//! Hot air above exposed lava, as a source of the shared heat haze.
use super::{ScreenRect, resolve_scopes, source_pipeline};
use crate::renderer::ninja_lava::exposure::LavaExposure;
use crate::renderer::slang_source::{SlangSource, slang_file};
use crate::renderer::{Renderer, PvsMode, aabb_intersects_clip_frustum};
use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3};
use std::sync::{Arc, atomic::{AtomicBool, AtomicU8, Ordering}};
use wgpu::util::DeviceExt as _;

const MAX_BODIES: usize = 16;
/// Hot air, not the tall LavaSteam volume. Map units (about 2.8 m).
const HEIGHT: f32 = 112.0;
static DEBUG: AtomicU8 = AtomicU8::new(0);
/// 0 normal, 1 deflection vectors, 2 amplified.
pub fn debug_mode() -> u8 { DEBUG.load(Ordering::Relaxed) }
pub fn set_debug_mode(value: u8) { DEBUG.store(value.min(2), Ordering::Relaxed); }
static ENABLED: AtomicBool = AtomicBool::new(true);
pub fn enabled() -> bool { ENABLED.load(Ordering::Relaxed) }
pub fn set_enabled(value: bool) { ENABLED.store(value, Ordering::Relaxed); }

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
    control: [f32; 4], // layer height, body count
    bodies: [Body; MAX_BODIES],
}

struct Gpu {
    gather: wgpu::RenderPipeline,
    group: wgpu::BindGroup,
    params: wgpu::Buffer,
}

#[derive(Default)]
pub(in crate::renderer) struct LavaHazeState {
    exposure: Option<Arc<LavaExposure>>,
    /// The mask of `exposure`, until the pipeline takes it.
    cells: Vec<f32>,
    gpu: Option<Box<Gpu>>,
    selected: Vec<(f32, usize)>,
}

fn bounds(exposure: &LavaExposure, index: usize) -> Option<([f32; 3], [f32; 3])> {
    // Keep the steam floor below the authored plane. The visible sheet dips
    // into this band and its opaque depth clips the air at the actual surface.
    let (lo, mut hi) = exposure.steam_bounds(index)?;
    let b = &exposure.bodies[index];
    hi[1] = hi[1].min(b.plane + HEIGHT);
    (hi[1] > lo[1]).then_some((lo, hi))
}

impl Renderer {
    /// Select the effect before frame planning, even if steam and fire are off.
    pub(in crate::renderer) fn prepare_ninja_lava_haze(&mut self, wanted: bool, eye: Vec3,
        view_proj: Mat4, area_mask: Option<&[u8; 32]>) -> bool {
        let failed = self.heat_haze.failed();
        let state = &mut self.heat_haze.lava;
        state.selected.clear();
        if !wanted || !enabled() || failed {
            *state = LavaHazeState::default();
            return false;
        }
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
        if state.exposure.as_ref().is_none_or(|known| !Arc::ptr_eq(known, exposure)) {
            let Some(world) = self.world.as_ref() else { return false; };
            state.cells = exposure.haze_cells(&world.lava_faces);
            state.exposure = Some(Arc::clone(exposure));
            state.gpu = None;
        }
        true
    }
}

impl LavaHazeState {
    /// Screen area of the selected bodies' hot air.
    pub(super) fn bounds_on_screen(&self, view_proj: Mat4) -> Option<ScreenRect> {
        let exposure = self.exposure.as_ref()?;
        ScreenRect::of_boxes(self.selected.iter().filter_map(|&(_, index)| bounds(exposure, index))
            .map(|(lo, hi)| (lo.into(), hi.into())), view_proj)
    }

    /// Builds what is missing and writes this frame's bodies.
    pub(super) fn prepare_draw(&mut self, device: &wgpu::Device, queue: &wgpu::Queue,
        shared_layout: &wgpu::BindGroupLayout) -> Result<(), String> {
        let Some(exposure) = self.exposure.as_ref() else { return Ok(()); };
        if self.gpu.is_none() {
            self.gpu = Some(Box::new(Gpu::new(device, &std::mem::take(&mut self.cells), shared_layout)?));
        }
        let mut params = Params::zeroed();
        for (slot, &(_, index)) in params.bodies.iter_mut().zip(&self.selected) {
            let Some((lo, hi)) = bounds(exposure, index) else { continue; };
            let body = &exposure.bodies[index];
            let grid = body.grid;
            *slot = Body {
                min: [lo[0], lo[1], lo[2], 0.0], max: [hi[0], hi[1], hi[2], 0.0],
                grid: [grid.origin[0], grid.origin[1], grid.cell, body.plane],
                dims: [grid.dims[0], grid.dims[1], grid.offset, 0],
            };
        }
        params.control = [HEIGHT, self.selected.len() as f32, 0.0, 0.0];
        queue.write_buffer(&self.gpu.as_ref().expect("lava haze created").params, 0, bytemuck::bytes_of(&params));
        Ok(())
    }

    pub(super) fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        let Some(gpu) = self.gpu.as_ref() else { return; };
        pass.set_pipeline(&gpu.gather);
        pass.set_bind_group(0, &gpu.group, &[]);
        pass.draw(0..3, 0..1);
    }
}

impl Gpu {
    fn new(device: &wgpu::Device, cells: &[f32], shared_layout: &wgpu::BindGroupLayout) -> Result<Self, String> {
        let shader = SlangSource::new(slang_file!("effects/lava_haze"));
        if cells.is_empty() || std::mem::size_of_val(cells) as u64 > u64::from(device.limits().max_storage_buffer_binding_size) {
            return Err("lava exposure mask is empty or exceeds the storage binding limit".into());
        }
        let validation = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let memory = device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry { binding, visibility: wgpu::ShaderStages::FRAGMENT, ty, count: None };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Lava heat haze volume"), entries: &[
                entry(1, wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Storage { read_only: true }, has_dynamic_offset: false, min_binding_size: None }),
                entry(3, wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false,
                    min_binding_size: wgpu::BufferSize::new(std::mem::size_of::<Params>() as u64) }),
            ],
        });
        let params = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Lava heat haze params"), size: std::mem::size_of::<Params>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false,
        });
        let mask = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Lava heat haze exposure"), contents: bytemuck::cast_slice(cells), usage: wgpu::BufferUsages::STORAGE,
        });
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Lava heat haze volume"), layout: &layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 1, resource: mask.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 3, resource: params.as_entire_binding() },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Lava heat haze"), bind_group_layouts: &[Some(&layout), None, Some(shared_layout)], immediate_size: 0,
        });
        let gather = source_pipeline(device, "Lava heat haze", &pipeline_layout,
            (&shader.vertex(device, "vertex_main"), "vertex_main"), (&shader.fragment(device, "gather_main"), "gather_main"), &[]);
        resolve_scopes(memory, validation)?;
        Ok(Self { gather, group, params })
    }
}
