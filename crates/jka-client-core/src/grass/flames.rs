//! The flames over burning grass: the turret flamethrower of the Fluid Ninja demo (Stage
//! 10), whose hidden fuel particles are thrown up here by the burning cells.
//! DinurdoJK-ninja docs/GRASS.md.
//!
//! HOST: the demo has one camera-facing window on one jet. Here up to four windows lie as
//! arcs around the eye, one for each range of distance, so that a fire as wide as the view
//! burns as one, near flames stand before far ones, and looking around moves nothing.
use super::burn::{unit, Flame, FLAME_MS};
use super::fire::FireMedia;
use super::ninja_clumps::{entry, poll, sampler_ty, scoped, storage_ty, uniform_ty, Slot};
use super::texture_entry;
use crate::pipeline_jobs::{PipelineJobKey, PipelineJobManager};
use crate::slang_runtime::Stage;
use glam::{Mat4, Vec2, Vec3};
use jka_ninja::ThrownFuel;
use std::sync::Arc;

const CM: f32 = 2.54;
const CELLS: [u32; 2] = [1024, 320];
/// How far a window reaches, the radius of its arc (units) and its texel (cm).
const RANGES: [(f32, f32, f32); 4] = [(260.0, 170.0, 2.6), (640.0, 360.0, 2.4), (1600.0, 1010.0, 3.6), (4200.0, 2400.0, 7.0)];
/// Fire comes no nearer than this to the eye, and dwindles before it does.
const NEAREST: f32 = 60.0;
const NEAR_FADE: f32 = 150.0;
/// Fuel a window takes, and all there is.
const WINDOW_FUEL: usize = 1536;
const MAX_FUEL: usize = 3072;
const MAX_EMBERS: usize = 2048;
/// Component .5 for a jet of 1200 cm/s. The front throws its fuel at under half of that, so
/// each lump would paint one spot more than twice as often.
const BRUSH_STRENGTH: f32 = 0.22;
/// Lumps a burning spot throws a second.
const FUEL_RATE: f32 = 9.0;
/// A window burns out this long after its last fuel; unused, all are dropped later.
const BURN_OUT: f32 = 1.2;
const KEEP_SECONDS: f32 = 45.0;
/// Coarse picture of where the fuel is.
const MAP: [usize; 2] = [128, 40];
const COLUMNS: u32 = 48;
const LAYER_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
const GROUPS: &[&[u32]] = &[&[0, 1, 2, 3, 4, 5, 6, 7]];

/// Forces of the turret's emitters: gravity, drag range and curl noise (cm/s², 1/s).
const FUEL_GRAVITY: f32 = 900.0;
const FUEL_CURL: f32 = 500.0;

/// A particle of `HiddenParticlesUsedAsNinjaInput`.
struct Fuel { at: Vec3, drawn: Vec3, velocity: Vec3, floor: f32, age: f32, life: f32, size_cm: f32, drag: f32 }

/// `VisualizedParticles1` (bright streaks) or `2` (soft dots that fall and settle).
struct Ember { at: Vec3, velocity: Vec3, floor: f32, age: f32, life: f32, size_cm: f32, drag: f32, color: [f32; 4], streak: bool }

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct EmberSprite { pub place: [f32; 4], pub along: [f32; 4], pub color: [f32; 4], pub shape: [f32; 4] }

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct Uniform {
    pub view_proj: [[f32; 4]; 4], pub eye_time: [f32; 4], pub window: [f32; 4], pub layer: [f32; 4], pub right: [f32; 4],
    pub up: [f32; 4], pub inverse: [[f32; 4]; 4], pub screen: [f32; 4],
    /// Centre, right with width and up with height of a flame jet's plane; unused here.
    pub jet: [[f32; 4]; 3],
}

struct Window {
    field: jka_ninja::FlameThrower,
    uniform: wgpu::Buffer,
    map: wgpu::Texture,
    map_view: wgpu::TextureView,
    group: Option<(wgpu::TextureView, wgpu::TextureView, wgpu::BindGroup)>,
    fuel: Vec<ThrownFuel>,
    away: Vec<f32>,
    /// Centre along the arc and up (cm) now, and in the picture there is.
    centre: Option<[f32; 2]>,
    drawn: [f32; 2],
    mean: f32,
    since_fuel: f32,
    /// In or near the view; out of it the fire holds still and costs nothing.
    visible: bool,
    extent: [f32; 2],
}

pub(crate) struct Parts { pub media: FireMedia, pub kernels: jka_ninja::FlameKernels }

pub(super) struct FlameFront {
    source: &'static str,
    parts: Slot<Arc<Parts>>,
    windows: Slot<Vec<Window>>,
    pipelines: Slot<[wgpu::RenderPipeline; 2]>,
    layout: wgpu::BindGroupLayout,
    embers_buffer: wgpu::Buffer,
    wrap: wgpu::Sampler,
    clamp: wgpu::Sampler,
    fuel: Vec<Fuel>,
    embers: Vec<Ember>,
    sprites: Vec<EmberSprite>,
    random: u32,
    clock: f64,
    delta: f32,
    /// Ticks a second, `r_physicsHz`.
    pub(super) hz: f32,
    /// Time since the fuel was last moved: it is needed once a tick, not every frame.
    pending: f32,
    wind: Vec3,
    idle: f32,
    embers_visible: bool,
}

impl FlameFront {
    pub(super) fn new(device: &wgpu::Device, source: &'static str) -> Self {
        let [wrap, clamp] = samplers(device);
        Self {
            source, parts: Slot::Pending, windows: Slot::Pending, pipelines: Slot::Pending, layout: layout(device),
            embers_buffer: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Grass embers"), size: (MAX_EMBERS * std::mem::size_of::<EmberSprite>()) as u64,
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false,
            }),
            wrap,
            clamp,
            fuel: Vec::new(), embers: Vec::new(), sprites: Vec::new(),
            random: 0x9e37_79b9, clock: 0.0, delta: 0.0, hz: 60.0, pending: 0.0, wind: Vec3::ZERO, idle: f32::MAX, embers_visible: false,
        }
    }

    /// Images, solver kernels and the material are made when the map starts, the windows
    /// (some 25 MB each) at the first fire; all on job threads.
    pub(super) fn ensure(
        &mut self, jobs: &mut PipelineJobManager, device: &wgpu::Device, burning: bool,
        load: impl FnOnce() -> Result<FireMedia, String> + Send + 'static,
    ) {
        let job_device = device.clone();
        poll(&mut self.parts, jobs, PipelineJobKey::new("grass-flames-parts", 0, 0), "grass flames", move ||
            Ok(Arc::new(Parts { media: load()?, kernels: jka_ninja::FlameKernels::new(&job_device)? })));
        let (job_device, source, layout) = (device.clone(), self.source, self.layout.clone());
        poll(&mut self.pipelines, jobs, PipelineJobKey::new("grass-flames-draw", 0, 0), "grass flames material", move ||
            build_pipelines(&job_device, source, &layout, ["fl_vs", "fl_fs"]));
        if let (true, Slot::Ready(parts)) = (burning, &self.parts) {
            let (job_device, parts) = (device.clone(), parts.clone());
            poll(&mut self.windows, jobs, PipelineJobKey::new("grass-flames-windows", 0, 0), "grass flames", move ||
                RANGES.iter().map(|&(_, _, texel)| Window::new(&job_device, texel, &parts)).collect());
        }
    }

    /// Its images, for the scorched ground.
    pub(super) fn media(&self) -> Option<&FireMedia> {
        match &self.parts { Slot::Ready(parts) => Some(&parts.media), _ => None }
    }

    pub(super) fn active(&self) -> bool {
        let (Slot::Ready(windows), Slot::Ready(_)) = (&self.windows, &self.pipelines) else { return false };
        self.embers_visible || windows.iter().any(Window::burns)
    }

    pub(super) fn clear(&mut self) {
        self.fuel.clear();
        self.embers.clear();
        self.sprites.clear();
        self.idle = f32::MAX;
        if let Slot::Ready(windows) = &mut self.windows {
            for window in windows { window.since_fuel = f32::MAX; window.centre = None; }
        }
    }

    fn roll(&mut self) -> f32 {
        self.random = self.random.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        unit(self.random)
    }

    /// Throw this frame's fuel, move what is in the air and point the windows at it.
    pub(super) fn prepare(&mut self, flames: &[Flame], now: i32, delta: f32, eye: Vec3, forward: Vec3, wind: [f32; 2]) {
        self.delta = delta;
        self.clock = f64::from(now.rem_euclid(4_000_000)) * 0.001;
        // Among the grass it blows less.
        self.wind = Vec3::new(wind[0], 0.0, wind[1]) * 0.6;
        if flames.is_empty() && self.fuel.is_empty() && self.embers.is_empty() {
            self.idle += delta;
            if self.idle > KEEP_SECONDS && matches!(self.windows, Slot::Ready(_)) { self.windows = Slot::Pending; }
        } else {
            self.fly_embers(delta);
            self.pending += delta;
            if self.pending >= self.hz.recip() {
                let step = std::mem::take(&mut self.pending).min(0.1);
                self.throw(flames, now, step, eye);
                self.fly_fuel(step);
                self.idle = if self.fuel.is_empty() { self.idle + step } else { 0.0 };
                if let Slot::Ready(windows) = &mut self.windows {
                    let mut near = 0.0;
                    for (window, &(far, radius, texel)) in windows.iter_mut().zip(&RANGES) {
                        window.aim(&self.fuel, near, far, radius, texel, eye, forward);
                        window.since_fuel = if window.fuel.is_empty() { window.since_fuel + step } else { 0.0 };
                        near = far;
                    }
                }
            }
        }
        let gaze = forward.normalize_or_zero();
        self.embers_visible = self.embers.iter().any(|ember| {
            let apart = ember.at - eye;
            apart.dot(gaze) > apart.length() * 0.3 || apart.length_squared() < 150.0 * 150.0
        });
        let Slot::Ready(windows) = &mut self.windows else { return };
        for (window, &(_, radius, _)) in windows.iter_mut().zip(&RANGES) {
            window.visible = window.centre.is_some_and(|[along, _]| {
                let turn = along / (radius * CM) - gaze.z.atan2(gaze.x);
                let turn = turn - (turn / std::f32::consts::TAU).round() * std::f32::consts::TAU;
                gaze.y.abs() > 0.75 || turn.abs() < window.extent[0] * 0.5 / (radius * CM) + 1.15
            });
        }
    }

    fn throw(&mut self, flames: &[Flame], now: i32, delta: f32, eye: Vec3) {
        let time = self.clock as f32;
        let room = (1.0 - self.fuel.len() as f32 / MAX_FUEL as f32).clamp(0.0, 1.0);
        for flame in flames {
            let age = now - flame.ignition;
            let distance = flame.position.distance(eye);
            if !(0..FLAME_MS).contains(&age) || distance > RANGES[3].0 { continue; }
            let t = age as f32 / FLAME_MS as f32;
            // It stops at once: single late lumps would burn alone on the bare ground.
            let envelope = (t * 8.0).min(1.0) * (1.0 - super::smoothstep(0.5, 0.9, t));
            if envelope < 0.2 && t > 0.3 { continue; }
            // The front flares up here and there, several metres of it at a time.
            let spot = Vec2::new(flame.position.x, flame.position.z) / 170.0;
            let surge = 0.5 + 0.5 * (spot.x * 2.1 + time * 1.3).sin() * (spot.y * 1.7 - time * 0.9).cos();
            let surge = 0.7 + 0.85 * surge * surge;
            let blast = if flame.blast { (1.0 - age as f32 / 900.0).max(0.0) } else { 0.0 };
            // Farther off, fewer and larger lumps.
            let coarse = (distance / 1300.0).clamp(1.0, 2.2);
            let expected = FUEL_RATE * envelope * flame.size * surge * (1.0 + 1.8 * blast) * delta * room.sqrt() / coarse;
            let mut count = (expected + self.roll()) as usize;
            while count > 0 && self.fuel.len() < MAX_FUEL {
                count -= 1;
                let at = flame.position + Vec3::new(self.roll() - 0.5, 0.0, self.roll() - 0.5) * 20.0 + Vec3::Y * 3.0;
                // Grass burns about waist high, a third of the turret's jet: speeds by the root
                // of that. Half of it stays low, a bed of fire that the tongues stand in.
                let low = self.roll() < 0.5 - 0.4 * blast;
                let up = if low { 40.0 + 80.0 * self.roll() } else { 120.0 + 170.0 * self.roll() } * (0.65 + 0.45 * surge) * (1.0 + 0.6 * blast);
                let aside = 70.0 + 130.0 * blast;
                let velocity = Vec3::new((self.roll() * 2.0 - 1.0) * aside, up, (self.roll() * 2.0 - 1.0) * aside) / CM + self.wind * 0.2;
                // InitializeParticle has Lifetime 1.2..1.6, Uniform Sprite Size 4..20 for the jet.
                let (life, drag) = (0.75 + 0.25 * self.roll(), 0.4 + 0.2 * self.roll());
                let (life, size) = if low { (life * 0.7, 4.5 + 4.0 * self.roll()) } else { (life, 2.5 + 5.0 * self.roll()) };
                self.fuel.push(Fuel { at, drawn: at, velocity, floor: flame.position.y, age: 0.0, life, size_cm: size * coarse, drag });
                if distance > 2200.0 || self.embers.len() >= MAX_EMBERS { continue; }
                // The turret's spawn rates: 80 and 180 embers to 250 lumps of fuel.
                let pick = self.roll();
                let streak = if pick < 0.32 { true } else if pick < 0.80 { false } else { continue };
                self.ember(at, flame.position.y, streak, blast);
            }
        }
    }

    fn ember(&mut self, at: Vec3, floor: f32, streak: bool, blast: f32) {
        // Recipes of effects/ninja_embers.slang.
        let (a, b) = (self.roll(), self.roll());
        let (life, size, speed, color) = if streak {
            (1.4 + 0.6 * a, 2.0 + 6.0 * b, 550.0 + 300.0 * self.roll(), [10.0 + 70.0 * a, 0.3 * a, 0.0, self.roll()])
        } else {
            (2.0 + a, 8.0 + 8.0 * b, 320.0 + 330.0 * self.roll(), [2.0 + 6.0 * a, 0.05 + 0.15 * a, 0.0, 0.5 * a])
        };
        let heading = self.roll() * std::f32::consts::TAU;
        let lean = 0.15 + 0.5 * self.roll();
        let direction = Vec3::new(heading.cos() * lean, 1.0, heading.sin() * lean).normalize();
        let velocity = direction * (speed * 0.7 * (1.0 + 0.5 * blast) / CM) + self.wind * 0.4;
        let drag = 0.4 + 0.2 * self.roll();
        self.embers.push(Ember { at, velocity, floor, age: 0.0, life, size_cm: size, drag, color, streak });
    }

    fn fly_fuel(&mut self, delta: f32) {
        let (time, wind) = (self.clock as f32, self.wind);
        for fuel in &mut self.fuel {
            fuel.age += delta;
            // Mass is SpriteSize / 10.
            let push = curl(fuel.at, time) * (FUEL_CURL / (fuel.size_cm * 0.1).max(1.0)) - Vec3::Y * FUEL_GRAVITY;
            advance(&mut fuel.at, &mut fuel.velocity, fuel.floor + 2.0, push / CM, fuel.drag, wind, delta);
        }
        self.fuel.retain(|fuel| fuel.age < fuel.life);
    }

    fn fly_embers(&mut self, delta: f32) {
        let (time, wind) = (self.clock as f32, self.wind);
        for ember in &mut self.embers {
            ember.age += delta;
            let (gravity, noise) = if ember.streak { (400.0, 800.0) } else { (900.0, 1600.0) };
            let push = curl(ember.at, time) * (noise / (ember.size_cm * 0.1).max(1.0)) - Vec3::Y * gravity;
            advance(&mut ember.at, &mut ember.velocity, ember.floor + 1.5, push / CM, ember.drag, wind, delta);
        }
        self.embers.retain(|ember| ember.age < ember.life);
    }

    /// A tick of every window that burns, when it is due.
    pub(super) fn encode(&mut self, queue: &wgpu::Queue, encoder: &mut wgpu::CommandEncoder) {
        let Slot::Ready(windows) = &mut self.windows else { return };
        let mut stepped = false;
        for window in windows.iter_mut().filter(|window| window.burns()) {
            let Some(centre) = window.centre else { continue };
            match window.field.encode(queue, encoder, &jka_ninja::FlameThrowerFrame {
                fuel: &window.fuel, window_cm: centre, wind_cm_s: [0.0; 2], game_delta: f64::from(self.delta), hz: self.hz,
                brush_strength: BRUSH_STRENGTH,
            }) {
                Ok(true) => {
                    stepped = true;
                    window.drawn = centre;
                    window.write_map(queue);
                }
                Ok(false) => {}
                Err(error) => {
                    log::warn!("[GRASS FIRE] flames stopped ({error})");
                    self.windows = Slot::Failed;
                    return;
                }
            }
        }
        if stepped { for fuel in &mut self.fuel { fuel.drawn = fuel.at; } }
    }

    /// Bindings for this view. `depth`: radial scene depth, or the depth buffer itself
    /// (`hardware`), finished before the flames are drawn.
    pub(super) fn prepare_draw(
        &mut self, device: &wgpu::Device, queue: &wgpu::Queue, (depth, hardware): (&wgpu::TextureView, bool), view_proj: Mat4, eye: Vec3,
    ) {
        if !self.active() { return; }
        let row = |index: usize| { let row = view_proj.row(index); Vec3::new(row.x, row.y, row.z).normalize_or_zero() };
        let (right, up) = (row(0), row(1));
        self.sprites.clear();
        self.sprites.extend(self.embers.iter().filter_map(|ember|
            sprite(ember.at, ember.velocity * CM, ember.age / ember.life, ember.size_cm / CM, ember.color, ember.streak)));
        if !self.sprites.is_empty() { queue.write_buffer(&self.embers_buffer, 0, bytemuck::cast_slice(&self.sprites)); }
        let (Slot::Ready(windows), Slot::Ready(parts)) = (&mut self.windows, &self.parts) else { return };
        let inverse = view_proj.inverse().to_cols_array_2d();
        let size = depth.texture();
        let screen = [2.0 / size.width() as f32, 2.0 / size.height() as f32, f32::from(u8::from(hardware)), 0.0];
        for (window, &(_, radius, texel)) in windows.iter_mut().zip(&RANGES) {
            queue.write_buffer(&window.uniform, 0, bytemuck::bytes_of(&Uniform {
                view_proj: view_proj.to_cols_array_2d(),
                eye_time: eye.extend(self.clock as f32).to_array(),
                window: [window.drawn[0], window.drawn[1], CELLS[0] as f32 * texel, CELLS[1] as f32 * texel],
                layer: [radius, window.mean, 80.0, CM],
                right: right.extend(0.0).to_array(), up: up.extend(0.0).to_array(), inverse, screen,
                jet: [[0.0; 4]; 3],
            }));
            // Before the first tick there is no picture yet; the embers need none.
            let field = window.field.velocity_density().unwrap_or(&parts.media.detail);
            if window.group.as_ref().is_some_and(|(old_field, old_depth, _)| old_field == field && old_depth == depth) { continue; }
            let view = |binding, view| wgpu::BindGroupEntry { binding, resource: wgpu::BindingResource::TextureView(view) };
            let sampler = |binding, sampler| wgpu::BindGroupEntry { binding, resource: wgpu::BindingResource::Sampler(sampler) };
            let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("Grass flames"), layout: &self.layout,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: window.uniform.as_entire_binding() },
                    view(1, field), view(2, &parts.media.detail), sampler(3, &self.clamp), sampler(4, &self.wrap),
                    view(5, depth), view(6, &window.map_view),
                    wgpu::BindGroupEntry { binding: 7, resource: self.embers_buffer.as_entire_binding() },
                ],
            });
            window.group = Some((field.clone(), depth.clone(), group));
        }
    }

    /// Into the Fire Smoke flame layer, far to near. True if anything was drawn.
    pub(super) fn draw(&self, pass: &mut wgpu::RenderPass<'_>) -> bool {
        let (true, Slot::Ready(windows), Slot::Ready([flames, embers])) = (self.active(), &self.windows, &self.pipelines) else { return false };
        let mut drawn = false;
        for window in windows.iter().rev().filter(|window| window.burns() && window.field.velocity_density().is_some()) {
            let Some((_, _, group)) = &window.group else { continue };
            pass.set_pipeline(flames);
            pass.set_bind_group(0, group, &[]);
            pass.draw(0..COLUMNS * 6, 0..1);
            drawn = true;
        }
        if let (false, Some((_, _, group))) = (self.sprites.is_empty(), &windows[0].group) {
            pass.set_pipeline(embers);
            pass.set_bind_group(0, group, &[]);
            pass.draw(0..6, 0..self.sprites.len() as u32);
            drawn = true;
        }
        drawn
    }
}

impl Window {
    fn burns(&self) -> bool { self.visible && self.since_fuel < BURN_OUT }

    fn new(device: &wgpu::Device, texel_cm: f32, parts: &Parts) -> Result<Self, String> {
        let map = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Grass flames distance"),
            size: wgpu::Extent3d { width: MAP[0] as u32, height: MAP[1] as u32, depth_or_array_layers: 1 },
            mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rg16Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST, view_formats: &[],
        });
        Ok(Self {
            field: jka_ninja::FlameThrower::new(
                device, CELLS, texel_cm, WINDOW_FUEL, parts.media.simulation.each_ref().map(Option::as_ref), &parts.kernels)?,
            uniform: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Grass flames uniform"), size: std::mem::size_of::<Uniform>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false,
            }),
            map_view: map.create_view(&Default::default()), map,
            group: None, fuel: Vec::new(), away: Vec::new(), centre: None, drawn: [0.0; 2], mean: 1.0, since_fuel: f32::MAX, visible: false,
            extent: CELLS.map(|cells| cells as f32 * texel_cm),
        })
    }

    /// Project the fuel of this range onto the arc and choose where the window lies.
    #[allow(clippy::too_many_arguments)]
    fn aim(&mut self, fuel: &[Fuel], near: f32, far: f32, radius: f32, texel: f32, eye: Vec3, forward: Vec3) {
        self.fuel.clear();
        self.away.clear();
        let flat = |at: Vec3| { let apart = at - eye; (Vec2::new(apart.x, apart.z), apart.y) };
        let reach = near.max(NEAREST).powi(2)..far * far;
        let inside = || fuel.iter().filter(|fuel| reach.contains(&flat(fuel.at).0.length_squared()));
        let mut sum = Vec2::ZERO;
        let mut count = 0.0;
        let gaze = Vec2::new(forward.x, forward.z).normalize_or_zero();
        for (apart, _) in inside().map(|fuel| flat(fuel.at)) {
            let direction = apart.normalize_or_zero();
            sum += direction * (1.0 + 3.0 * direction.dot(gaze).max(0.0));
            count += 1.0;
        }
        if count == 0.0 { return; }
        let arc_cm = radius * CM;
        let [width, height] = CELLS.map(|cells| cells as f32 * texel);
        let turn = std::f32::consts::TAU;
        let nearest_turn = |angle: f32, to: f32| angle + ((to - angle) / turn).round() * turn;
        // Angles run on from the last window, so that it never jumps a full turn.
        let old = self.centre.filter(|_| self.since_fuel < BURN_OUT);
        let mean = nearest_turn(sum.y.atan2(sum.x), old.map_or(0.0, |[along, _]| along / arc_cm));
        let gaze = nearest_turn(gaze.y.atan2(gaze.x), mean);
        let place = |at: Vec3| {
            let (apart, up) = flat(at);
            let away = apart.length().max(NEAREST);
            ([nearest_turn(apart.y.atan2(apart.x), mean) * arc_cm, up / away * arc_cm], away)
        };
        let (mut low, mut high, mut away_sum) = ([f32::MAX; 2], [f32::MIN; 2], 0.0);
        for fuel in inside() {
            let (at, away) = place(fuel.at);
            for axis in 0..2 { low[axis] = low[axis].min(at[axis]); high[axis] = high[axis].max(at[axis]); }
            away_sum += away;
        }
        self.mean = away_sum / count;
        // Everything if it fits between the soft rims, else what is looked at.
        let choose = |low: f32, high: f32, size: f32, wanted: f32| {
            let (first, last) = (low + size * 0.32, high - size * 0.32);
            if first >= last { (low + high) * 0.5 } else { wanted.clamp(first, last) }
        };
        let along = choose(low[0], high[0], width, gaze * arc_cm);
        // Flames stand above their fuel.
        let up = choose(low[1], high[1] + height * 0.22, height, low[1] + height * 0.32);
        // Moved seldom, and by whole texels of every grid: the picture is not blurred.
        let grid = texel * 8.0;
        let settle = |old: Option<f32>, wanted: f32, slack: f32| match old {
            Some(old) if (old - wanted).abs() < slack => old,
            _ => (wanted / grid).round() * grid,
        };
        let centre = [settle(old.map(|c| c[0]), along, width * 0.06), settle(old.map(|c| c[1]), up, height * 0.08)];
        self.centre = Some(centre);
        for lump in inside() {
            let (at, away) = place(lump.at);
            let position_cm = [at[0] - centre[0], at[1] - centre[1]];
            if position_cm[0].abs() > width * 0.5 || position_cm[1].abs() > height * 0.5 { continue; }
            let (before, _) = place(lump.drawn);
            // Perspective onto the arc, as ProjectPositionToCameraFacingPlane.
            let scale = radius / away;
            let (apart, _) = flat(lump.at);
            let aside = Vec2::new(-apart.y, apart.x) / away;
            self.fuel.push(ThrownFuel {
                position_cm, previous_cm: [before[0] - centre[0], before[1] - centre[1]],
                velocity_cm_s: [Vec2::new(lump.velocity.x, lump.velocity.z).dot(aside) * scale * CM, lump.velocity.y * scale * CM],
                size_cm: lump.size_cm * scale.clamp(0.4, 2.5) * super::smoothstep(NEAREST, NEAR_FADE, away),
            });
            self.away.push(away);
        }
        if self.fuel.len() > WINDOW_FUEL {
            // Thin evenly.
            let (count, mut index) = (self.fuel.len(), 0);
            let keep = |index: usize| index * WINDOW_FUEL / count != (index + 1) * WINDOW_FUEL / count;
            self.fuel.retain(|_| { index += 1; keep(index - 1) });
            index = 0;
            self.away.retain(|_| { index += 1; keep(index - 1) });
        }
    }

    /// How far the fire is in each part of the picture: the distance of the fuel there and
    /// just below, blurred.
    fn write_map(&self, queue: &wgpu::Queue) {
        let mut sums = vec![[0.0_f32; 2]; MAP[0] * MAP[1]];
        for (fuel, &away) in self.fuel.iter().zip(&self.away) {
            let x = (0.5 + fuel.position_cm[0] / self.extent[0]) * MAP[0] as f32 - 0.5;
            let y = (0.5 - fuel.position_cm[1] / self.extent[1]) * MAP[1] as f32 - 0.5;
            let first = (x.round() as i32 - 4).max(0) as usize;
            let across: [f32; 9] = std::array::from_fn(|step| {
                let aside = ((first + step) as f32 - x) / 2.0;
                (-aside * aside).exp()
            });
            for row in (y - 12.0).floor().max(0.0) as usize..=((y + 2.0).ceil().max(0.0) as usize).min(MAP[1] - 1) {
                let rise = y - row as f32;
                let fall = if rise > 0.0 { rise / 6.0 } else { rise / 1.4 };
                let fall = (-fall * fall).exp();
                for (column, across) in (first..MAP[0]).zip(across) {
                    let weight = across * fall;
                    let cell = &mut sums[row * MAP[0] + column];
                    cell[0] += weight * away * 0.001;
                    cell[1] += weight;
                }
            }
        }
        let half = jka_river::river_slw::f32_to_f16;
        let data: Vec<[u16; 2]> = sums.iter().map(|&[away, weight]| {
            let scale = if weight > 1.0 { weight.recip() } else { 1.0 };
            [half(away * scale), half(weight * scale)]
        }).collect();
        queue.write_texture(
            self.map.as_image_copy(), bytemuck::cast_slice(&data),
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(MAP[0] as u32 * 4), rows_per_image: Some(MAP[1] as u32) },
            self.map.size(),
        );
    }
}

/// SolveForcesAndVelocity with drag towards the wind; the ground stops what lands on it
/// (Restitution .1, Friction 100). `push`: units/s².
fn advance(at: &mut Vec3, velocity: &mut Vec3, floor: f32, push: Vec3, drag: f32, wind: Vec3, delta: f32) {
    *velocity += push * delta;
    *velocity = (wind + (*velocity - wind) * (-drag * delta).exp()).clamp_length_max(1000.0 / CM);
    *at += *velocity * delta;
    if at.y < floor {
        at.y = floor;
        *velocity = Vec3::new(velocity.x * (-8.0 * delta).exp(), velocity.y.abs() * 0.1, velocity.z * (-8.0 * delta).exp());
    }
}

/// A divergence-free vector field of length about 1 in place of TilingCurl32 (Noise
/// Frequency 4, a period of 250 cm).
pub(crate) fn curl(at: Vec3, time: f32) -> Vec3 {
    let p = at * (CM * std::f32::consts::TAU / 250.0) * 0.5;
    let q = p * 2.3 + Vec3::new(1.7, 4.1, 2.9);
    Vec3::new(
        (p.y + time).sin() + (p.z * 1.3 - time * 0.7).cos() + 0.5 * (q.y - time * 1.9).sin(),
        (p.z + time * 1.2).sin() + (p.x * 1.3 + time * 0.6).cos() + 0.5 * (q.z + time * 1.6).sin(),
        (p.x - time * 0.9).sin() + (p.y * 1.3 + time * 0.8).cos() + 0.5 * (q.x + time * 2.1).sin(),
    ) * 0.6
}

/// The sprite of an ember: `velocity` in the demo's cm/s, `t` its share of life, `width` in units.
pub(crate) fn sprite(at: Vec3, velocity: Vec3, t: f32, width: f32, mut color: [f32; 4], streak: bool) -> Option<EmberSprite> {
    let speed = velocity.length();
    let (along, length) = if streak {
        let fade = ((speed - 100.0) / 1400.0).clamp(0.0, 1.0);
        color = color.map(|lane| lane * fade);
        (velocity.normalize_or_zero(), 1.0 + (speed / 1000.0).min(1.0))
    } else {
        color[3] *= if t < 0.266 { 1.413 - 1.514 * t } else { 1.004 * (1.0 - (t - 0.266) / 0.734) };
        (Vec3::ZERO, 1.0)
    };
    (color[3] > 0.0).then(|| EmberSprite {
        place: at.extend(width).to_array(), along: along.extend(width * length).to_array(), color,
        // SphereMask hardness .5 and -4; the soft dots meet the ground softly.
        shape: if streak { [2.0, width * 0.2, 0.0, 0.0] } else { [0.2, width * 0.5, 0.0, 0.0] },
    })
}

pub(crate) fn layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    let vf = wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT;
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Grass flames"),
        entries: &[
            entry(0, vf, uniform_ty()), texture_entry(1), texture_entry(2), entry(3, vf, sampler_ty()), entry(4, vf, sampler_ty()),
            entry(5, wgpu::ShaderStages::FRAGMENT, wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: false },
                view_dimension: wgpu::TextureViewDimension::D2, multisampled: false,
            }),
            texture_entry(6), entry(7, wgpu::ShaderStages::VERTEX, storage_ty(true)),
        ],
    })
}

/// Repeating with mips for the detail image, clamped for the field.
pub(crate) fn samplers(device: &wgpu::Device) -> [wgpu::Sampler; 2] {
    let sampler = |label, mode, mips| device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some(label), address_mode_u: mode, address_mode_v: mode,
        mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, mipmap_filter: mips,
        ..Default::default()
    });
    [
        sampler("Grass flames wrap", wgpu::AddressMode::Repeat, wgpu::MipmapFilterMode::Linear),
        sampler("Grass flames clamp", wgpu::AddressMode::ClampToEdge, wgpu::MipmapFilterMode::Nearest),
    ]
}

/// The flames with the vertex and fragment entries `flames`, and their embers.
pub(crate) fn build_pipelines(
    device: &wgpu::Device, source: &str, layout: &wgpu::BindGroupLayout, flames: [&str; 2],
) -> Result<[wgpu::RenderPipeline; 2], String> {
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("Grass flames"), bind_group_layouts: &[Some(layout)], immediate_size: 0,
    });
    let cache = crate::pipeline_cache::get();
    let build = |label, vs_entry, fs_entry, blend| {
        let stage = |entry, stage| crate::renderer::prepare_slang_stage(device, source, entry, stage, &Default::default(), GROUPS, (1, 1, 1));
        let (vs, fs) = (stage(vs_entry, Stage::Vertex)?, stage(fs_entry, Stage::Fragment)?);
        scoped(device, false, || device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(label), layout: Some(&layout),
            vertex: wgpu::VertexState { module: &vs, entry_point: Some(vs_entry), compilation_options: Default::default(), buffers: &[] },
            primitive: Default::default(), depth_stencil: None, multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &fs, entry_point: Some(fs_entry), compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState { format: LAYER_FORMAT, blend: Some(blend), write_mask: wgpu::ColorWrites::ALL })],
            }),
            multiview_mask: None, cache: cache.as_ref(),
        }))
    };
    // As the other Fire Smoke sprites: they add light and leave the coverage alone.
    let add = wgpu::BlendState {
        color: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::SrcAlpha, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Add },
        alpha: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::Zero, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Add },
    };
    Ok([build("Grass flames", flames[0], flames[1], wgpu::BlendState::ALPHA_BLENDING)?, build("Grass embers", "fl_ember_vs", "fl_ember_fs", add)?])
}
