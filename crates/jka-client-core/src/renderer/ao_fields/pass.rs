//! Draws cached AO fields over the scene. `Surfaces` first finds the surface at every pixel the fields
//! can reach; then each posed caster draws its field's box, instanced by field, multiplied into the color target.
use super::bake::{Field, RECEIVER_BIAS};
use crate::renderer::screen_slang::{self, ScreenShader};
use bytemuck::{Pod, Zeroable};
use glam::{Mat3, Mat4, Vec3};

/// Camera depth and packed normal (`ao_receiver.slang`).
const SURFACE_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rg32Uint;

/// `AoFrame` in ao_frame.slang.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct Frame {
    view_proj: [[f32; 4]; 4],
    inverse_view_proj: [[f32; 4]; 4],
    size: [f32; 4],
}

/// `Caster` in ao_field.slang.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct GpuCaster {
    world_to_local: [[f32; 4]; 4],
    local_to_world: [[f32; 4]; 4],
    minimum: [f32; 4],
    extent: [f32; 4],
    dims_strength: [f32; 4],
    own_minimum: [f32; 4],
    own_extent: [f32; 4],
    reach_minimum: [f32; 4],
    reach_extent: [f32; 4],
}
const _: () = assert!(std::mem::size_of::<GpuCaster>() == 240);

/// The surfaces a field leaves alone: those within its own model's bounds.
#[derive(Clone, Copy)]
pub(super) enum Spared {
    Nothing,
    /// The field's own caster.
    Caster,
    /// A whole character, by its bounds in render space: its bones do not shade each other either.
    Character(Vec3, Vec3),
}

/// A caster on screen, and the pixels [x0, y0, x1, y1] its box covers.
#[derive(Clone, Copy)]
pub(super) struct Caster {
    gpu: GpuCaster,
    rect: [u32; 4],
}

/// The camera one pass draws with.
pub(super) struct View {
    view_proj: Mat4,
    inverse: Mat4,
    size: (u32, u32),
    /// Pixels of `size` per pixel drawn, each way.
    step: u32,
}
impl View {
    pub(super) fn new(view_proj: Mat4, size: (u32, u32)) -> Option<Self> {
        let inverse = view_proj.inverse();
        (size.0 != 0 && size.1 != 0 && inverse.is_finite()).then_some(Self { view_proj, inverse, size, step: 1 })
    }
    /// The same camera at half the width and height.
    pub(super) fn halved(&self) -> Self { Self { step: 2, ..*self } }
    fn drawn_size(&self) -> (u32, u32) { (self.size.0.div_ceil(self.step), self.size.1.div_ceil(self.step)) }
    /// None when no pixel can be darkened.
    pub(super) fn caster(&self, field: &Field, matrix: Mat4, strength: f32, spared: Spared) -> Option<Caster> {
        let clip = self.view_proj * matrix;
        let (low, high) = field.reach?;
        let OnScreen { rect, crosses_near, far_depth } = on_screen(low, high, clip, self.drawn_size())?;
        // A box reaching the camera has no near side to draw: its far side stands in, before everything.
        let mirrored = front_faces_clockwise(clip) != crosses_near;
        let [nx, ny, nz] = field.dims.map(|d| d as f32);
        let flag = |on: bool| if on { 1.0 } else { 0.0 };
        // The kind of bounds, and how much of their size may be ground the model stands in.
        let (own_min, own_max, kind, sunk) = match spared {
            Spared::Nothing => (Vec3::ZERO, Vec3::ZERO, 0., 0.),
            Spared::Caster => (field.min + field.padding, field.max - field.padding, 1., 0.25),
            Spared::Character(min, max) => (min, max, 2., 1.),
        };
        Some(Caster {
            gpu: GpuCaster {
                world_to_local: matrix.inverse().to_cols_array_2d(),
                local_to_world: matrix.to_cols_array_2d(),
                minimum: field.min.extend(RECEIVER_BIAS).to_array(),
                extent: (field.max - field.min).extend(far_depth).to_array(),
                dims_strength: [nx, ny, nz, strength],
                own_minimum: own_min.extend(kind).to_array(),
                own_extent: (own_max - own_min).extend(sunk).to_array(),
                reach_minimum: low.extend(flag(crosses_near)).to_array(),
                reach_extent: (high - low).extend(flag(mirrored)).to_array(),
            },
            rect,
        })
    }
    pub(super) fn frame(&self) -> Frame {
        Frame {
            view_proj: self.view_proj.to_cols_array_2d(),
            inverse_view_proj: self.inverse.to_cols_array_2d(),
            size: [self.size.0 as f32, self.size.1 as f32, 0., 0.],
        }
    }
    /// For ao_world.slang.
    pub(super) fn debug_frame(&self, time: f32, baked: bool) -> Frame {
        let mut frame = self.frame();
        frame.size[2] = time;
        frame.size[3] = f32::from(baked);
        frame
    }
    pub(super) fn pixels(&self) -> u64 {
        let (width, height) = self.drawn_size();
        u64::from(width) * u64::from(height)
    }
}
impl Caster {
    pub(super) fn pixels(&self) -> u64 {
        let [x0, y0, x1, y1] = self.rect;
        u64::from(x1 - x0) * u64::from(y1 - y0)
    }
}

/// Whether a triangle wound outward (counter-clockwise from outside) is clockwise on screen when it faces the camera.
fn front_faces_clockwise(clip: Mat4) -> bool {
    let row = |i: usize| clip.row(i).truncate();
    Mat3::from_cols(row(0), row(1), row(3)).determinant() > 0.
}

/// Color and depth formats. The late pass draws on resolved color, the reef on the scene's samples.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Target {
    pub format: wgpu::TextureFormat,
    pub color_samples: u32,
    pub depth_samples: u32,
    /// 1, or 2 for a target of its own at half the width and height (`HalfPass`).
    pub step: u32,
}

impl Target {
    /// Depth can only be tested at the color's sample count; otherwise the pass resolves its own.
    fn tests_scene_depth(self) -> bool { self.step == 1 && self.color_samples == self.depth_samples }
}

/// The per-pixel surfaces, shared by every field pass at one size.
pub(super) struct Surfaces {
    size: (u32, u32),
    surface: wgpu::TextureView,
    depth: Option<wgpu::TextureView>,
}
impl Surfaces {
    /// `own_depth`: some pass cannot test the scene depth.
    fn new(device: &wgpu::Device, size: (u32, u32), own_depth: bool) -> Self {
        let texture = |label, format, usage| device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | usage,
            view_formats: &[],
        }).create_view(&Default::default());
        Self {
            size,
            surface: texture("AO field surfaces", SURFACE_FORMAT, wgpu::TextureUsages::TEXTURE_BINDING),
            depth: own_depth.then(|| texture("AO field depth", crate::renderer::depth_format(), wgpu::TextureUsages::empty())),
        }
    }
    /// The surfaces for this frame's size, made again when it or the need for depth changed.
    pub(super) fn sized<'a>(slot: &'a mut Option<Self>, device: &wgpu::Device, view: &View, target: Target) -> &'a Self {
        let own_depth = !target.tests_scene_depth();
        if slot.as_ref().is_none_or(|s| s.size != view.drawn_size() || (own_depth && s.depth.is_none())) {
            *slot = Some(Self::new(device, view.drawn_size(), own_depth));
        }
        slot.as_ref().unwrap()
    }
}

pub(super) struct FieldPass {
    pub(super) target: Target,
    surface_layout: wgpu::BindGroupLayout,
    surface_pipeline: wgpu::RenderPipeline,
    field_layout: wgpu::BindGroupLayout,
    field_pipeline: wgpu::RenderPipeline,
    /// Counts boxes instead of shading them; made when r_aoDebug first asks.
    overlap_pipeline: Option<wgpu::RenderPipeline>,
    frame: wgpu::Buffer,
    casters: wgpu::Buffer,
}
impl FieldPass {
    /// `texture_layout` is the layout of one field's bind group.
    pub(super) fn new(device: &wgpu::Device, texture_layout: &wgpu::BindGroupLayout, target: Target, capacity: usize) -> Self {
        let caster_size = std::mem::size_of::<GpuCaster>() as u64;
        let buffer = |label, size, usage| device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label),
            size,
            usage: usage | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let frame = buffer("AO field frame", std::mem::size_of::<Frame>() as u64, wgpu::BufferUsages::UNIFORM);
        let casters = buffer("AO field casters", capacity as u64 * caster_size, wgpu::BufferUsages::STORAGE);
        let entry = |binding, visibility, ty| wgpu::BindGroupLayoutEntry { binding, visibility, ty, count: None };
        let uniform = |visibility| entry(0, visibility, wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: std::num::NonZeroU64::new(std::mem::size_of::<Frame>() as u64),
        });
        let texture = |sample_type, multisampled| wgpu::BindingType::Texture {
            sample_type,
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled,
        };
        let surface_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("AO field surface layout"),
            entries: &[
                uniform(wgpu::ShaderStages::FRAGMENT),
                entry(1, wgpu::ShaderStages::FRAGMENT, texture(wgpu::TextureSampleType::Depth, target.depth_samples > 1)),
            ],
        });
        let field_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("AO field frame layout"),
            entries: &[
                uniform(wgpu::ShaderStages::VERTEX_FRAGMENT),
                entry(1, wgpu::ShaderStages::VERTEX_FRAGMENT, wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Storage { read_only: true },
                    has_dynamic_offset: false,
                    min_binding_size: std::num::NonZeroU64::new(caster_size),
                }),
                entry(2, wgpu::ShaderStages::FRAGMENT, texture(wgpu::TextureSampleType::Uint, false)),
            ],
        });
        let mut defines = String::new();
        if target.depth_samples > 1 {
            defines += &format!("#define DJK_SAMPLES {}u\n", target.depth_samples);
        }
        if !target.tests_scene_depth() {
            defines += "#define DJK_WRITE_DEPTH\n";
        }
        defines += &step_define(target);
        let surface_pipeline = pipeline(device, "AO field surfaces", ScreenShader::AoReceiver, &defines, &[Some(&surface_layout)], Raster {
            primitive: wgpu::PrimitiveState::default(),
            depth: (!target.tests_scene_depth()).then_some((true, wgpu::CompareFunction::Always)),
            samples: 1,
            vertices: &[],
        }, wgpu::ColorTargetState { format: SURFACE_FORMAT, blend: None, write_mask: wgpu::ColorWrites::ALL });
        let field_pipeline = field_pipeline(device, &field_layout, texture_layout, target, false);
        Self { target, surface_layout, surface_pipeline, field_layout, field_pipeline, overlap_pipeline: None, frame, casters }
    }

    /// `overlap`, the layout of one field's bind group, counts the boxes over each pixel instead of shading.
    /// `groups` pairs each field with its casters; their total is at most the pass's capacity.
    /// Returns the pixels [x0, y0, x1, y1] drawn within, if any. A half-resolution target is cleared first.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw(
        &mut self, device: &wgpu::Device, queue: &wgpu::Queue, encoder: &mut wgpu::CommandEncoder,
        overlap: Option<&wgpu::BindGroupLayout>, view: &View, surfaces: &Surfaces, groups: &[(&wgpu::BindGroup, Vec<Caster>)],
        depth: &wgpu::TextureView, color: &wgpu::TextureView, resolve: Option<&wgpu::TextureView>,
    ) -> Option<[u32; 4]> {
        if let (Some(texture_layout), None) = (overlap, &self.overlap_pipeline) {
            self.overlap_pipeline = Some(field_pipeline(device, &self.field_layout, texture_layout, self.target, true));
        }
        let field_pipeline = self.overlap_pipeline.as_ref().filter(|_| overlap.is_some()).unwrap_or(&self.field_pipeline);
        let casters = || groups.iter().flat_map(|(_, casters)| casters);
        let [x0, y0, x1, y1] = casters().map(|c| c.rect)
            .reduce(|a, b| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])])?;
        let packed: Vec<GpuCaster> = casters().map(|c| c.gpu).collect();
        queue.write_buffer(&self.casters, 0, bytemuck::cast_slice(&packed));
        queue.write_buffer(&self.frame, 0, bytemuck::bytes_of(&view.frame()));
        let own_depth = if self.target.tests_scene_depth() { None } else { surfaces.depth.as_ref() };
        let bind = |label, layout, entries: &[wgpu::BindingResource<'_>]| {
            let entries: Vec<_> = entries.iter().enumerate()
                .map(|(binding, resource)| wgpu::BindGroupEntry { binding: binding as u32, resource: resource.clone() }).collect();
            device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some(label), layout, entries: &entries })
        };
        let surface_group = bind("AO field surface binding", &self.surface_layout,
            &[self.frame.as_entire_binding(), wgpu::BindingResource::TextureView(depth)]);
        let field_group = bind("AO field frame binding", &self.field_layout,
            &[self.frame.as_entire_binding(), self.casters.as_entire_binding(), wgpu::BindingResource::TextureView(&surfaces.surface)]);
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("AO field surfaces"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &surfaces.surface,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: own_depth.map(|view| wgpu::RenderPassDepthStencilAttachment {
                    view,
                    depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(0.), store: wgpu::StoreOp::Store }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            pass.set_pipeline(&self.surface_pipeline);
            pass.set_bind_group(0, &surface_group, &[]);
            pass.set_scissor_rect(x0, y0, x1 - x0, y1 - y0);
            pass.draw(0..3, 0..1);
        }
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("AO fields"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: color,
                depth_slice: None,
                resolve_target: resolve,
                ops: wgpu::Operations {
                    load: if self.target.step == 1 { wgpu::LoadOp::Load } else { wgpu::LoadOp::Clear(wgpu::Color::WHITE) },
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: own_depth.unwrap_or(depth),
                depth_ops: None, // read-only
                stencil_ops: None,
            }),
            ..Default::default()
        });
        pass.set_pipeline(field_pipeline);
        pass.set_bind_group(0, &field_group, &[]);
        let mut first = 0;
        for (field, casters) in groups {
            let end = first + casters.len() as u32;
            pass.set_bind_group(1, *field, &[]);
            pass.draw(0..14, first..end);
            first = end;
        }
        Some([x0, y0, x1, y1])
    }
}

fn step_define(target: Target) -> String {
    if target.step == 1 { String::new() } else { format!("#define DJK_STEP {}\n", target.step) }
}

/// The fields at half the width and height, multiplied together in a target of their own
/// and then over the scene (`r_aoHalfRes`).
pub(super) struct HalfPass {
    fields: FieldPass,
    surfaces: Option<Surfaces>,
    occlusion: Option<((u32, u32), wgpu::TextureView)>,
    layout: wgpu::BindGroupLayout,
    composite: wgpu::RenderPipeline,
}
impl HalfPass {
    const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::R16Float;

    pub(super) fn new(device: &wgpu::Device, texture_layout: &wgpu::BindGroupLayout, scene: Target, capacity: usize) -> Self {
        let target = Target { format: Self::FORMAT, color_samples: 1, depth_samples: scene.depth_samples, step: 2 };
        let texture = |binding, sample_type, multisampled| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture { sample_type, view_dimension: wgpu::TextureViewDimension::D2, multisampled },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("AO field composite layout"),
            entries: &[
                texture(0, wgpu::TextureSampleType::Depth, scene.depth_samples > 1),
                texture(1, wgpu::TextureSampleType::Uint, false),
                texture(2, wgpu::TextureSampleType::Float { filterable: false }, false),
            ],
        });
        let defines = if scene.depth_samples > 1 { format!("#define DJK_SAMPLES {}u\n", scene.depth_samples) } else { String::new() };
        let composite = pipeline(device, "AO field composite", ScreenShader::AoComposite, &defines, &[Some(&layout)], Raster {
            primitive: wgpu::PrimitiveState::default(),
            depth: None,
            samples: 1,
            vertices: &[],
        }, multiplied(scene.format));
        Self { fields: FieldPass::new(device, texture_layout, target, capacity), surfaces: None, occlusion: None, layout, composite }
    }

    /// `view` is halved, and so are the casters' pixels.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw(
        &mut self, device: &wgpu::Device, queue: &wgpu::Queue, encoder: &mut wgpu::CommandEncoder, view: &View,
        groups: &[(&wgpu::BindGroup, Vec<Caster>)], depth: &wgpu::TextureView, color: &wgpu::TextureView,
    ) {
        let size = view.drawn_size();
        if self.occlusion.as_ref().is_none_or(|(at, _)| *at != size) {
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("Half-resolution AO fields"),
                size: wgpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: Self::FORMAT,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            });
            self.occlusion = Some((size, texture.create_view(&Default::default())));
        }
        let Some((_, occlusion)) = &self.occlusion else { return; };
        let surfaces = Surfaces::sized(&mut self.surfaces, device, view, self.fields.target);
        let Some([x0, y0, x1, y1]) = self.fields.draw(
            device, queue, encoder, None, view, surfaces, groups, depth, occlusion, None) else { return; };
        let entry = |binding, view| wgpu::BindGroupEntry { binding, resource: wgpu::BindingResource::TextureView(view) };
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("AO field composite binding"),
            layout: &self.layout,
            entries: &[entry(0, depth), entry(1, &surfaces.surface), entry(2, occlusion)],
        });
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("AO field composite"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: color,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
            })],
            ..Default::default()
        });
        // Pixel 2i - 1 also blends in texel i.
        let (left, top) = ((x0 * 2).saturating_sub(1), (y0 * 2).saturating_sub(1));
        let (right, bottom) = ((x1 * 2).min(view.size.0), (y1 * 2).min(view.size.1));
        pass.set_pipeline(&self.composite);
        pass.set_bind_group(0, &group, &[]);
        pass.set_scissor_rect(left, top, right - left, bottom - top);
        pass.draw(0..3, 0..1);
    }
}

/// A color target multiplied by what is drawn.
fn multiplied(format: wgpu::TextureFormat) -> wgpu::ColorTargetState {
    blended(format, wgpu::BlendFactor::Dst, wgpu::BlendFactor::Zero)
}
fn blended(format: wgpu::TextureFormat, src_factor: wgpu::BlendFactor, dst_factor: wgpu::BlendFactor) -> wgpu::ColorTargetState {
    wgpu::ColorTargetState {
        format,
        blend: Some(wgpu::BlendState {
            color: wgpu::BlendComponent { src_factor, dst_factor, operation: wgpu::BlendOperation::Add },
            alpha: wgpu::BlendComponent::REPLACE,
        }),
        write_mask: wgpu::ColorWrites::COLOR,
    }
}

/// What differs between the AO pipelines apart from shader, bindings and color.
pub(super) struct Raster<'a> {
    pub(super) primitive: wgpu::PrimitiveState,
    /// Whether depth is written, and how it is tested.
    pub(super) depth: Option<(bool, wgpu::CompareFunction)>,
    pub(super) samples: u32,
    pub(super) vertices: &'a [Option<wgpu::VertexBufferLayout<'a>>],
}
pub(super) fn pipeline(
    device: &wgpu::Device, label: &str, shader_id: ScreenShader, defines: &str,
    layouts: &[Option<&wgpu::BindGroupLayout>], raster: Raster<'_>, color: wgpu::ColorTargetState,
) -> wgpu::RenderPipeline {
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some(label), bind_group_layouts: layouts, immediate_size: 0,
    });
    let shader = crate::renderer::slang_source::no_module(device);
    screen_slang::render_defined(device, shader_id, defines, &wgpu::RenderPipelineDescriptor {
        label: Some(label),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs_main"),
            compilation_options: Default::default(),
            buffers: raster.vertices,
        },
        primitive: raster.primitive,
        depth_stencil: raster.depth.map(|(write, compare)| wgpu::DepthStencilState {
            format: crate::renderer::depth_format(),
            depth_write_enabled: Some(write),
            depth_compare: Some(compare),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: wgpu::MultisampleState { count: raster.samples, ..Default::default() },
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fs_main"),
            compilation_options: Default::default(),
            targets: &[Some(color)],
        }),
        multiview_mask: None,
        cache: crate::pipeline_cache::get().as_ref(),
    })
}
/// Draws field boxes: multiplied into the color, or for `overlap` counted into it.
fn field_pipeline(
    device: &wgpu::Device, field_layout: &wgpu::BindGroupLayout, texture_layout: &wgpu::BindGroupLayout,
    target: Target, overlap: bool,
) -> wgpu::RenderPipeline {
    let (defines, color) = if overlap {
        ("#define DJK_OVERLAP\n".to_owned(), blended(target.format, wgpu::BlendFactor::One, wgpu::BlendFactor::One))
    } else {
        (step_define(target), multiplied(target.format))
    };
    pipeline(device, "AO field boxes", ScreenShader::AoField, &defines, &[Some(field_layout), Some(texture_layout)], Raster {
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleStrip,
            front_face: wgpu::FrontFace::Ccw,
            cull_mode: Some(wgpu::Face::Back),
            ..Default::default()
        },
        depth: Some((false, crate::renderer::camera_depth_compare())),
        samples: target.color_samples,
        vertices: &[],
    }, color)
}

struct OnScreen {
    /// [x0, y0, x1, y1].
    rect: [u32; 4],
    crosses_near: bool,
    /// Depth of the box's farthest corner (reversed: nothing in the box is less).
    far_depth: f32,
}
/// Where a box is on screen, or None when it is off it.
fn on_screen(min: Vec3, max: Vec3, clip: Mat4, size: (u32, u32)) -> Option<OnScreen> {
    let mut lo = Vec3::splat(f32::INFINITY);
    let mut hi = Vec3::splat(f32::NEG_INFINITY);
    let mut crosses_near = false;
    let mut far_depth = 1f32;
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
        far_depth = far_depth.min(q.z);
        lo = lo.min(q);
        hi = hi.max(q);
    }
    if outside.iter().any(|&out| out) {
        return None;
    }
    if crosses_near {
        return Some(OnScreen { rect: [0, 0, size.0, size.1], crosses_near, far_depth });
    }
    if lo.x > 1. || hi.x < -1. || lo.y > 1. || hi.y < -1. || hi.z < 0. {
        return None;
    }
    let (w, h) = (size.0 as f32, size.1 as f32);
    let x0 = ((lo.x * 0.5 + 0.5) * w - 1.).floor().clamp(0., w) as u32;
    let x1 = ((hi.x * 0.5 + 0.5) * w + 1.).ceil().clamp(0., w) as u32;
    let y0 = ((0.5 - hi.y * 0.5) * h - 1.).floor().clamp(0., h) as u32;
    let y1 = ((0.5 - lo.y * 0.5) * h + 1.).ceil().clamp(0., h) as u32;
    (x1 > x0 && y1 > y0).then_some(OnScreen { rect: [x0, y0, x1, y1], crosses_near, far_depth })
}
