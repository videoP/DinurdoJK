//! Heat haze: hot air over lava, above Ninja flames and around modern saber blades.
//!
//! Every source adds a screen-space deflection into one half-size vector
//! buffer; one pass then moves the HDR scene by the sum. The split between
//! accumulating and applying, and the soft depth threshold of the apply pass,
//! follow Unreal's distortion pass (DistortionRendering.cpp, Distort*.usf).
//! The deflection is the gradient of a rising noise field baked here.
//!
//! Runs on the HDR scene before post, before the flame layer lands, so flames
//! and blades stay sharp in front of the moving background. Nothing runs
//! without a source on screen, and the targets are freed a while after the last.
use super::ninja_fire::NinjaFireState;
use super::slang_source::{SlangSource, slang_file};
use super::{CloudForegroundBlade, Renderer, aabb_intersects_clip_frustum, aabb_screen_rect};
use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3};
use std::sync::atomic::{AtomicU32, Ordering};

pub mod lava;

/// Lattice cells of the noise per tile (HEAT_NOISE_FEATURES in the shader).
const NOISE_CELLS: usize = 6;
const NOISE_SIZE: usize = 48;
/// The shaders' clock repeats after this many seconds without a seam.
const CLOCK_WRAP: f32 = 1200.0;
const VECTOR_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::R32Float;
const MAX_BLADES: usize = 32;
/// Reach of a blade's hot air in blade radii (BLADE_AIR in the shader).
const BLADE_AIR: f32 = 5.5;
/// Frames without a source before the targets are freed.
const IDLE_FRAMES: u32 = 1200;

/// Heat a blade gives off at `r_saberHeatHaze 1`; the bend is linear in it.
const BLADE_HEAT: f32 = 0.5;
/// Bits of the f32 strength of `r_saberHeatHaze`.
static SABER_STRENGTH: AtomicU32 = AtomicU32::new(0x3f80_0000);
pub fn saber_strength() -> f32 { f32::from_bits(SABER_STRENGTH.load(Ordering::Relaxed)) }
pub fn set_saber_strength(value: f32) {
    SABER_STRENGTH.store(value.clamp(0.0, 3.0).to_bits(), Ordering::Relaxed);
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct HeatUniform {
    view_proj: [[f32; 4]; 4],
    inv_view_proj: [[f32; 4]; 4],
    eye_time: [f32; 4],
    right_aspect: [f32; 4],
    up_focal: [f32; 4],
    inv_size: [f32; 4],
    control: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Blade {
    base: [f32; 4],
    tip: [f32; 4],
}

/// The frame the haze is drawn into.
pub(super) struct HeatView<'a> {
    pub scene: &'a wgpu::TextureView,
    pub scene_texture: &'a wgpu::Texture,
    /// Hardware depth (reversed, `samples` per pixel) at `render_size`.
    pub depth: &'a wgpu::TextureView,
    pub samples: u32,
    pub render_size: [u32; 2],
    /// Without temporal jitter.
    pub view_proj: Mat4,
    pub eye: Vec3,
    pub time: f32,
}

/// Normalized screen rectangle: left, top, right, bottom.
#[derive(Clone, Copy)]
pub(super) struct ScreenRect([f32; 4]);

impl ScreenRect {
    const EMPTY: Self = Self([1.0, 1.0, 0.0, 0.0]);

    fn add(&mut self, other: Self) {
        for i in 0..2 {
            self.0[i] = self.0[i].min(other.0[i]);
            self.0[i + 2] = self.0[i + 2].max(other.0[i + 2]);
        }
    }

    /// The box on screen, or `None` when no part of it is.
    fn of_box(lo: Vec3, hi: Vec3, view_proj: Mat4) -> Option<Self> {
        let (lo, hi) = (lo.to_array(), hi.to_array());
        if !aabb_intersects_clip_frustum(lo, hi, view_proj) {
            return None;
        }
        // A box reaching behind the eye can cover any part of the screen.
        let (left, top, right, bottom) = aabb_screen_rect(lo, hi, view_proj, 1, 1).unwrap_or((0.0, 0.0, 1.0, 1.0));
        Some(Self([left, top, right, bottom]))
    }

    /// The part of the screen the boxes cover.
    pub(super) fn of_boxes(boxes: impl Iterator<Item = (Vec3, Vec3)>, view_proj: Mat4) -> Option<Self> {
        let mut rect: Option<Self> = None;
        for area in boxes.filter_map(|(lo, hi)| Self::of_box(lo, hi, view_proj)) {
            rect.get_or_insert(Self::EMPTY).add(area);
        }
        rect
    }

    /// Pixels of a `size` target, grown by `pad` of the screen on each side.
    fn scissor(self, size: [u32; 2], pad: f32) -> Option<[u32; 4]> {
        let edge = |value: f32, size: u32, up: bool| {
            let value = value * size as f32;
            (if up { value.ceil() } else { value.floor() }).clamp(0.0, size as f32) as u32
        };
        let (x, y) = (edge(self.0[0] - pad, size[0], false), edge(self.0[1] - pad, size[1], false));
        let (right, bottom) = (edge(self.0[2] + pad, size[0], true), edge(self.0[3] + pad, size[1], true));
        (right > x && bottom > y).then(|| [x, y, right - x, bottom - y])
    }
}

struct Targets {
    depth: wgpu::TextureView,
    vectors: wgpu::TextureView,
    warped: wgpu::TextureView,
    render_size: [u32; 2],
    scene_size: [u32; 2],
    format: wgpu::TextureFormat,
    /// Views bound below that belong to the renderer.
    device_depth: wgpu::TextureView,
    scene: wgpu::TextureView,
    depth_group: wgpu::BindGroup,
    shared_group: wgpu::BindGroup,
    warp_group: wgpu::BindGroup,
    resolve_group: wgpu::BindGroup,
}

pub(super) struct Gpu {
    shader: SlangSource,
    uniform: wgpu::Buffer,
    uniform_layout: wgpu::BindGroupLayout,
    uniform_group: wgpu::BindGroup,
    /// Group 2 of every source: uniform, nearest depth, noise.
    pub(super) shared_layout: wgpu::BindGroupLayout,
    screen_layout: wgpu::BindGroupLayout,
    noise: wgpu::TextureView,
    repeat: wgpu::Sampler,
    clamp: wgpu::Sampler,
    blades: wgpu::Buffer,
    blade_pipeline: wgpu::RenderPipeline,
    /// By sample count.
    depth: Option<(u32, wgpu::BindGroupLayout, wgpu::RenderPipeline)>,
    /// By scene format: warp, then resolve.
    screen: Option<(wgpu::TextureFormat, [wgpu::RenderPipeline; 2])>,
    targets: Option<Targets>,
}

#[derive(Default)]
pub(super) struct HeatHaze {
    gpu: Option<Box<Gpu>>,
    failed: bool,
    idle: u32,
    blades: Vec<Blade>,
    pub(super) lava: lava::LavaHazeState,
}

impl HeatHaze {
    pub(super) fn failed(&self) -> bool { self.failed }

    fn select_blades(&mut self, blades: &[CloudForegroundBlade], view: &HeatView<'_>) -> Option<ScreenRect> {
        self.blades.clear();
        let strength = saber_strength();
        if strength <= 0.0 { return None; }
        let mut rect: Option<ScreenRect> = None;
        for blade in blades.iter().take(MAX_BLADES) {
            let (start, end) = (Vec3::from(blade.start), Vec3::from(blade.end));
            if start.distance_squared(end) < 1.0 { continue; }
            let reach = Vec3::splat(blade.radius * BLADE_AIR);
            let Some(area) = ScreenRect::of_box(start.min(end) - reach, start.max(end) + reach, view.view_proj) else { continue; };
            rect.get_or_insert(ScreenRect::EMPTY).add(area);
            self.blades.push(Blade {
                base: start.extend(strength * BLADE_HEAT).to_array(),
                tip: end.extend(blade.radius).to_array(),
            });
        }
        rect
    }
}

impl Renderer {
    /// The whole haze at the HDR post point, then the flame layer that waited
    /// for it. Takes disjoint renderer fields: the frame keeps `self` partly
    /// borrowed where this runs.
    #[allow(clippy::too_many_arguments)]
    pub(in crate::renderer) fn encode_heat_haze(
        haze: &mut HeatHaze, fire: &mut NinjaFireState, lava: bool,
        blades: &[CloudForegroundBlade],
        device: &wgpu::Device, queue: &wgpu::Queue, encoder: &mut wgpu::CommandEncoder, view: &HeatView<'_>,
    ) {
        let flames = fire.take_haze_composite();
        if !haze.failed {
            if let Err(error) = encode(haze, fire, flames, lava, blades, device, queue, encoder, view) {
                log::warn!("[HEAT HAZE] off ({error})");
                haze.failed = true;
                haze.gpu = None;
            }
        }
        if flames {
            // The world pass left the flames out this frame; they must always land.
            fire.composite_after_haze(device, encoder, view.scene, view.scene_texture.format());
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn encode(
    haze: &mut HeatHaze, fire: &mut NinjaFireState, flames: bool, lava: bool,
    blades: &[CloudForegroundBlade],
    device: &wgpu::Device, queue: &wgpu::Queue, encoder: &mut wgpu::CommandEncoder, view: &HeatView<'_>,
) -> Result<(), String> {
    let blade_rect = haze.select_blades(blades, view);
    let flame_rect = flames.then(|| fire.haze_bounds(view.view_proj)).flatten();
    let lava_rect = lava.then(|| haze.lava.bounds_on_screen(view.view_proj)).flatten();
    let mut rect = ScreenRect::EMPTY;
    for area in [blade_rect, flame_rect, lava_rect].into_iter().flatten() { rect.add(area); }
    let scene_size = [view.scene_texture.width(), view.scene_texture.height()];
    let vector_size = view.render_size.map(|size| size.div_ceil(2).max(1));
    let (Some(depth_rect), Some(vector_rect), Some(scene_rect)) = (
        rect.scissor(vector_size, 0.04), rect.scissor(vector_size, 0.0), rect.scissor(scene_size, 0.0),
    ) else {
        haze.idle += 1;
        if haze.idle > IDLE_FRAMES {
            if let Some(gpu) = &mut haze.gpu { gpu.targets = None; }
        }
        return Ok(());
    };
    haze.idle = 0;
    if haze.gpu.is_none() {
        haze.gpu = Some(Box::new(Gpu::new(device, queue)?));
    }
    let gpu = haze.gpu.as_mut().expect("heat haze created");
    gpu.prepare(device, view, scene_size, vector_size)?;
    if flame_rect.is_some() { fire.ensure_haze_pipelines(device, &gpu.shared_layout)?; }
    if lava_rect.is_some() { haze.lava.prepare_draw(device, queue, &gpu.shared_layout)?; }

    let debug = lava::debug_mode();
    let [right, up] = [0, 1].map(|row| view.view_proj.row(row).truncate());
    let uniform = HeatUniform {
        view_proj: view.view_proj.to_cols_array_2d(),
        inv_view_proj: view.view_proj.inverse().to_cols_array_2d(),
        eye_time: view.eye.extend(view.time.rem_euclid(CLOCK_WRAP)).to_array(),
        right_aspect: right.normalize_or_zero().extend(view.render_size[1] as f32 / view.render_size[0].max(1) as f32).to_array(),
        up_focal: up.normalize_or_zero().extend(0.5 * up.length()).to_array(),
        inv_size: [
            1.0 / vector_size[0] as f32, 1.0 / vector_size[1] as f32,
            1.0 / scene_size[0].max(1) as f32, 1.0 / scene_size[1].max(1) as f32,
        ],
        control: [if debug == 2 { 6.0 } else { 1.0 }, f32::from(u8::from(debug == 1)), 0.0, 0.0],
    };
    queue.write_buffer(&gpu.uniform, 0, bytemuck::bytes_of(&uniform));
    if !haze.blades.is_empty() {
        queue.write_buffer(&gpu.blades, 0, bytemuck::cast_slice(&haze.blades));
    }

    let targets = gpu.targets.as_ref().expect("heat haze targets");
    let (_, _, depth_pipeline) = gpu.depth.as_ref().expect("heat haze depth pipeline");
    let (_, [warp, resolve]) = gpu.screen.as_ref().expect("heat haze screen pipelines");
    let begin = |encoder: &mut wgpu::CommandEncoder, label, view: &wgpu::TextureView, load, [x, y, w, h]: [u32; 4]| {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some(label),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view, depth_slice: None, resolve_target: None,
                ops: wgpu::Operations { load, store: wgpu::StoreOp::Store },
            })],
            ..Default::default()
        }).forget_lifetime();
        pass.set_scissor_rect(x, y, w, h);
        pass
    };
    {
        let clear = wgpu::LoadOp::Clear(wgpu::Color { r: 65000.0, ..wgpu::Color::BLACK });
        let mut pass = begin(encoder, "Heat haze depth", &targets.depth, clear, depth_rect);
        pass.set_pipeline(depth_pipeline);
        pass.set_bind_group(0, &targets.depth_group, &[]);
        pass.set_bind_group(2, &gpu.uniform_group, &[]);
        pass.draw(0..3, 0..1);
    }
    {
        let clear = wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT);
        let mut pass = begin(encoder, "Heat haze vectors", &targets.vectors, clear, vector_rect);
        pass.set_bind_group(2, &targets.shared_group, &[]);
        if let Some(area) = lava_rect.and_then(|rect| rect.scissor(vector_size, 0.0)) {
            pass.set_scissor_rect(area[0], area[1], area[2], area[3]);
            haze.lava.draw(&mut pass);
            pass.set_scissor_rect(vector_rect[0], vector_rect[1], vector_rect[2], vector_rect[3]);
        }
        if flame_rect.is_some() { fire.draw_haze(&mut pass); }
        if !haze.blades.is_empty() {
            pass.set_pipeline(&gpu.blade_pipeline);
            pass.set_bind_group(2, &targets.shared_group, &[]);
            pass.set_vertex_buffer(0, gpu.blades.slice(..));
            pass.draw(0..6, 0..haze.blades.len() as u32);
        }
    }
    for (label, target, load, pipeline, group) in [
        ("Heat haze warp", &targets.warped, wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), warp, &targets.warp_group),
        ("Heat haze resolve", view.scene, wgpu::LoadOp::Load, resolve, &targets.resolve_group),
    ] {
        let mut pass = begin(encoder, label, target, load, scene_rect);
        pass.set_pipeline(pipeline);
        pass.set_bind_group(1, group, &[]);
        pass.set_bind_group(2, &targets.shared_group, &[]);
        pass.draw(0..3, 0..1);
    }
    Ok(())
}

pub(super) fn resolve_scopes(memory: wgpu::ErrorScopeGuard, validation: wgpu::ErrorScopeGuard) -> Result<(), String> {
    super::ninja_fire::resolve_scopes(memory, validation)
}

/// A pipeline adding deflection vectors to the shared buffer.
pub(super) fn source_pipeline(
    device: &wgpu::Device, label: &str, layout: &wgpu::PipelineLayout,
    (vertex, vertex_entry): (&wgpu::ShaderModule, &str), (fragment, fragment_entry): (&wgpu::ShaderModule, &str),
    buffers: &[Option<wgpu::VertexBufferLayout<'_>>],
) -> wgpu::RenderPipeline {
    let add = wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Add,
    };
    pipeline(device, label, layout, (vertex, vertex_entry), (fragment, fragment_entry), buffers,
        wgpu::ColorTargetState {
            format: VECTOR_FORMAT, blend: Some(wgpu::BlendState { color: add, alpha: add }), write_mask: wgpu::ColorWrites::ALL,
        })
}

fn pipeline(
    device: &wgpu::Device, label: &str, layout: &wgpu::PipelineLayout,
    vertex: (&wgpu::ShaderModule, &str), fragment: (&wgpu::ShaderModule, &str),
    buffers: &[Option<wgpu::VertexBufferLayout<'_>>], target: wgpu::ColorTargetState,
) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(label),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: vertex.0, entry_point: Some(vertex.1), buffers, compilation_options: Default::default(),
        },
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        fragment: Some(wgpu::FragmentState {
            module: fragment.0, entry_point: Some(fragment.1), compilation_options: Default::default(), targets: &[Some(target)],
        }),
        multiview_mask: None,
        cache: crate::pipeline_cache::get().as_ref(),
    })
}

fn texture_entry(binding: u32, sample_type: wgpu::TextureSampleType, view_dimension: wgpu::TextureViewDimension, multisampled: bool) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding, visibility: wgpu::ShaderStages::FRAGMENT, count: None,
        ty: wgpu::BindingType::Texture { sample_type, view_dimension, multisampled },
    }
}

fn view_entry(binding: u32, view: &wgpu::TextureView) -> wgpu::BindGroupEntry<'_> {
    wgpu::BindGroupEntry { binding, resource: wgpu::BindingResource::TextureView(view) }
}

fn sampler_entry(binding: u32, sampler: &wgpu::Sampler) -> wgpu::BindGroupEntry<'_> {
    wgpu::BindGroupEntry { binding, resource: wgpu::BindingResource::Sampler(sampler) }
}

const FILTERED: wgpu::TextureSampleType = wgpu::TextureSampleType::Float { filterable: true };
const UNFILTERED: wgpu::TextureSampleType = wgpu::TextureSampleType::Float { filterable: false };
const D2: wgpu::TextureViewDimension = wgpu::TextureViewDimension::D2;

impl Gpu {
    fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Result<Self, String> {
        let validation = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let memory = device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let shader = SlangSource::new(slang_file!("effects/heat_haze"));
        let uniform_entry = wgpu::BindGroupLayoutEntry {
            binding: 0, visibility: wgpu::ShaderStages::VERTEX_FRAGMENT, count: None,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false,
                min_binding_size: wgpu::BufferSize::new(std::mem::size_of::<HeatUniform>() as u64),
            },
        };
        let filtering = |binding| wgpu::BindGroupLayoutEntry {
            binding, visibility: wgpu::ShaderStages::FRAGMENT, count: None,
            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
        };
        let layout = |label, entries: &[wgpu::BindGroupLayoutEntry]| device.create_bind_group_layout(
            &wgpu::BindGroupLayoutDescriptor { label: Some(label), entries });
        let uniform_layout = layout("Heat haze view", &[uniform_entry]);
        let shared_layout = layout("Heat haze source", &[
            uniform_entry, texture_entry(1, UNFILTERED, D2, false),
            texture_entry(2, FILTERED, wgpu::TextureViewDimension::D3, false), filtering(3),
        ]);
        let screen_layout = layout("Heat haze screen", &[
            texture_entry(0, FILTERED, D2, false), texture_entry(1, FILTERED, D2, false), filtering(2),
        ]);
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Heat haze view"), size: std::mem::size_of::<HeatUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false,
        });
        let uniform_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Heat haze view"), layout: &uniform_layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: uniform.as_entire_binding() }],
        });
        let sampler = |address_mode| device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Heat haze"),
            address_mode_u: address_mode, address_mode_v: address_mode, address_mode_w: address_mode,
            mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let blades = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Heat haze blades"), size: (MAX_BLADES * std::mem::size_of::<Blade>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false,
        });
        let blade_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Heat haze blades"), bind_group_layouts: &[None, None, Some(&shared_layout)], immediate_size: 0,
        });
        let blade_pipeline = source_pipeline(device, "Heat haze blades", &blade_layout,
            (&shader.vertex(device, "heat_blade_vertex"), "heat_blade_vertex"),
            (&shader.fragment(device, "heat_blade_fragment"), "heat_blade_fragment"),
            &[Some(wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<Blade>() as u64, step_mode: wgpu::VertexStepMode::Instance,
                attributes: &wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4],
            })]);
        let noise = noise_texture(device, queue);
        let (repeat, clamp) = (sampler(wgpu::AddressMode::Repeat), sampler(wgpu::AddressMode::ClampToEdge));
        resolve_scopes(memory, validation)?;
        Ok(Self {
            shader, uniform, uniform_layout, uniform_group, shared_layout, screen_layout, noise, repeat, clamp,
            blades, blade_pipeline, depth: None, screen: None, targets: None,
        })
    }

    /// Targets, pipelines and bind groups for this frame's scene.
    fn prepare(&mut self, device: &wgpu::Device, view: &HeatView<'_>, scene_size: [u32; 2], vector_size: [u32; 2]) -> Result<(), String> {
        let format = view.scene_texture.format();
        if self.depth.as_ref().is_some_and(|depth| depth.0 == view.samples)
            && self.screen.as_ref().is_some_and(|screen| screen.0 == format)
            && self.targets.as_ref().is_some_and(|targets| targets.render_size == view.render_size
                && targets.scene_size == scene_size && targets.format == format
                && &targets.device_depth == view.depth && &targets.scene == view.scene) {
            return Ok(());
        }
        let validation = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let memory = device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let vertex = self.shader.vertex(device, "heat_fullscreen");
        if self.depth.as_ref().is_none_or(|depth| depth.0 != view.samples) {
            let shader = if view.samples > 1 {
                SlangSource::new(&format!("#define HEAT_DEPTH_MSAA 1\n{}", slang_file!("effects/heat_haze")))
            } else { self.shader.clone() };
            let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("Heat haze depth"),
                entries: &[texture_entry(0, wgpu::TextureSampleType::Depth, D2, view.samples > 1)],
            });
            let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("Heat haze depth"), bind_group_layouts: &[Some(&layout), None, Some(&self.uniform_layout)], immediate_size: 0,
            });
            let pipeline = pipeline(device, "Heat haze depth", &pipeline_layout, (&vertex, "heat_fullscreen"),
                (&shader.fragment(device, "heat_depth_fragment"), "heat_depth_fragment"), &[],
                wgpu::ColorTargetState { format: DEPTH_FORMAT, blend: None, write_mask: wgpu::ColorWrites::ALL });
            self.depth = Some((view.samples, layout, pipeline));
        }
        if self.screen.as_ref().is_none_or(|screen| screen.0 != format) {
            let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("Heat haze screen"), bind_group_layouts: &[None, Some(&self.screen_layout), Some(&self.shared_layout)], immediate_size: 0,
            });
            // The scene keeps its own alpha.
            let pipelines = [("Heat haze warp", "heat_apply_fragment"), ("Heat haze resolve", "heat_resolve_fragment")]
                .map(|(label, entry)| pipeline(device, label, &layout, (&vertex, "heat_fullscreen"),
                    (&self.shader.fragment(device, entry), entry), &[],
                    wgpu::ColorTargetState { format, blend: None, write_mask: wgpu::ColorWrites::COLOR }));
            self.screen = Some((format, pipelines));
        }
        let target = |label, [width, height]: [u32; 2], format| device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d { width: width.max(1), height: height.max(1), depth_or_array_layers: 1 },
            mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::RENDER_ATTACHMENT, view_formats: &[],
        }).create_view(&Default::default());
        let kept = self.targets.take().filter(|targets| targets.render_size == view.render_size
            && targets.scene_size == scene_size && targets.format == format);
        let (depth, vectors, warped) = match kept {
            Some(targets) => (targets.depth, targets.vectors, targets.warped),
            None => (
                target("Heat haze depth", vector_size, DEPTH_FORMAT),
                target("Heat haze vectors", vector_size, VECTOR_FORMAT),
                target("Heat haze warped scene", scene_size, format),
            ),
        };
        let group = |label, layout: &wgpu::BindGroupLayout, entries: &[wgpu::BindGroupEntry<'_>]| device.create_bind_group(
            &wgpu::BindGroupDescriptor { label: Some(label), layout, entries });
        let depth_layout = &self.depth.as_ref().expect("heat haze depth pipeline").1;
        let depth_group = group("Heat haze depth", depth_layout, &[view_entry(0, view.depth)]);
        let shared_group = group("Heat haze source", &self.shared_layout, &[
            wgpu::BindGroupEntry { binding: 0, resource: self.uniform.as_entire_binding() },
            view_entry(1, &depth), view_entry(2, &self.noise), sampler_entry(3, &self.repeat),
        ]);
        let screen = |label, color| group(label, &self.screen_layout,
            &[view_entry(0, &vectors), view_entry(1, color), sampler_entry(2, &self.clamp)]);
        let warp_group = screen("Heat haze warp", view.scene);
        let resolve_group = screen("Heat haze resolve", &warped);
        resolve_scopes(memory, validation)?;
        self.targets = Some(Targets {
            render_size: view.render_size, scene_size, format,
            device_depth: view.depth.clone(), scene: view.scene.clone(),
            depth, vectors, warped, depth_group, shared_group, warp_group, resolve_group,
        });
        Ok(())
    }
}

/// Tiling temperature noise as (gradient, value), the gradient at unit RMS.
fn noise_texture(device: &wgpu::Device, queue: &wgpu::Queue) -> wgpu::TextureView {
    use wgpu::util::DeviceExt as _;
    let size = NOISE_SIZE as u32;
    device.create_texture_with_data(queue, &wgpu::TextureDescriptor {
        label: Some("Heat haze noise"),
        size: wgpu::Extent3d { width: size, height: size, depth_or_array_layers: size },
        mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D3,
        format: wgpu::TextureFormat::Rgba16Float, usage: wgpu::TextureUsages::TEXTURE_BINDING, view_formats: &[],
    }, wgpu::util::TextureDataOrder::LayerMajor, bytemuck::cast_slice(&bake_noise())).create_view(&Default::default())
}

fn bake_noise() -> Vec<[u16; 4]> {
    const N: usize = NOISE_SIZE;
    let step = NOISE_CELLS as f32 / N as f32;
    let mut value = vec![0.0f32; N * N * N];
    for (i, value) in value.iter_mut().enumerate() {
        let p = Vec3::new((i % N) as f32, (i / N % N) as f32, (i / (N * N)) as f32) * step;
        *value = perlin(p, NOISE_CELLS as i32) + 0.35 * perlin(p * 2.0 + Vec3::splat(0.5), 2 * NOISE_CELLS as i32);
    }
    let at = |x: usize, y: usize, z: usize| value[(z % N * N + y % N) * N + x % N];
    let gradient: Vec<Vec3> = (0..N * N * N).map(|i| {
        let (x, y, z) = (i % N, i / N % N, i / (N * N));
        Vec3::new(
            at(x + 1, y, z) - at(x + N - 1, y, z),
            at(x, y + 1, z) - at(x, y + N - 1, z),
            at(x, y, z + 1) - at(x, y, z + N - 1),
        )
    }).collect();
    let mean_square = gradient.iter().map(|g| f64::from(g.length_squared()) / 3.0).sum::<f64>() / gradient.len() as f64;
    let scale = (mean_square.sqrt() as f32).max(1e-6).recip();
    gradient.iter().zip(&value).map(|(g, value)| (*g * scale).extend(*value).to_array().map(crate::materials::f32_to_f16_bits)).collect()
}

/// Perlin's improved gradient noise, repeating every `period` cells.
fn perlin(p: Vec3, period: i32) -> f32 {
    let cell = p.floor();
    let f = p - cell;
    let fade = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    let corner = |dx: i32, dy: i32, dz: i32| {
        let [x, y, z] = [cell.x as i32 + dx, cell.y as i32 + dy, cell.z as i32 + dz].map(|c| c.rem_euclid(period) as u32);
        let mut hash = x.wrapping_mul(0x9E37_79B1) ^ y.wrapping_mul(0x85EB_CA77) ^ z.wrapping_mul(0xC2B2_AE3D) ^ period as u32;
        hash = (hash ^ (hash >> 15)).wrapping_mul(0x2C1B_3C6D);
        hash = (hash ^ (hash >> 12)).wrapping_mul(0x297A_2D39);
        hash ^= hash >> 15;
        let d = f - Vec3::new(dx as f32, dy as f32, dz as f32);
        // The twelve cube edges, four of them twice.
        let u = if hash & 15 < 8 { d.x } else { d.y };
        let v = if hash & 15 < 4 { d.y } else if matches!(hash & 15, 12 | 14) { d.x } else { d.z };
        (if hash & 1 == 0 { u } else { -u }) + (if hash & 2 == 0 { v } else { -v })
    };
    let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let plane = |dz| mix(
        mix(corner(0, 0, dz), corner(1, 0, dz), fade.x),
        mix(corner(0, 1, dz), corner(1, 1, dz), fade.x), fade.y);
    mix(plane(0), plane(1), fade.z)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noise_tiles_and_is_finite() {
        for p in [Vec3::new(0.3, 1.7, 2.2), Vec3::new(5.9, 0.1, 3.4)] {
            let shifted = p + Vec3::new(NOISE_CELLS as f32, 0.0, -(NOISE_CELLS as f32));
            assert!((perlin(p, NOISE_CELLS as i32) - perlin(shifted, NOISE_CELLS as i32)).abs() < 1e-4);
        }
        let noise = bake_noise();
        assert_eq!(noise.len(), NOISE_SIZE.pow(3));
        // Finite halves: the exponent is never all ones.
        assert!(noise.iter().flatten().all(|bits| bits & 0x7c00 != 0x7c00));
    }

    #[test]
    fn scissor_is_empty_without_a_source() {
        assert!(ScreenRect::EMPTY.scissor([1920, 1080], 0.04).is_none());
        assert_eq!(ScreenRect([-1.0, 0.25, 0.5, 9.0]).scissor([100, 100], 0.0), Some([0, 25, 50, 75]));
    }
}
