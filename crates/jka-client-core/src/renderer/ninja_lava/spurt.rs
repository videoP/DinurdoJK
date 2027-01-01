//! Molten crown and droplets shared by all bubble ruptures. The vertex shader
//! animates the mesh in units of the bubble radius, on the lava material clock.
use crate::renderer::slang_source::{slang_file, SlangSource};
use super::{FlameBurst, BUBBLE_VENTS, activity_random};
use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3};
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use wgpu::util::DeviceExt;

static ENABLED: AtomicBool = AtomicBool::new(true);
pub fn enabled() -> bool { ENABLED.load(Ordering::Relaxed) }
pub fn set_enabled(value: bool) { ENABLED.store(value, Ordering::Relaxed); }
static DEBUG: AtomicU8 = AtomicU8::new(0);
pub fn debug_mode() -> u8 { DEBUG.load(Ordering::Relaxed) }
pub fn set_debug_mode(value: u8) { DEBUG.store(value.min(3), Ordering::Relaxed); }

type Target = (wgpu::TextureFormat, wgpu::TextureFormat, u32);

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Vertex {
    // Horizontal direction and vertical launch speed in normalized time.
    launch: [f32; 3],
    normal: [f32; 3],
    // Height along the crown, outward speed, droplet radius (zero for crown).
    shape: [f32; 3],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Instance {
    origin_size: [f32; 4],
    // sin(yaw), cos(yaw), temperature, diagnostic colour flag
    rotation_heat: [f32; 4],
}

/// Connect two rings, closing the seam. Winding faces away from the axis.
fn join_rings(indices: &mut Vec<u16>, start: u16, sides: u16) {
    for i in 0..sides {
        let a = start + i;
        let b = start + (i + 1) % sides;
        indices.extend_from_slice(&[a, a + sides, b, b, a + sides, b + sides]);
    }
}

fn splash_mesh() -> (Vec<Vertex>, Vec<u16>) {
    use std::f32::consts::{PI, TAU};
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    const SIDES: u16 = 64;
    // Irregular peaks with a continuous skirt that stays rooted in the sheet.
    for row in 0..=4 {
        for i in 0..SIDES {
            let angle = TAU * f32::from(i) / f32::from(SIDES);
            let (z, x) = angle.sin_cos();
            let peak = (0.5 + 0.5 * (7.0 * angle + (3.0 * angle).sin()).cos()).powi(3);
            let speed = 0.34 + 0.32 * peak + 0.07 * (5.0 * angle).sin();
            vertices.push(Vertex {
                launch: [x, speed, z],
                normal: [x, -0.35, z],
                shape: [row as f32 * 0.25, 0.72 + 0.16 * (3.0 * angle).cos(), 0.0],
            });
        }
        if row > 0 { join_rings(&mut indices, (row - 1) * SIDES, SIDES); }
    }
    // Low-poly beads. Each ring of a bead shares one trajectory.
    let mut seed = 0x5e37_48d1;
    const BEAD: u16 = 8;
    for i in 0..15 {
        let mut rand = || activity_random(&mut seed);
        let angle = TAU * (i as f32 + rand() * 0.7) / 15.0;
        let (z, x) = angle.sin_cos();
        let launch = [x, 0.56 + 0.34 * rand(), z];
        let shape = [1.0, 0.48 + 0.72 * rand(), 0.04 + 0.056 * rand()];
        for row in 0..=5 {
            let (y, r) = ((row as f32 / 5.0 - 0.5) * PI).sin_cos();
            let start = vertices.len() as u16;
            for j in 0..BEAD {
                let (nz, nx) = (TAU * f32::from(j) / f32::from(BEAD)).sin_cos();
                vertices.push(Vertex { launch, normal: [nx * r, y, nz * r], shape });
            }
            if row > 0 { join_rings(&mut indices, start - BEAD, BEAD); }
        }
    }
    (vertices, indices)
}

struct Gpu {
    vertex: wgpu::Buffer,
    index: wgpu::Buffer,
    count: u32,
    instances: wgpu::Buffer,
    pipelines: Option<(Target, wgpu::RenderPipeline, wgpu::RenderPipeline)>,
    diagnostic_depth: bool,
}

impl Gpu {
    fn new(device: &wgpu::Device) -> Self {
        let (vertices, indices) = splash_mesh();
        let vertex = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Lava crown and droplets"), contents: bytemuck::cast_slice(&vertices),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let index = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Lava splash indices"), contents: bytemuck::cast_slice(&indices),
            usage: wgpu::BufferUsages::INDEX,
        });
        let instances = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Ninja lava splash instances"),
            size: (BUBBLE_VENTS * std::mem::size_of::<Instance>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self { vertex, index, count: indices.len() as u32, instances, pipelines: None, diagnostic_depth: false }
    }
}

#[derive(Default)]
pub(super) struct LavaSpurts {
    gpu: Option<Gpu>,
    failed: bool,
    count: u32,
    debug: u8,
    next_report: f64,
    reported_event: [Option<f64>; BUBBLE_VENTS],
    draw_reported: AtomicBool,
}

impl LavaSpurts {
    pub(super) fn prepare(&mut self, device: &wgpu::Device, queue: &wgpu::Queue,
        layout: &wgpu::PipelineLayout, target: Target, time: f64, bursts: &[Option<FlameBurst>; BUBBLE_VENTS],
        view_proj: Mat4) {
        self.count = 0;
        if !enabled() {
            *self = Self::default();
            return;
        }
        let debug = debug_mode();
        if self.debug != debug {
            self.debug = debug;
            self.next_report = time;
            self.reported_event = Default::default();
            self.draw_reported.store(false, Ordering::Relaxed);
        }
        if debug != 0 && time >= self.next_report {
            self.next_report = time + 3.0;
            log::info!("[LAVA SPURT DBG] tick mode={debug} time={time:.2} bursts={} failed={}",
                bursts.iter().flatten().count(), self.failed);
        }
        if self.failed { return; }
        let mut instances = [Instance::zeroed(); BUBBLE_VENTS];
        for (slot, burst) in bursts.iter().enumerate() {
            let Some(burst) = burst else { continue; };
            let radius = burst.radius_cm / crate::ninja_fire_debug::CM_PER_MAP_UNIT;
            // Shader gravity term is -5 * radius * phase^2. Match a constant
            // acceleration of 560 map units/s² for every bubble size.
            let duration = (10.0 * radius / 560.0).sqrt();
            let phase = (time - burst.start) as f32 / duration;
            if !(0.0..1.0).contains(&phase) { continue; }
            let extent = Vec3::splat(2.0 * radius + 80.0);
            let visible = crate::renderer::aabb_intersects_clip_frustum(
                (burst.anchor - extent).to_array(), (burst.anchor + extent).to_array(), view_proj);
            if debug != 0 && self.reported_event[slot] != Some(burst.start) {
                self.reported_event[slot] = Some(burst.start);
                self.draw_reported.store(false, Ordering::Relaxed);
                log::info!("[LAVA SPURT DBG] rupture slot={slot} origin={:?} radius={radius:.2} duration={duration:.3} frustum={visible}", burst.anchor);
            }
            if !visible { continue; }
            let yaw = burst.seed as f32 * (std::f32::consts::TAU / 16_777_216.0);
            let (sin, cos) = yaw.sin_cos();
            instances[self.count as usize] = Instance {
                origin_size: burst.anchor.extend(radius).to_array(),
                rotation_heat: [sin, cos, 1.0 - phase, if debug >= 2 { 1.0 } else { 0.0 }],
            };
            self.count += 1;
        }
        if self.count == 0 { return; }
        let gpu = self.gpu.get_or_insert_with(|| Gpu::new(device));
        let diagnostic_depth = debug == 3;
        if gpu.pipelines.as_ref().is_none_or(|p| p.0 != target) || gpu.diagnostic_depth != diagnostic_depth {
            // Standalone shader uses the existing lava bindings for local WPO,
            // and of the material only its surface height.
            // Compile separately so a splash-specific failure cannot disable the lava sheet.
            let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
            let shader = SlangSource::new(&format!("{}\n{}", slang_file!("effects/ninja_lava_spurt"),
                jka_ninja::lava_material_slang().unwrap_or_default()));
            let surface = pipeline(device, layout, &shader, target.0, target.2, false, diagnostic_depth);
            let glow = pipeline(device, layout, &shader, target.1, target.2, true, false);
            if let Err(error) = jka_river::river_ninja::checked_scope(scope) {
                log::warn!("[NINJA LAVA] Bubble splash pipelines unavailable ({error})");
                self.count = 0;
                self.failed = true;
                return;
            }
            gpu.pipelines = Some((target, surface, glow));
            gpu.diagnostic_depth = diagnostic_depth;
        }
        queue.write_buffer(&gpu.instances, 0, bytemuck::cast_slice(&instances[..self.count as usize]));
    }

    pub(super) fn draw<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>,
        camera: &'a wgpu::BindGroup, lava: &'a wgpu::BindGroup, glow: bool) {
        if self.count == 0 { return; }
        let Some(gpu) = self.gpu.as_ref() else { return; };
        let Some((_, surface, emissive)) = gpu.pipelines.as_ref() else { return; };
        if glow && self.debug >= 2 { return; }
        pass.set_pipeline(if glow { emissive } else { surface });
        pass.set_bind_group(0, camera, &[]);
        pass.set_bind_group(1, lava, &[]);
        pass.set_vertex_buffer(0, gpu.vertex.slice(..));
        pass.set_vertex_buffer(1, gpu.instances.slice(..));
        pass.set_index_buffer(gpu.index.slice(..), wgpu::IndexFormat::Uint16);
        pass.draw_indexed(0..gpu.count, 0, 0..self.count);
        if !glow && self.debug != 0 && !self.draw_reported.swap(true, Ordering::Relaxed) {
            log::info!("[LAVA SPURT DBG] surface draw encoded instances={} indices={} mode={}", self.count, gpu.count, self.debug);
        }
    }
}

fn pipeline(device: &wgpu::Device, layout: &wgpu::PipelineLayout, shader: &SlangSource,
    format: wgpu::TextureFormat, samples: u32, glow: bool, diagnostic_depth: bool) -> wgpu::RenderPipeline {
    let vertices = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 4 => Float32x3];
    let instances = wgpu::vertex_attr_array![2 => Float32x4, 3 => Float32x4];
    let fragment = if glow { "lava_spurt_glow" } else { "lava_spurt_fragment" };
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(if glow { "Ninja lava splash glow" } else { "Ninja lava splash surface" }),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: &shader.vertex(device, "lava_spurt_vertex"), entry_point: Some("lava_spurt_vertex"),
            buffers: &[
                Some(wgpu::VertexBufferLayout { array_stride: std::mem::size_of::<Vertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex, attributes: &vertices }),
                Some(wgpu::VertexBufferLayout { array_stride: std::mem::size_of::<Instance>() as u64,
                    step_mode: wgpu::VertexStepMode::Instance, attributes: &instances }),
            ],
            compilation_options: Default::default(),
        },
        primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: crate::renderer::depth_format(), depth_write_enabled: Some(!glow && !diagnostic_depth),
            depth_compare: Some(if diagnostic_depth { wgpu::CompareFunction::Always } else { crate::renderer::camera_depth_compare() }),
            stencil: Default::default(), bias: Default::default(),
        }),
        multisample: wgpu::MultisampleState { count: samples, ..Default::default() },
        fragment: Some(wgpu::FragmentState {
            module: &shader.fragment(device, fragment), entry_point: Some(fragment),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState { format, blend: None, write_mask: wgpu::ColorWrites::ALL })],
        }),
        multiview_mask: None, cache: None,
    })
}
