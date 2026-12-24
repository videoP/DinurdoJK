//! Fluid Ninja lake wake for the Source lakes (backend 3) and Tidewater (backend 4): one
//! player-following window of the private dense-water solver (`jka_ninja::LakeField`,
//! authority Water_Dense_Lake) over the lake the camera is on, driven by the
//! shared actor wake (`river_ninja::water_points`). The lake shader samples its
//! velocity/pressure for normals and the Lake material's velocity foam.
//! Source lakes are flat planes, so contact is a CPU band test against the plane.
use std::sync::mpsc::{sync_channel, Receiver, TryRecvError};
use jka_ninja::{LakeDesc, LakeField, LakeFrame, LakeKernels, WakeTrack, WAKE_MAX_TRACKS};
use jka_river::river_ninja::{water_points, ActorHistory, ActorKind, ActorSample, Track, WakePoint, timeline_epoch};
use super::{OceanMasks, OCEAN_MAX_SURFACES, OCEAN_UNITS_PER_METER};

/// Window side (m) and solver cells: 4.9 cm texels, the Water_Dense_Lake actor's
/// own density (ResolutionX 2048 over ExtentsXYZ 100 m). At 512 (9.8 cm) the
/// ~18 cm joint strokes smeared over two texels and the pawn trail lost its
/// divergence streaks (measured 2026-11-29: GPU +0.1-0.25 ms vs 512).
pub(super) const EXTENT_M: f32 = 50.0;
const RESOLUTION: u32 = 1024;
const CM_PER_UNIT: f32 = 100.0 / OCEAN_UNITS_PER_METER;
/// The camera must be within this many map units of a lake plane to run the field.
const PLANE_REACH: f32 = 800.0;
/// Without an actor this close to the plane (map units, 4 m) nothing can disturb the water, and
/// after QUIET_SECONDS every wake has faded (the foam layer to e^-5, the solver sooner): the field
/// then rests, neither stepped nor drawn. Starting this far out gives its density time to fill.
const ACTOR_REACH: f32 = 4.0 * OCEAN_UNITS_PER_METER;
const QUIET_SECONDS: f64 = 20.0;
/// Host wake-foam stamp radius per wet joint point (cm).
const FOAM_STAMP_RADIUS_CM: f32 = 30.0;

/// The window leans from the camera toward a brush model moving at the water, up to this far
/// per axis (m): the camera stays inside it, clear of the edge fade (5 m).
const LEAN_MAX_M: f32 = 20.0;
/// Room kept beyond the model for its rings and the edge fade (m), and the lean's speed (m/s).
const LEAN_MARGIN_M: f32 = 8.0;
const LEAN_SPEED_M_S: f32 = 20.0;
/// The lean outlives the model's last motion by this, so its rings fade in view.
const LEAN_HOLD_SECONDS: f64 = 5.0;

/// Slower than this (map units/s) a brush model counts as resting. Scripts keep re-sending a move to
/// models that stay put, so a moving trajectory alone does not tell.
const MODEL_MIN_SPEED: f32 = 4.0;

fn model_moves(t: &Track) -> bool {
    t.previous.is_some_and(|p| {
        let seconds = (t.current.time_ms - p.time_ms) as f32 * 0.001;
        let moved: f32 = (0..3).map(|i| (t.current.origin_map[i] - p.origin_map[i]).powi(2)).sum();
        moved > (MODEL_MIN_SPEED * seconds).powi(2)
    })
}

/// How far (map units) the camera is outside a lake's bounds: 0 above or inside it.
fn outside(p: &LakePool, eye: [f32; 3]) -> f32 {
    let away = |v: f32, low: f32, high: f32| (low - v).max(v - high).max(0.0);
    away(eye[0], p.bounds[0], p.bounds[2]).hypot(away(eye[2], p.bounds[1], p.bounds[3]))
}

/// The model the window should lean to, as (centre, half extents) in map units: the widest one
/// moving at the pool within reach. None while the player is in this water: the window is then theirs.
fn lean_target(tracks: &[Track], pool: &LakePool, eye: [f32; 2], masks: &OceanMasks) -> Option<([f32; 2], [f32; 2])> {
    let over = |a: &ActorSample| masks.contains(pool.index, [a.origin_map[0], -a.origin_map[1]]);
    let owner = jka_river::river_ninja::wake_owner();
    if tracks.iter().any(|t| Some(t.current.id) == owner && t.current.kind == ActorKind::Player
        && t.current.mins_map[2] <= pool.plane && over(&t.current)) { return None; }
    tracks.iter().filter(|t| t.current.kind == ActorKind::Mover && model_moves(t)).map(|t| &t.current)
        .filter(|a| a.mins_map[2] <= pool.plane + ACTOR_REACH && a.maxs_map[2] >= pool.plane)
        .map(|a| (a, [0, 1].map(|i| 0.5 * (a.mins_map[i] + a.maxs_map[i])), [0, 1].map(|i| 0.5 * (a.maxs_map[i] - a.mins_map[i]))))
        .filter(|(a, centre, _)| over(a)
            && (0..2).all(|i| (centre[i] - eye[i]).abs() <= (LEAN_MAX_M + EXTENT_M * 0.5) * OCEAN_UNITS_PER_METER))
        .max_by(|a, b| (a.2[0] + a.2[1]).total_cmp(&(b.2[0] + b.2[1])))
        .map(|(_, centre, half)| (centre, half))
}

/// Least offset (m, JKA x/y) from the camera that holds the model and its rings in the window.
fn lean_for(eye: [f32; 2], (centre, half): ([f32; 2], [f32; 2])) -> [f32; 2] {
    std::array::from_fn(|i| {
        let away = (centre[i] - eye[i]) / OCEAN_UNITS_PER_METER;
        let need = away.abs() + half[i] / OCEAN_UNITS_PER_METER + LEAN_MARGIN_M - EXTENT_M * 0.5;
        need.clamp(0.0, away.abs().min(LEAN_MAX_M)).copysign(away)
    })
}

/// One candidate lake: pool index, plane height and render-space XZ bounds.
pub(super) struct LakePool { pub index: usize, pub plane: f32, pub bounds: [f32; 4] }

type BuiltField = Result<(LakeKernels, LakeField), String>;

pub(super) struct NinjaLake {
    field: Option<LakeField>,
    /// Compiled once, kept while the field comes and goes with the camera's reach.
    kernels: Option<LakeKernels>,
    /// The next field, built on its own thread: compiling and allocating it stalls a frame.
    building: Option<Receiver<BuiltField>>,
    unavailable: bool,
    history: ActorHistory,
    epoch: u64,
    last_time: Option<f32>,
    /// Active pool and plane; a change rebuilds the field.
    pool: Option<(usize, f32)>,
    /// Absolute window centre in field cells (JKA x/y).
    origin_cells: [i32; 2],
    flags: wgpu::Buffer,
    params: wgpu::Buffer,
    tracks: Vec<WakeTrack>,
    flag_data: Vec<u32>,
    points: Vec<WakePoint>,
    active: bool,
    /// Seconds since an actor was within ACTOR_REACH.
    quiet: f64,
    /// The field rested: its next step takes no stroke from the actors' last positions.
    resume: bool,
    /// Window centre from the camera (m, JKA x/y), the model it follows and the seconds since that moved.
    lean: [f32; 2],
    lean_to: Option<([f32; 2], [f32; 2])>,
    lean_age: f64,
    /// Host wake-foam layer over the same window (wake_foam.rs, approximation).
    foam: super::wake_foam::WakeFoam,
    stamps: Vec<super::wake_foam::Stamp>,
    /// When r_riverNinjaDebug last logged this wake.
    logged: f32,
}

impl NinjaLake {
    pub fn new(device: &wgpu::Device, foam: super::wake_foam::WakeFoamPipeline) -> Self {
        let buffer = |label, size, usage| device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label), size, usage, mapped_at_creation: false });
        Self {
            field: None, kernels: None, building: None, unavailable: false, history: ActorHistory::default(),
            epoch: timeline_epoch(), last_time: None, pool: None, origin_cells: [0; 2],
            flags: buffer("Ninja lake contact flags", (WAKE_MAX_TRACKS * 4) as u64,
                wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST),
            params: buffer("Ninja lake wake window",
                std::mem::size_of::<blue_water_gpu::lakes::NinjaLakeWakeUniform>() as u64,
                wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST),
            tracks: Vec::new(), flag_data: Vec::new(), points: Vec::new(), active: false,
            quiet: f64::INFINITY, resume: false, lean: [0.0; 2], lean_to: None, lean_age: 0.0,
            foam: super::wake_foam::WakeFoam::new(device, foam), stamps: Vec::new(), logged: f32::NEG_INFINITY,
        }
    }

    /// Stop drawing and forget the simulation (setting off, map change, no lake near).
    pub fn idle(&mut self, queue: &wgpu::Queue) {
        if self.active || self.field.is_some() {
            queue.write_buffer(&self.params, 0, bytemuck::bytes_of(&blue_water_gpu::lakes::NinjaLakeWakeUniform::default()));
        }
        // Left while its field was being built: keep the kernels only.
        if let Some(Ok(built)) = self.building.as_ref().map(Receiver::try_recv) {
            self.building = None;
            if let Ok((kernels, _)) = built { self.kernels = Some(kernels); }
        }
        self.active = false;
        self.field = None;
        self.pool = None;
        self.history.reset();
        self.last_time = None;
        self.quiet = f64::INFINITY;
        self.lean = [0.0; 2];
        self.lean_to = None;
        self.foam.reset();
    }

    /// The field once its thread is done, starting that thread if none runs. None while it builds.
    fn build_field(&mut self, device: &wgpu::Device, images: &[wgpu::TextureView; 4]) -> Result<Option<LakeField>, String> {
        if let Some(building) = &self.building {
            let built = match building.try_recv() {
                Ok(built) => built,
                Err(TryRecvError::Empty) => return Ok(None),
                Err(TryRecvError::Disconnected) => Err("its build thread stopped".into()),
            };
            self.building = None;
            let (kernels, field) = built?;
            self.kernels = Some(kernels);
            return Ok(Some(field));
        }
        let (send, receive) = sync_channel(1);
        let (device, images, kernels) = (device.clone(), images.clone(), self.kernels.clone());
        std::thread::Builder::new().name("ninja-lake-field".into()).spawn(move || {
            crate::pipeline_jobs::apply_compile_thread_priority();
            let build = || -> BuiltField {
                let kernels = match kernels { Some(kernels) => kernels, None => LakeKernels::new(&device)? };
                let desc = LakeDesc { resolution: RESOLUTION, extent_cm: EXTENT_M * 100.0, max_tracks: WAKE_MAX_TRACKS as u32 };
                let field = LakeField::new(&device, &desc, images.each_ref(), &kernels)?;
                Ok((kernels, field))
            };
            let _ = send.send(build());
        }).map_err(|e| e.to_string())?;
        self.building = Some(receive);
        Ok(None)
    }

    /// The window centre's offset from the camera in render x/z (m).
    pub fn lean_render(&self) -> [f32; 2] { [self.lean[0], -self.lean[1]] }

    /// The pool the window is on, while it runs.
    pub fn pool(&self) -> Option<usize> { self.pool.filter(|_| self.active).map(|(index, _)| index) }

    /// r_riverNinjaDebug: the last frame's state and this frame's input, twice a second.
    fn log_state(&self, eye: [f32; 3], actors: &[ActorSample], pools: &[LakePool], masks: &OceanMasks) {
        let at = |v: [f32; 3]| v.map(|v| v as i32);
        let count = |kind| actors.iter().filter(|a| a.kind == kind).count();
        eprintln!("[LAKE NINJA DEBUG] unavailable={} active={} pool={:?} field={} building={} resume={} quiet={:.1} lean={:?} strokes={} wet={} \
            eye={:?} owner={:?} players={} impacts={} pools={:?}",
            self.unavailable, self.active, self.pool, self.field.is_some(), self.building.is_some(), self.resume, self.quiet, self.lean,
            self.tracks.len(), self.flag_data.iter().sum::<u32>(), at(eye), jka_river::river_ninja::wake_owner(),
            count(ActorKind::Player), count(ActorKind::Impact),
            pools.iter().map(|p| (p.index, p.plane, p.bounds.map(|v| v as i32))).collect::<Vec<_>>());
        for a in actors.iter().filter(|a| a.kind == ActorKind::Mover) {
            let track = self.history.tracks().iter().find(|t| t.current.id == a.id);
            eprintln!("[LAKE NINJA DEBUG]   model {} moves={:?} mins={:?} maxs={:?} over={:?}", a.id, track.map(model_moves), at(a.mins_map), at(a.maxs_map),
                pools.iter().filter(|p| masks.contains(p.index, [a.origin_map[0], -a.origin_map[1]])).map(|p| p.index).collect::<Vec<_>>());
        }
    }

    /// Whether r_riverNinjaDebug logged this wake at `time`.
    pub fn logs_at(&self, time: f32) -> bool { self.logged == time && jka_river::river_ninja::wake_debug_enabled() }

    /// Advance the field for this frame. `eye` is the camera in render space
    /// (x, y up, z). Returns the views for the lake bindings while drawing.
    #[allow(clippy::too_many_arguments)]
    pub fn prepare(
        &mut self, device: &wgpu::Device, queue: &wgpu::Queue, encoder: &mut wgpu::CommandEncoder,
        time: f32, eye: [f32; 3], actors: &[ActorSample], pools: &[LakePool], masks: &OceanMasks,
        assets: &super::lakes::NinjaLakeAssets,
    ) -> Option<(wgpu::TextureView, wgpu::TextureView, wgpu::TextureView, &wgpu::Buffer, wgpu::TextureView)> {
        if jka_river::river_ninja::wake_debug_enabled() && (time - self.logged).abs() >= 0.5 {
            self.logged = time;
            self.log_state(eye, actors, pools, masks);
        }
        if self.unavailable { return None; }
        // The lake under the camera, else the nearest one: neighbouring lakes often share a height.
        let margin = EXTENT_M * OCEAN_UNITS_PER_METER * 0.5;
        let pool = pools.iter()
            .filter(|p| p.index < OCEAN_MAX_SURFACES && (eye[1] - p.plane).abs() <= PLANE_REACH
                && eye[0] >= p.bounds[0] - margin && eye[0] <= p.bounds[2] + margin
                && eye[2] >= p.bounds[1] - margin && eye[2] <= p.bounds[3] + margin)
            .min_by(|a, b| outside(a, eye).total_cmp(&outside(b, eye))
                .then((eye[1] - a.plane).abs().total_cmp(&(eye[1] - b.plane).abs())));
        let Some(pool) = pool else { self.idle(queue); return None; };
        let epoch = timeline_epoch();
        let delta = self.last_time.map_or(0.0, |t| f64::from(time - t));
        let reset = self.epoch != epoch || !delta.is_finite() || !(0.0..=0.5).contains(&delta)
            || self.pool != Some((pool.index, pool.plane));
        self.last_time = Some(time);
        self.epoch = epoch;
        if reset { self.lean = [0.0; 2]; self.lean_to = None; self.quiet = f64::INFINITY; self.field = None; self.history.reset(); self.foam.reset(); }
        self.pool = Some((pool.index, pool.plane));
        self.history.update(actors.iter().copied());
        // Lean toward a model moving at the water beyond the camera's own reach.
        let step = if delta.is_finite() { delta.clamp(0.0, 0.5) } else { 0.0 };
        let eye_map = [eye[0], -eye[2]];
        match lean_target(self.history.tracks(), pool, eye_map, masks) {
            Some(target) => { self.lean_to = Some(target); self.lean_age = 0.0; }
            None => {
                self.lean_age += step;
                let owner_swims = jka_river::river_ninja::wake_owner().is_some_and(|id| self.history.tracks().iter()
                    .any(|t| t.current.id == id && t.current.mins_map[2] <= pool.plane
                        && masks.contains(pool.index, [t.current.origin_map[0], -t.current.origin_map[1]])));
                if self.lean_age > LEAN_HOLD_SECONDS || owner_swims { self.lean_to = None; }
            }
        }
        let wanted = self.lean_to.map_or([0.0; 2], |target| lean_for(eye_map, target));
        let travel = LEAN_SPEED_M_S * step as f32;
        for (lean, wanted) in self.lean.iter_mut().zip(wanted) {
            // Nothing to keep in view while the field rests: go straight there.
            *lean = if self.active { *lean + (wanted - *lean).clamp(-travel, travel) } else { wanted };
        }
        // Window centre in JKA cm (x, y = -render z).
        let centre_cm: [f32; 2] = std::array::from_fn(|i| eye_map[i] * CM_PER_UNIT + self.lean[i] * 100.0);
        let reach = margin + ACTOR_REACH;
        let near = self.history.tracks().iter().any(|t| {
            let a = &t.current;
            (a.kind != ActorKind::Mover || model_moves(t))
                && a.mins_map[2] <= pool.plane + ACTOR_REACH && a.maxs_map[2] >= pool.plane - ACTOR_REACH
                && a.mins_map[0] <= eye[0] + reach && a.maxs_map[0] >= eye[0] - reach
                && a.mins_map[1] <= -eye[2] + reach && a.maxs_map[1] >= -eye[2] - reach
        });
        if near || self.lean_to.is_some() { self.quiet = 0.0; } else if delta.is_finite() { self.quiet += delta.max(0.0); }
        if self.quiet > QUIET_SECONDS {
            if self.active {
                queue.write_buffer(&self.params, 0, bytemuck::bytes_of(&blue_water_gpu::lakes::NinjaLakeWakeUniform::default()));
            }
            self.active = false;
            self.resume = true;
            return None;
        }
        if self.field.is_none() {
            match self.build_field(device, &assets.simulation) {
                // No wake until it is built. Its first step then takes no stroke from before.
                Ok(None) => {
                    if self.active {
                        queue.write_buffer(&self.params, 0, bytemuck::bytes_of(&blue_water_gpu::lakes::NinjaLakeWakeUniform::default()));
                    }
                    self.active = false;
                    self.resume = true;
                    return None;
                }
                Ok(Some(field)) => {
                    let cell = field.cell_cm();
                    self.origin_cells = centre_cm.map(|v| (v / cell).round() as i32);
                    self.field = Some(field);
                }
                Err(e) => { eprintln!("[LAKE NINJA] wake unavailable: {e}"); self.unavailable = true; return None; }
            }
        }
        let field = self.field.as_mut().expect("created above");
        let cell = field.cell_cm();
        let target = centre_cm.map(|v| (v / cell).round() as i32);
        let shift = [target[0] - self.origin_cells[0], target[1] - self.origin_cells[1]];
        if shift != [0, 0] {
            field.shift(shift);
            self.origin_cells = target;
        }
        let centre = self.origin_cells.map(|c| c as f32 * cell);
        // Shared wake points, relative to the window centre, z from the plane.
        self.tracks.clear();
        self.flag_data.clear();
        self.stamps.clear();
        let half_cm = EXTENT_M * 50.0;
        let plane = pool.plane;
        for track in self.history.tracks() {
            self.points.clear();
            water_points(track, &mut self.points);
            let rate = super::wake_foam::stamp_rate(super::wake_foam::track_speed_cm_s(track));
            for point in &self.points {
                let rel = |q: [f32; 3]| [q[0] * CM_PER_UNIT - centre[0], q[1] * CM_PER_UNIT - centre[1], (q[2] - plane) * CM_PER_UNIT];
                let position = rel(point.position_map);
                if position[0].abs().max(position[1].abs()) >= half_cm { continue; }
                if self.tracks.len() >= WAKE_MAX_TRACKS { break; }
                let q = point.position_map;
                // Flat plane: the point's contact band straddles it, over this pool's water.
                let wet = point.mins_map[2] <= plane && plane <= point.maxs_map[2]
                    && masks.contains(pool.index, [q[0], -q[1]]);
                let mut stroke = point.track(rel);
                if self.resume { stroke.previous_cm = None; }
                self.tracks.push(stroke);
                self.flag_data.push(u32::from(wet));
                if wet && rate > 0.0 && self.stamps.len() < super::wake_foam::MAX_STAMPS {
                    self.stamps.push(super::wake_foam::Stamp { centre_cm: [q[0] * CM_PER_UNIT, q[1] * CM_PER_UNIT],
                        radius_cm: super::wake_foam::stamp_radius_cm(track, FOAM_STAMP_RADIUS_CM), rate });
                }
            }
        }
        if !self.flag_data.is_empty() {
            queue.write_buffer(&self.flags, 0, bytemuck::cast_slice(&self.flag_data));
        }
        let stepped = field.encode(device, queue, encoder, &LakeFrame { game_delta: delta, tracks: &self.tracks,
            // The window follows the player: wakes are relative to its motion (UE pawn-attached sim).
            // While it is on a model instead, they are the model's own.
            frame_velocity_cm_s: if self.lean_to.is_some() { [0.0; 3] }
                else { jka_river::river_ninja::wake_owner_velocity_cm_s(self.history.tracks()) },
            contacts: Some(&self.flags) });
        match stepped {
            Ok(stepped) => if stepped { self.resume = false; },
            Err(e) => {
                eprintln!("[LAKE NINJA] wake disabled: {e}");
                self.unavailable = true;
                self.idle(queue);
                return None;
            }
        }
        let o = field.outputs();
        let (Some(vd), Some(pd)) = (o.velocity_density, o.pressure_divergence) else {
            return None;
        };
        let (vd, pd) = (vd.clone(), pd.clone());
        self.foam.update(device, queue, encoder, centre, EXTENT_M * 100.0, delta as f32,
            Some((&vd, centre, EXTENT_M * 100.0)), &self.stamps);
        let uniform = blue_water_gpu::lakes::NinjaLakeWakeUniform {
            window: [centre[0], centre[1], 1.0 / (EXTENT_M * 100.0), 1.0],
            params: [0.0; 4],
        };
        queue.write_buffer(&self.params, 0, bytemuck::bytes_of(&uniform));
        self.active = true;
        let flow = assets.flow.clone();
        Some((vd, pd, flow, &self.params, self.foam.view().clone()))
    }
}
