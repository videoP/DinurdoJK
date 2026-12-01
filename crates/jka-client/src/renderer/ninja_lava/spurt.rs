//! Renderer-owned molten mesh splashes. The same validated baked clip as blood,
//! but the lava rupture clock owns the lifetime and the lava shader owns colour.
use super::{FlameBurst, BUBBLE_VENTS};
use crate::ninja_blood_air::spurt::Clip;
use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3};
use std::{path::Path, sync::atomic::{AtomicBool, AtomicU8, Ordering}};
use wgpu::util::DeviceExt;

static ENABLED: AtomicBool = AtomicBool::new(true);
pub(crate) fn enabled() -> bool { ENABLED.load(Ordering::Relaxed) }
pub(crate) fn set_enabled(value: bool) { ENABLED.store(value, Ordering::Relaxed); }
static DEBUG: AtomicU8 = AtomicU8::new(0);
pub(crate) fn debug_mode() -> u8 { DEBUG.load(Ordering::Relaxed) }
pub(crate) fn set_debug_mode(value: u8) { DEBUG.store(value.min(3), Ordering::Relaxed); }

type Target = (wgpu::TextureFormat, wgpu::TextureFormat, u32);

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Vertex {
    position: [f32; 3],
    normal: [f32; 3],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Instance {
    origin_size: [f32; 4],
    // sin(yaw), cos(yaw), temperature, diagnostic colour flag
    rotation_heat: [f32; 4],
}

struct GpuFrame {
    vertex: wgpu::Buffer,
    index: wgpu::Buffer,
    count: u32,
}

struct Gpu {
    clip: Clip,
    // Each baked frame is uploaded once, only when used. Indices and geometry
    // are shared by every simultaneous lava spurt of that frame.
    frames: Vec<Option<GpuFrame>>,
    inverse_extent: f32,
    instances: wgpu::Buffer,
    pipelines: Option<(Target, wgpu::RenderPipeline, wgpu::RenderPipeline)>,
    diagnostic_depth: bool,
}

impl Gpu {
    fn new(device: &wgpu::Device, base: &Path, game: Option<&Path>) -> Result<Self, String> {
        let clip = Clip::load(base, game)?;
        let extent = clip.frames[..=clip.last_visible_frame].iter()
            .flat_map(|f| f.vertices.iter().map(move |(p, _)| (*p - f.anchor).length()))
            .fold(0.0_f32, f32::max);
        if !extent.is_finite() || extent <= 0.0 {
            return Err("degenerate spurt clip".into());
        }
        let frames = (0..=clip.last_visible_frame).map(|_| None).collect();
        let instances = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Ninja lava splash instances"),
            size: (BUBBLE_VENTS * std::mem::size_of::<Instance>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Ok(Self { clip, frames, inverse_extent: extent.recip(), instances, pipelines: None, diagnostic_depth: false })
    }

    fn ensure_frame(&mut self, device: &wgpu::Device, frame: usize) {
        if self.frames[frame].is_some() { return; }
        let source = &self.clip.frames[frame];
        let vertices: Vec<Vertex> = source.vertices.iter().map(|&(p, n)| Vertex {
            position: crate::scene::render_position(((p - source.anchor) * self.inverse_extent).to_array()),
            normal: crate::scene::render_position(n.to_array()),
        }).collect();
        let vertex = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Ninja lava splash baked vertices"),
            contents: bytemuck::cast_slice(&vertices), usage: wgpu::BufferUsages::VERTEX,
        });
        let index = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Ninja lava splash baked indices"),
            contents: bytemuck::cast_slice(source.indices.as_slice()), usage: wgpu::BufferUsages::INDEX,
        });
        self.frames[frame] = Some(GpuFrame { vertex, index, count: source.indices.len() as u32 });
    }
}

#[derive(Default)]
pub(super) struct LavaSpurts {
    gpu: Option<Gpu>,
    failed: bool,
    draws: [Option<usize>; BUBBLE_VENTS],
    debug: u8,
    next_report: f64,
    reported_event: [Option<f64>; BUBBLE_VENTS],
    reported_prepared: [Option<f64>; BUBBLE_VENTS],
    draw_reported: AtomicBool,
}

impl LavaSpurts {
    fn clear_draws(&mut self) { self.draws = Default::default(); }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn prepare(&mut self, device: &wgpu::Device, queue: &wgpu::Queue,
        base: &Path, game: Option<&Path>, layout: &wgpu::PipelineLayout,
        target: Target, time: f64, bursts: &[Option<FlameBurst>; BUBBLE_VENTS],
        strength: f32, view_proj: Mat4) {
        self.clear_draws();
        if !enabled() || strength <= 0.0 {
            // Off means no retained splash GPU resources. Toggling on retries a failed asset.
            *self = Self::default();
            return;
        }
        let debug = debug_mode();
        if self.debug != debug {
            self.debug = debug;
            self.next_report = time;
            self.reported_event = Default::default();
            self.reported_prepared = Default::default();
            self.draw_reported.store(false, Ordering::Relaxed);
        }
        let report = debug != 0 && time >= self.next_report;
        if report {
            self.next_report = time + 3.0;
            log::info!("[LAVA SPURT DBG] tick mode={debug} time={time:.2} strength={strength:.2} bursts={} asset_loaded={} failed={}",
                bursts.iter().flatten().count(), self.gpu.is_some(), self.failed);
        }
        if self.failed { return; }
        let mut instances = [Instance::zeroed(); BUBBLE_VENTS];
        let mut phases = [None; BUBBLE_VENTS];
        for (slot, burst) in bursts.iter().enumerate() {
            let Some(burst) = burst else { continue; };
            // True ballistic flight from the lava surface. Larger bubbles launch
            // harder, but the mesh always starts at the sheet and returns into it.
            let launch_speed = 145.0 + 95.0 * f64::from(burst.scale);
            let gravity = 560.0;
            let flight = (2.0 * launch_speed / gravity).clamp(0.55, 0.95);
            let sink = 0.42 + 0.08 * f64::from(burst.scale);
            let age = time - burst.start;
            let duration = flight + sink;
            let phase = (age / duration) as f32;
            let new_event = debug != 0 && self.reported_event[slot] != Some(burst.start);
            if new_event {
                self.reported_event[slot] = Some(burst.start);
                self.draw_reported.store(false, Ordering::Relaxed);
                log::info!("[LAVA SPURT DBG] rupture slot={slot} start={:.3} age={:.3} phase={phase:.3} anchor={:?} scale={:.2}",
                    burst.start, time - burst.start, burst.anchor.to_array(), burst.scale);
            }
            if !(0.0..1.0).contains(&phase) {
                if new_event { log::info!("[LAVA SPURT DBG] slot={slot} outside animation lifetime"); }
                continue;
            }
            let scale = burst.scale * (0.5 + 0.5 * strength);
            // Bigger bubbles deserve much larger visible spurts.
            let size = (18.0 + 96.0 * scale).clamp(56.0, 156.0);
            let t = age as f32;
            let launch = launch_speed as f32;
            let gravity = gravity as f32;
            // Launch from the lava surface itself (small epsilon avoids z-fighting),
            // then follow gravity. After recontact, sink fully below the sheet.
            let descent = ((age - flight) / sink).clamp(0.0, 1.0) as f32;
            let height = if age < flight {
                1.5 + launch * t - 0.5 * gravity * t * t
            } else {
                -(0.75 * size + 64.0) * descent * descent
            };
            // The vertex shader adds the local material WPO to this authored
            // anchor. Diagnostics use the exact same placement as normal.
            let origin = burst.anchor + Vec3::Y * height;
            let extent = Vec3::splat(size + 80.0);
            // Play the baked blood-mesh deformation quickly, then hold the last
            // substantial shape for the downward arc and submersion.
            let shape_time = (0.26 + 0.16 * f64::from(burst.scale)).clamp(0.24, 0.46);
            let shape_phase = (age / shape_time).clamp(0.0, 1.0) as f32;
            let visible = crate::renderer::aabb_intersects_clip_frustum(
                (origin - extent).to_array(), (origin + extent).to_array(), view_proj);
            if new_event {
                log::info!("[LAVA SPURT DBG] slot={slot} origin={:?} size={size:.2} flight={flight:.3} shape={shape_time:.3} frustum={visible}", origin.to_array());
            }
            if !visible { continue; }
            let yaw = burst.seed as f32 * (std::f32::consts::TAU / 16_777_216.0);
            let (sin, cos) = yaw.sin_cos();
            instances[slot] = Instance {
                origin_size: [origin.x, origin.y, origin.z, size],
                rotation_heat: [sin, cos, 1.0 - phase, if debug >= 2 { 1.0 } else { 0.0 }],
            };
            // Use a faster shape playback than the ballistic flight, then hold the
            // last substantial frame while the splash falls back under the lava.
            phases[slot] = Some(shape_phase);
        }
        if phases.iter().all(Option::is_none) {
            if report { log::info!("[LAVA SPURT DBG] no visible live mesh instances"); }
            return;
        }
        if self.gpu.is_none() {
            match Gpu::new(device, base, game) {
                Ok(gpu) => {
                    if debug != 0 {
                        log::info!("[LAVA SPURT DBG] asset loaded frames={} extent={:.3} base={} game={:?}",
                            gpu.frames.len(), gpu.inverse_extent.recip(), base.display(), game);
                    }
                    self.gpu = Some(gpu);
                }
                Err(error) => {
                    log::warn!("[NINJA LAVA] Bubble splash meshes unavailable ({error})");
                    self.failed = true;
                    return;
                }
            }
        }
        let gpu = self.gpu.as_mut().expect("initialized above");
        let diagnostic_depth = debug == 3;
        if gpu.pipelines.as_ref().is_none_or(|p| p.0 != target) || gpu.diagnostic_depth != diagnostic_depth {
            // Standalone shader uses the existing lava bindings for local WPO,
            // but never imports the full material graph or acid entry points.
            // Compile separately so a splash-specific failure cannot disable the lava sheet.
            let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
            let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("Ninja lava splash"),
                source: wgpu::ShaderSource::Wgsl(include_str!("spurt.wgsl").into()),
            });
            let surface = pipeline(device, layout, &shader, target.0, target.2, false, diagnostic_depth);
            let glow = pipeline(device, layout, &shader, target.1, target.2, true, false);
            if let Err(error) = jka_river::river_ninja::checked_scope(scope) {
                log::warn!("[NINJA LAVA] Bubble splash pipelines unavailable ({error})");
                self.failed = true;
                return;
            }
            log::info!("[NINJA LAVA] Bubble splash pipelines ready ({} visible baked frames)", gpu.frames.len());
            gpu.pipelines = Some((target, surface, glow));
            gpu.diagnostic_depth = diagnostic_depth;
        }
        for (slot, phase) in phases.into_iter().enumerate() {
            let Some(phase) = phase else { continue; };
            let frame = ((phase * (gpu.frames.len() as f32)) as usize).min(gpu.frames.len() - 1);
            gpu.ensure_frame(device, frame);
            self.draws[slot] = Some(frame);
            if debug != 0 {
                let start = bursts[slot].as_ref().map(|burst| burst.start);
                if self.reported_prepared[slot] != start {
                    self.reported_prepared[slot] = start;
                    self.draw_reported.store(false, Ordering::Relaxed);
                    log::info!("[LAVA SPURT DBG] prepared slot={slot} frame={frame} indices={} origin_size={:?}",
                        gpu.frames[frame].as_ref().map_or(0, |f| f.count), instances[slot].origin_size);
                }
            }
        }
        queue.write_buffer(&gpu.instances, 0, bytemuck::cast_slice(&instances));
    }

    pub(super) fn draw<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>,
        camera: &'a wgpu::BindGroup, lava: &'a wgpu::BindGroup, glow: bool) {
        if self.draws.iter().all(Option::is_none) { return; }
        let Some(gpu) = self.gpu.as_ref() else { return; };
        let Some((_, surface, emissive)) = gpu.pipelines.as_ref() else { return; };
        // Debug meshes are unlit opaque colour; keep glow out of the diagnostic.
        if glow && self.debug >= 2 { return; }
        pass.set_pipeline(if glow { emissive } else { surface });
        pass.set_bind_group(0, camera, &[]);
        pass.set_bind_group(1, lava, &[]);
        pass.set_vertex_buffer(1, gpu.instances.slice(..));
        for (slot, frame) in self.draws.iter().enumerate() {
            let Some(frame) = frame.and_then(|i| gpu.frames[i].as_ref()) else { continue; };
            pass.set_vertex_buffer(0, frame.vertex.slice(..));
            pass.set_index_buffer(frame.index.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..frame.count, 0, slot as u32..slot as u32 + 1);
            if !glow && self.debug != 0 && !self.draw_reported.swap(true, Ordering::Relaxed) {
                log::info!("[LAVA SPURT DBG] surface draw encoded slot={slot} indices={} mode={}", frame.count, self.debug);
            }
        }
    }
}

fn pipeline(device: &wgpu::Device, layout: &wgpu::PipelineLayout, shader: &wgpu::ShaderModule,
    format: wgpu::TextureFormat, samples: u32, glow: bool, diagnostic_depth: bool) -> wgpu::RenderPipeline {
    let vertices = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3];
    let instances = wgpu::vertex_attr_array![2 => Float32x4, 3 => Float32x4];
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(if glow { "Ninja lava splash glow" } else { "Ninja lava splash surface" }),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader, entry_point: Some("lava_spurt_vertex"),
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
            module: shader, entry_point: Some(if glow { "lava_spurt_glow" } else { "lava_spurt_fragment" }),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState { format, blend: None, write_mask: wgpu::ColorWrites::ALL })],
        }),
        multiview_mask: None, cache: None,
    })
}
