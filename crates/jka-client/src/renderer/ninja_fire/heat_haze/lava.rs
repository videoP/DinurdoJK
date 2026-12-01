//! Depth-limited hot air above exposed lava, using the same curl field,
//! gather scratch and alpha-preserving resolve as surface fire heat haze.
use super::{HeatHaze, haze_blend};
use super::super::{NinjaFireState, resolve_scopes, texture};
use crate::renderer::{Renderer, PvsMode, aabb_intersects_clip_frustum, aabb_screen_rect};
use crate::renderer::ninja_lava::{LavaFace, exposure::LavaExposure};
use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3};
use std::sync::{Arc, atomic::{AtomicBool, AtomicU8, Ordering}};
use wgpu::util::DeviceExt as _;

const MAX_BODIES: usize = 16;
/// Hot air, not the tall LavaSteam volume. Map units (about 2.8 m).
const HEIGHT: f32 = 112.0;
const STRENGTH: f32 = 0.38;
static DEBUG: AtomicU8 = AtomicU8::new(0);
pub(crate) fn debug_mode() -> u8 { DEBUG.load(Ordering::Relaxed) }
pub(crate) fn set_debug_mode(value: u8) { DEBUG.store(value.min(5), Ordering::Relaxed); }
static ENABLED: AtomicBool = AtomicBool::new(true);
pub(crate) fn enabled() -> bool { ENABLED.load(Ordering::Relaxed) }
pub(crate) fn set_enabled(value: bool) { ENABLED.store(value, Ordering::Relaxed); }

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Body {
    min: [f32; 4],
    max: [f32; 4],
    grid: [f32; 4], // origin x/z, cell size, authored plane
    dims: [u32; 4], // x/z, offset, unused
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Params {
    inv_view_proj: [[f32; 4]; 4],
    eye_height: [f32; 4],
    count: [u32; 4],
    bodies: [Body; MAX_BODIES],
}

struct Gpu {
    exposure: Arc<LavaExposure>,
    format: wgpu::TextureFormat,
    haze: HeatHaze,
    gather: wgpu::RenderPipeline,
    apply: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    material_layout: wgpu::BindGroupLayout,
    params: wgpu::Buffer,
    mask: wgpu::Buffer,
    group: Option<(wgpu::TextureView, wgpu::BindGroup)>,
}

#[derive(Default)]
pub(in crate::renderer) struct LavaHazeState {
    gpu: Option<Box<Gpu>>,
    selected: Vec<(f32, usize)>,
    failed: bool,
}

fn bounds(exposure: &LavaExposure, index: usize) -> Option<([f32; 3], [f32; 3])> {
    let (mut lo, mut hi) = exposure.steam_bounds(index)?;
    let b = &exposure.bodies[index];
    lo[1] = b.plane;
    hi[1] = hi[1].min(b.plane + HEIGHT);
    (hi[1] > lo[1]).then_some((lo, hi))
}

impl Renderer {
    /// Select the effect before frame planning, even if steam and fire are off.
    pub(in crate::renderer) fn prepare_ninja_lava_haze(&mut self, wanted: bool, eye: Vec3,
        view_proj: Mat4, area_mask: Option<&[u8; 32]>) -> bool {
        let state = &mut self.ninja_fire.lava_haze;
        state.selected.clear();
        if !wanted || !enabled() {
            state.gpu = None;
            state.failed = false;
            return false;
        }
        if state.failed { return false; }
        let Some(exposure) = self.ninja_lava.exposure() else { return false; };
        let visibility = self.world.as_ref().and_then(|world| world.visibility.as_ref())
            .filter(|_| self.pvs_mode != PvsMode::Off);
        let cluster = visibility.and_then(|vis| vis.cluster_at(crate::scene::jka_position(eye.to_array())));
        let area_mask = area_mask.filter(|_| cluster.is_some());
        for (index, body) in exposure.bodies.iter().enumerate() {
            let Some((lo, hi)) = bounds(exposure, index) else { continue; };
            let (min, max) = (Vec3::from_array(lo), Vec3::from_array(hi));
            let inside = eye.cmpge(min).all() && eye.cmple(max).all();
            if !inside {
                if !aabb_intersects_clip_frustum(lo, hi, view_proj) { continue; }
                if let (Some(vis), Some(leaves)) = (visibility, body.steam_leaves.as_deref()) {
                    if !vis.leaves_visible(cluster, leaves, area_mask) { continue; }
                }
            }
            state.selected.push((eye.clamp(min, max).distance_squared(eye), index));
        }
        if state.selected.is_empty() { return false; }
        if state.selected.len() > MAX_BODIES {
            state.selected.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
            state.selected.truncate(MAX_BODIES);
        }
        // Share the fire TilingCurl64 asset, including when no fire scene exists.
        let exposure = Arc::clone(exposure);
        if self.ninja_fire.spark_curl.is_none() && !self.ninja_fire.spark_curl_failed {
            match self.load_ninja_spark_curl() {
                Ok((curl, rms)) => {
                    self.ninja_fire.spark_curl = Some(curl);
                    self.ninja_fire.spark_curl_inv_rms = rms;
                }
                Err(error) => {
                    log::warn!("[NINJA LAVA] Heat haze curl unavailable ({error})");
                    self.ninja_fire.spark_curl_failed = true;
                }
            }
        }
        if self.ninja_fire.spark_curl.is_none() { return false; }
        let format = self.scene_format();
        let Some((material_layout, _)) = self.ninja_lava.haze_material() else { return false; };
        let state = &mut self.ninja_fire.lava_haze;
        if state.gpu.as_ref().is_none_or(|gpu| !Arc::ptr_eq(&gpu.exposure, &exposure) || gpu.format != format || &gpu.material_layout != material_layout) {
            let Some(world) = self.world.as_ref() else { return false; };
            match Gpu::new(&self.device, exposure, &world.lava_faces, format, material_layout) {
                Ok(gpu) => state.gpu = Some(Box::new(gpu)),
                Err(error) => {
                    log::warn!("[NINJA LAVA] Heat haze unavailable ({error})");
                    state.failed = true;
                    state.gpu = None;
                    return false;
                }
            }
        }
        true
    }

    #[allow(clippy::too_many_arguments)]
    pub(in crate::renderer) fn encode_ninja_lava_haze(fire: &mut NinjaFireState,
        lava_state: &crate::renderer::ninja_lava::NinjaLavaState,
        device: &wgpu::Device, queue: &wgpu::Queue, encoder: &mut wgpu::CommandEncoder,
        scene: &wgpu::TextureView, scene_texture: &wgpu::Texture,
        depth: &wgpu::TextureView, render_size: [u32; 2], view_proj: Mat4, eye: Vec3, time: f32) {
        let Some((_, material_group)) = lava_state.haze_material() else { return; };
        let state = &mut fire.lava_haze;
        let (Some(gpu), Some(curl)) = (state.gpu.as_mut(), fire.spark_curl.as_ref()) else { return; };
        if state.selected.is_empty() { return; }
        let scene_size = [scene_texture.width(), scene_texture.height()];
        let mut params = Params::zeroed();
        params.inv_view_proj = view_proj.inverse().to_cols_array_2d();
        params.eye_height = eye.extend(HEIGHT).to_array();
        params.count[1] = u32::from(debug_mode());
        let mut rect = [1.0f32, 1.0, 0.0, 0.0];
        for &(_, index) in &state.selected {
            let Some((lo, hi)) = bounds(&gpu.exposure, index) else { continue; };
            let b = &gpu.exposure.bodies[index];
            let g = b.grid;
            let slot = params.count[0] as usize;
            params.bodies[slot] = Body {
                min: [lo[0], lo[1], lo[2], 0.0], max: [hi[0], hi[1], hi[2], 0.0],
                grid: [g.origin[0], g.origin[1], g.cell, b.plane],
                dims: [g.dims[0], g.dims[1], g.offset, 0],
            };
            params.count[0] += 1;
            // Project into normalized screen coordinates (aabb_screen_rect returns min/max).
            let r = aabb_screen_rect(lo, hi, view_proj, 1, 1).unwrap_or((0.0, 0.0, 1.0, 1.0));
            rect[0] = rect[0].min(r.0); rect[1] = rect[1].min(r.1);
            rect[2] = rect[2].max(r.2); rect[3] = rect[3].max(r.3);
        }
        let Some(gather_rect) = scissor(rect, render_size) else { return; };
        let Some(apply_rect) = scissor(rect, scene_size) else { return; };
        if params.count[0] == 0 { return; }
        queue.write_buffer(&gpu.params, 0, bytemuck::bytes_of(&params));
        if gpu.group.as_ref().is_none_or(|(old, _)| old != depth) {
            let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("Lava heat haze volume"), layout: &gpu.layout,
                entries: &[
                    wgpu::BindGroupEntry { binding: 3, resource: gpu.params.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 1, resource: gpu.mask.as_entire_binding() },
                    texture(2, depth),
                ],
            });
            gpu.group = Some((depth.clone(), group));
        }
        gpu.haze.prepare_with_strength(device, queue, scene, scene_size, depth,
            (render_size[0], render_size[1]), curl, fire.spark_curl_inv_rms, time, STRENGTH);
        let groups = gpu.haze.groups.as_ref().expect("prepared haze");
        let group = &gpu.group.as_ref().expect("prepared lava volume").1;
        // One gather and one apply, independent of the number of overlapping bodies.
        // Clear the scratch so filtering at the scissor edge cannot read a previous frame.
        for (target, pipeline, source, r, clear) in [
            (&groups.scratch, &gpu.gather, &groups.gather, gather_rect, true),
            (scene, &gpu.apply, &groups.apply, apply_rect, false),
        ] {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some(if clear { "Lava heat haze gather" } else { "Lava heat haze apply" }),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target, depth_slice: None, resolve_target: None,
                    ops: wgpu::Operations {
                        load: if clear { wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT) } else { wgpu::LoadOp::Load },
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, group, &[]);
            pass.set_bind_group(1, material_group, &[]);
            pass.set_bind_group(2, source, &[]);
            pass.set_scissor_rect(r[0], r[1], r[2], r[3]);
            pass.draw(0..3, 0..1);
        }
    }
}

fn scissor(rect: [f32; 4], size: [u32; 2]) -> Option<[u32; 4]> {
    let x = (rect[0] * size[0] as f32).floor().max(0.0).min(size[0] as f32) as u32;
    let y = (rect[1] * size[1] as f32).floor().max(0.0).min(size[1] as f32) as u32;
    let right = (rect[2] * size[0] as f32).ceil().max(0.0).min(size[0] as f32) as u32;
    let bottom = (rect[3] * size[1] as f32).ceil().max(0.0).min(size[1] as f32) as u32;
    (right > x && bottom > y).then(|| [x, y, right - x, bottom - y])
}

impl Gpu {
    fn new(device: &wgpu::Device, exposure: Arc<LavaExposure>, faces: &[LavaFace], format: wgpu::TextureFormat,
        material_layout: &wgpu::BindGroupLayout) -> Result<Self, String> {
        let material = jka_ninja::lava_material_wgsl().ok_or("Fluid Ninja lava material unavailable")?;
        // Share only the material bindings/helpers, not the surface entry points.
        // The latter dispatch to acid_shade and require the acid material module,
        // even when FLUID_ACID is false (WGSL resolves names before dead-code elimination).
        let surface_host = include_str!("../../ninja_lava.wgsl");
        let (material_host, _) = surface_host.split_once("@vertex")
            .ok_or("lava heat haze: missing surface vertex boundary")?;
        let (_, shade_tail) = surface_host.split_once("fn lava_shade_at(")
            .ok_or("lava heat haze: missing shared lava_shade_at helper")?;
        // Only the shared helper body, ending at its top-level closing brace.
        // Do not include lava_shade, lighting, or any surface/acid entry points.
        let (shade_body, _) = shade_tail.split_once("\n}")
            .ok_or("lava heat haze: missing lava_shade_at closing brace")?;
        let shader_source = format!("{material}\n{material_host}\nfn lava_shade_at({shade_body}\n}}\n{}",
            include_str!("lava.wgsl"));
        if exposure.cells.is_empty() || std::mem::size_of_val(exposure.cells.as_slice()) > device.limits().max_storage_buffer_binding_size as usize {
            return Err("lava exposure mask is empty or exceeds the storage binding limit".into());
        }
        let haze = HeatHaze::new(device)?;
        let validation = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let memory = device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry { binding, visibility: wgpu::ShaderStages::FRAGMENT, ty, count: None };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Lava heat haze volume"), entries: &[
                entry(3, wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false,
                    min_binding_size: wgpu::BufferSize::new(std::mem::size_of::<Params>() as u64) }),
                entry(1, wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Storage { read_only: true }, has_dynamic_offset: false, min_binding_size: None }),
                entry(2, wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: false },
                    view_dimension: wgpu::TextureViewDimension::D2, multisampled: false }),
            ],
        });
        let params = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Lava heat haze params"), size: std::mem::size_of::<Params>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false,
        });
        let cells = exposure.haze_cells(faces);
        let mask = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Lava heat haze exposure"), contents: bytemuck::cast_slice(&cells),
            usage: wgpu::BufferUsages::STORAGE,
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Lava heat haze"), source: wgpu::ShaderSource::Wgsl(shader_source.into()),
        });
        let pipe_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Lava heat haze"), bind_group_layouts: &[Some(&layout), Some(material_layout), Some(&haze.layout)], immediate_size: 0,
        });
        let pipeline = |label, fragment, format, blend| device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(label), layout: Some(&pipe_layout),
            vertex: wgpu::VertexState { module: &shader, entry_point: Some("vertex_main"), buffers: &[], compilation_options: Default::default() },
            primitive: Default::default(), depth_stencil: None, multisample: Default::default(),
            fragment: Some(wgpu::FragmentState { module: &shader, entry_point: Some(fragment), compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState { format, blend, write_mask: wgpu::ColorWrites::ALL })] }),
            multiview_mask: None, cache: None,
        });
        let gather = pipeline("Lava heat haze gather", "gather_main", wgpu::TextureFormat::Rgba16Float, None);
        let apply = pipeline("Lava heat haze apply", "apply_main", format, Some(haze_blend()));
        resolve_scopes(memory, validation)?;
        Ok(Self { exposure, format, haze, gather, apply, layout, material_layout: material_layout.clone(), params, mask, group: None })
    }
}
