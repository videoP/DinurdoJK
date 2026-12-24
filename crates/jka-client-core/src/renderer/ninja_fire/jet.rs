//! Stock flame jets drawn as the turret flamethrower of the Fluid Ninja demo
//! Fire_Smoke_Explosive, Stage 10 (`ninja_fire_reactions` finds the jets).
//!
//! Each jet is simulated in the demo's own centimetres, from its nozzle, and drawn at the
//! scale that takes the demo jet's height to the reach of the stock effect. The fuel is
//! `HiddenParticlesUsedAsNinjaInput`, the field `TurretFlameThrower`, the embers
//! `VisualizedParticles1/2`.
//!
//! HOST: a stock jet can point anywhere. Gravity brakes the fuel along the jet, as it does
//! in the upright demo, and pulls it down once it is spent. When the stock effect stops
//! throwing sprites, what is in the air burns out within `SPENT_LIFE`.
use glam::{Mat4, Vec2, Vec3};
use jka_ninja::{FlameThrower, FlameThrowerFrame, ThrownFuel, FLAME_JET_BRUSH_STRENGTH};
use std::sync::Arc;

use crate::grass::fire::FireMedia;
use crate::grass::flames::{build_pipelines, curl, layout, samplers, sprite, EmberSprite, Parts, Uniform};
use crate::grass::ninja_clumps::{poll, Slot};
use crate::ninja_fire_debug::{WorldBrush, CM_PER_MAP_UNIT as CM};
use crate::ninja_fire_reactions::{FlameJet, MAX_JETS};
use crate::pipeline_jobs::{PipelineJobKey, PipelineJobManager};

/// The turret's field has 1280 texels over 25 m; a single jet needs the middle of it.
const CELLS: u32 = 512;
const TEXEL_CM: f32 = 2500.0 / 1280.0;
const WINDOW_CM: f32 = CELLS as f32 * TEXEL_CM;
const TICK_HZ: f32 = 90.0;
/// How high the demo's fuel flies (its emitter's speed, gravity and drag).
const DEMO_REACH_CM: f32 = 408.0;
const MIN_SCALE: f32 = 0.2;
const MAX_SCALE: f32 = 3.0;

const FUEL_RATE: f32 = 250.0;
const MAX_FUEL: usize = 512;
const EMBER_RATES: [f32; 2] = [80.0, 180.0];
const MAX_EMBERS: usize = 768;
const SPEED_LIMIT: f32 = 1000.0;
/// SphereLocation, flattened to a disc.
const NOZZLE_RADIUS_CM: f32 = 25.0;
const SPENT_LIFE: f32 = 0.5;
/// The picture fades within this long after the last fuel.
const BURN_OUT: f32 = 1.2;
const KEEP_SECONDS: f32 = 45.0;

/// A particle in the demo's centimetres from the nozzle, render axes.
struct Particle { at: Vec3, drawn: Vec3, velocity: Vec3, age: f32, life: f32, size: f32, drag: f32 }

struct Ember { particle: Particle, color: [f32; 4], streak: bool }

struct Window {
    field: FlameThrower,
    uniform: wgpu::Buffer,
    sprites: wgpu::Buffer,
    group: Option<(wgpu::TextureView, wgpu::TextureView, wgpu::BindGroup)>,
    jet: Option<FlameJet>,
    scale: f32,
    /// Brushes in reach of the jet, in its centimetres.
    walls: Vec<Vec<(Vec3, f32)>>,
    fuel: Vec<Particle>,
    embers: Vec<Ember>,
    thrown: Vec<ThrownFuel>,
    drawn_embers: Vec<EmberSprite>,
    owed: [f32; 3],
    since_fuel: f32,
    /// Moved by whole windows for a new jet, which takes the old picture out of sight.
    offset: f32,
    random: u32,
}

pub(super) struct FlameJets {
    source: &'static str,
    parts: Slot<Arc<Parts>>,
    pipelines: Slot<[wgpu::RenderPipeline; 2]>,
    windows: Slot<Vec<Window>>,
    layout: wgpu::BindGroupLayout,
    wrap: wgpu::Sampler,
    clamp: wgpu::Sampler,
    unused_since: Option<std::time::Instant>,
}

pub(super) struct JetView<'a> {
    pub jets: &'a [FlameJet],
    pub brushes: &'a [WorldBrush],
    /// Radial scene depth.
    pub depth: &'a wgpu::TextureView,
    pub view_proj: Mat4,
    pub eye: Vec3,
    pub camera_right: Vec3,
    pub time: f32,
    pub delta: f32,
    pub embers: bool,
}

impl FlameJets {
    pub(super) fn new(device: &wgpu::Device, source: &'static str) -> Self {
        let [wrap, clamp] = samplers(device);
        Self {
            source, parts: Slot::Pending, pipelines: Slot::Pending, windows: Slot::Pending,
            layout: layout(device), wrap, clamp, unused_since: None,
        }
    }

    /// Requests what is missing on job threads. False once it has long been unused.
    pub(super) fn ensure(
        &mut self, jobs: &mut PipelineJobManager, device: &wgpu::Device, wanted: bool,
        load: impl FnOnce() -> Result<FireMedia, String> + Send + 'static,
    ) -> bool {
        if !wanted {
            return self.unused_since.get_or_insert_with(std::time::Instant::now).elapsed().as_secs_f32() < KEEP_SECONDS;
        }
        self.unused_since = None;
        let job_device = device.clone();
        poll(&mut self.parts, jobs, PipelineJobKey::new("ninja-jet-parts", 0, 0), "flame jets", move ||
            Ok(Arc::new(Parts { media: load()?, kernels: jka_ninja::FlameKernels::new(&job_device)? })));
        let (job_device, source, layout) = (device.clone(), self.source, self.layout.clone());
        poll(&mut self.pipelines, jobs, PipelineJobKey::new("ninja-jet-draw", 0, 0), "flame jet material", move ||
            build_pipelines(&job_device, source, &layout, ["fl_jet_vs", "fl_jet_fs"]));
        if let Slot::Ready(parts) = &self.parts {
            let (job_device, parts) = (device.clone(), parts.clone());
            poll(&mut self.windows, jobs, PipelineJobKey::new("ninja-jet-windows", 0, 0), "flame jets", move ||
                (0..MAX_JETS as u32).map(|index| Window::new(&job_device, &parts, index)).collect());
        }
        true
    }

    pub(super) fn ready(&self) -> bool {
        matches!((&self.parts, &self.pipelines, &self.windows), (Slot::Ready(_), Slot::Ready(_), Slot::Ready(_)))
    }

    /// A jet is on or still burns out.
    pub(super) fn burn(&self, jets: &[FlameJet]) -> bool {
        self.ready() && (jets.iter().any(|jet| jet.emitting)
            || matches!(&self.windows, Slot::Ready(windows) if windows.iter().any(|window| window.burns() || !window.embers.is_empty())))
    }

    /// After a seek.
    pub(super) fn clear(&mut self) {
        if let Slot::Ready(windows) = &mut self.windows { for window in windows { window.clear(); } }
    }

    /// Moves the fuel, steps the fields and prepares them for this view.
    pub(super) fn encode(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, encoder: &mut wgpu::CommandEncoder, view: &JetView<'_>) {
        if !self.ready() { return; }
        let (Slot::Ready(windows), Slot::Ready(parts)) = (&mut self.windows, &self.parts) else { return };
        for window in windows.iter_mut() {
            // A jet that is gone only burns out.
            let now = window.jet.and_then(|old| view.jets.iter().find(|jet| jet.id == old.id));
            if let Some(now) = now { window.follow(now, view.brushes); }
            else if let Some(old) = &mut window.jet { old.emitting = false; }
        }
        for jet in view.jets.iter().filter(|jet| jet.emitting) {
            if windows.iter().any(|window| window.jet.is_some_and(|old| old.id == jet.id)) { continue; }
            // Of the windows whose own jet is off, the one that burnt out longest ago.
            let free = windows.iter_mut().filter(|window| window.jet.is_none_or(|old| !view.jets.iter().any(|jet| jet.id == old.id)))
                .max_by(|a, b| a.since_fuel.total_cmp(&b.since_fuel));
            if let Some(window) = free { window.assign(jet, view.brushes); }
        }
        let mut failed = None;
        for window in windows.iter_mut() {
            window.fly(view);
            if let Err(error) = window.encode(queue, encoder, view) { failed = Some(error); }
            window.bind(device, queue, view, parts, (&self.layout, &self.wrap, &self.clamp));
        }
        if let Some(error) = failed {
            log::warn!("[NINJA FIRE] flame jets stopped ({error})");
            self.windows = Slot::Failed;
        }
    }

    /// Into the Fire Smoke flame layer. True if anything was drawn.
    pub(super) fn draw(&self, pass: &mut wgpu::RenderPass<'_>) -> bool {
        let (Slot::Ready(windows), Slot::Ready([flames, embers])) = (&self.windows, &self.pipelines) else { return false };
        let mut drawn = false;
        for window in windows {
            let Some((_, _, group)) = &window.group else { continue };
            if window.burns() && window.field.velocity_density().is_some() {
                pass.set_pipeline(flames);
                pass.set_bind_group(0, group, &[]);
                pass.draw(0..6, 0..1);
                drawn = true;
            }
            if !window.drawn_embers.is_empty() {
                pass.set_pipeline(embers);
                pass.set_bind_group(0, group, &[]);
                pass.draw(0..6, 0..window.drawn_embers.len() as u32);
                drawn = true;
            }
        }
        drawn
    }
}

impl Window {
    fn new(device: &wgpu::Device, parts: &Parts, index: u32) -> Result<Self, String> {
        let buffer = |label, size: usize, usage| device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label), size: size as u64, usage: usage | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false,
        });
        Ok(Self {
            field: FlameThrower::new(
                device, [CELLS; 2], TEXEL_CM, MAX_FUEL, parts.media.simulation.each_ref().map(Option::as_ref), &parts.kernels)?,
            uniform: buffer("Flame jet uniform", std::mem::size_of::<Uniform>(), wgpu::BufferUsages::UNIFORM),
            sprites: buffer("Flame jet embers", MAX_EMBERS * std::mem::size_of::<EmberSprite>(), wgpu::BufferUsages::STORAGE),
            group: None, jet: None, scale: 1.0, walls: Vec::new(), fuel: Vec::new(), embers: Vec::new(), thrown: Vec::new(),
            drawn_embers: Vec::new(), owed: [0.0; 3], since_fuel: f32::MAX, offset: 0.0, random: 0x9e37_79b9 ^ (index << 16),
        })
    }

    fn burns(&self) -> bool { self.since_fuel < BURN_OUT }

    fn clear(&mut self) {
        self.fuel.clear();
        self.embers.clear();
        self.drawn_embers.clear();
        self.jet = None;
        self.since_fuel = f32::MAX;
    }

    fn assign(&mut self, jet: &FlameJet, brushes: &[WorldBrush]) {
        self.clear();
        self.offset += 4.0 * WINDOW_CM;
        self.place(jet, brushes);
    }

    fn follow(&mut self, jet: &FlameJet, brushes: &[WorldBrush]) {
        let same = self.jet.is_some_and(|old| {
            old.nozzle.distance_squared(jet.nozzle) < 0.01 && old.direction.dot(jet.direction) > 0.9999 && (old.reach - jet.reach).abs() < 0.1
        });
        if same { self.jet = Some(*jet); } else { self.place(jet, brushes); }
    }

    fn place(&mut self, jet: &FlameJet, brushes: &[WorldBrush]) {
        self.jet = Some(*jet);
        self.scale = (jet.reach * CM / DEMO_REACH_CM).clamp(MIN_SCALE, MAX_SCALE);
        let nozzle = jet.nozzle * CM;
        let near = Vec3::splat(0.5 * WINDOW_CM * self.scale);
        let middle = nozzle + jet.direction * (0.5 * DEMO_REACH_CM * self.scale);
        self.walls.clear();
        self.walls.extend(brushes.iter()
            .filter(|brush| brush.mins.cmple(middle + near).all() && brush.maxs.cmpge(middle - near).all())
            .map(|brush| brush.planes.iter().map(|&(normal, distance)| (normal, (distance - normal.dot(nozzle)) / self.scale)).collect::<Vec<_>>())
            // The brush that the jet comes out of does not stop it.
            .filter(|planes| !planes.is_empty() && planes.iter().any(|&(_, distance)| distance < -1.0)));
    }

    fn roll(&mut self) -> f32 {
        self.random = self.random.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.random >> 8) as f32 / 16_777_216.0
    }

    fn fly(&mut self, view: &JetView<'_>) {
        let Some(jet) = self.jet else { return };
        let delta = view.delta.min(0.1);
        if delta <= 0.0 { return; }
        let (scale, nozzle) = (self.scale, jet.nozzle);
        // The noise is fixed to the world, at the size it has in the demo.
        let push = |particle: &Particle, strength: f32| curl(nozzle / scale + particle.at / CM, view.time) * (strength / (particle.size * 0.1).max(1.0));
        let direction = jet.direction;
        for fuel in &mut self.fuel {
            if !jet.emitting { fuel.life = fuel.life.min(fuel.age + SPENT_LIFE); }
            let brake = if fuel.velocity.dot(direction) > 0.0 { direction } else { Vec3::Y };
            let force = push(fuel, 800.0) - brake * 900.0;
            fuel.advance(force, delta, &self.walls);
        }
        self.fuel.retain(|fuel| fuel.age < fuel.life);
        for Ember { particle, streak, .. } in &mut self.embers {
            let (gravity, noise) = if *streak { (400.0, 800.0) } else { (900.0, 1600.0) };
            let force = push(particle, noise) - Vec3::Y * gravity;
            particle.advance(force, delta, &self.walls);
        }
        self.embers.retain(|ember| ember.particle.age < ember.particle.life);
        if jet.emitting { self.emit(direction, delta, view.embers); } else { self.owed = [0.0; 3]; }
        self.since_fuel = if self.fuel.is_empty() { self.since_fuel + delta } else { 0.0 };
    }

    fn emit(&mut self, direction: Vec3, delta: f32, embers: bool) {
        let (right, up) = direction.any_orthonormal_pair();
        for (kind, rate) in [FUEL_RATE, EMBER_RATES[0], EMBER_RATES[1]].into_iter().enumerate() {
            if kind > 0 && !embers { continue; }
            self.owed[kind] += rate * delta;
            while self.owed[kind] >= 1.0 {
                self.owed[kind] -= 1.0;
                // SphereLocation: a point in the ball, laid flat across the jet.
                let (angle, height, depth) = (self.roll() * std::f32::consts::TAU, 2.0 * self.roll() - 1.0, self.roll());
                let spread = NOZZLE_RADIUS_CM * depth.cbrt() * (1.0 - height * height).sqrt();
                let at = (right * angle.cos() + up * angle.sin()) * spread;
                let drag = 0.4 + 0.2 * self.roll();
                let heading = self.roll() * std::f32::consts::TAU;
                let aside = right * heading.cos() + up * heading.sin();
                if kind == 0 {
                    if self.fuel.len() >= MAX_FUEL { continue; }
                    // Cone of one degree.
                    let lean = 1.0_f32.to_radians() * 0.5 * self.roll();
                    let speed = 1200.0 + 50.0 * self.roll();
                    let velocity = (direction + aside * lean).normalize() * speed + direction * 50.0;
                    // Born during the frame, not all at once at its end.
                    let start = self.roll() * delta;
                    let (life, size) = (1.2 + 0.4 * self.roll(), 4.0 + 16.0 * self.roll());
                    let velocity = velocity.clamp_length_max(SPEED_LIMIT);
                    self.fuel.push(Particle { at: at + velocity * start, drawn: at, velocity, age: start, life, size, drag });
                } else {
                    if self.embers.len() >= MAX_EMBERS { continue; }
                    // Recipes of effects/ninja_embers.slang.
                    let (a, b, c) = (self.roll(), self.roll(), self.roll());
                    let (life, size, speed, color) = if kind == 1 {
                        (1.4 + 0.6 * c, 2.0 + 6.0 * b, 550.0 + 300.0 * self.roll(), [10.0 + 70.0 * a, 0.3 * a, 0.0, self.roll()])
                    } else {
                        (2.0 + c, 8.0 + 8.0 * b, 320.0 + 330.0 * self.roll(), [2.0 + 6.0 * a, 0.05 + 0.15 * a, 0.0, 0.5 * a])
                    };
                    let along = -0.35 + 1.3 * self.roll();
                    let velocity = (direction * along + aside * (1.0 - along * along).sqrt()) * speed;
                    self.embers.push(Ember { particle: Particle { at, drawn: at, velocity, age: 0.0, life, size, drag }, color, streak: kind == 1 });
                }
            }
        }
    }

    /// The plane the jet is simulated and seen in: through its middle, towards the eye.
    /// It stands upright unless seen from steeply above or below.
    fn plane(jet: &FlameJet, scale: f32, view: &JetView<'_>) -> (Vec3, Vec3, Vec3) {
        let centre = jet.nozzle + jet.direction * (0.5 * DEMO_REACH_CM * scale / CM);
        let gaze = (centre - view.eye).normalize_or(Vec3::Z);
        // Near the vertical the direction to the jet gives no right.
        let steep = ((gaze.y.abs() - 0.9) / 0.09).clamp(0.0, 1.0);
        let level = gaze.cross(Vec3::Y).normalize_or_zero();
        let right = (level * (1.0 - steep) + view.camera_right * steep).normalize_or(Vec3::X);
        let facing = right.cross(gaze).normalize_or(Vec3::Y);
        let tilt = ((gaze.y.abs() - 0.5) / 0.4).clamp(0.0, 1.0);
        let tilt = tilt * tilt * (3.0 - 2.0 * tilt);
        (centre, right, Vec3::Y.lerp(facing, tilt).normalize_or(facing))
    }

    /// One tick of the field when it is due.
    fn encode(&mut self, queue: &wgpu::Queue, encoder: &mut wgpu::CommandEncoder, view: &JetView<'_>) -> Result<(), String> {
        let Some(jet) = self.jet.filter(|_| self.burns()) else { return Ok(()) };
        let (_, right, up) = Self::plane(&jet, self.scale, view);
        let middle = jet.direction * (0.5 * DEMO_REACH_CM);
        let flat = |at: Vec3| Vec2::new(at.dot(right), at.dot(up));
        self.thrown.clear();
        self.thrown.extend(self.fuel.iter().map(|fuel| ThrownFuel {
            position_cm: flat(fuel.at - middle).to_array(), previous_cm: flat(fuel.drawn - middle).to_array(),
            velocity_cm_s: flat(fuel.velocity).to_array(), size_cm: fuel.size,
        }).filter(|fuel| fuel.position_cm.iter().all(|at| at.abs() < 0.5 * WINDOW_CM)));
        let stepped = self.field.encode(queue, encoder, &FlameThrowerFrame {
            fuel: &self.thrown, window_cm: [self.offset, 0.0], wind_cm_s: [0.0; 2], game_delta: f64::from(view.delta),
            hz: TICK_HZ, brush_strength: FLAME_JET_BRUSH_STRENGTH,
        })?;
        if stepped { for fuel in &mut self.fuel { fuel.drawn = fuel.at; } }
        Ok(())
    }

    fn bind(
        &mut self, device: &wgpu::Device, queue: &wgpu::Queue, view: &JetView<'_>, parts: &Parts,
        (layout, wrap, clamp): (&wgpu::BindGroupLayout, &wgpu::Sampler, &wgpu::Sampler),
    ) {
        self.drawn_embers.clear();
        let Some(jet) = self.jet.filter(|_| self.burns() || !self.embers.is_empty()) else { return };
        let to_units = self.scale / CM;
        self.drawn_embers.extend(self.embers.iter().filter_map(|Ember { particle, color, streak }| sprite(
            jet.nozzle + particle.at * to_units, particle.velocity, particle.age / particle.life, particle.size * to_units, *color, *streak)));
        if !self.drawn_embers.is_empty() { queue.write_buffer(&self.sprites, 0, bytemuck::cast_slice(&self.drawn_embers)); }
        let row = |index: usize| { let row = view.view_proj.row(index); Vec3::new(row.x, row.y, row.z).normalize_or_zero() };
        let (centre, right, up) = Self::plane(&jet, self.scale, view);
        let size = WINDOW_CM * to_units;
        // As over burning grass: JKA's rooms are too tight for the demo's fade of 300 cm.
        let (depth, fade) = (40.0 * self.scale, 80.0 * self.scale);
        queue.write_buffer(&self.uniform, 0, bytemuck::bytes_of(&Uniform {
            view_proj: view.view_proj.to_cols_array_2d(), eye_time: view.eye.extend(view.time).to_array(),
            window: [0.0, 0.0, WINDOW_CM, WINDOW_CM], layer: [0.0, depth, fade, CM],
            right: row(0).extend(0.0).to_array(), up: row(1).extend(0.0).to_array(),
            inverse: Mat4::IDENTITY.to_cols_array_2d(), screen: [0.0; 4],
            jet: [centre.extend(0.0).to_array(), right.extend(size).to_array(), up.extend(size).to_array()],
        }));
        // Before the first tick there is no picture yet; the embers need none.
        let field = self.field.velocity_density().unwrap_or(&parts.media.detail);
        if self.group.as_ref().is_some_and(|(old_field, old_depth, _)| old_field == field && old_depth == view.depth) { return; }
        let image = |binding, view| wgpu::BindGroupEntry { binding, resource: wgpu::BindingResource::TextureView(view) };
        let sampler = |binding, sampler| wgpu::BindGroupEntry { binding, resource: wgpu::BindingResource::Sampler(sampler) };
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Flame jet"), layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: self.uniform.as_entire_binding() },
                image(1, field), image(2, &parts.media.detail), sampler(3, clamp), sampler(4, wrap), image(5, view.depth),
                // The distance map belongs to the fires over grass.
                image(6, &parts.media.detail),
                wgpu::BindGroupEntry { binding: 7, resource: self.sprites.as_entire_binding() },
            ],
        });
        self.group = Some((field.clone(), view.depth.clone(), group));
    }
}

impl Particle {
    /// SolveForcesAndVelocity with the speed limit, then collision (Restitution .1,
    /// Friction 100).
    fn advance(&mut self, force: Vec3, delta: f32, walls: &[Vec<(Vec3, f32)>]) {
        self.age += delta;
        self.velocity = ((self.velocity + force * delta) * (-self.drag * delta).exp()).clamp_length_max(SPEED_LIMIT);
        let from = self.at;
        self.at += self.velocity * delta;
        for planes in walls {
            if planes.iter().any(|&(normal, distance)| normal.dot(self.at) >= distance) { continue; }
            // Inside: back through the face it came in by, or else the nearest one.
            let Some(&(normal, distance)) = planes.iter().max_by(|a, b| {
                let outside = |&(normal, distance): &(Vec3, f32)| normal.dot(from) - distance;
                outside(a).total_cmp(&outside(b))
            }) else { continue };
            self.at += normal * (distance - normal.dot(self.at) + 0.5);
            let into = self.velocity.dot(normal);
            if into < 0.0 {
                let slide = (self.velocity - normal * into) * (-8.0 * delta).exp();
                self.velocity = slide - normal * (into * 0.1);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_demo_jet_flies_as_high_as_its_scale_assumes() {
        let mut fuel = Particle {
            at: Vec3::ZERO, drawn: Vec3::ZERO, velocity: Vec3::Y * SPEED_LIMIT, age: 0.0, life: 1.6, size: 12.0, drag: 0.5,
        };
        let mut top = 0.0_f32;
        for _ in 0..144 {
            fuel.advance(Vec3::Y * -900.0, 1.0 / 90.0, &[]);
            top = top.max(fuel.at.y);
        }
        assert!((top / DEMO_REACH_CM - 1.0).abs() < 0.08, "{top}");
    }

    #[test]
    fn fuel_stops_at_a_wall_and_slides() {
        let wall = vec![(Vec3::X, 200.0), (Vec3::NEG_X, -100.0), (Vec3::Y, 500.0), (Vec3::NEG_Y, 500.0), (Vec3::Z, 500.0), (Vec3::NEG_Z, 500.0)];
        let mut fuel = Particle {
            at: Vec3::new(95.0, 0.0, 0.0), drawn: Vec3::ZERO, velocity: Vec3::new(900.0, 100.0, 0.0), age: 0.0, life: 1.0, size: 12.0, drag: 0.0,
        };
        fuel.advance(Vec3::ZERO, 1.0 / 60.0, &[wall]);
        assert!(fuel.at.x < 100.0 && fuel.velocity.x < 0.0 && fuel.velocity.y > 50.0, "{:?} {:?}", fuel.at, fuel.velocity);
    }
}
