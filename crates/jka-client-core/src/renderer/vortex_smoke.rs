//! r_vehicleVortexSmoke: the vortices off a flying vehicle's wingtips as smoke moved by Fluid Ninja's solver
//! (`jka_ninja::TrailSmoke`). Each vehicle has a field along the path it flew, with a lane for each wingtip, drawn on a
//! ribbon that faces the eye. The path, the lift and the way the vortices take are `vortex_trails`'.
use super::vortex_trails::{smoothstep, Trail, VortexTrails, UNITS};
use super::Renderer;
use crate::grass::ninja_clumps::{poll, Slot};
use crate::pipeline_jobs::{hash_config, PipelineJobKey, PipelineJobManager};
use crate::slang_runtime::Stage;
use glam::{Mat4, Vec3};
use jka_ninja::{FlameKernels, TrailSmoke, TrailStroke, TRAIL_SMOKE_IMAGES};
use std::f32::consts::TAU;
use std::path::PathBuf;
use std::sync::Arc;

const JOBS: [&str; 3] = ["vortex-smoke-parts", "vortex-smoke-draw", "vortex-smoke-field"];
/// The nearest vehicles have smoke, the others the plain trails.
const MOST_VEHICLES: usize = 3;
const MOST_PAIRS: usize = 2;
/// Cells of a field along the path and of each lane, and a cell's size (m) for the span below: a TIE fighter's.
/// Everything grows with the span.
const CELLS_ALONG: u32 = 768;
const CELLS_ACROSS: u32 = 48;
const CELL: f32 = 0.16;
const SPAN: f32 = 6.1;

// The look (all of it chosen by eye), in metres and seconds at that span.
/// Radius of the roll at the wingtip, what it gains, and how fast.
const RADIUS: [f32; 2] = [0.15, 1.55];
const WIDENING: f32 = 0.7;
/// Turns the roll makes in all, and how fast it slows down.
const TURNS: f32 = 1.67;
const SLOWING: f32 = 1.5;
/// Half the ribbon's width, of the roll's radius.
const REACH: f32 = 1.3;
/// It starts this far behind the wingtip and is gone between these ages.
const START: f32 = 4.0;
const GONE: [f32; 2] = [3.5, 6.0];
const SECTION: f32 = 2.5;
/// Cells of path that a tick's stroke is made for.
const STROKE_CELLS: f32 = 10.4;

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

/// `RibbonIn` of vortex_smoke.slang.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Section { a: [f32; 4], b: [f32; 4], tangent_a: [f32; 4], tangent_b: [f32; 4], smoke: [f32; 4], lane: [f32; 4] }

/// What every field is made from.
struct Parts { images: [wgpu::TextureView; TRAIL_SMOKE_IMAGES], kernels: FlameKernels }

struct Draw { layout: wgpu::BindGroupLayout, pipeline: wgpu::RenderPipeline, params: wgpu::Buffer, clamp: wgpu::Sampler }

struct Smoke {
    /// Of the trail it belongs to.
    serial: u32,
    lanes: usize,
    field: TrailSmoke,
    /// Metres along the path up to which it is painted.
    painted: f64,
    /// With the field's picture and the depth it was made for.
    group: Option<(wgpu::TextureView, wgpu::TextureView, wgpu::BindGroup)>,
}

pub(in crate::renderer) struct VortexSmoke {
    pub(super) strength: f32,
    assets: Option<(PathBuf, Option<PathBuf>)>,
    parts: Slot<Arc<Parts>>,
    draw: Slot<Draw>,
    key: Option<Key>,
    smokes: Vec<Smoke>,
    /// Lanes of a field that is wanted, and the job that makes it.
    missing: Option<usize>,
    building: Option<(PipelineJobKey, usize)>,
    built: u64,
    failed: bool,
    sections: Option<wgpu::Buffer>,
    /// On the trails' clock.
    stepped: Option<f32>,
}

impl Default for VortexSmoke {
    fn default() -> Self {
        Self { strength: 0.0, assets: None, parts: Slot::Pending, draw: Slot::Pending, key: None, smokes: Vec::new(), missing: None,
            building: None, built: 0, failed: false, sections: None, stepped: None }
    }
}

impl Renderer {
    /// Builds what the smoke needs while a vehicle flies, on workers; switched off, all is freed.
    pub(in crate::renderer) fn prepare_vortex_smoke(&mut self, key: Key) {
        let smoke = &mut self.vortex_smoke;
        let jobs = &mut self.pipeline_jobs;
        if smoke.strength <= 0.0 {
            if smoke.key.is_some() {
                for job in JOBS { jobs.cancel_slot(job, 0); }
                *smoke = Default::default();
            }
            return;
        }
        if self.vortex_trails.trails().is_empty() || smoke.failed { return; }
        if smoke.key != Some(key) {
            if smoke.key.is_some() { jobs.cancel_slot(JOBS[1], 0); }
            (smoke.key, smoke.draw) = (Some(key), Slot::Pending);
        }
        if smoke.assets.is_none() { smoke.assets = Some((self.base.clone(), self.detail_texture_game.clone())); }
        let (device, queue, assets) = (self.device.clone(), self.queue.clone(), smoke.assets.clone());
        poll(&mut smoke.parts, jobs, PipelineJobKey::new(JOBS[0], 0, 0), "vehicle vortex smoke", move ||
            Parts::load(&device, &queue, assets).map(Arc::new));
        let device = self.device.clone();
        poll(&mut smoke.draw, jobs, PipelineJobKey::new(JOBS[1], 0, hash_config(&key)), "vehicle vortex smoke", move || Draw::new(&device, key));
        smoke.failed = matches!(smoke.parts, Slot::Failed) || matches!(smoke.draw, Slot::Failed);
        smoke.build_field(&self.device, jobs);
        if smoke.failed { smoke.smokes.clear(); }
    }
}

impl VortexSmoke {
    fn build_field(&mut self, device: &wgpu::Device, jobs: &mut PipelineJobManager) {
        if let Some((job, lanes)) = self.building {
            match jobs.take_ready::<Result<TrailSmoke, String>>(job) {
                Some(Ok(field)) => self.smokes.push(Smoke { serial: 0, lanes, field, painted: 0.0, group: None }),
                Some(Err(error)) => {
                    eprintln!("Vehicle vortex smoke unavailable: {error}");
                    self.failed = true;
                }
                None if jobs.is_failed(job) => self.failed = true,
                None => if jobs.is_compiling(job) { return },
            }
            self.building = None;
            return;
        }
        let (Some(lanes), Slot::Ready(parts)) = (self.missing.take(), &self.parts) else { return };
        self.built += 1;
        let job = PipelineJobKey::new(JOBS[2], 0, self.built);
        let (device, parts) = (device.clone(), parts.clone());
        jobs.request(job, "vehicle vortex smoke", move || TrailSmoke::new(&device, [CELLS_ALONG, CELLS_ACROSS * lanes as u32], lanes,
            parts.images.each_ref(), &parts.kernels));
        self.building = Some((job, lanes));
    }

    /// The trails drawn as smoke.
    pub(super) fn shown(&self) -> Vec<u32> {
        if self.strength <= 0.0 || !matches!(self.draw, Slot::Ready(_)) { return Vec::new(); }
        self.smokes.iter().filter(|smoke| smoke.group.is_some()).map(|smoke| smoke.serial).collect()
    }

    /// Whether `draw` may have something to do this frame.
    pub(in crate::renderer) fn ready(&self, trails: &VortexTrails, key: Key) -> bool {
        self.strength > 0.0 && !self.failed && self.key == Some(key) && matches!((&self.parts, &self.draw), (Slot::Ready(_), Slot::Ready(_)))
            && trails.trails().iter().any(Trail::visible)
    }

    /// Steps the fields and draws them, in a pass of its own: the scene depth is sampled here.
    #[allow(clippy::too_many_arguments)]
    pub(in crate::renderer) fn draw(&mut self, trails: &VortexTrails, device: &wgpu::Device, queue: &wgpu::Queue, encoder: &mut wgpu::CommandEncoder,
        color: &wgpu::TextureView, depth: &wgpu::TextureView, size: [u32; 2], view_projection: Mat4, eye: Vec3, [to_sun, sun, sky]: [Vec3; 3]) {
        let Slot::Ready(draw) = &self.draw else { return };
        self.missing = None;
        let mut near: Vec<&Trail> = trails.trails().iter().filter(|trail| trail.visible() && lanes(trail) > 0).collect();
        let away = |trail: &Trail| (trail.position * UNITS).distance_squared(eye);
        near.sort_by(|a, b| away(a).total_cmp(&away(b)));
        near.truncate(MOST_VEHICLES);
        for smoke in &mut self.smokes {
            if !near.iter().any(|trail| trail.serial == smoke.serial) { (smoke.serial, smoke.group) = (0, None); }
        }
        for trail in &near {
            if self.smokes.iter().any(|smoke| smoke.serial == trail.serial) { continue; }
            let lanes = lanes(trail);
            if let Some(smoke) = self.smokes.iter_mut().find(|smoke| smoke.serial == 0 && smoke.lanes == lanes) {
                smoke.serial = trail.serial;
                smoke.painted = trail.shed.back().map_or(0.0, |shed| shed.along);
                smoke.field.restart();
            } else {
                if self.smokes.len() >= MOST_VEHICLES {
                    if let Some(idle) = self.smokes.iter().position(|smoke| smoke.serial == 0) { self.smokes.swap_remove(idle); }
                }
                self.missing = Some(lanes);
            }
        }
        // The same moment may be drawn more than once.
        let now = trails.now();
        let seconds = self.stepped.replace(now).map_or(0.0, |last| now - last).clamp(0.0, 0.25);
        let mut sections = Vec::new();
        let mut ranges = Vec::new();
        let mut failed = None;
        // Far ones first.
        for trail in near.iter().rev() {
            let Some(smoke) = self.smokes.iter_mut().find(|smoke| smoke.serial == trail.serial) else { continue };
            if seconds > 0.0 {
                if let Err(error) = smoke.step(queue, encoder, trail, now, seconds) { failed = Some(error); }
            }
            let Some(picture) = smoke.field.velocity_density() else { continue };
            if smoke.group.as_ref().is_none_or(|(field, bound, _)| field != picture || bound != depth) {
                let group = device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("Vehicle vortex smoke"), layout: &draw.layout, entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: draw.params.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(depth) },
                    wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(picture) },
                    wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(&draw.clamp) },
                ] });
                smoke.group = Some((picture.clone(), depth.clone(), group));
            }
            let start = sections.len();
            smoke.lay(trail, now, &mut sections);
            if let Some((_, _, group)) = smoke.group.as_ref().filter(|_| sections.len() > start) {
                ranges.push((group.clone(), start as u32..sections.len() as u32));
            }
        }
        if let Some(error) = failed {
            eprintln!("Vehicle vortex smoke stopped: {error}");
            self.failed = true;
            self.smokes.clear();
            return;
        }
        if ranges.is_empty() { return; }
        let format = self.key.map_or(wgpu::TextureFormat::Rgba16Float, |(format, _)| format);
        let float = matches!(format, wgpu::TextureFormat::Rgba16Float | wgpu::TextureFormat::Rg11b10Ufloat);
        queue.write_buffer(&draw.params, 0, bytemuck::bytes_of(&Params {
            inverse_view_projection: view_projection.inverse().to_cols_array_2d(),
            view_projection: view_projection.to_cols_array_2d(),
            eye: eye.extend(0.0).to_array(),
            // Targets holding display values take the light in display space.
            target: [2.0 / size[0].max(1) as f32, 2.0 / size[1].max(1) as f32,
                if float || format.is_srgb() { 1.0 } else { 1.0 / 2.2 }, if float { 64.0 } else { 1.0 }],
            to_sun: to_sun.normalize_or(Vec3::Y).extend(self.strength).to_array(),
            sun: sun.extend(0.0).to_array(),
            sky: sky.extend(0.0).to_array(),
        }));
        let bytes = bytemuck::cast_slice(&sections);
        if self.sections.as_ref().is_none_or(|buffer| buffer.size() < bytes.len() as u64) {
            self.sections = Some(device.create_buffer(&wgpu::BufferDescriptor { label: Some("Vehicle vortex smoke"),
                size: (bytes.len() as u64).next_power_of_two().max(16384),
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false }));
        }
        let Some(buffer) = self.sections.as_ref() else { return };
        queue.write_buffer(buffer, 0, bytes);
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Vehicle vortex smoke"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: color, depth_slice: None, resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store } })],
            ..Default::default()
        });
        pass.set_pipeline(&draw.pipeline);
        pass.set_vertex_buffer(0, buffer.slice(..));
        for (group, range) in ranges {
            pass.set_bind_group(0, &group, &[]);
            pass.draw(0..6, range);
        }
    }
}

fn pairs(trail: &Trail) -> usize { trail.shed.iter().map(|shed| shed.tips.len()).min().unwrap_or(0).min(MOST_PAIRS) }
fn lanes(trail: &Trail) -> usize { pairs(trail) * 2 }

/// Against the span the look is made for.
fn scale(trail: &Trail) -> f32 {
    let span = trail.shed.back().map_or(0.0, |shed| shed.tips.iter().map(|[l, r]| l.distance(*r)).fold(0.0, f32::max));
    (span / SPAN).clamp(0.3, 6.0)
}

fn random(seed: u32) -> f32 {
    let mut value = seed.wrapping_mul(0x9e37_79b9) ^ 0x5bd1_e995;
    value = (value ^ (value >> 15)).wrapping_mul(0x85eb_ca6b);
    ((value ^ (value >> 13)) >> 8) as f32 / 16_777_216.0
}

impl Smoke {
    fn step(&mut self, queue: &wgpu::Queue, encoder: &mut wgpu::CommandEncoder, trail: &Trail, now: f32, seconds: f32) -> Result<(), String> {
        let Some(newest) = trail.shed.back() else { return Ok(()) };
        let cell = f64::from(CELL * scale(trail));
        let head = newest.along / cell;
        // A vehicle that is gone or stands sheds nothing.
        let flown = ((newest.along - self.painted) / cell) as f32;
        let smoke = newest.shows * (flown / STROKE_CELLS).clamp(0.0, 2.0);
        let mut strokes = Vec::with_capacity(self.lanes);
        if now - newest.at < 0.1 && smoke > 0.0 {
            let turn = head / f64::from(STROKE_CELLS);
            for lane in 0..self.lanes as u32 {
                // It sways across its lane and comes in puffs, for the solver to make billows of.
                let phase = (turn % 1.0e5) as f32 + 37.0 * lane as f32;
                let puff = random((turn as u32).wrapping_mul(8).wrapping_add(lane)).powi(2);
                strokes.push(TrailStroke {
                    across: (lane as f32 + 0.5) * CELLS_ACROSS as f32 + 9.0 * (phase * 0.55).sin() + 3.0 * (phase * 1.7).sin(),
                    radius: 9.0,
                    strength: (0.15 + 0.7 * puff) * smoke,
                    velocity: [0.4, 0.8 * (phase * 0.55).cos()],
                });
            }
        }
        if self.field.encode(queue, encoder, &strokes, head, f64::from(seconds))? { self.painted = newest.along; }
        Ok(())
    }

    /// The path cut into sections, for each wingtip.
    fn lay(&self, trail: &Trail, now: f32, out: &mut Vec<Section>) {
        let Some(newest) = trail.shed.back() else { return };
        let scale = scale(trail);
        let cell = f64::from(CELL * scale);
        let step = f64::from(SECTION * scale);
        // From the vehicle back, as far as the field reaches.
        let mut sheds = Vec::new();
        let mut last = f64::INFINITY;
        for shed in trail.shed.iter().rev() {
            if last - shed.along < step { continue; }
            last = shed.along;
            sheds.push(shed);
            if self.field.coordinate(shed.along / cell) <= 0.0 { break; }
        }
        let pairs = self.lanes / 2;
        // Wings above one another share the room.
        let girth = scale * if pairs > 1 { 0.75 } else { 1.0 };
        for lane in 0..self.lanes {
            let (pair, side) = (lane / 2, lane % 2);
            let places: Vec<Vec3> = sheds.iter().map(|shed| shed.place(pair, side, now).0 * UNITS).collect();
            let points: Vec<_> = sheds.iter().enumerate().map(|(i, shed)| {
                let way = (places[i.saturating_sub(1)] - places[(i + 1).min(places.len() - 1)]).normalize_or(Vec3::X);
                let age = (now - shed.at).max(0.0);
                let rolled = 1.0 - (-age / WIDENING).exp();
                let reach = REACH * girth * (RADIUS[0] + RADIUS[1] * rolled) * UNITS;
                // The vortices off the two wingtips turn against each other.
                let turned = TURNS * TAU * (1.0 - (-age / SLOWING).exp()) * if side == 0 { 1.0 } else { -1.0 };
                let along = self.field.coordinate(shed.along / cell);
                let shows = smoothstep(0.0, START * scale, (newest.along - shed.along) as f32)
                    * (1.0 - smoothstep(GONE[0], GONE[1], age)) * smoothstep(0.02, 0.2, along);
                (places[i].extend(along), way.extend(reach), turned, shows)
            }).collect();
            for pair in points.windows(2) {
                let (a, b) = (&pair[1], &pair[0]);
                if a.3 <= 0.0 && b.3 <= 0.0 { continue; }
                out.push(Section {
                    a: a.0.to_array(), b: b.0.to_array(), tangent_a: a.1.to_array(), tangent_b: b.1.to_array(),
                    smoke: [a.2, b.2, a.3, b.3],
                    lane: [lane as f32 / self.lanes as f32, 1.0 / self.lanes as f32, 1.0 / (CELLS_ALONG as f32 * cell as f32 * UNITS), 0.0],
                });
            }
        }
    }
}

impl Parts {
    fn load(device: &wgpu::Device, queue: &wgpu::Queue, assets: Option<(PathBuf, Option<PathBuf>)>) -> Result<Self, String> {
        let specs = jka_ninja::trail_smoke_images().ok_or("Fluid Ninja private provider not included")?;
        let (base, game) = assets.ok_or("no game data")?;
        let mut assets = super::AssetSearchPath::open_game(&base, game.as_deref()).map_err(|error| error.to_string())?;
        let mut views = Vec::with_capacity(specs.len());
        for spec in specs {
            let data = super::textures::decode_ninja_fluid_image(&mut assets, spec)?;
            views.push(super::textures::upload_texture(device, queue, &data).view.clone());
        }
        Ok(Self { images: std::array::from_fn(|i| views[i].clone()), kernels: FlameKernels::new(device)? })
    }
}

impl Draw {
    fn new(device: &wgpu::Device, (format, samples): Key) -> Result<Self, String> {
        let source = format!("// DJK_ROW_MAJOR\n{}{}", if samples > 1 { "#define DJK_MSAA_DEPTH\n" } else { "" },
            include_str!("vortex_smoke.slang"));
        let vertex = crate::renderer::compile_host_slang(device, &source, "vs_smoke", Stage::Vertex)?;
        let fragment = crate::renderer::compile_host_slang(device, &source, "fs_smoke", Stage::Fragment)?;
        let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let entry = |binding, visibility, ty| wgpu::BindGroupLayoutEntry { binding, visibility, ty, count: None };
        let texture = |sample_type, multisampled| wgpu::BindingType::Texture { sample_type, view_dimension: wgpu::TextureViewDimension::D2, multisampled };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("Vehicle vortex smoke"), entries: &[
            entry(0, wgpu::ShaderStages::VERTEX_FRAGMENT,
                wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None }),
            entry(1, wgpu::ShaderStages::FRAGMENT, texture(wgpu::TextureSampleType::Depth, samples > 1)),
            entry(2, wgpu::ShaderStages::FRAGMENT, texture(wgpu::TextureSampleType::Float { filterable: true }, false)),
            entry(3, wgpu::ShaderStages::FRAGMENT, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering)),
        ] });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Vehicle vortex smoke"), bind_group_layouts: &[Some(&layout)], immediate_size: 0 });
        let attributes = wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32x4, 4 => Float32x4, 5 => Float32x4];
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Vehicle vortex smoke"), layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState { module: &vertex, entry_point: Some("vs_smoke"), compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout { array_stride: size_of::<Section>() as u64,
                    step_mode: wgpu::VertexStepMode::Instance, attributes: &attributes })] },
            fragment: Some(wgpu::FragmentState { module: &fragment, entry_point: Some("fs_smoke"), compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState { format, write_mask: wgpu::ColorWrites::COLOR,
                    blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING) })] }),
            primitive: Default::default(), depth_stencil: None,
            multisample: wgpu::MultisampleState { count: samples, ..Default::default() },
            multiview_mask: None, cache: crate::pipeline_cache::get().as_ref(),
        });
        let params = device.create_buffer(&wgpu::BufferDescriptor { label: Some("Vehicle vortex smoke"), size: size_of::<Params>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let clamp = device.create_sampler(&wgpu::SamplerDescriptor { label: Some("Vehicle vortex smoke"),
            mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, ..Default::default() });
        match futures_lite::future::block_on(scope.pop()) {
            None => Ok(Self { layout, pipeline, params, clamp }),
            Some(error) => Err(error.to_string()),
        }
    }
}
