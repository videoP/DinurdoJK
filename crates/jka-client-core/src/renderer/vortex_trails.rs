//! r_vehicleVortices: condensation in the vortices off a flying vehicle's wingtips. How strong the vortices are, how
//! they roll up, sink and spread is aeronautic's model (github.com/Romainlg29/aeronautic, MIT, (c) 2026 Romain Le Gall,
//! release-licenses/aeronautic-MIT.txt: Trails, VaporField). The lift, which JKA's vehicles do not have, comes from the
//! path they fly. `wing_vapor` reads it here too. Drawn over the finished scene as ribbons, each with the exact depth of vapor through its tube.
use super::Renderer;
use crate::pipeline_jobs::{hash_config, PipelineJobKey, PipelineJobManager};
use crate::slang_runtime::Stage;
use crate::vehicle_fx::{VehicleFrame, VehicleSample, VEHICLE_MASS_KG};
use glam::{Mat4, Vec3};
use std::collections::VecDeque;
use std::sync::Arc;

const JOB: &str = "vehicle-vortices";
pub(super) const UNITS: f32 = 40.0; // map units per metre
pub(super) const GRAVITY: f32 = 9.81;
/// Sea level air: density, and what the pressure deficit about a vortex is of its circulation squared, density / (8 pi^2 pressure).
const DENSITY: f32 = 1.225;
const VORTEX_K: f32 = 1.531e-7;
/// Aerodynamics.VortexSpacing: rolled up, the vortices are this share of the span apart.
const VORTEX_SPACING: f32 = std::f32::consts::FRAC_PI_4;
/// VaporAirframe TipCoreShare and TipCoreRadius (of the span); VaporField TipStartShare and RollupCoefficient.
const TIP_CORE_SHARE: f32 = 0.35;
const TIP_CORE_RADIUS: f32 = 0.02;
const TIP_START_SHARE: f32 = 0.4;
const ROLLUP: f32 = 0.28;
/// How fast a core spreads: a quarter of VaporField.VortexEddyViscosity. JKA's fighters fly a quarter as fast as the
/// jets that one is for, so their trails would be gone a quarter as far behind them.
const EDDY_VISCOSITY: f32 = 5e-5;
/// The deficit that condenses the day's air at strength 1.
const CONDENSING: f32 = 0.04;
/// The most lift, in weights of the vehicle, and the speed (m/s) under which it cannot carry its own.
const MOST_LOAD: f32 = 2.0;
const STALL_SPEED: f32 = 35.0;
/// The lift, in weights, from which a vortex shows, and that at which all of it does: level flight leaves none.
const SHOWS: [f32; 2] = [1.2, 2.0];
/// The span (m) `VEHICLE_MASS_KG` belongs to: a TIE fighter's, between its trail tags.
const MASS_SPAN: f32 = 6.1;
/// The most a trail sinks for the air it was shed into gone by.
const MOST_DESCENT: f32 = 0.05;
const MOST_AGE: f32 = 6.0;
/// Trail points are this far apart at least (m), and this many at most.
const STEP_M: f32 = 0.5;
const MOST_POINTS: usize = 768;
/// Frames further apart than this do not join.
const GAP_SECONDS: f32 = 0.5;

/// Color format and samples of the scene.
type Key = (wgpu::TextureFormat, u32);

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Params {
    inverse_view_projection: [[f32; 4]; 4],
    view_projection: [[f32; 4]; 4],
    eye: [f32; 4],
    target: [f32; 4],
    to_sun: [f32; 4],
    sun: [f32; 4],
    sky: [f32; 4],
}

/// `RibbonIn` of vortex_trails.slang.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Ribbon { a: [f32; 4], b: [f32; 4], tangent_a: [f32; 4], tangent_b: [f32; 4], core: [f32; 4] }

/// What a vehicle shed at one place of its path (render axes, metres).
pub(super) struct Shed {
    /// Seconds on the packets' clock.
    pub(super) at: f32,
    pub(super) tips: Vec<[Vec3; 2]>,
    /// The way the lift points.
    pub(super) up: Vec3,
    /// How far the vehicle had flown (m), and how much of its vortices the turn or pull it flew brings out.
    pub(super) along: f64,
    pub(super) shows: f32,
    speed: f32,
    /// Circulation about the whole wing (m^2/s).
    circulation: f32,
    /// Metres behind the tip over which the vortices roll up.
    rollup: f32,
}

pub(super) struct Trail {
    /// Its own, unlike `id`.
    pub(super) serial: u32,
    id: u16,
    continuity: i32,
    pub(super) position: Vec3,
    velocity: Vec3,
    acceleration: Vec3,
    /// Seconds of flight behind `velocity` and `acceleration`: too few and they are noise.
    settled: f32,
    pub(super) shed: VecDeque<Shed>,
    flown: f32,
    along: f64,
    seen: bool,
}

#[derive(Default)]
pub(in crate::renderer) struct VortexTrails {
    /// 0 off, 1 normal.
    strength: f32,
    /// The trails that `vortex_smoke` draws.
    smoked: Vec<u32>,
    time_ms: Option<i32>,
    /// Seconds since `time_ms` first came.
    now: f32,
    trails: Vec<Trail>,
    serial: u32,
    gpu: Option<Gpu>,
    failed: Option<Key>,
    compiling: bool,
}

struct Gpu {
    key: Key,
    layout: wgpu::BindGroupLayout,
    pipeline: wgpu::RenderPipeline,
    params: wgpu::Buffer,
    /// With the depth it was made for.
    group: Option<(wgpu::TextureView, wgpu::BindGroup)>,
    ribbons: Option<wgpu::Buffer>,
}

impl Renderer {
    /// The vehicles of this frame, for their water wakes and vortices.
    pub(in crate::renderer) fn set_vehicle_fx(&mut self, frame: Option<Arc<VehicleFrame>>, vortices: f32, smoke: bool, vapor: bool) {
        self.vortex_trails.advance(frame.as_deref(), vortices, vapor);
        self.vortex_smoke.strength = if smoke && jka_ninja::INCLUDED { vortices } else { 0.0 };
        self.vortex_trails.smoked = self.vortex_smoke.shown();
        self.wing_vapor.advance(frame.as_deref(), &self.vortex_trails, vapor);
        if let Some(ocean) = self.ocean.as_mut() { ocean.set_vehicle_fx(frame); }
    }

    /// The light on the nearest trail: towards the sun, its illuminance, the sky's radiance.
    pub(in crate::renderer) fn vortex_light(&self, eye: Vec3) -> [Vec3; 3] {
        let at = self.vortex_trails.trails.iter().filter(|trail| !trail.shed.is_empty()).map(|trail| trail.position * UNITS)
            .min_by(|a, b| a.distance_squared(eye).total_cmp(&b.distance_squared(eye)));
        let light = self.water_light(at.unwrap_or(eye));
        [light.to_sun, light.sun, light.sky]
    }
}

impl VortexTrails {
    /// `wanted`: the vehicles' motion is, though the trails may be off.
    fn advance(&mut self, frame: Option<&VehicleFrame>, strength: f32, wanted: bool) {
        self.strength = strength;
        let Some(frame) = frame.filter(|_| strength > 0.0 || wanted) else {
            (self.time_ms, self.now) = (None, 0.0);
            self.trails.clear();
            return;
        };
        let dt = self.time_ms.map_or(f32::INFINITY, |last| frame.time_ms.wrapping_sub(last) as f32 / 1000.0);
        if dt == 0.0 { return; } // the same moment drawn again
        self.time_ms = Some(frame.time_ms);
        if !(0.0..GAP_SECONDS).contains(&dt) {
            self.trails.clear();
            self.now = 0.0;
        } else {
            self.now += dt;
        }
        for trail in &mut self.trails { trail.seen = false; }
        for vehicle in frame.vehicles.iter().filter(|vehicle| vehicle.flies && !vehicle.tips.is_empty()) {
            let position = metres(vehicle.origin);
            if !position.is_finite() { continue; }
            match self.trails.iter_mut().find(|trail| trail.id == vehicle.id) {
                Some(trail) if trail.continuity == vehicle.continuity => trail.fly(vehicle, position, self.now, dt),
                // Respawned or teleported: what hangs in the air stays under no vehicle's name.
                found => {
                    if let Some(old) = found { old.id = u16::MAX; }
                    self.serial = self.serial.wrapping_add(1);
                    self.trails.push(Trail { serial: self.serial, along: 0.0, id: vehicle.id, continuity: vehicle.continuity, position, velocity: Vec3::ZERO,
                        acceleration: Vec3::ZERO, settled: 0.0, shed: VecDeque::new(), flown: 0.0, seen: true });
                }
            }
        }
        for trail in &mut self.trails {
            while trail.shed.front().is_some_and(|shed| self.now - shed.at > MOST_AGE) || trail.shed.len() > MOST_POINTS { trail.shed.pop_front(); }
        }
        self.trails.retain(|trail| trail.seen || !trail.shed.is_empty());
    }

    /// Seconds on the packets' clock.
    pub(super) fn now(&self) -> f32 { self.now }

    pub(super) fn trails(&self) -> &[Trail] { &self.trails }

    /// How a vehicle moves (m/s, m/s^2), and whether that is known well enough yet.
    pub(super) fn motion(&self, id: u16, continuity: i32) -> Option<(Vec3, Vec3, bool)> {
        self.trails.iter().find(|trail| trail.id == id && trail.continuity == continuity)
            .map(|trail| (trail.velocity, trail.acceleration, trail.settled > 0.25))
    }

    /// Builds the pipeline once a vehicle that sheds vortices flies; switched off, all is freed.
    pub(in crate::renderer) fn prepare(&mut self, device: &wgpu::Device, jobs: &mut PipelineJobManager, key: Key) {
        if self.strength <= 0.0 {
            if self.compiling { jobs.cancel_slot(JOB, 0); }
            (self.gpu, self.failed, self.compiling) = (None, None, false);
            return;
        }
        if self.trails.is_empty() || self.gpu.as_ref().is_some_and(|gpu| gpu.key == key) || self.failed == Some(key) { return; }
        let job = PipelineJobKey::new(JOB, 0, hash_config(&key));
        let built = jobs.take_ready::<Result<Gpu, String>>(job);
        self.compiling = built.is_none();
        match built {
            Some(Ok(gpu)) => self.gpu = Some(gpu),
            Some(Err(error)) => {
                eprintln!("Vehicle vortices unavailable: {error}");
                self.failed = Some(key);
            }
            None if jobs.is_failed(job) => (self.failed, self.compiling) = (Some(key), false),
            None => if !jobs.is_compiling(job) {
                let device = device.clone();
                jobs.request(job, "vehicle vortices", move || Gpu::new(&device, key));
            },
        }
    }

    /// Whether `draw` may have something to draw this frame.
    pub(in crate::renderer) fn ready(&self, key: Key) -> bool {
        self.strength > 0.0 && self.gpu.as_ref().is_some_and(|gpu| gpu.key == key) && self.trails.iter().any(|trail| trail.visible() && !self.smoked.contains(&trail.serial))
    }

    /// In a pass of its own: the scene depth is sampled here.
    #[allow(clippy::too_many_arguments)]
    pub(in crate::renderer) fn draw(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, encoder: &mut wgpu::CommandEncoder, color: &wgpu::TextureView,
        depth: &wgpu::TextureView, size: [u32; 2], view_projection: Mat4, eye: Vec3, [to_sun, sun, sky]: [Vec3; 3]) {
        let needed = CONDENSING / self.strength;
        // As visible as the moistest air makes them (SPREAD of the shader).
        let mut ribbons = Vec::new();
        for trail in self.trails.iter().filter(|trail| !self.smoked.contains(&trail.serial)) { trail.lay(self.now, needed * 0.73, &mut ribbons); }
        let Some(gpu) = self.gpu.as_mut().filter(|_| !ribbons.is_empty()) else { return };
        let format = gpu.key.0;
        let float = matches!(format, wgpu::TextureFormat::Rgba16Float | wgpu::TextureFormat::Rg11b10Ufloat);
        let vertical = view_projection.row(1).truncate().length().max(1e-6);
        queue.write_buffer(&gpu.params, 0, bytemuck::bytes_of(&Params {
            inverse_view_projection: view_projection.inverse().to_cols_array_2d(),
            view_projection: view_projection.to_cols_array_2d(),
            eye: eye.extend(1.0 / (size[1].max(1) as f32 * vertical)).to_array(),
            // Targets holding display values take the light in display space.
            target: [2.0 / size[0].max(1) as f32, 2.0 / size[1].max(1) as f32,
                if float || format.is_srgb() { 1.0 } else { 1.0 / 2.2 }, if float { 64.0 } else { 1.0 }],
            to_sun: to_sun.normalize_or(Vec3::Y).extend(needed).to_array(),
            sun: sun.extend(0.0).to_array(),
            sky: sky.extend(0.0).to_array(),
        }));
        let bytes = bytemuck::cast_slice(&ribbons);
        if gpu.ribbons.as_ref().is_none_or(|buffer| buffer.size() < bytes.len() as u64) {
            gpu.ribbons = Some(device.create_buffer(&wgpu::BufferDescriptor { label: Some("Vehicle vortices"),
                size: (bytes.len() as u64).next_power_of_two().max(4096),
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false }));
        }
        let Some(buffer) = gpu.ribbons.as_ref() else { return };
        queue.write_buffer(buffer, 0, bytes);
        if gpu.group.as_ref().is_none_or(|(bound, _)| bound != depth) {
            gpu.group = Some((depth.clone(), device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("Vehicle vortices"), layout: &gpu.layout, entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: gpu.params.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(depth) },
                ] })));
        }
        let Some((_, group)) = gpu.group.as_ref() else { return };
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Vehicle vortices"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: color, depth_slice: None, resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store } })],
            ..Default::default()
        });
        pass.set_pipeline(&gpu.pipeline);
        pass.set_bind_group(0, group, &[]);
        pass.set_vertex_buffer(0, buffer.slice(..));
        pass.draw(0..6, 0..ribbons.len() as u32);
    }
}

pub(super) fn smoothstep(low: f32, high: f32, value: f32) -> f32 {
    let t = ((value - low) / (high - low)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub(super) fn metres(map: [f32; 3]) -> Vec3 { Vec3::from_array(crate::scene::render_position(map)) / UNITS }

impl Shed {
    /// Where the vortex off a wingtip is by now, the span (m) and how far the vortices have rolled up.
    pub(super) fn place(&self, pair: usize, side: usize, now: f32) -> (Vec3, f32, f32) {
        let along = (now - self.at) * self.speed;
        let rolled = 1.0 - (-along / self.rollup).exp();
        let [tip, other] = [self.tips[pair][side], self.tips[pair][1 - side]];
        let span = tip.distance(other);
        let middle = (tip + other) * 0.5;
        let descent = (self.circulation / (std::f32::consts::TAU * VORTEX_SPACING * span.max(0.5)) / self.speed).min(MOST_DESCENT);
        (middle + (tip - middle) * (1.0 - (1.0 - VORTEX_SPACING) * rolled) - self.up * (along * descent), span, rolled)
    }
}

impl Trail {
    /// Whether anything of it may show.
    pub(super) fn visible(&self) -> bool { self.shed.len() > 1 && self.shed.iter().any(|shed| shed.shows > 0.0) }

    /// On to this frame's place, `dt` seconds after the last.
    fn fly(&mut self, vehicle: &VehicleSample, position: Vec3, now: f32, dt: f32) {
        self.seen = true;
        let measured = (position - self.position) / dt;
        self.flown += position.distance(self.position);
        self.along += f64::from(position.distance(self.position));
        self.position = position;
        if self.settled == 0.0 { self.velocity = measured; }
        // The path comes in snapshots: over a few of them it bends as the vehicle flew it.
        let before = self.velocity;
        self.velocity += (measured - before) * (1.0 - (-dt / 0.08).exp());
        self.acceleration += ((self.velocity - before) / dt - self.acceleration) * (1.0 - (-dt / 0.15).exp());
        self.settled += dt;
        let speed = self.velocity.length();
        let Some(way) = self.velocity.try_normalize().filter(|_| speed > 5.0 && self.settled > 0.25) else {
            // Hovering: the next flight starts a trail of its own.
            if speed <= 5.0 { self.shed.clear(); }
            return;
        };
        let needed = self.acceleration + Vec3::Y * GRAVITY;
        let lift = needed - way * needed.dot(way);
        let load = (lift.length() / GRAVITY).min(MOST_LOAD).min((speed / STALL_SPEED).powi(2));
        let tips: Vec<[Vec3; 2]> = vehicle.tips.iter().map(|pair| pair.map(metres)).collect();
        let span = tips.iter().map(|[l, r]| l.distance(*r)).fold(0.0, f32::max);
        if span < 0.5 { return; }
        // As loaded for its wing as a TIE: one mass for all would leave a wide craft's vortices too weak to be seen.
        let force = load * VEHICLE_MASS_KG * (span / MASS_SPAN).powi(2) * GRAVITY;
        let scale = vehicle.axis[0].iter().map(|v| v * v).sum::<f32>().sqrt();
        let area = span * (vehicle.hull.maxs[0] - vehicle.hull.mins[0]).max(1.0) * scale / UNITS;
        let lift_coefficient = force / (0.5 * DENSITY * speed * speed * area);
        let shed = Shed {
            at: now,
            tips,
            up: lift.normalize_or(Vec3::Y),
            along: self.along,
            shows: if vehicle.airless { 0.0 } else { smoothstep(SHOWS[0], SHOWS[1], load) },
            speed,
            circulation: force / (DENSITY * speed * VORTEX_SPACING * span),
            rollup: span * (ROLLUP * span * span / area / lift_coefficient.max(1e-3)).clamp(0.5, 4.0),
        };
        // The last point goes with the vehicle until it is far enough from the one before it.
        if self.flown < STEP_M { self.shed.pop_back(); } else { self.flown = 0.0; }
        self.shed.push_back(shed);
    }

    /// Ribbons along what there is to see of the trails where the deficit passes `needed`.
    fn lay(&self, now: f32, needed: f32, out: &mut Vec<Ribbon>) {
        let pairs = self.shed.iter().map(|shed| shed.tips.len()).min().unwrap_or(0);
        for pair in 0..pairs {
            for side in 0..2 {
                // Where the trail runs now, its strength (A of A / (r^2 + core^2), m^2) and core^2.
                let points: Vec<(Vec3, f32, f32, f32)> = self.shed.iter().map(|shed| {
                    let age = now - shed.at;
                    let (at, span, rolled) = shed.place(pair, side, now);
                    let circulation = TIP_CORE_SHARE * shed.circulation * (TIP_START_SHARE + (1.0 - TIP_START_SHARE) * rolled);
                    (at, VORTEX_K * circulation * circulation * shed.shows, (TIP_CORE_RADIUS * span).powi(2) + 4.0 * EDDY_VISCOSITY * shed.circulation * age, age)
                }).collect();
                let tangent = |i: usize| (points[(i + 1).min(points.len() - 1)].0 - points[i.saturating_sub(1)].0).normalize_or(Vec3::Y);
                let shows = |i: usize| points[i].1 > needed * points[i].2;
                for i in 1..points.len() {
                    if !shows(i - 1) && !shows(i) { continue; }
                    let ((a, strength_a, core_a, age_a), (b, strength_b, core_b, age_b)) = (points[i - 1], points[i]);
                    out.push(Ribbon {
                        a: (a * UNITS).extend(age_a).to_array(),
                        b: (b * UNITS).extend(age_b).to_array(),
                        tangent_a: tangent(i - 1).extend(strength_a).to_array(),
                        tangent_b: tangent(i).extend(strength_b).to_array(),
                        core: [core_a, core_b, 0.0, 0.0],
                    });
                }
            }
        }
    }
}

impl Gpu {
    fn new(device: &wgpu::Device, key: Key) -> Result<Self, String> {
        let (format, samples) = key;
        let source = format!("// DJK_ROW_MAJOR\n{}{}", if samples > 1 { "#define DJK_MSAA_DEPTH\n" } else { "" }, include_str!("vortex_trails.slang"));
        let vertex = crate::renderer::compile_host_slang(device, &source, "vs_trail", Stage::Vertex)?;
        let fragment = crate::renderer::compile_host_slang(device, &source, "fs_trail", Stage::Fragment)?;
        let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("Vehicle vortices"), entries: &[
            wgpu::BindGroupLayoutEntry { binding: 0, visibility: wgpu::ShaderStages::VERTEX_FRAGMENT, count: None,
                ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None } },
            wgpu::BindGroupLayoutEntry { binding: 1, visibility: wgpu::ShaderStages::FRAGMENT, count: None,
                ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Depth, view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: samples > 1 } },
        ] });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Vehicle vortices"), bind_group_layouts: &[Some(&layout)], immediate_size: 0 });
        let attributes = wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32x4, 4 => Float32x4];
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Vehicle vortices"), layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState { module: &vertex, entry_point: Some("vs_trail"), compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout { array_stride: size_of::<Ribbon>() as u64,
                    step_mode: wgpu::VertexStepMode::Instance, attributes: &attributes })] },
            fragment: Some(wgpu::FragmentState { module: &fragment, entry_point: Some("fs_trail"), compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState { format, write_mask: wgpu::ColorWrites::COLOR,
                    blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING) })] }),
            primitive: Default::default(), depth_stencil: None,
            multisample: wgpu::MultisampleState { count: samples, ..Default::default() },
            multiview_mask: None, cache: crate::pipeline_cache::get().as_ref(),
        });
        let params = device.create_buffer(&wgpu::BufferDescriptor { label: Some("Vehicle vortices"), size: size_of::<Params>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        match futures_lite::future::block_on(scope.pop()) {
            None => Ok(Self { key, layout, pipeline, params, group: None, ribbons: None }),
            Some(error) => Err(error.to_string()),
        }
    }
}
