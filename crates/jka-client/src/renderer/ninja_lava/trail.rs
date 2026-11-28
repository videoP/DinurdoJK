//! r_lavaWake: the Fluid Ninja `NinjaLive_PawnTrail` interaction (private
//! `jka_ninja::LavaTrailField`). A 60 m window that follows the followed player
//! (the view in free camera), painted by
//! players' calf joints (UE OverlapFilterInclusiveBoneNameExact calf_l/calf_r =
//! shared wake slots 3 and 4, `river_ninja_pose`). Its VelocityDensity export
//! replaces the idle texel as the lava material's SimUV buffer.
//!
//! Host deviations (UE paints whenever the pawn moves; its lava planes are at the
//! pawn's feet): a calf paints only over drawn lava (sheet below it, cell not
//! solid) and within `WADE_BELOW_CM`..`WADE_ABOVE_CM` of the sheet. The field
//! runs only while the window overlaps a lava sheet. Mode 1 runs 800 cells with
//! the solver's scale-invariant step; mode 2 the authored 1600.
//! Joints come from the shared wake (`cg_waterwake` on).
use std::sync::atomic::{AtomicU8, Ordering};
use jka_ninja::{LavaTrailDesc, LavaTrailField, LavaTrailFrame, WakeTrack,
    LAVA_TRAIL_EXTENT_CM, LAVA_TRAIL_IMAGES, LAVA_TRAIL_REFERENCE_CELLS};
use jka_river::river_ninja::{timeline_epoch, wake_owner_velocity_cm_s, wake_points,
    ActorHistory, ActorKind, ActorSample, WakePoint};

static MODE: AtomicU8 = AtomicU8::new(1);
/// r_lavaWakeNoise: authored PawnTrail field-wide density/direction noise on lava
/// (1, default). 0 leaves only the wade/impact disturbance. Acid never uses it.
static NOISE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);
pub(crate) fn noise() -> bool { NOISE.load(Ordering::Relaxed) }
pub(crate) fn set_noise(value: bool) { NOISE.store(value, Ordering::Relaxed); }
/// r_lavaWake: 0 off, 1 reduced window (800 cells), 2 authored (1600 cells).
pub(crate) fn mode() -> u8 { MODE.load(Ordering::Relaxed) }
pub(crate) fn set_mode(value: u8) { MODE.store(value.min(2), Ordering::Relaxed); }

const REDUCED_CELLS: u32 = 800;
/// Shared wake slots of calf_l/ltibia and calf_r/rtibia (`river_ninja_pose` order + 1).
const CALF_SLOTS: [u8; 2] = [3, 4];
const MAX_TRACKS: usize = 2 * 64 + jka_river::river_ninja::IMPACT_TRACKS;
/// Calf joint height above the authored sheet that still paints (host gate).
const WADE_ABOVE_CM: f32 = 100.0;
const WADE_BELOW_CM: f32 = 150.0;
const CM: f32 = crate::ninja_fire_debug::CM_PER_MAP_UNIT;

#[derive(Default)]
pub(in crate::renderer) struct LavaTrail {
    field: Option<LavaTrailField>,
    resolution: u32,
    unavailable: bool,
    history: ActorHistory,
    epoch: u64,
    /// Absolute window centre in field cells (JKA x/y).
    origin_cells: [i32; 2],
    tracks: Vec<WakeTrack>,
    points: Vec<WakePoint>,
    /// Lava bind group with the trail texture at binding 5 (built by the host once live).
    pub(in crate::renderer) bind_group: Option<wgpu::BindGroup>,
    /// Acid trail: never the field-wide noise (`LavaTrailField::set_field_noise`), set by the host.
    pub(in crate::renderer) acid: bool,
}

impl LavaTrail {
    /// Drop the field (off, no lava under the window, reset); the idle texel returns.
    pub(in crate::renderer) fn idle(&mut self) {
        self.field = None;
        self.bind_group = None;
        self.history.reset();
    }

    pub(in crate::renderer) fn view(&self) -> Option<&wgpu::TextureView> {
        self.field.as_ref()?.velocity_density()
    }

    /// Advance the trail for this frame. `eye_cm` is the view in JKA cm (x, y);
    /// `lava_height` returns the drawn lava sheet height (map units) under a JKA
    /// map point. Returns the window centre (cm) while the trail texture is live.
    #[allow(clippy::too_many_arguments)]
    pub(in crate::renderer) fn prepare(
        &mut self, device: &wgpu::Device, queue: &wgpu::Queue, encoder: &mut wgpu::CommandEncoder,
        delta: f64, eye_cm: [f32; 2], near_lava: bool, actors: &[ActorSample],
        images: [&wgpu::TextureView; LAVA_TRAIL_IMAGES], lava_height: impl Fn([f32; 3]) -> Option<f32>,
    ) -> Option<[f32; 2]> {
        let resolution = match mode() { 0 => 0, 1 => REDUCED_CELLS, _ => LAVA_TRAIL_REFERENCE_CELLS };
        if resolution == 0 || !near_lava || self.unavailable {
            if self.field.is_some() { self.idle(); }
            return None;
        }
        let epoch = timeline_epoch();
        let reset = self.epoch != epoch || !delta.is_finite() || !(0.0..=0.5).contains(&delta)
            || self.resolution != resolution;
        self.epoch = epoch;
        if reset { self.idle(); }
        self.resolution = resolution;
        self.history.update(actors.iter().copied());
        // UE attaches the sim to the pawn's capsule: centre on the followed player,
        // not the camera (a third-person orbit must not move the window). Free
        // camera without a followed player: the view.
        let owner = jka_river::river_ninja::wake_owner();
        let eye_cm = self.history.tracks().iter()
            .find(|t| Some(t.current.id) == owner && t.current.kind == ActorKind::Player)
            .map_or(eye_cm, |t| [t.current.origin_map[0] * CM, t.current.origin_map[1] * CM]);
        if self.field.is_none() {
            let desc = LavaTrailDesc { resolution, extent_cm: LAVA_TRAIL_EXTENT_CM, max_tracks: MAX_TRACKS as u32 };
            match LavaTrailField::new(device, &desc, images) {
                Ok(field) => {
                    let cell = field.cell_cm();
                    self.origin_cells = eye_cm.map(|v| (v / cell).round() as i32);
                    self.field = Some(field);
                }
                Err(error) => {
                    log::warn!("[NINJA LAVA] lava wake unavailable ({error})");
                    self.unavailable = true;
                    return None;
                }
            }
        }
        let field = self.field.as_mut().expect("created above");
        field.set_field_noise(!self.acid && noise());
        let cell = field.cell_cm();
        let target = eye_cm.map(|v| (v / cell).round() as i32);
        let shift = [target[0] - self.origin_cells[0], target[1] - self.origin_cells[1]];
        if shift != [0, 0] {
            field.shift(shift);
            self.origin_cells = target;
        }
        let centre = self.origin_cells.map(|c| c as f32 * cell);
        self.tracks.clear();
        let half = LAVA_TRAIL_EXTENT_CM * 0.5;
        'actors: for track in self.history.tracks() {
            // Weapon ripples paint when the sheet lies in their contact band.
            let impact = track.current.kind == ActorKind::Impact;
            if track.current.kind != ActorKind::Player && !impact { continue; }
            self.points.clear();
            wake_points(track, &mut self.points);
            for point in &self.points {
                if !impact && !CALF_SLOTS.contains(&point.slot) { continue; }
                let q = point.position_map;
                let Some(height) = lava_height(q) else { continue; };
                let rise = (q[2] - height) * CM;
                if impact {
                    if !(point.mins_map[2] <= height && height <= point.maxs_map[2]) { continue; }
                } else if !(-WADE_BELOW_CM..=WADE_ABOVE_CM).contains(&rise) { continue; }
                let rel = |p: [f32; 3]| [p[0] * CM - centre[0], p[1] * CM - centre[1], (p[2] - height) * CM];
                let position = rel(q);
                if position[0].abs().max(position[1].abs()) >= half { continue; }
                if self.tracks.len() >= MAX_TRACKS { break 'actors; }
                self.tracks.push(point.track(rel));
            }
        }
        // The window follows the view: strokes are relative to its motion (UE pawn-attached sim).
        let frame = LavaTrailFrame { game_delta: delta, tracks: &self.tracks,
            frame_velocity_cm_s: wake_owner_velocity_cm_s(self.history.tracks()) };
        if let Err(error) = field.encode(queue, encoder, &frame) {
            log::warn!("[NINJA LAVA] lava wake stopped ({error})");
            self.unavailable = true;
            self.idle();
            return None;
        }
        // The material must use the window the export was made in: a shift is only
        // applied by the next fixed tick, and frames between ticks would otherwise
        // sample the old texture one cell off (flicker while moving).
        let pending = field.pending_shift();
        let exported = [0, 1].map(|a| (self.origin_cells[a] - pending[a]) as f32 * cell);
        self.view().map(|_| exported)
    }
}
