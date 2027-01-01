//! Sand, dirt, gravel and leaves blowing off the map's own ground (r_windVisuals). The
//! ground and its colors come from `scene::ground_debris`; the motion is
//! ground_debris_sim.slang, the look ground_debris.slang.
use std::sync::Arc;

use bytemuck::{Pod, Zeroable};
use glam::Vec3;

use super::rain::{light_volume_entry, uniform_entry, WeatherOcclusionInfo};
use crate::gpu_bindings::storage_buffer_entry;
use crate::ocean::AtmosphericWind;
use crate::pipeline_jobs::{hash_config, PipelineJobKey, PipelineJobManager};
use crate::renderer::screen_slang::{self, ComputeShader, ScreenShader};
use crate::scene::ground_debris::{GroundDebris, Root};

const SLOTS: u32 = 16_384;
const PARTICLE_BYTES: u64 = 48;
const GROUP_SIZE: u32 = 64;
const MAX_ROOTS: usize = 4096;
/// Debris lifts off within this distance of the camera (30 m), one ground point per meter.
const RADIUS: f32 = 1200.0;
const ROOT_SPACING: f32 = 40.0;
/// Ground points are gathered again after the camera moved this far.
const ROOT_REFRESH: f32 = 64.0;
/// Slots per ground point at `r_windVisuals 1`.
const SLOTS_PER_ROOT: f32 = 6.0;
/// Lift attempts per free slot and second.
const LIFT_RATE: f32 = 1.2;
/// Longest `Motion.life` in ground_debris_sim.slang.
const MAX_LIFE: f32 = 4.0;
/// Lowest `Motion.lift.x` there, and how far a local gust exceeds the wind (`local_wind`).
const LIFT_MIN: f32 = 145.0;
const GUST_MAX: f32 = 1.25;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct SimUniform {
    wind: [f32; 4],
    base_wind: [f32; 4],
    camera: [f32; 4],
    collision_uv: [f32; 4],
    counts: [u32; 4],
    step: [u32; 4],
    whirl: [f32; 4],
    whirl_reach: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct DrawUniform {
    open_light: [f32; 4],
    grid: [f32; 4],
    sky: [[f32; 4]; 8],
}

/// The map's light grid: ambient cube atlas, cell validity, sampler, transform.
pub type LightGrid<'a> = (&'a wgpu::TextureView, &'a wgpu::TextureView, &'a wgpu::Sampler, &'a wgpu::Buffer);

/// A tornado's wind along the ground: around its foot and into it.
#[derive(Clone, Copy, Debug)]
pub struct DebrisWhirl {
    pub foot: Vec3,
    /// Where it is strongest, and where it ends.
    pub core: f32,
    pub reach: f32,
    /// Units per second there; negative the other way about.
    pub speed: f32,
}

pub struct GroundDebrisFrame {
    pub camera: Vec3,
    pub frame_time: f32,
    pub viewport_height: u32,
    pub wind: AtmosphericWind,
    pub whirl: Option<DebrisWhirl>,
    /// None until the map's weather heightfield is ready: nothing lifts off before that.
    pub occlusion: Option<WeatherOcclusionInfo>,
    pub sun_intensity: f32,
    /// The light grid holds encoded values (JK2 legacy color).
    pub encoded_light: bool,
    /// The relit sky as models take it (`relit_weather_sky`); zeros while the map is not relit.
    pub sky: [[f32; 4]; 8],
    /// Light in the open without the sun, where the light grid already holds the relit sky.
    pub open_sky: Option<[f32; 3]>,
}

pub struct GroundDebrisSystem {
    /// 0 = off: nothing is gathered, simulated or drawn.
    amount: f32,
    ground: Option<Arc<GroundDebris>>,
    particles: wgpu::Buffer,
    roots: wgpu::Buffer,
    sim_uniform: wgpu::Buffer,
    draw_uniform: wgpu::Buffer,
    sim_layout: wgpu::BindGroupLayout,
    sim_group: wgpu::BindGroup,
    draw_layout: wgpu::BindGroupLayout,
    draw_group: wgpu::BindGroup,
    sim_pipeline_layout: wgpu::PipelineLayout,
    draw_pipeline_layout: wgpu::PipelineLayout,
    sim_pipeline: Option<wgpu::ComputePipeline>,
    draw_pipeline: Option<wgpu::RenderPipeline>,
    format: wgpu::TextureFormat,
    samples: u32,
    has_grid: bool,
    root_scratch: Vec<Root>,
    root_count: u32,
    roots_at: Option<Vec3>,
    /// Slots that may hold live debris; 0 = none in the air.
    slots: u32,
    /// Seconds until everything lifted so far has gone.
    airborne: f32,
    tick: u32,
    last_time: Option<f32>,
    step_queued: bool,
    clear_queued: bool,
}

impl GroundDebrisSystem {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        device: &wgpu::Device, camera_layout: &wgpu::BindGroupLayout, format: wgpu::TextureFormat, samples: u32,
        collision: &wgpu::TextureView, wind_noise: &wgpu::TextureView, wind_noise_sampler: &wgpu::Sampler,
    ) -> Self {
        let buffer = |label, size, usage| device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label), size, usage: usage | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false,
        });
        let particles = buffer("ground debris particles", u64::from(SLOTS) * PARTICLE_BYTES, wgpu::BufferUsages::STORAGE);
        let roots = buffer("ground debris roots", (MAX_ROOTS * size_of::<Root>()) as u64, wgpu::BufferUsages::STORAGE);
        let sim_uniform = buffer("ground debris simulation", size_of::<SimUniform>() as u64, wgpu::BufferUsages::UNIFORM);
        let draw_uniform = buffer("ground debris draw", size_of::<DrawUniform>() as u64, wgpu::BufferUsages::UNIFORM);
        let compute = wgpu::ShaderStages::COMPUTE;
        let vertex = wgpu::ShaderStages::VERTEX;
        let texture = |binding, filterable| wgpu::BindGroupLayoutEntry {
            binding, visibility: compute, count: None,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable },
                view_dimension: wgpu::TextureViewDimension::D2, multisampled: false,
            },
        };
        let sampler = |binding, visibility| wgpu::BindGroupLayoutEntry {
            binding, visibility, count: None,
            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
        };
        let sim_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ground debris simulation"),
            entries: &[
                storage_buffer_entry(0, false, compute), uniform_entry(1, compute), texture(2, false), texture(3, true),
                sampler(4, compute), storage_buffer_entry(5, true, compute),
            ],
        });
        let draw_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ground debris draw"),
            entries: &[
                storage_buffer_entry(0, true, vertex), uniform_entry(1, vertex), light_volume_entry(2), light_volume_entry(3),
                sampler(4, vertex), uniform_entry(5, vertex),
            ],
        });
        let sim_group = sim_group(device, &sim_layout, &particles, &sim_uniform, collision, wind_noise, wind_noise_sampler, &roots);
        let draw_group = draw_group(device, &draw_layout, &particles, &draw_uniform, None);
        let pipeline_layout = |label, groups: &[Option<&wgpu::BindGroupLayout>]| device.create_pipeline_layout(
            &wgpu::PipelineLayoutDescriptor { label: Some(label), bind_group_layouts: groups, immediate_size: 0 });
        Self {
            sim_pipeline_layout: pipeline_layout("ground debris simulation", &[Some(&sim_layout)]),
            draw_pipeline_layout: pipeline_layout("ground debris draw", &[Some(camera_layout), Some(&draw_layout)]),
            amount: 0.0, ground: None, particles, roots, sim_uniform, draw_uniform, sim_layout, sim_group, draw_layout, draw_group,
            sim_pipeline: None, draw_pipeline: None, format, samples, has_grid: false,
            root_scratch: Vec::new(), root_count: 0, roots_at: None, slots: 0, airborne: 0.0, tick: 0,
            last_time: None, step_queued: false, clear_queued: false,
        }
    }

    pub fn set_amount(&mut self, amount: f32) {
        let amount = if amount.is_finite() { amount.clamp(0.0, 1.0) } else { 0.0 };
        if amount <= 0.0 && self.amount > 0.0 { self.settle(); }
        self.amount = amount;
    }

    /// New map, or None on unload.
    pub fn install(&mut self, ground: Option<Arc<GroundDebris>>) {
        self.ground = ground;
        self.settle();
    }

    /// Nothing in the air; the ground is gathered again.
    fn settle(&mut self) {
        self.clear_queued = true;
        self.step_queued = false;
        self.slots = 0;
        self.airborne = 0.0;
        self.roots_at = None;
        self.root_count = 0;
        self.last_time = None;
    }

    pub fn active(&self) -> bool { self.amount > 0.0 && self.ground.is_some() }

    pub fn install_light_grid(&mut self, device: &wgpu::Device, grid: Option<LightGrid<'_>>) {
        self.has_grid = grid.is_some();
        self.draw_group = draw_group(device, &self.draw_layout, &self.particles, &self.draw_uniform, grid);
    }

    pub fn rebuild_field_bind_group(
        &mut self, device: &wgpu::Device, collision: &wgpu::TextureView, wind_noise: &wgpu::TextureView, sampler: &wgpu::Sampler,
    ) {
        self.sim_group = sim_group(device, &self.sim_layout, &self.particles, &self.sim_uniform, collision, wind_noise, sampler, &self.roots);
    }

    pub fn rebuild_render_pipeline(&mut self, format: wgpu::TextureFormat, samples: u32) {
        (self.format, self.samples) = (format, samples);
        self.draw_pipeline = None;
    }

    /// Request the pipeline in use for another scene target. After the usual rebuild
    /// the owner finds it by its job key.
    pub fn prewarm_scene_target(
        &mut self, jobs: &mut PipelineJobManager, device: &wgpu::Device, format: wgpu::TextureFormat, samples: u32,
    ) {
        if self.draw_pipeline.is_none() { return; }
        let current = (self.format, self.samples, self.draw_pipeline.take());
        (self.format, self.samples) = (format, samples);
        self.ensure_draw_pipeline(jobs, device);
        (self.format, self.samples, self.draw_pipeline) = current;
    }

    fn ensure_draw_pipeline(&mut self, jobs: &mut PipelineJobManager, device: &wgpu::Device) {
        if self.draw_pipeline.is_some() { return; }
        let (format, samples) = (self.format, self.samples);
        let key = PipelineJobKey::new("ground-debris-draw", 0, hash_config(&(format, samples)));
        self.draw_pipeline = jobs.take_ready(key);
        if self.draw_pipeline.is_none() {
            let (device, layout) = (device.clone(), self.draw_pipeline_layout.clone());
            jobs.request(key, "ground debris", move || create_draw_pipeline(&device, &layout, format, samples));
        }
    }

    fn ensure_sim_pipeline(&mut self, jobs: &mut PipelineJobManager, device: &wgpu::Device) {
        if self.sim_pipeline.is_some() { return; }
        let key = PipelineJobKey::new("ground-debris-sim", 0, 0);
        self.sim_pipeline = jobs.take_ready(key);
        if self.sim_pipeline.is_none() {
            let (device, layout) = (device.clone(), self.sim_pipeline_layout.clone());
            jobs.request(key, "ground debris simulation", move || {
                let module = crate::renderer::slang_source::no_module(&device);
                screen_slang::compute(&device, ComputeShader::GroundDebrisSim, &wgpu::ComputePipelineDescriptor {
                    label: Some("ground debris simulation"), layout: Some(&layout), module: &module, entry_point: Some("cs_main"),
                    compilation_options: Default::default(), cache: crate::pipeline_cache::get().as_ref(),
                })
            });
        }
    }

    pub fn prepare(&mut self, jobs: &mut PipelineJobManager, device: &wgpu::Device, queue: &wgpu::Queue, frame: &GroundDebrisFrame) {
        self.step_queued = false;
        if self.amount <= 0.0 || !frame.camera.is_finite() { return; }
        let Some(ground) = self.ground.clone() else { return };
        let elapsed = frame.frame_time - self.last_time.replace(frame.frame_time).unwrap_or(frame.frame_time);
        let dt = elapsed.clamp(0.0, 0.05);
        let wind = frame.wind.sanitize();
        let now = wind.at(frame.frame_time);
        let field = frame.occlusion;
        let whirl = frame.whirl.filter(|whirl| (whirl.foot.x - frame.camera.x).hypot(whirl.foot.z - frame.camera.z) < whirl.reach + RADIUS);
        let lifting = field.is_some() && (whirl.is_some() || now[0].hypot(now[1]) * GUST_MAX > LIFT_MIN);
        if lifting && self.roots_at.is_none_or(|at| at.distance_squared(frame.camera) > ROOT_REFRESH * ROOT_REFRESH) {
            self.roots_at = Some(frame.camera);
            ground.roots(frame.camera, RADIUS, ROOT_SPACING, MAX_ROOTS, &mut self.root_scratch);
            self.root_count = self.root_scratch.len() as u32;
            if self.root_count > 0 { queue.write_buffer(&self.roots, 0, bytemuck::cast_slice(&self.root_scratch)); }
        }
        let open_slots = if lifting {
            ((self.root_count as f32 * SLOTS_PER_ROOT * self.amount) as u32).min(SLOTS)
        } else { 0 };
        if open_slots > 0 {
            self.ensure_sim_pipeline(jobs, device);
            self.airborne = MAX_LIFE;
            self.slots = self.slots.max(open_slots);
        } else {
            self.airborne -= dt;
            if self.airborne <= 0.0 { self.slots = 0; }
        }
        if self.slots == 0 { return; }
        self.ensure_draw_pipeline(jobs, device);
        if self.sim_pipeline.is_none() || self.draw_pipeline.is_none() { return; }

        self.tick = self.tick.wrapping_add(1);
        let angle = wind.direction.to_radians();
        let (uv, size) = field.map_or(([0.0; 4], [1, 1]), |info| (
            [info.min_xz[0], info.min_xz[1], info.inv_extent_xz[0], info.inv_extent_xz[1]], [info.width, info.height],
        ));
        queue.write_buffer(&self.sim_uniform, 0, bytemuck::bytes_of(&SimUniform {
            wind: [now[0], now[1], frame.frame_time, dt],
            base_wind: [angle.cos() * wind.speed, angle.sin() * wind.speed, LIFT_RATE, RADIUS],
            camera: frame.camera.extend(0.0).to_array(),
            collision_uv: uv,
            counts: [open_slots, self.root_count, size[0], size[1]],
            step: [self.tick, self.slots, 0, 0],
            whirl: whirl.map_or([0.0; 4], |whirl| [whirl.foot.x, whirl.foot.z, whirl.core, whirl.speed]),
            whirl_reach: [whirl.map_or(0.0, |whirl| whirl.reach), 0.0, 0.0, 0.0],
        }));
        let open = frame.open_sky.unwrap_or([(frame.sun_intensity / 250.0).max(0.0).sqrt().clamp(0.28, 1.0); 3]);
        queue.write_buffer(&self.draw_uniform, 0, bytemuck::bytes_of(&DrawUniform {
            open_light: [open[0], open[1], open[2], frame.viewport_height.max(1) as f32],
            // 2: a relit grid, with `open_light` to go with it.
            grid: [if frame.open_sky.is_some() && self.has_grid { 2.0 } else { f32::from(self.has_grid) },
                f32::from(frame.encoded_light), RADIUS, RADIUS * 1.4],
            sky: frame.sky,
        }));
        self.step_queued = true;
    }

    pub fn dispatch(&mut self, encoder: &mut wgpu::CommandEncoder) {
        if !self.step_queued { return; }
        let Some(pipeline) = &self.sim_pipeline else { return };
        if std::mem::take(&mut self.clear_queued) { encoder.clear_buffer(&self.particles, 0, None); }
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("ground debris simulation"), timestamp_writes: None,
        });
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &self.sim_group, &[]);
        pass.dispatch_workgroups(self.slots.div_ceil(GROUP_SIZE), 1, 1);
    }

    pub fn render(&self, pass: &mut wgpu::RenderPass<'_>, camera: &wgpu::BindGroup) {
        let Some(pipeline) = self.draw_pipeline.as_ref().filter(|_| self.step_queued) else { return };
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, camera, &[]);
        pass.set_bind_group(1, &self.draw_group, &[]);
        pass.draw(0..4, 0..self.slots);
    }
}

#[allow(clippy::too_many_arguments)]
fn sim_group(
    device: &wgpu::Device, layout: &wgpu::BindGroupLayout, particles: &wgpu::Buffer, uniform: &wgpu::Buffer,
    collision: &wgpu::TextureView, wind_noise: &wgpu::TextureView, sampler: &wgpu::Sampler, roots: &wgpu::Buffer,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("ground debris simulation"), layout,
        entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: particles.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 1, resource: uniform.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(collision) },
            wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(wind_noise) },
            wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::Sampler(sampler) },
            wgpu::BindGroupEntry { binding: 5, resource: roots.as_entire_binding() },
        ],
    })
}

/// Without a grid the bindings hold one black cell, which `DrawUniform::grid` keeps unread.
fn draw_group(
    device: &wgpu::Device, layout: &wgpu::BindGroupLayout, particles: &wgpu::Buffer, uniform: &wgpu::Buffer, grid: Option<LightGrid<'_>>,
) -> wgpu::BindGroup {
    let none;
    let (volume, cells, sampler, info) = match grid {
        Some(grid) => grid,
        None => {
            none = super::rain::no_light_grid(device);
            (&none.0, &none.0, &none.1, &none.2)
        }
    };
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("ground debris draw"), layout,
        entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: particles.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 1, resource: uniform.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(volume) },
            wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(cells) },
            wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::Sampler(sampler) },
            wgpu::BindGroupEntry { binding: 5, resource: info.as_entire_binding() },
        ],
    })
}

fn create_draw_pipeline(
    device: &wgpu::Device, layout: &wgpu::PipelineLayout, format: wgpu::TextureFormat, samples: u32,
) -> wgpu::RenderPipeline {
    let module = crate::renderer::slang_source::no_module(device);
    screen_slang::render(device, ScreenShader::GroundDebris, &wgpu::RenderPipelineDescriptor {
        label: Some("ground debris"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: &module, entry_point: Some("vs_main"), compilation_options: Default::default(), buffers: &[],
        },
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleStrip, cull_mode: None, ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: wgpu::TextureFormat::Depth32Float,
            depth_write_enabled: Some(false),
            depth_compare: Some(wgpu::CompareFunction::GreaterEqual),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: wgpu::MultisampleState { count: samples, ..Default::default() },
        fragment: Some(wgpu::FragmentState {
            module: &module, entry_point: Some("fs_main"), compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format, blend: Some(wgpu::BlendState::ALPHA_BLENDING), write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: crate::pipeline_cache::get().as_ref(),
    })
}
