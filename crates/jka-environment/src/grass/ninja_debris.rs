//! Grass torn off by the wind: NS_WorldSpaceParticles_GrassDebris1, emitter
//! "Grass", GPU-simulated as in the Fluid Ninja "Grass" level. The provider owns
//! the Slang; this module owns the storage, the tick and the draw. Blades leave
//! real clumps around the followed body wherever the air is fast enough.
//! Host adapters: DinurdoJK-ninja docs/GRASS.md.
use super::ninja_clumps::{
    entry, fog_defines, opaque_depth, poll, sampler_ty, scoped, storage_ty, uniform_ty, ClumpWind, Slot, CAMERA,
    CM_PER_UNIT, RECEIVER,
};
use super::{texture_entry, GrassMapGpu};
use crate::pipeline_jobs::{hash_config, PipelineJobKey, PipelineJobManager};
use crate::slang_runtime::Stage;
use glam::Vec3;

const CAPACITY: u32 = 16_384;
const PARTICLE_BYTES: u64 = 64;
const PARAMS_BYTES: u64 = 80;
const ARGS_BYTES: u64 = 40;
const MAX_ROOTS: usize = 4096;
/// Upstream's emitter covers 16 x 16 m about its owner; a view distance wider here.
const RADIUS_UNITS: f32 = 1600.0 / CM_PER_UNIT;
/// Clump origins are resampled after the body moved this far.
const ROOT_REFRESH_UNITS: f32 = 64.0;
/// Host: 2.4 times upstream's SpawnRate over its ellipsoid's ground area (5).
/// Blades are thin and grass-coloured; fewer go unnoticed over JKA's dark ground.
const ATTEMPTS_PER_SQUARE_METRE: f32 = 12.0;
const MAX_ATTEMPTS_PER_SECOND: f32 = 6000.0;
/// `r_windVisuals` at which the rates above apply: its default.
const REFERENCE_AMOUNT: f32 = 0.5;
const JITTER_CM: f32 = 60.0;
/// Host: air speed (cm/s) that lifts like the fluid's velocity 1. A blade's weight takes
/// 1.5 to 1.8 of it, and the strongest gusts are 2.1 times the wind (`gd_wind`): nothing
/// leaves the ground below 12 knots of momentary wind.
const LIFT_SPEED: f32 = 900.0;
const TICK_SECONDS: f32 = 1.0 / 60.0;
const MAX_TICK_SECONDS: f32 = 0.1;
/// Byte offsets into the argument buffer (`gd_args`).
const UPDATE_ARGS: u64 = 0;
const SPAWN_ARGS: u64 = 12;
const DRAW_ARGS: u64 = 24;
const SIM_GROUPS: &[&[u32]] = &[&[0, 1, 2, 3, 4, 5, 6, 7, 8, 9], &[0]];
const DRAW_GROUPS: &[&[u32]] = &[CAMERA, &[0, 1, 2, 3], &[0], RECEIVER];

struct SimPipelines {
    begin: wgpu::ComputePipeline,
    update: wgpu::ComputePipeline,
    spawn: wgpu::ComputePipeline,
    end: wgpu::ComputePipeline,
}

/// Clumps the debris may leave from.
pub(super) struct DebrisRoots<'a> { pub map: &'a GrassMapGpu, pub follow: Vec3 }

pub(super) struct GrassDebris {
    sim_source: &'static str,
    draw_source: &'static str,
    sim_layout: wgpu::BindGroupLayout,
    sim_pipeline_layout: wgpu::PipelineLayout,
    args_pipeline_layout: wgpu::PipelineLayout,
    draw_pipeline_layout: wgpu::PipelineLayout,
    buffers: [wgpu::Buffer; 2],
    counters: wgpu::Buffer,
    roots: wgpu::Buffer,
    params: wgpu::Buffer,
    args: wgpu::Buffer,
    lead: wgpu::Buffer,
    curl: wgpu::TextureView,
    wrap: wgpu::Sampler,
    clamp: wgpu::Sampler,
    sim_groups: [wgpu::BindGroup; 2],
    args_group: wgpu::BindGroup,
    material: wgpu::BindGroup,
    particles: [wgpu::BindGroup; 2],
    sim: Slot<SimPipelines>,
    draw: Slot<wgpu::RenderPipeline>,
    /// Where the uploaded roots were gathered, their count and their ground (m^2).
    roots_at: Option<Vec3>,
    root_count: u32,
    root_area: f32,
    /// `r_windVisuals`, 0 = off.
    amount: f32,
    pending: f32,
    tick: u32,
    /// Buffer the last tick wrote.
    current: usize,
    ticked: bool,
    queued: bool,
    reset: bool,
}

impl GrassDebris {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn new(
        device: &wgpu::Device, queue: &wgpu::Queue, assets: &jka_ninja::GrassClumpAssets, globals: &wgpu::Buffer,
        camera_layout: &wgpu::BindGroupLayout, receiver_layout: &wgpu::BindGroupLayout,
        atlas: &wgpu::TextureView, wind_noise: &wgpu::TextureView, wrap: &wgpu::Sampler, clamp: &wgpu::Sampler,
    ) -> Result<Self, String> {
        const CURL: u32 = 16;
        if assets.curl16.len() != (CURL * CURL * CURL * 8) as usize { return Err("TilingCurl16 has an unexpected size".into()); }
        let extent = wgpu::Extent3d { width: CURL, height: CURL, depth_or_array_layers: CURL };
        let curl = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Ninja grass TilingCurl16"),
            size: extent,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D3,
            format: wgpu::TextureFormat::Rgba16Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        queue.write_texture(curl.as_image_copy(), assets.curl16,
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(CURL * 8), rows_per_image: Some(CURL) }, extent);
        let curl = curl.create_view(&Default::default());

        let c = wgpu::ShaderStages::COMPUTE;
        let vf = wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT;
        let layout = |label, entries: &[wgpu::BindGroupLayoutEntry]| device.create_bind_group_layout(
            &wgpu::BindGroupLayoutDescriptor { label: Some(label), entries });
        let sim_layout = layout("Ninja grass debris simulation", &[
            entry(0, c, uniform_ty()), entry(1, c, storage_ty(true)), entry(2, c, storage_ty(false)),
            entry(3, c, storage_ty(false)), entry(4, c, storage_ty(true)), texture_entry(5), texture_entry(6),
            entry(7, c, wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D3, multisampled: false,
            }),
            entry(8, c, sampler_ty()), entry(9, c, sampler_ty()),
        ]);
        let args_layout = layout("Ninja grass debris arguments", &[entry(0, c, storage_ty(false))]);
        let material_layout = layout("Ninja grass debris material", &[
            entry(0, vf, uniform_ty()), entry(1, vf, uniform_ty()), entry(2, vf, sampler_ty()), texture_entry(3),
        ]);
        let particle_layout = layout("Ninja grass debris particles", &[entry(0, wgpu::ShaderStages::VERTEX, storage_ty(true))]);
        let pipeline_layout = |label, groups: &[Option<&wgpu::BindGroupLayout>]| device.create_pipeline_layout(
            &wgpu::PipelineLayoutDescriptor { label: Some(label), bind_group_layouts: groups, immediate_size: 0 });

        let storage = wgpu::BufferUsages::STORAGE;
        let copy = wgpu::BufferUsages::COPY_DST;
        let make = |label, size, usage| device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label), size, usage, mapped_at_creation: false,
        });
        let particle_bytes = u64::from(CAPACITY) * PARTICLE_BYTES;
        let buffers = [
            make("Ninja grass debris A", particle_bytes, storage), make("Ninja grass debris B", particle_bytes, storage),
        ];
        let counters = make("Ninja grass debris counters", 32, storage | copy);
        let roots = make("Ninja grass debris roots", MAX_ROOTS as u64 * 16, storage | copy);
        let params = make("Ninja grass debris params", PARAMS_BYTES, wgpu::BufferUsages::UNIFORM | copy);
        let args = make("Ninja grass debris arguments", ARGS_BYTES, storage | wgpu::BufferUsages::INDIRECT);
        let lead = make("Ninja grass debris lead", 16, wgpu::BufferUsages::UNIFORM | copy);
        let args_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Ninja grass debris arguments"), layout: &args_layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: args.as_entire_binding() }],
        });
        let material = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Ninja grass debris material"), layout: &material_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: globals.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: lead.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(clamp) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(atlas) },
            ],
        });
        let particles = std::array::from_fn(|index| device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Ninja grass debris particles"), layout: &particle_layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: buffers[index].as_entire_binding() }],
        }));
        // The field replaces the wind noise once it exists; `window.w` guards it until then.
        let sim_groups = sim_groups(device, &sim_layout, &params, &buffers, &counters, &roots, wind_noise, wind_noise, &curl, wrap, clamp);
        Ok(Self {
            sim_source: assets.debris_sim, draw_source: assets.debris_draw,
            sim_pipeline_layout: pipeline_layout("Ninja grass debris simulation", &[Some(&sim_layout)]),
            args_pipeline_layout: pipeline_layout("Ninja grass debris bookkeeping", &[Some(&sim_layout), Some(&args_layout)]),
            draw_pipeline_layout: pipeline_layout("Ninja grass debris",
                &[Some(camera_layout), Some(&material_layout), Some(&particle_layout), Some(receiver_layout)]),
            sim_layout, buffers, counters, roots, params, args, lead, curl, wrap: wrap.clone(), clamp: clamp.clone(),
            sim_groups, args_group, material, particles,
            sim: Slot::Pending, draw: Slot::Pending,
            roots_at: None, root_count: 0, root_area: 0.0, amount: 0.0,
            pending: 0.0, tick: 0, current: 0, ticked: false, queued: false, reset: true,
        })
    }

    /// The wind area came up.
    pub(super) fn set_field(&mut self, device: &wgpu::Device, field: &wgpu::TextureView, wind_noise: &wgpu::TextureView) {
        self.sim_groups = sim_groups(device, &self.sim_layout, &self.params, &self.buffers, &self.counters, &self.roots,
            field, wind_noise, &self.curl, &self.wrap, &self.clamp);
    }

    pub(super) fn reset_draw(&mut self) { self.draw = Slot::Pending; }

    /// Next tick starts from an empty pool and fresh roots.
    pub(super) fn clear(&mut self) {
        self.reset = true;
        self.ticked = false;
        self.queued = false;
        self.pending = 0.0;
        self.roots_at = None;
    }

    /// `r_windVisuals`. Off empties the pool: nothing is built, simulated or drawn.
    pub(super) fn set_amount(&mut self, amount: f32) {
        if amount <= 0.0 && self.amount > 0.0 { self.clear(); }
        self.amount = amount;
    }

    pub(super) fn ensure_pipelines(
        &mut self, jobs: &mut PipelineJobManager, device: &wgpu::Device,
        format: wgpu::TextureFormat, samples: u32, legacy_fog: bool,
    ) {
        if self.amount <= 0.0 { return; }
        let (job_device, source) = (device.clone(), self.sim_source);
        let (sim_layout, args_layout) = (self.sim_pipeline_layout.clone(), self.args_pipeline_layout.clone());
        poll(&mut self.sim, jobs, PipelineJobKey::new("grass-debris-sim", 0, 0), "flying grass simulation", move ||
            build_sim(&job_device, source, &sim_layout, &args_layout));
        let key = PipelineJobKey::new("grass-debris-draw", 0, hash_config(&(format, samples, legacy_fog)));
        let (job_device, source, layout) = (device.clone(), self.draw_source, self.draw_pipeline_layout.clone());
        poll(&mut self.draw, jobs, key, "flying grass material", move ||
            build_draw(&job_device, source, &layout, format, samples, legacy_fog));
    }

    fn refresh_roots(&mut self, queue: &wgpu::Queue, from: &DebrisRoots<'_>) {
        if self.roots_at.is_some_and(|at| at.distance_squared(from.follow) < ROOT_REFRESH_UNITS.powi(2)) { return; }
        self.roots_at = Some(from.follow);
        let centre = [from.follow.x * CM_PER_UNIT, -from.follow.z * CM_PER_UNIT, from.follow.y * CM_PER_UNIT];
        let reach = (RADIUS_UNITS * CM_PER_UNIT).powi(2);
        let mut roots = Vec::<[u32; 4]>::new();
        self.root_area = 0.0;
        for (bounds, patch) in from.map.bounds.iter().zip(&from.map.patches) {
            if bounds.center.distance_squared(from.follow) > (bounds.radius + RADIUS_UNITS).powi(2) { continue; }
            let debris = &patch.debris;
            if debris.roots.is_empty() { continue; }
            let before = roots.len();
            roots.extend(debris.roots.iter().filter(|root| {
                (0..3).map(|i| (f32::from_bits(root[i]) - centre[i]).powi(2)).sum::<f32>() <= reach
            }));
            self.root_area += debris.area * (roots.len() - before) as f32 / debris.roots.len() as f32;
        }
        if roots.len() > MAX_ROOTS {
            let step = roots.len();
            roots = (0..MAX_ROOTS).map(|index| roots[index * step / MAX_ROOTS]).collect();
        }
        self.root_count = roots.len() as u32;
        if !roots.is_empty() { queue.write_buffer(&self.roots, 0, bytemuck::cast_slice(&roots)); }
    }

    pub(super) fn prepare(
        &mut self, queue: &wgpu::Queue, roots: DebrisRoots<'_>, window: [f32; 4], wind: ClumpWind, delta: f32,
    ) {
        if self.amount <= 0.0 { return; }
        if !matches!((&self.sim, &self.draw), (Slot::Ready(_), Slot::Ready(_))) || !roots.follow.is_finite() { return; }
        if std::mem::take(&mut self.reset) { queue.write_buffer(&self.counters, 0, &[0u8; 32]); }
        self.pending = (self.pending + delta).min(MAX_TICK_SECONDS);
        if self.pending >= TICK_SECONDS {
            let dt = std::mem::take(&mut self.pending);
            self.refresh_roots(queue, &roots);
            self.tick = self.tick.wrapping_add(1);
            let attempts = (self.root_area * ATTEMPTS_PER_SQUARE_METRE).min(MAX_ATTEMPTS_PER_SECOND) * self.amount / REFERENCE_AMOUNT;
            let floats: [[f32; 4]; 4] = [
                [dt, attempts, JITTER_CM, 0.0], window,
                [wind.heading[0], wind.heading[1], wind.speed_cm, LIFT_SPEED],
                [wind.pan[0], wind.pan[1], 0.0, 0.0],
            ];
            let misc = [CAPACITY, self.tick, self.root_count, 0u32];
            let mut params = [0u8; PARAMS_BYTES as usize];
            params[..64].copy_from_slice(bytemuck::cast_slice(&floats));
            params[64..].copy_from_slice(bytemuck::cast_slice(&misc));
            queue.write_buffer(&self.params, 0, &params);
            self.queued = true;
        }
        // Drawn ahead by the time since the last tick.
        queue.write_buffer(&self.lead, 0, bytemuck::cast_slice(&[self.pending, 0.0, 0.0, 0.0]));
    }

    pub(super) fn dispatch(&mut self, encoder: &mut wgpu::CommandEncoder) {
        let Slot::Ready(sim) = &self.sim else { return };
        if !std::mem::take(&mut self.queued) { return; }
        let src = self.current;
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("Ninja grass debris"), timestamp_writes: None,
        });
        pass.set_bind_group(0, &self.sim_groups[src], &[]);
        pass.set_bind_group(1, &self.args_group, &[]);
        pass.set_pipeline(&sim.begin);
        pass.dispatch_workgroups(1, 1, 1);
        // The update and spawn layouts have one group; the arguments group is inactive there.
        pass.set_pipeline(&sim.update);
        pass.dispatch_workgroups_indirect(&self.args, UPDATE_ARGS);
        pass.set_pipeline(&sim.spawn);
        pass.dispatch_workgroups_indirect(&self.args, SPAWN_ARGS);
        pass.set_pipeline(&sim.end);
        pass.dispatch_workgroups(1, 1, 1);
        drop(pass);
        self.current = 1 - src;
        self.ticked = true;
    }

    pub(super) fn draw(&self, pass: &mut wgpu::RenderPass<'_>, camera: &wgpu::BindGroup, receiver: &wgpu::BindGroup) {
        let Slot::Ready(pipeline) = &self.draw else { return };
        if !self.ticked { return; }
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, camera, &[]);
        pass.set_bind_group(1, &self.material, &[]);
        pass.set_bind_group(2, &self.particles[self.current], &[]);
        pass.set_bind_group(3, receiver, &[]);
        pass.draw_indirect(&self.args, DRAW_ARGS);
    }
}

fn build_sim(
    device: &wgpu::Device, source: &str, sim_layout: &wgpu::PipelineLayout, args_layout: &wgpu::PipelineLayout,
) -> Result<SimPipelines, String> {
    let cache = crate::pipeline_cache::get();
    let make = |entry: &str, layout: &wgpu::PipelineLayout, workgroup| -> Result<wgpu::ComputePipeline, String> {
        let module = crate::renderer::prepare_slang_stage(
            device, source, entry, Stage::Compute, &Default::default(), SIM_GROUPS, workgroup)?;
        scoped(device, true, || device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some(entry), layout: Some(layout), module: &module, entry_point: Some(entry),
            compilation_options: Default::default(), cache: cache.as_ref(),
        }))
    };
    Ok(SimPipelines {
        begin: make("gd_begin", args_layout, (1, 1, 1))?,
        update: make("gd_update_main", sim_layout, (64, 1, 1))?,
        spawn: make("gd_spawn_main", sim_layout, (64, 1, 1))?,
        end: make("gd_end", args_layout, (1, 1, 1))?,
    })
}

fn build_draw(
    device: &wgpu::Device, source: &str, layout: &wgpu::PipelineLayout,
    format: wgpu::TextureFormat, samples: u32, legacy_fog: bool,
) -> Result<wgpu::RenderPipeline, String> {
    let defines = fog_defines(legacy_fog);
    let stage = |entry, stage| crate::renderer::prepare_slang_stage(device, source, entry, stage, &defines, DRAW_GROUPS, (1, 1, 1));
    let vs = stage("gd_vs", Stage::Vertex)?;
    let fs = stage("gd_fs", Stage::Fragment)?;
    let cache = crate::pipeline_cache::get();
    scoped(device, false, || device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("Ninja grass debris"),
        layout: Some(layout),
        vertex: wgpu::VertexState { module: &vs, entry_point: Some("gd_vs"), compilation_options: Default::default(), buffers: &[] },
        primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
        depth_stencil: Some(opaque_depth()),
        multisample: wgpu::MultisampleState { count: samples, ..Default::default() },
        fragment: Some(wgpu::FragmentState {
            module: &fs, entry_point: Some("gd_fs"), compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState { format, blend: None, write_mask: wgpu::ColorWrites::ALL })],
        }),
        multiview_mask: None,
        cache: cache.as_ref(),
    }))
}

#[allow(clippy::too_many_arguments)]
fn sim_groups(
    device: &wgpu::Device, layout: &wgpu::BindGroupLayout, params: &wgpu::Buffer, buffers: &[wgpu::Buffer; 2],
    counters: &wgpu::Buffer, roots: &wgpu::Buffer, field: &wgpu::TextureView, wind_noise: &wgpu::TextureView,
    curl: &wgpu::TextureView, wrap: &wgpu::Sampler, clamp: &wgpu::Sampler,
) -> [wgpu::BindGroup; 2] {
    std::array::from_fn(|src| device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("Ninja grass debris simulation"),
        layout,
        entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: params.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 1, resource: buffers[src].as_entire_binding() },
            wgpu::BindGroupEntry { binding: 2, resource: buffers[1 - src].as_entire_binding() },
            wgpu::BindGroupEntry { binding: 3, resource: counters.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 4, resource: roots.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 5, resource: wgpu::BindingResource::TextureView(field) },
            wgpu::BindGroupEntry { binding: 6, resource: wgpu::BindingResource::TextureView(wind_noise) },
            wgpu::BindGroupEntry { binding: 7, resource: wgpu::BindingResource::TextureView(curl) },
            wgpu::BindGroupEntry { binding: 8, resource: wgpu::BindingResource::Sampler(wrap) },
            wgpu::BindGroupEntry { binding: 9, resource: wgpu::BindingResource::Sampler(clamp) },
        ],
    }))
}
