//! r_vehicleWingVapor: vapor that condenses over a vehicle's wings when it turns hard. What condenses, and where, is
//! aeronautic's model (github.com/Romainlg29/aeronautic, MIT, (c) 2026 Romain Le Gall,
//! release-licenses/aeronautic-MIT.txt: `air`, `cover`, `field`, `planform`). It is asked once for each model, on a
//! thread of its own, and laid down as a small map seen from above (`map`), which the shader draws as a layer of fog.
mod air;
mod cover;
mod field;
mod map;
mod planform;
use self::map::WingMap;
use super::vortex_trails::{metres, smoothstep, VortexTrails, GRAVITY, UNITS};
use super::Renderer;
use crate::grass::ninja_clumps::{poll, Slot};
use crate::pipeline_jobs::{hash_config, PipelineJobKey};
use crate::slang_runtime::Stage;
use crate::vehicle_fx::{VehicleFrame, VehicleHull, VehicleSample, VEHICLE_MASS_KG};
use glam::{Mat3, Mat4, Vec3};
use std::sync::{Arc, OnceLock};

const JOB: &str = "wing-vapor-draw";
/// The nearest vehicles have vapor.
const MOST_VEHICLES: usize = 6;
/// Models kept though none of them flies.
const MOST_MODELS: usize = 12;
/// The lift, in weights of the vehicle, from which vapor forms, as the trails off the wingtips do, and that at which all of it is there.
const SHOWS: [f32; 2] = [1.2, 5.0];
/// The least and the most of a layer's strength that a turn brings out. All of it would be a closed white sheet, which
/// is not wanted: the hardest turn leaves torn patches.
const STRENGTH: [f32; 2] = [0.07, 0.2];
/// m/s below which there is none, and above which there is all of it.
const FLIES: [f32; 2] = [4.5, 10.5];
/// How fast it comes and goes (s).
const COMES: f32 = 0.25;
const GOES: f32 = 0.2;
/// Texels a side of the noise, the cells of its two octaves, and a cell's length along the flight (m), as in the shader.
const NOISE: usize = 64;
const NOISE_CELLS: [usize; 2] = [12, 28];
const STREAK: f32 = 1.6;

/// Color format and samples of the scene.
type Key = (wgpu::TextureFormat, u32);

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Params {
    inverse_view_projection: [[f32; 4]; 4],
    rect: [f32; 4],
    eye: [f32; 4],
    aft: [f32; 4],
    up: [f32; 4],
    across: [f32; 4],
    low: [f32; 4],
    high: [f32; 4],
    target: [f32; 4],
    to_sun: [f32; 4],
    sun: [f32; 4],
    sky: [f32; 4],
    eye_world: [f32; 4],
}

struct Model {
    hull: Arc<VehicleHull>,
    scale: f32,
    /// Set by the thread that bakes it; None for a model without flat wings.
    map: OnceLock<Option<WingMap>>,
    texture: OnceLock<wgpu::TextureView>,
}

struct Flyer {
    id: u16,
    continuity: i32,
    seen: bool,
    model: Arc<Model>,
    /// Its place (m) and frame: aft, up, along a wing.
    at: Vec3,
    axes: Mat3,
    /// How much of the vapor is there, 0 to 1.
    shows: f32,
    /// Metres of air gone by, within a repeat of the noise.
    flown: f32,
}

struct Draw { layout: wgpu::BindGroupLayout, pipeline: wgpu::RenderPipeline, clamp: wgpu::Sampler, repeat: wgpu::Sampler, noise: wgpu::TextureView, params: Vec<wgpu::Buffer> }

pub(in crate::renderer) struct WingVapor {
    on: bool,
    /// On the trails' clock.
    now: f32,
    models: Vec<Arc<Model>>,
    flyers: Vec<Flyer>,
    draw: Slot<Draw>,
    key: Option<Key>,
}

impl Default for WingVapor {
    fn default() -> Self { Self { on: false, now: 0.0, models: Vec::new(), flyers: Vec::new(), draw: Slot::Pending, key: None } }
}

impl Renderer {
    /// Builds the pipeline once a vehicle flies; switched off, all is freed.
    pub(in crate::renderer) fn prepare_wing_vapor(&mut self, key: Key) {
        let vapor = &mut self.wing_vapor;
        let jobs = &mut self.pipeline_jobs;
        if !vapor.on {
            if vapor.key.is_some() {
                jobs.cancel_slot(JOB, 0);
                *vapor = Default::default();
            }
            return;
        }
        if vapor.flyers.is_empty() { return; }
        if vapor.key != Some(key) {
            if vapor.key.is_some() { jobs.cancel_slot(JOB, 0); }
            (vapor.key, vapor.draw) = (Some(key), Slot::Pending);
        }
        let (device, queue) = (self.device.clone(), self.queue.clone());
        poll(&mut vapor.draw, jobs, PipelineJobKey::new(JOB, 0, hash_config(&key)), "vehicle wing vapor", move || Draw::new(&device, &queue, key));
    }
}

impl WingVapor {
    /// After `trails` took the same frame: the vehicles' motion is read from there.
    pub(in crate::renderer) fn advance(&mut self, frame: Option<&VehicleFrame>, trails: &VortexTrails, on: bool) {
        self.on = on;
        let Some(frame) = frame.filter(|_| on) else {
            self.flyers.clear();
            self.now = 0.0;
            return;
        };
        let now = trails.now();
        let dt = now - self.now;
        if dt < 0.0 { self.flyers.clear(); }
        self.now = now;
        if dt <= 0.0 { return; } // the same moment drawn again, or the first
        for flyer in &mut self.flyers { flyer.seen = false; }
        for vehicle in frame.vehicles.iter().filter(|vehicle| vehicle.flies) {
            let Some((velocity, acceleration, settled)) = trails.motion(vehicle.id, vehicle.continuity) else { continue };
            let model = self.model(vehicle);
            let axis = vehicle.axis.map(|a| Vec3::from_array(crate::scene::render_position(a)).normalize_or_zero());
            let (at, axes) = (metres(vehicle.origin), Mat3::from_cols(-axis[0], axis[2], axis[1]));
            let flyer = match self.flyers.iter().position(|flyer| flyer.id == vehicle.id && flyer.continuity == vehicle.continuity) {
                Some(found) => &mut self.flyers[found],
                None => {
                    self.flyers.push(Flyer { id: vehicle.id, continuity: vehicle.continuity, seen: true, model: Arc::clone(&model), at, axes, shows: 0.0, flown: 0.0 });
                    self.flyers.last_mut().expect("just pushed")
                }
            };
            // Its wings have moved: what lay on them is gone.
            if !Arc::ptr_eq(&flyer.model, &model) { flyer.shows = 0.0; }
            let baked = matches!(model.map.get(), Some(Some(_)));
            (flyer.seen, flyer.model, flyer.at, flyer.axes) = (true, model, at, axes);
            // The lift that bends the path so. None over a wing that is pushed down, nor without air.
            let speed = velocity.length();
            let needed = acceleration + Vec3::Y * GRAVITY;
            let way = velocity.normalize_or_zero();
            let lift = needed - way * needed.dot(way);
            let wanted = if !settled || !baked || vehicle.moving || vehicle.airless || lift.normalize_or_zero().dot(axis[2]) < -0.5 { 0.0 } else {
                smoothstep(SHOWS[0], SHOWS[1], lift.length() / GRAVITY) * smoothstep(FLIES[0], FLIES[1], speed)
            };
            flyer.shows += (wanted - flyer.shows) * (1.0 - (-dt / if wanted > flyer.shows { COMES } else { GOES }).exp());
            if wanted == 0.0 && flyer.shows < 0.004 { flyer.shows = 0.0; }
            flyer.flown = (flyer.flown + speed * dt).rem_euclid(STREAK * NOISE_CELLS[0] as f32);
        }
        self.flyers.retain(|flyer| flyer.seen);
        if self.models.len() > MOST_MODELS { self.models.retain(|model| Arc::strong_count(model) > 1); }
    }

    fn model(&mut self, vehicle: &VehicleSample) -> Arc<Model> {
        let scale = Vec3::from_array(vehicle.axis[0]).length();
        if let Some(model) = self.models.iter().find(|model| Arc::ptr_eq(&model.hull, &vehicle.hull) && (model.scale / scale - 1.0).abs() < 0.01) {
            return Arc::clone(model);
        }
        let model = Arc::new(Model { hull: Arc::clone(&vehicle.hull), scale, map: OnceLock::new(), texture: OnceLock::new() });
        self.models.push(Arc::clone(&model));
        let baked = Arc::clone(&model);
        let bake = move || { let _ = baked.map.set(map::bake(&baked.hull, scale, f64::from(VEHICLE_MASS_KG))); };
        if let Err(error) = std::thread::Builder::new().name("wing-vapor".into()).spawn(bake) {
            eprintln!("Vehicle wing vapor unavailable: {error}");
            let _ = model.map.set(None);
        }
        model
    }

    /// Whether `draw` may have something to do this frame.
    pub(in crate::renderer) fn ready(&self, key: Key) -> bool {
        self.on && self.key == Some(key) && matches!(self.draw, Slot::Ready(_)) && self.flyers.iter().any(Flyer::visible)
    }

    /// In a pass of its own: the scene depth is sampled here.
    #[allow(clippy::too_many_arguments)]
    pub(in crate::renderer) fn draw(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, encoder: &mut wgpu::CommandEncoder, color: &wgpu::TextureView,
        depth: &wgpu::TextureView, size: [u32; 2], view_projection: Mat4, eye: Vec3, [to_sun, sun, sky]: [Vec3; 3]) {
        let Slot::Ready(draw) = &mut self.draw else { return };
        let mut near: Vec<&Flyer> = self.flyers.iter().filter(|flyer| flyer.visible()).collect();
        let away = |flyer: &Flyer| (flyer.at * UNITS).distance_squared(eye);
        near.sort_by(|a, b| away(a).total_cmp(&away(b)));
        near.truncate(MOST_VEHICLES);
        let format = self.key.map_or(wgpu::TextureFormat::Rgba16Float, |(format, _)| format);
        let float = matches!(format, wgpu::TextureFormat::Rgba16Float | wgpu::TextureFormat::Rg11b10Ufloat);
        let pixel = [2.0 / size[0].max(1) as f32, 2.0 / size[1].max(1) as f32];
        let mut groups = Vec::new();
        // Far ones first.
        for flyer in near.into_iter().rev() {
            let Some(map) = flyer.model.map.get().and_then(Option::as_ref) else { continue };
            let Some(rect) = flyer.on_screen(map, view_projection).filter(|r| r[2] - r[0] > 2.0 * pixel[0] && r[3] - r[1] > 2.0 * pixel[1]) else { continue };
            let slot = groups.len();
            if draw.params.len() <= slot {
                draw.params.push(device.create_buffer(&wgpu::BufferDescriptor { label: Some("Vehicle wing vapor"), size: size_of::<Params>() as u64,
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false }));
            }
            let (low, high) = (Vec3::from_array(map.low), Vec3::from_array(map.high));
            let strength = STRENGTH[0] + (STRENGTH[1] - STRENGTH[0]) * flyer.shows;
            queue.write_buffer(&draw.params[slot], 0, bytemuck::bytes_of(&Params {
                inverse_view_projection: view_projection.inverse().to_cols_array_2d(),
                rect,
                eye: (flyer.axes.transpose() * (eye / UNITS - flyer.at)).extend(strength).to_array(),
                // The first of it fades in.
                aft: flyer.axes.x_axis.extend((flyer.shows * 12.0).min(1.0)).to_array(),
                up: flyer.axes.y_axis.extend(flyer.flown / (STREAK * NOISE_CELLS[0] as f32)).to_array(),
                across: flyer.axes.z_axis.extend(f32::from(flyer.id) * 0.37 % 1.0).to_array(),
                low: low.extend(1.0 / (high.x - low.x)).to_array(),
                high: high.extend(1.0 / high.z).to_array(),
                // Targets holding display values take the light in display space.
                target: [pixel[0], pixel[1], if float || format.is_srgb() { 1.0 } else { 1.0 / 2.2 }, if float { 64.0 } else { 1.0 }],
                to_sun: to_sun.normalize_or(Vec3::Y).extend(0.0).to_array(),
                sun: sun.extend(0.0).to_array(),
                sky: sky.extend(0.0).to_array(),
                eye_world: eye.extend(map.size[0] as f32 / (high.x - low.x)).to_array(),
            }));
            let texture = flyer.model.texture.get_or_init(|| upload_map(device, queue, map));
            groups.push(device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("Vehicle wing vapor"), layout: &draw.layout, entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: draw.params[slot].as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(depth) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(texture) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(&draw.clamp) },
                wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::TextureView(&draw.noise) },
                wgpu::BindGroupEntry { binding: 5, resource: wgpu::BindingResource::Sampler(&draw.repeat) },
            ] }));
        }
        if groups.is_empty() { return; }
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Vehicle wing vapor"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: color, depth_slice: None, resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store } })],
            ..Default::default()
        });
        pass.set_pipeline(&draw.pipeline);
        for group in &groups {
            pass.set_bind_group(0, group, &[]);
            pass.draw(0..6, 0..1);
        }
    }
}

impl Flyer {
    fn visible(&self) -> bool { self.shows > 0.0 && matches!(self.model.map.get(), Some(Some(_))) }

    /// Its box in the view: left, bottom, right, top.
    fn on_screen(&self, map: &WingMap, view_projection: Mat4) -> Option<[f32; 4]> {
        let (low, high) = (Vec3::from_array(map.low), Vec3::from_array(map.high));
        let mut rect = [f32::INFINITY, f32::INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY];
        let mut ahead = 0;
        for corner in 0..8 {
            let p = Vec3::select(glam::BVec3::new(corner & 1 != 0, corner & 2 != 0, corner & 4 != 0), high, low);
            let clip = view_projection * ((self.at + self.axes * p) * UNITS).extend(1.0);
            if clip.w <= 1e-3 { continue; }
            ahead += 1;
            let (x, y) = (clip.x / clip.w, clip.y / clip.w);
            rect = [rect[0].min(x), rect[1].min(y), rect[2].max(x), rect[3].max(y)];
        }
        if ahead == 0 { return None; }
        // The eye is in or beside it.
        if ahead < 8 { return Some([-1.0, -1.0, 1.0, 1.0]); }
        let rect = rect.map(|v| v.clamp(-1.0, 1.0));
        (rect[2] > rect[0] && rect[3] > rect[1]).then_some(rect)
    }
}

fn upload_map(device: &wgpu::Device, queue: &wgpu::Queue, map: &WingMap) -> wgpu::TextureView {
    let levels = map.levels();
    let half = crate::materials::f32_to_f16_bits;
    let texture = device.create_texture(&wgpu::TextureDescriptor { label: Some("Vehicle wing vapor"),
        size: wgpu::Extent3d { width: map.size[0], height: map.size[1], depth_or_array_layers: 1 }, mip_level_count: levels.len() as u32,
        sample_count: 1, dimension: wgpu::TextureDimension::D2, format: wgpu::TextureFormat::Rgba16Float,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST, view_formats: &[] });
    for (level, ([width, height], texels)) in levels.iter().enumerate() {
        let texels: Vec<[u16; 4]> = texels.iter().map(|t| [half(t[0]), half(t[1]), half(t[2]), 0]).collect();
        queue.write_texture(wgpu::TexelCopyTextureInfo { texture: &texture, mip_level: level as u32, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
            bytemuck::cast_slice(&texels), wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(width * 8), rows_per_image: Some(*height) },
            wgpu::Extent3d { width: *width, height: *height, depth_or_array_layers: 1 });
    }
    texture.create_view(&Default::default())
}

/// vapor.slang's patches (aeronautic's VaporVolume): two octaves of value noise, here repeating, 0 to 1.
fn noise() -> Vec<f32> {
    let hash = |x: usize, y: usize, z: usize, octave: usize| {
        let mut value = (x + 57 * (y + 57 * (z + 57 * octave))) as u32 ^ 0x5bd1_e995;
        value = (value ^ (value >> 15)).wrapping_mul(0x85eb_ca6b);
        value = (value ^ (value >> 13)).wrapping_mul(0xc2b2_ae35);
        ((value ^ (value >> 16)) >> 8) as f32 / 16_777_216.0
    };
    let mut out = vec![0.0; NOISE * NOISE * NOISE];
    for (octave, (cells, share)) in NOISE_CELLS.into_iter().zip([0.65, 0.35]).enumerate() {
        // The cells either side of each texel, and how far it is from one to the other.
        let places: Vec<(usize, usize, f32)> = (0..NOISE).map(|i| {
            let at = (i as f32 + 0.5) * cells as f32 / NOISE as f32;
            (at as usize % cells, (at as usize + 1) % cells, smoothstep(0.0, 1.0, at.fract()))
        }).collect();
        for (i, value) in out.iter_mut().enumerate() {
            let ((x0, x1, tx), (y0, y1, ty), (z0, z1, tz)) = (places[i % NOISE], places[i / NOISE % NOISE], places[i / (NOISE * NOISE)]);
            let along = |y, z| { let a = hash(x0, y, z, octave); a + (hash(x1, y, z, octave) - a) * tx };
            let across = |z| { let a = along(y0, z); a + (along(y1, z) - a) * ty };
            let a = across(z0);
            *value += share * (a + (across(z1) - a) * tz);
        }
    }
    for value in &mut out { *value = ((*value - 0.5) * 1.2 + 0.5).clamp(0.0, 1.0); }
    out
}

fn upload_noise(device: &wgpu::Device, queue: &wgpu::Queue) -> wgpu::TextureView {
    let levels = NOISE.ilog2() + 1;
    let texture = device.create_texture(&wgpu::TextureDescriptor { label: Some("Vehicle wing vapor noise"),
        size: wgpu::Extent3d { width: NOISE as u32, height: NOISE as u32, depth_or_array_layers: NOISE as u32 }, mip_level_count: levels,
        sample_count: 1, dimension: wgpu::TextureDimension::D3, format: wgpu::TextureFormat::R8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST, view_formats: &[] });
    let (mut side, mut texels) = (NOISE, noise());
    for level in 0..levels {
        let bytes: Vec<u8> = texels.iter().map(|v| (v * 255.0 + 0.5) as u8).collect();
        queue.write_texture(wgpu::TexelCopyTextureInfo { texture: &texture, mip_level: level, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
            &bytes, wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(side as u32), rows_per_image: Some(side as u32) },
            wgpu::Extent3d { width: side as u32, height: side as u32, depth_or_array_layers: side as u32 });
        if side == 1 { break; }
        let half = side / 2;
        texels = (0..half * half * half).map(|i| {
            let (x, y, z) = (i % half * 2, i / half % half * 2, i / (half * half) * 2);
            (0..8).map(|c| texels[((z + (c >> 2)) * side + y + (c >> 1 & 1)) * side + x + (c & 1)]).sum::<f32>() / 8.0
        }).collect();
        side = half;
    }
    texture.create_view(&Default::default())
}

impl Draw {
    fn new(device: &wgpu::Device, queue: &wgpu::Queue, (format, samples): Key) -> Result<Self, String> {
        let source = format!("// DJK_ROW_MAJOR\n{}{}", if samples > 1 { "#define DJK_MSAA_DEPTH\n" } else { "" }, include_str!("wing_vapor.slang"));
        let vertex = crate::renderer::compile_host_slang(device, &source, "vs_vapor", Stage::Vertex)?;
        let fragment = crate::renderer::compile_host_slang(device, &source, "fs_vapor", Stage::Fragment)?;
        let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let entry = |binding, visibility, ty| wgpu::BindGroupLayoutEntry { binding, visibility, ty, count: None };
        let texture = |sample_type, view_dimension, multisampled| wgpu::BindingType::Texture { sample_type, view_dimension, multisampled };
        let filtered = wgpu::TextureSampleType::Float { filterable: true };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("Vehicle wing vapor"), entries: &[
            entry(0, wgpu::ShaderStages::VERTEX_FRAGMENT,
                wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None }),
            entry(1, wgpu::ShaderStages::FRAGMENT, texture(wgpu::TextureSampleType::Depth, wgpu::TextureViewDimension::D2, samples > 1)),
            entry(2, wgpu::ShaderStages::FRAGMENT, texture(filtered, wgpu::TextureViewDimension::D2, false)),
            entry(3, wgpu::ShaderStages::FRAGMENT, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering)),
            entry(4, wgpu::ShaderStages::FRAGMENT, texture(filtered, wgpu::TextureViewDimension::D3, false)),
            entry(5, wgpu::ShaderStages::FRAGMENT, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering)),
        ] });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Vehicle wing vapor"), bind_group_layouts: &[Some(&layout)], immediate_size: 0 });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Vehicle wing vapor"), layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState { module: &vertex, entry_point: Some("vs_vapor"), compilation_options: Default::default(), buffers: &[] },
            fragment: Some(wgpu::FragmentState { module: &fragment, entry_point: Some("fs_vapor"), compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState { format, write_mask: wgpu::ColorWrites::COLOR,
                    blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING) })] }),
            primitive: Default::default(), depth_stencil: None,
            multisample: wgpu::MultisampleState { count: samples, ..Default::default() },
            multiview_mask: None, cache: crate::pipeline_cache::get().as_ref(),
        });
        let sampler = |address: wgpu::AddressMode| device.create_sampler(&wgpu::SamplerDescriptor { label: Some("Vehicle wing vapor"),
            address_mode_u: address, address_mode_v: address, address_mode_w: address, mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear, mipmap_filter: wgpu::MipmapFilterMode::Linear, ..Default::default() });
        let (clamp, repeat) = (sampler(wgpu::AddressMode::ClampToEdge), sampler(wgpu::AddressMode::Repeat));
        let noise = upload_noise(device, queue);
        match futures_lite::future::block_on(scope.pop()) {
            None => Ok(Self { layout, pipeline, clamp, repeat, noise, params: Vec::new() }),
            Some(error) => Err(error.to_string()),
        }
    }
}
