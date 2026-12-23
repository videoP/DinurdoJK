use egui::Pos2;
use glam::{Mat4, Vec3};
use jka_movement::{TraceQuery, TraceWorld};

/// Raven/OpenJK renderer default when worldspawn does not author distanceCull.
pub const DEFAULT_DISTANCE_CULL: f32 = 6000.0;
/// TaystJK's archived field-of-view default. `cg_fov` is a horizontal FOV
/// authored against the original 4:3 viewport, not a raw vertical WGPU FOV.
pub const DEFAULT_CG_FOV: f32 = 90.0;
pub const MIN_CG_FOV: f32 = 1.0;
pub const MAX_CG_FOV: f32 = 160.0;
pub const MIN_SPECTATOR_ORBIT_RANGE: f32 = 24.0;
pub const MAX_SPECTATOR_ORBIT_RANGE: f32 = 1200.0;
/// OpenJK keeps the camera far plane at least this far out.
pub const MIN_FAR_DISTANCE: f32 = 2048.0;
/// Raven expands distanceCull by the diagonal of a unit cube so the far plane
/// does not clip geometry at the corners of the visibility volume.
const DISTANCE_CULL_DIAGONAL: f32 = 1.732_050_8;

// OpenJK MP third-person camera constants.  The cgame camera performs two
// box traces per frame with MASK_CAMERACLIP.  MASK_SOLID includes terrain in
// JKA; MASK_CAMERACLIP adds CONTENTS_PLAYERCLIP.
const CAMERA_DAMP_INTERVAL: f32 = 1000.0 / 125.0;

/// TaystJK CG_DampPosition uses cg_cameraFPS=125 by default. At the
/// reference FPS, strength 0.3 retains 70% of the existing damping offset.
/// This is only the decay factor; the *moving-ideal* correction is also needed
/// for FPS independence (see damp_position below).
#[inline]
fn calibrated_125_damping_retention(remaining_per_reference_frame: f32, elapsed_ms: f32) -> f32 {
    remaining_per_reference_frame.powf(elapsed_ms / CAMERA_DAMP_INTERVAL)
}
const CAMERA_SIZE: f32 = 4.0;
const CONTENTS_SOLID: i32 = 0x0000_0001;
const CONTENTS_PLAYERCLIP: i32 = 0x0000_0010;
const CONTENTS_TERRAIN: i32 = 0x0000_1000;
const MASK_CAMERACLIP: i32 = CONTENTS_SOLID | CONTENTS_PLAYERCLIP | CONTENTS_TERRAIN;

/// Direct Rust representation of the stock OpenJK MP cg_thirdPerson* cvars.
/// Most defaults come from codemp/cgame/cg_xcvar.h. DinurdoJK intentionally
/// defaults both damping controls to 1.0 so the Setup -> Game defaults match
/// the requested camera behavior.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ThirdPersonSettings {
    pub enabled: bool,
    pub alpha: f32,
    pub angle: f32,
    pub camera_damp: f32,
    pub horz_offset: f32,
    pub pitch_offset: f32,
    pub range: f32,
    pub special_cam: bool,
    pub target_damp: f32,
    pub vert_offset: f32,
}

/// Internal decoded form of `cg_thirdPerson` for spectator/demo follow views.
/// `cg_thirdPerson 2` means Orbit only while spectating; active-player camera
/// policy still treats every nonzero value as ordinary third person.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpectatorCameraMode {
    FirstPerson,
    ThirdPerson,
    Orbit,
}

impl SpectatorCameraMode {
    pub const fn from_i32(value: i32) -> Self {
        match value {
            1 => Self::ThirdPerson,
            2 => Self::Orbit,
            _ => Self::FirstPerson,
        }
    }

    pub const fn as_i32(self) -> i32 {
        match self {
            Self::FirstPerson => 0,
            Self::ThirdPerson => 1,
            Self::Orbit => 2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpectatorCameraSettings {
    pub mode: SpectatorCameraMode,
    /// TaystJK `cg_thirdPersonAngle -1` semantics: use the current presented
    /// horizontal velocity directly as the chase yaw.
    pub motion_direction: bool,
    pub orbit_range: f32,
}

impl Default for SpectatorCameraSettings {
    fn default() -> Self {
        Self {
            mode: SpectatorCameraMode::FirstPerson,
            motion_direction: false,
            orbit_range: 140.0,
        }
    }
}

/// Free-orbit input state. Position/collision damping stays in the existing
/// `ThirdPersonCameraState`; this only owns the spectator's chosen angles.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpectatorCameraState {
    orbit_angles: [f32; 3],
    orbit_initialized: bool,
}

impl Default for SpectatorCameraState {
    fn default() -> Self {
        Self {
            orbit_angles: [0.0; 3],
            orbit_initialized: false,
        }
    }
}

impl SpectatorCameraState {
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    pub fn orbit_angles(&mut self, fallback: [f32; 3]) -> [f32; 3] {
        if !self.orbit_initialized {
            self.orbit_angles = fallback;
            self.orbit_angles[2] = 0.0;
            self.orbit_initialized = true;
        }
        self.orbit_angles
    }

    pub fn apply_orbit_mouse(&mut self, yaw_delta: f32, pitch_delta: f32, fallback: [f32; 3]) {
        let _ = self.orbit_angles(fallback);
        self.orbit_angles[1] -= yaw_delta;
        self.orbit_angles[0] = (self.orbit_angles[0] + pitch_delta).clamp(-80.0, 80.0);
        self.orbit_angles[2] = 0.0;
    }
}

impl Default for ThirdPersonSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            alpha: 1.0,
            angle: 0.0,
            camera_damp: 1.0,
            horz_offset: 0.0,
            pitch_offset: 0.0,
            range: 100.0,
            special_cam: false,
            target_damp: 1.0,
            vert_offset: 16.0,
        }
    }
}

/// Persistent globals used by OpenJK's third-person damp code.  OpenJK stores
/// these as cgame file statics; keeping them together makes the same lifetime
/// explicit in the Rust client.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ThirdPersonCameraState {
    current_target: [f32; 3],
    current_location: [f32; 3],
    // TaystJK dampPos_t.ideal / prevIdeal are distinct: prevIdeal advances
    // only on positive camera time, while ideal changes every rendered frame.
    target_ideal: [f32; 3],
    location_ideal: [f32; 3],
    previous_target_ideal: [f32; 3],
    previous_location_ideal: [f32; 3],
    last_frame: f64,
    last_yaw: f32,
    stiff_factor: f32,
    last_camera_trace_fraction: f32,
    initialized: bool,
}

impl Default for ThirdPersonCameraState {
    fn default() -> Self {
        Self {
            current_target: [0.0; 3],
            current_location: [0.0; 3],
            target_ideal: [0.0; 3],
            location_ideal: [0.0; 3],
            previous_target_ideal: [0.0; 3],
            previous_location_ideal: [0.0; 3],
            last_frame: 0.0,
            last_yaw: 0.0,
            stiff_factor: 0.0,
            last_camera_trace_fraction: 0.0,
            initialized: false,
        }
    }
}

impl ThirdPersonCameraState {
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Read-only damping state for diagnostics:
    /// `(ideal target, damped target, ideal location, damped location, last clock)`.
    pub fn debug_snapshot(&self) -> ([f32; 3], [f32; 3], [f32; 3], [f32; 3], f64) {
        (self.target_ideal, self.current_target, self.location_ideal,
            self.current_location, self.last_frame)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ThirdPersonViewInput {
    /// Player actor origin in native JKA coordinates (Z up).
    pub origin: [f32; 3],
    /// Client view angles in native JKA degrees: pitch, yaw, roll.
    pub view_angles: [f32; 3],
    /// Horizontal motion source for TaystJK `cg_thirdPersonAngle -1`.
    pub velocity: [f32; 3],
    pub view_height: i32,
    pub health: i32,
    pub dead_yaw: f32,
    pub client_num: i32,
    /// Presentation clock in milliseconds. Live/OpenJK callers may pass whole
    /// milliseconds; demo/spectator rendering may pass fractional values.
    pub time: f64,
    pub teleported: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ThirdPersonViewOutput {
    /// Final camera origin in native JKA coordinates.
    pub origin: [f32; 3],
    /// Final camera angles in native JKA degrees.
    pub angles: [f32; 3],
    /// Render-only state that can rebuild the ordinary on-foot camera from a
    /// newer real mouse orientation without repeating BSP collision traces.
    /// This is only provided when camera damping has already resolved directly
    /// to the ideal location and the authoritative camera trace was unobstructed.
    pub late_latch: Option<ThirdPersonLateLatchView>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ThirdPersonLateLatchView {
    settings: ThirdPersonSettings,
    current_target: [f32; 3],
    ideal_target: [f32; 3],
}

#[inline]
fn add(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

#[inline]
fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

#[inline]
fn scale(a: [f32; 3], s: f32) -> [f32; 3] {
    [a[0] * s, a[1] * s, a[2] * s]
}

#[inline]
fn length(a: [f32; 3]) -> f32 {
    (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt()
}

#[inline]
fn normalize(a: [f32; 3]) -> ([f32; 3], f32) {
    let len = length(a);
    if len == 0.0 {
        ([0.0; 3], 0.0)
    } else {
        (scale(a, 1.0 / len), len)
    }
}

/// OpenJK/Q3 AngleVectors, retaining the native PITCH/YAW/ROLL convention.
pub fn angle_vectors(angles: [f32; 3]) -> ([f32; 3], [f32; 3], [f32; 3]) {
    let pitch = angles[0].to_radians();
    let yaw = angles[1].to_radians();
    let roll = angles[2].to_radians();
    let (sp, cp) = pitch.sin_cos();
    let (sy, cy) = yaw.sin_cos();
    let (sr, cr) = roll.sin_cos();

    let forward = [cp * cy, cp * sy, -sp];
    let right = [
        -sr * sp * cy + -cr * -sy,
        -sr * sp * sy + -cr * cy,
        -sr * cp,
    ];
    let up = [
        cr * sp * cy + -sr * -sy,
        cr * sp * sy + -sr * cy,
        cr * cp,
    ];
    (forward, right, up)
}

/// OpenJK AnglesToAxis uses -right as axis[1].
fn angles_axis1(angles: [f32; 3]) -> [f32; 3] {
    let (_, right, _) = angle_vectors(angles);
    scale(right, -1.0)
}

/// OpenJK vectoangles, including its negative pitch convention.
fn vector_to_angles(value: [f32; 3]) -> [f32; 3] {
    let (yaw, pitch) = if value[0] == 0.0 && value[1] == 0.0 {
        let pitch = if value[2] > 0.0 { 90.0 } else { 270.0 };
        (0.0, pitch)
    } else {
        let mut yaw = value[1].atan2(value[0]).to_degrees();
        if yaw < 0.0 {
            yaw += 360.0;
        }
        let forward = (value[0] * value[0] + value[1] * value[1]).sqrt();
        let mut pitch = value[2].atan2(forward).to_degrees();
        if pitch < 0.0 {
            pitch += 360.0;
        }
        (yaw, pitch)
    };
    [-pitch, yaw, 0.0]
}

#[inline]
fn motion_direction_yaw(input: ThirdPersonViewInput) -> Option<f32> {
    // TaystJK CG_OffsetThirdPersonView: cg_thirdPersonAngle -1 does not add a
    // second presentation filter. cg.predictedPlayerState is already predicted
    // for the local player and interpolated while following/demoing, so consume
    // that presented velocity directly on every camera frame.
    let speed_sq = input.velocity[0] * input.velocity[0] + input.velocity[1] * input.velocity[1];
    (speed_sq > f32::EPSILON)
        .then(|| input.velocity[1].atan2(input.velocity[0]).to_degrees())
}

fn camera_query(start: [f32; 3], end: [f32; 3], pass_entity: i32) -> TraceQuery {
    TraceQuery {
        start,
        mins: [-CAMERA_SIZE; 3],
        maxs: [CAMERA_SIZE; 3],
        end,
        pass_entity,
        mask: MASK_CAMERACLIP,
    }
}

fn camera_trace_with_fraction<W: TraceWorld>(
    world: &mut W,
    start: [f32; 3],
    end: [f32; 3],
    pass_entity: i32,
) -> ([f32; 3], f32) {
    let trace = world.trace(camera_query(start, end, pass_entity));
    (trace.end, trace.fraction)
}

fn camera_trace<W: TraceWorld>(
    world: &mut W,
    start: [f32; 3],
    end: [f32; 3],
    pass_entity: i32,
) -> [f32; 3] {
    camera_trace_with_fraction(world, start, end, pass_entity).0
}

fn ideal_target(settings: ThirdPersonSettings, input: ThirdPersonViewInput) -> ([f32; 3], [f32; 3]) {
    // CG_CalcIdealThirdPersonViewTarget, ordinary on-foot path.
    let mut focus = input.origin;
    focus[2] += input.view_height as f32;
    let mut target = focus;
    target[2] += settings.vert_offset;
    (focus, target)
}

fn ideal_location(target: [f32; 3], forward: [f32; 3], range: f32) -> [f32; 3] {
    // CG_CalcIdealThirdPersonViewLocation, ordinary on-foot path.
    add(target, scale(forward, -range))
}

fn reset_third_person_damp<W: TraceWorld>(
    world: &mut W,
    settings: ThirdPersonSettings,
    state: &mut ThirdPersonCameraState,
    input: ThirdPersonViewInput,
    focus_angles: &mut [f32; 3],
) {
    // CG_ResetThirdPersonViewDamp.
    focus_angles[0] = focus_angles[0].clamp(-89.0, 89.0);
    let (forward, _, _) = angle_vectors(*focus_angles);
    let (focus, target) = ideal_target(settings, input);
    let location = ideal_location(target, forward, settings.range);

    state.target_ideal = target;
    state.location_ideal = location;
    state.previous_target_ideal = target;
    state.previous_location_ideal = location;
    state.current_target = camera_trace(world, focus, target, input.client_num);
    let (location, camera_fraction) =
        camera_trace_with_fraction(world, state.current_target, location, input.client_num);
    state.current_location = location;
    state.last_camera_trace_fraction = camera_fraction;
    state.last_frame = input.time;
    state.last_yaw = focus_angles[1];
    state.stiff_factor = 0.0;
    state.initialized = true;
}

/// Exact moving-ideal recurrence from TaystJK cg_view.c::CG_DampPosition
/// (cg_cameraFPS=125). The previous position is ideal + damp, including any
/// correction from the last collision trace. Merely exponentiating the
/// positional difference (old position - new ideal) is *not* equivalent at
/// render rates other than the reference FPS and causes excess follow lag.
#[inline]
fn damp_position(
    current: &mut [f32; 3],
    current_ideal: &mut [f32; 3],
    previous_ideal: &mut [f32; 3],
    ideal: [f32; 3],
    remaining_per_frame: f32,
    elapsed_ms: f32,
) {
    // cam.damp is independent of cam.ideal and is preserved on zero-time
    // frames. Keep the two ideals distinct to avoid double-applying movement
    // when the next positive interval arrives.
    let damp = sub(*current, *current_ideal);
    *current_ideal = ideal;
    if elapsed_ms <= 0.0 {
        *current = add(ideal, damp);
        return;
    }
    let ideal_delta = sub(ideal, *previous_ideal);
    *previous_ideal = ideal;

    let relative_time = elapsed_ms / CAMERA_DAMP_INTERVAL;
    let time_factor = calibrated_125_damping_retention(remaining_per_frame, elapsed_ms);
    // TaystJK: shift = (idealDelta / dtime) * dampfactor/(1-dampfactor)
    //           damp  = time_factor * (damp + shift) - shift
    let shift_scale = remaining_per_frame / (1.0 - remaining_per_frame) / relative_time;
    let shift = scale(ideal_delta, shift_scale);
    *current = add(ideal, sub(scale(add(damp, shift), time_factor), shift));
}

fn update_target_damp<W: TraceWorld>(
    world: &mut W,
    settings: ThirdPersonSettings,
    state: &mut ThirdPersonCameraState,
    input: ThirdPersonViewInput,
) {
    // CG_UpdateThirdPersonTargetDamp, ordinary on-foot path.
    let (focus, ideal) = ideal_target(settings, input);
    if settings.target_damp >= 1.0 || input.teleported {
        state.target_ideal = ideal;
        state.current_target = ideal;
    } else if settings.target_damp > 0.0 {
        damp_position(
            &mut state.current_target,
            &mut state.target_ideal,
            &mut state.previous_target_ideal,
            ideal,
            1.0 - settings.target_damp,
            (input.time - state.last_frame) as f32,
        );
    } else {
        // TaystJK's zero-damping branch holds prevIdeal, not the previous
        // potentially collision-clipped output.
        state.target_ideal = ideal;
        state.current_target = state.previous_target_ideal;
    }
    state.current_target = camera_trace(world, focus, state.current_target, input.client_num);
}

fn update_camera_damp<W: TraceWorld>(
    world: &mut W,
    settings: ThirdPersonSettings,
    state: &mut ThirdPersonCameraState,
    input: ThirdPersonViewInput,
    focus_angles: [f32; 3],
    forward: [f32; 3],
) {
    // CG_UpdateThirdPersonCameraDamp, ordinary on-foot path.
    let (_, ideal_target) = ideal_target(settings, input);
    let ideal = ideal_location(ideal_target, forward, settings.range);
    let mut damp_factor = 0.0;
    if settings.camera_damp != 0.0 {
        let pitch = focus_angles[0].abs() / 115.0;
        damp_factor = (1.0 - settings.camera_damp) * (pitch * pitch) + settings.camera_damp;
        if state.stiff_factor > 0.0 {
            damp_factor += (1.0 - damp_factor) * state.stiff_factor;
        }
    }

    if damp_factor >= 1.0 || input.teleported {
        state.location_ideal = ideal;
        state.current_location = ideal;
    } else if damp_factor > 0.0 {
        damp_position(
            &mut state.current_location,
            &mut state.location_ideal,
            &mut state.previous_location_ideal,
            ideal,
            1.0 - damp_factor,
            (input.time - state.last_frame) as f32,
        );
    } else {
        state.location_ideal = ideal;
        state.current_location = state.previous_location_ideal;
    }
    let location = state.current_location;
    let mut trace = world.trace(camera_query(state.current_target, location, input.client_num));
    if trace.fraction < 1.0 {
        // A hit mover is traced again where it is drawn this frame. Like the
        // reference, that retrace starts at the undamped target.
        let retrace = camera_query(state.target_ideal, location, input.client_num);
        if let Some(presented) = world.retrace_presented_mover(retrace, trace.entity) {
            trace = presented;
        }
    }
    state.current_location = if trace.fraction < 1.0 { trace.end } else { location };
    state.last_camera_trace_fraction = trace.fraction;
}

/// Port of the ordinary, on-foot OpenJK MP CG_OffsetThirdPersonView camera
/// path. Callers apply vehicle overrides and the Rancor-held camera through
/// `settings` and `input`. `world` is CG_Trace: the BSP plus solid movers.
pub fn offset_third_person_view<W: TraceWorld>(
    world: &mut W,
    settings: ThirdPersonSettings,
    state: &mut ThirdPersonCameraState,
    input: ThirdPersonViewInput,
) -> ThirdPersonViewOutput {
    let mut focus_angles = input.view_angles;
    state.stiff_factor = 0.0;

    if input.health <= 0 {
        focus_angles[1] = input.dead_yaw;
    } else {
        if settings.angle == -1.0 {
            // TaystJK/jaPRO extension: a magic -1 makes the chase camera face
            // the player's current presented horizontal velocity. When there
            // is no horizontal motion TaystJK leaves the normal view yaw alone.
            if let Some(motion_yaw) = motion_direction_yaw(input) {
                focus_angles[1] = motion_yaw;
            }
        } else {
            focus_angles[1] += settings.angle;
        }
        focus_angles[0] += settings.pitch_offset;
    }

    let reset_damp = !state.initialized || state.last_frame == 0.0 || state.last_frame > input.time;
    if reset_damp {
        reset_third_person_damp(world, settings, state, input, &mut focus_angles);
    } else {
        focus_angles[0] = focus_angles[0].clamp(-80.0, 80.0);
        let (forward, _, _) = angle_vectors(focus_angles);
        let mut delta_yaw = (focus_angles[1] - state.last_yaw).abs();
        if delta_yaw > 180.0 {
            delta_yaw = (delta_yaw - 360.0).abs();
        }
        let delta_time = input.time - state.last_frame;
        if delta_time > 0.0 {
            state.stiff_factor = delta_yaw / delta_time as f32;
            if state.stiff_factor < 1.0 {
                state.stiff_factor = 0.0;
            } else if state.stiff_factor > 2.5 {
                state.stiff_factor = 0.75;
            } else {
                state.stiff_factor = (state.stiff_factor - 1.0) * 0.5;
            }
        }
        state.last_yaw = focus_angles[1];
        update_target_damp(world, settings, state, input);
        update_camera_damp(world, settings, state, input, focus_angles, forward);
    }

    let (forward, _, _) = angle_vectors(focus_angles);
    let (mut aim, dist) = normalize(sub(state.current_target, state.current_location));
    if dist == 0.0 || aim[0] == 0.0 || aim[1] == 0.0 {
        aim = forward;
    }
    let angles = vector_to_angles(aim);

    // TaystJK applies horzOffset only to the rendered vieworg. It must NOT
    // feed back into cam.loc.damp, otherwise the next frame dampens an offset
    // which was never part of the ideal camera location.
    let mut rendered_location = state.current_location;
    if settings.horz_offset != 0.0 {
        rendered_location = add(
            rendered_location,
            scale(angles_axis1(angles), settings.horz_offset),
        );
    }

    state.last_frame = input.time;
    let (_, ideal_target) = ideal_target(settings, input);
    let late_latch = (!reset_damp
        && input.health > 0
        && !input.teleported
        && settings.angle != -1.0
        && settings.camera_damp >= 1.0
        && state.last_camera_trace_fraction >= 0.999_999)
        .then_some(ThirdPersonLateLatchView {
            settings,
            current_target: state.current_target,
            ideal_target,
        });
    ThirdPersonViewOutput {
        origin: rendered_location,
        angles,
        late_latch,
    }
}

/// TaystJK cg_view.c `CG_OffsetFighterView`, used instead of the first- and
/// third-person views while `BG_UnrestrainedPitchRoll` holds (a fighter with
/// `bg_fighterAltControl`). `view_origin` is `cg.refdef.vieworg` at that
/// point (the predicted origin plus prediction-error decay, no viewheight)
/// and `view_angles` the vehicle's predicted viewangles, roll included.
/// `settings` carries the cg_thirdPerson* values or the vehicle's
/// cameraOverride (range/offsets, hackingTime widening applied by the caller).
/// There is no damping: "FIXME: do we need to smooth the org?"
pub fn offset_fighter_view<W: TraceWorld>(
    world: &mut W,
    settings: ThirdPersonSettings,
    view_origin: [f32; 3],
    view_angles: [f32; 3],
    client_num: i32,
) -> ThirdPersonViewOutput {
    let (_, right, up) = angle_vectors(view_angles);
    // Set camera viewing position, traced from the view origin.
    let mut camera = add(view_origin, scale(right, settings.horz_offset));
    camera = add(camera, scale(up, settings.vert_offset));
    camera = camera_trace(world, view_origin, camera, client_num);
    // Set camera viewing direction (yaw and pitch offsets; roll is kept).
    let mut angles = view_angles;
    angles[1] += settings.angle;
    angles[0] += settings.pitch_offset;
    // Now bring the cam back from that pos and angles at range.
    let (forward, _, _) = angle_vectors(angles);
    let back = add(camera, scale(forward, -settings.range));
    let origin = camera_trace(world, camera, back, client_num);
    ThirdPersonViewOutput { origin, angles, late_latch: None }
}

/// Rebuild only the angle-dependent, no-collision portion of the ordinary
/// OpenJK third-person camera. The authoritative camera call above has already
/// resolved target damping/target clipping for this presentation frame. This
/// helper is intentionally available only through `ThirdPersonLateLatchView`,
/// which is withheld while the camera is damped or collision-clipped.
pub fn late_latch_third_person_view(
    latch: ThirdPersonLateLatchView,
    view_angles: [f32; 3],
) -> ThirdPersonViewOutput {
    let mut focus_angles = view_angles;
    focus_angles[1] += latch.settings.angle;
    focus_angles[0] += latch.settings.pitch_offset;
    focus_angles[0] = focus_angles[0].clamp(-80.0, 80.0);

    let (forward, _, _) = angle_vectors(focus_angles);
    let mut location = ideal_location(latch.ideal_target, forward, latch.settings.range);
    let (mut aim, dist) = normalize(sub(latch.current_target, location));
    if dist == 0.0 || aim[0] == 0.0 || aim[1] == 0.0 {
        aim = forward;
    }
    let angles = vector_to_angles(aim);

    if latch.settings.horz_offset != 0.0 {
        location = add(
            location,
            scale(angles_axis1(angles), latch.settings.horz_offset),
        );
    }

    ThirdPersonViewOutput {
        origin: location,
        angles,
        late_latch: Some(latch),
    }
}

pub fn far_distance_for_cull(distance_cull: f32) -> f32 {
    if !distance_cull.is_finite() || distance_cull <= 0.0 {
        return DEFAULT_DISTANCE_CULL * DISTANCE_CULL_DIAGONAL;
    }
    (distance_cull * DISTANCE_CULL_DIAGONAL).max(MIN_FAR_DISTANCE)
}

/// OpenJK `MAX_SHAKE_INTENSITY`.
const MAX_SHAKE_INTENSITY: f32 = 16.0;

/// One active `CGCam_Shake`: linear falloff over `duration` from `start`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CameraShake {
    pub intensity: f32,
    pub start: std::time::Instant,
    pub duration: std::time::Duration,
}

impl CameraShake {
    pub fn new(intensity: f32, start: std::time::Instant, duration_ms: i32) -> Option<Self> {
        (intensity > 0.0 && duration_ms > 0).then(|| Self {
            intensity: intensity.min(MAX_SHAKE_INTENSITY),
            start,
            duration: std::time::Duration::from_millis(duration_ms as u64),
        })
    }

    pub fn expired(&self, now: std::time::Instant) -> bool {
        now.saturating_duration_since(self.start) >= self.duration
    }

    /// Port of `CG_SE_UpdateShake`: a fresh random offset every frame, scaled by
    /// the remaining fraction. Roll is left alone, as in OpenJK.
    pub fn sample(&self, now: std::time::Instant, rng: &mut ShakeRng) -> Option<CameraShakeOffset> {
        let elapsed = now.saturating_duration_since(self.start);
        if elapsed >= self.duration {
            return None;
        }
        let remaining = 1.0 - elapsed.as_secs_f32() / self.duration.as_secs_f32();
        let intensity = self.intensity * remaining;
        let position = Vec3::new(rng.next_signed(), rng.next_signed(), rng.next_signed()) * intensity;
        Some(CameraShakeOffset {
            position,
            pitch: (rng.next_signed() * intensity).to_radians(),
            yaw: (rng.next_signed() * intensity).to_radians(),
        })
    }
}

/// Per-frame shake displacement in renderer space (position units, radians).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct CameraShakeOffset {
    pub position: Vec3,
    pub yaw: f32,
    pub pitch: f32,
}

/// xorshift32 stand-in for `Q_flrand(-1, 1)`; shake needs no quality.
#[derive(Debug, Clone, Copy)]
pub struct ShakeRng(u32);

impl Default for ShakeRng {
    fn default() -> Self {
        Self(0x9E37_79B9)
    }
}

impl ShakeRng {
    fn next_signed(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) as f32 / (1u32 << 23) as f32 - 1.0
    }
}

/// Exact five archived first-person view-motion cvars in TaystJK cg_xcvar.h.
/// TaystJK defaults ALL five to zero (unlike stock OpenJK).
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct ViewBobSettings {
    pub bob_up: f32,
    pub bob_pitch: f32,
    pub bob_roll: f32,
    pub run_pitch: f32,
    pub run_roll: f32,
}

/// TaystJK cg_weapons.c first-person gun/viewmodel cvars. Client-only; the
/// authoritative server still owns the weapon and its gameplay effects.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ViewWeaponSettings {
    /// cg_drawGun: 0 hide; 1 normal; 2 no weapon bob; 3 no landing;
    /// 4 no idle sway. The levels are cumulative (CG_CalculateWeaponPosition).
    pub draw_gun: u8,
    pub gun_x: f32,
    pub gun_y: f32,
    pub gun_z: f32,
    /// cg_fovViewmodel: 0 = follow cg_fov; otherwise a separate viewmodel FOV.
    pub fov_viewmodel: f32,
    pub fov_viewmodel_adjust: bool,
    pub gun_alpha: f32,
}

impl Default for ViewWeaponSettings {
    fn default() -> Self {
        Self {
            draw_gun: 1,
            gun_x: 0.0,
            gun_y: 0.0,
            gun_z: 0.0,
            fov_viewmodel: 80.0,
            fov_viewmodel_adjust: true,
            gun_alpha: 1.0,
        }
    }
}

/// The predicted playerState inputs consumed by TaystJK's
/// CG_CalcViewValues / CG_OffsetFirstPersonView. Angles and velocity are in
/// native JKA units. This state is presentation-only.
#[derive(Debug, Clone, Copy)]
pub struct ViewBobInput {
    pub angles: [f32; 3],
    pub velocity: [f32; 3],
    pub bob_cycle: i32,
    pub pm_flags: i32,
    pub pm_type: i32,
    pub health: i32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct ViewBobAngles {
    pitch: f32,
    roll: f32,
    height: f32,
}

/// TaystJK cg_view.c: the 0..127 phase makes two identical positive half
/// cycles, while bit 7 flips the lateral (roll) direction each step.
fn tayst_view_bob(settings: ViewBobSettings, input: ViewBobInput) -> ViewBobAngles {
    // PM_INTERMISSION bypasses CG_OffsetFirstPersonView. Dead views use the
    // fixed dead camera instead of velocity/bob motion.
    if input.pm_type == 7 || input.health <= 0 {
        return ViewBobAngles::default();
    }
    let [pitch_deg, yaw_deg, _] = input.angles;
    let pitch = pitch_deg.to_radians();
    let yaw = yaw_deg.to_radians();
    let (sp, cp) = pitch.sin_cos();
    let (sy, cy) = yaw.sin_cos();
    // OpenJK AngleVectors: viewaxis[0] = forward, viewaxis[1] = RIGHT,
    // computed *before* run/bob pitch and roll are added.
    let forward = [cp * cy, cp * sy, -sp];
    let right = [sy, -cy, 0.0];
    let dot = |axis: [f32; 3]| -> f32 {
        input.velocity.iter().zip(axis).map(|(v, a)| *v * a).sum()
    };
    // CG_CalcViewValues caps xyspeed at 270, but the velocity-based tilts
    // above intentionally use the full predicted velocity vector.
    let xyspeed = input.velocity[0].hypot(input.velocity[1]).min(270.0);
    let bobfracsin = (((input.bob_cycle & 127) as f32 / 127.0) * std::f32::consts::PI).sin().abs();
    let duck_multiplier = if input.pm_flags & 1 != 0 { 3.0 } else { 1.0 }; // PMF_DUCKED
    let speed = xyspeed.max(200.0);
    let native_pitch = dot(forward) * settings.run_pitch
        + bobfracsin * settings.bob_pitch * speed * duck_multiplier;
    let alternate = if input.bob_cycle & 128 != 0 { -1.0 } else { 1.0 };
    let native_roll = -dot(right) * settings.run_roll
        + alternate * bobfracsin * settings.bob_roll * speed * duck_multiplier;
    // Tayst clamps the positive bob height at six units, not symmetrically.
    let height = (bobfracsin * xyspeed * settings.bob_up).min(6.0);
    // JKA pitch is positive downward; our renderer pitch is positive upward.
    // JKA roll maps to RH rotation around the forward axis in render space.
    ViewBobAngles {
        pitch: -native_pitch.to_radians(),
        roll: native_roll.to_radians(),
        height,
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Camera {
    pub position: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    /// Renderer-space roll in radians. Positive is right-hand rotation about forward.
    pub roll: f32,
    /// Pitch offset for late-latched first-person input. Already in renderer radians.
    view_bob_pitch: f32,
    /// Pending CGame screen shake. Not part of the base view: it is re-applied
    /// after every late-latch overwrite of position/yaw/pitch.
    pub shake: CameraShakeOffset,
    /// OpenJK/TaystJK `cg_fov`: horizontal degrees on the legacy 4:3 baseline.
    cg_fov: f32,
    near: f32,
    far: f32,
    /// Optional subregion of the physical swapchain for an embedded full-world
    /// preview. Unlike the model-only asset viewport this preserves the native
    /// BSP/entity/FX renderer, including its post-processing path.
    studio_viewport: Option<[u32; 4]>,
    // Capture-only crop: full-face size, signed pixel origin, tile size.
    photo_tile: Option<[f32; 4]>,
}
impl Camera {
    #[cfg(any(test, feature = "test-support"))]
    pub fn new(position: [f32; 3], yaw: f32) -> Self {
        Self::new_with_fov(position, yaw, DEFAULT_CG_FOV)
    }

    pub fn new_with_fov(position: [f32; 3], yaw: f32, cg_fov: f32) -> Self {
        Self {
            position: Vec3::from_array(position),
            yaw,
            pitch: 0.0,
            roll: 0.0,
            view_bob_pitch: 0.0,
            shake: CameraShakeOffset::default(),
            cg_fov: cg_fov.clamp(MIN_CG_FOV, MAX_CG_FOV),
            near: 1.0,
            far: far_distance_for_cull(DEFAULT_DISTANCE_CULL),
            studio_viewport: None,
            photo_tile: None,
        }
    }

    /// Apply JKA worldspawn distanceCull semantics. The authored distance is a
    /// visibility/culling distance, not the literal projection far plane.
    pub fn set_distance_cull(&mut self, distance_cull: f32) {
        self.far = far_distance_for_cull(distance_cull);
    }

    pub fn set_cg_fov(&mut self, cg_fov: f32) {
        self.cg_fov = cg_fov.clamp(MIN_CG_FOV, MAX_CG_FOV);
    }

    /// CGame-only presentation override used by TaystJK's held +zoom. Unlike
    /// archived cg_fov, TaystJK permits the temporary zoom FOV up to 176.
    pub fn set_presentation_fov(&mut self, cg_fov: f32) {
        self.cg_fov = cg_fov.clamp(1.0, 176.0);
    }

    pub fn cg_fov(&self) -> f32 {
        self.cg_fov
    }

    /// Projection far plane (renderer-space map units), for r_speeds 5.
    pub fn far_distance(&self) -> f32 { self.far }

    pub fn near_distance(&self) -> f32 { self.near }

    /// Presentation-only TaystJK first-person movement view offsets.
    /// Call once when establishing a new first-person base camera. The late
    /// input mailbox reapplies *only* view_bob_pitch after replacing pitch;
    /// it never double-applies the vertical offset.
    pub fn apply_first_person_bob(&mut self, settings: ViewBobSettings, input: ViewBobInput) {
        let offset = tayst_view_bob(settings, input);
        self.position.y += offset.height;
        self.pitch += offset.pitch;
        self.roll = offset.roll;
        self.view_bob_pitch = offset.pitch;
    }

    /// Clear first-person-only view motion when switching to a chase/free camera.
    pub fn clear_first_person_bob(&mut self) {
        self.view_bob_pitch = 0.0;
        self.roll = 0.0;
    }

    /// Latest input angle samples contain unbobbed view pitch; retain the bob
    /// during direct late latching without shifting the eye position twice.
    pub fn late_latched_pitch(&self, unbobbed_pitch: f32) -> f32 {
        unbobbed_pitch + self.view_bob_pitch
    }

    /// Add the pending shake to a freshly assigned base view (position + angles).
    pub fn apply_shake(&mut self) {
        self.position += self.shake.position;
        self.apply_shake_angles();
    }

    /// Angles only: for late-latch paths that leave the base position untouched.
    pub fn apply_shake_angles(&mut self) {
        self.yaw += self.shake.yaw;
        self.pitch += self.shake.pitch;
    }

    pub fn forward(&self) -> Vec3 {
        let (sy, cy) = self.yaw.sin_cos();
        let (sp, cp) = self.pitch.sin_cos();
        Vec3::new(cy * cp, sp, -sy * cp).normalize_or_zero()
    }

    /// Port of OpenJK/TaystJK `CG_CalcFov` with aspect adjustment permanently
    /// enabled. `cg_fov` is authored as horizontal FOV on the legacy 4:3
    /// baseline; widescreen expands horizontally (Hor+) while preserving the
    /// corresponding vertical framing.
    pub fn set_photo_tile(&mut self, face: u32, x: i32, y: i32, side: u32) {
        self.photo_tile = Some([face as f32, x as f32, y as f32, side as f32]);
    }

    pub fn has_photo_tile(&self) -> bool { self.photo_tile.is_some() }

    /// Shared by BSP, native sky, clouds and water. Keep the same eye and
    /// reverse-Z depth convention; crop only homogeneous X/Y.
    pub fn projection_for_viewport(&self, width: u32, height: u32, near: f32, far: f32) -> Mat4 {
        if let Some([face, x, y, side]) = self.photo_tile {
            let base = glam::camera::rh::proj::directx::perspective(self.base_fov_y(1, 1), 1.0, far, near);
            return Mat4::from_translation(Vec3::new((face - 2.0*x - side)/side, (2.0*y + side - face)/side, 0.0))
                * Mat4::from_scale(Vec3::new(face/side, face/side, 1.0)) * base;
        }
        glam::camera::rh::proj::directx::perspective(self.base_fov_y(width, height), width.max(1) as f32 / height.max(1) as f32, far, near)
    }

    pub fn view_at(&self, position: Vec3) -> Mat4 {
        let forward = self.forward();
        let right = Vec3::new(self.yaw.sin(), 0.0, self.yaw.cos());
        let up = glam::Quat::from_axis_angle(forward, self.roll) * right.cross(forward).normalize_or_zero();
        glam::camera::rh::view::look_to_mat4(position, forward, up)
    }

    pub fn fov_y_for_viewport(&self, width: u32, height: u32) -> f32 {
        let base = self.base_fov_y(width, height);
        if let Some([face, _, _, side]) = self.photo_tile {
            return 2.0 * ((base * 0.5).tan() * side / face).atan();
        }
        base
    }

    fn base_fov_y(&self, width: u32, height: u32) -> f32 {
        let width = width.max(1) as f32;
        let height = height.max(1) as f32;
        let aspect = width / height;
        let desired_fov_x = self.cg_fov.to_radians();
        let base_aspect = 0.75_f32; // TaystJK/OpenJK: 3 / 4.
        let fov_x = 2.0 * ((desired_fov_x * 0.5).tan() * base_aspect * aspect).atan();

        2.0 * ((height / width) * (fov_x * 0.5).tan()).atan()
    }

    /// Present the *same* perspective camera inside a rectangle of the full
    /// render target. The homogeneous clip transform maps NDC [-1,1] into the
    /// rectangle, without requiring a second shader/scene graph or a second
    /// demo decoder. Screen-space passes still use the full render resolution.
    pub fn set_studio_viewport(&mut self, viewport: Option<[u32; 4]>) {
        self.studio_viewport = viewport;
    }

    pub fn frustum_corners(
        &self,
        width: u32,
        height: u32,
        near_distance: f32,
        far_distance: f32,
    ) -> [Vec3; 8] {
        if self.has_photo_tile() {
            let inverse = self.view_projection(width, height).inverse();
            let forward = self.forward();
            let mut corners = [Vec3::ZERO; 8];
            for (plane, distance) in [near_distance.max(self.near), far_distance.min(self.far)].into_iter().enumerate() {
                for (i, (x, y)) in [(-1.,-1.),(1.,-1.),(1.,1.),(-1.,1.)].into_iter().enumerate() {
                    let p = inverse * glam::Vec4::new(x, y, 1., 1.);
                    let ray = p.truncate() / p.w - self.position;
                    corners[plane*4+i] = self.position + ray * (distance / ray.dot(forward));
                }
            }
            return corners;
        }
        let (width, height) = self.studio_viewport.map_or((width, height), |v| (v[2], v[3]));
        let fov_y = self.fov_y_for_viewport(width, height);
        let width = width.max(1) as f32;
        let height = height.max(1) as f32;
        let aspect = width / height;
        let tan_half_fov = (fov_y * 0.5).tan();
        let forward = self.forward();
        let right = Vec3::new(self.yaw.sin(), 0.0, self.yaw.cos());
        let up = right.cross(forward).normalize_or_zero();
        let rotation = glam::Quat::from_axis_angle(forward, self.roll);
        let right = rotation * right;
        let up = rotation * up;
        let mut corners = [Vec3::ZERO; 8];
        for (plane, distance) in [near_distance.max(self.near), far_distance.min(self.far)]
            .into_iter()
            .enumerate()
        {
            let centre = self.position + forward * distance;
            let half_height = tan_half_fov * distance;
            let half_width = half_height * aspect;
            let base = plane * 4;
            corners[base] = centre - right * half_width - up * half_height;
            corners[base + 1] = centre + right * half_width - up * half_height;
            corners[base + 2] = centre + right * half_width + up * half_height;
            corners[base + 3] = centre - right * half_width + up * half_height;
        }
        corners
    }

    pub fn view_projection(&self, width: u32, height: u32) -> Mat4 {
        self.view_projection_jittered(width, height, [0.0, 0.0])
    }

    /// Projects a renderer-space (post `scene::render_position`) world point to
    /// screen-space pixel coordinates, or `None` when it's behind the camera
    /// or outside the near/far range. Shared by the map editor's egui overlay
    /// and the `r_drawEntities` label painter.
    pub fn project_to_screen(&self, width: u32, height: u32, render_point: Vec3) -> Option<Pos2> {
        let view_proj = self.view_projection(width, height);
        let clip = view_proj * render_point.extend(1.0);
        if clip.w <= 0.001 {
            return None;
        }
        let ndc = clip.truncate() / clip.w;
        if ndc.z < -0.1 || ndc.z > 1.1 {
            return None;
        }
        Some(Pos2::new(
            (ndc.x * 0.5 + 0.5) * width as f32,
            (1.0 - (ndc.y * 0.5 + 0.5)) * height as f32,
        ))
    }

    pub fn view_projection_jittered(
        &self,
        width: u32,
        height: u32,
        jitter_pixels: [f32; 2],
    ) -> Mat4 {
        let rect = self.studio_viewport;
        let (proj_width, proj_height) = rect.map_or((width, height), |v| (v[2], v[3]));
        let width = width.max(1) as f32;
        let height = height.max(1) as f32;
        let view = self.view_at(self.position);
        // Camera depth is permanently reversed-Z: near -> 1, far -> 0.
        // Shadow maps keep their own conventional depth convention.
        let projection = self.projection_for_viewport(proj_width, proj_height, self.near, self.far);
        let jitter = Mat4::from_translation(Vec3::new(
            2.0 * jitter_pixels[0] / width,
            -2.0 * jitter_pixels[1] / height,
            0.0,
        ));
        // After projecting with the viewport's own aspect ratio, remap clip
        // coordinates to the physical screen. Translation in homogeneous clip
        // space is intentional: multiplying by `w` keeps perspective correct.
        let placement = rect.map_or(Mat4::IDENTITY, |v| {
            let sx = (v[2] as f32 / width).clamp(0.0, 1.0);
            let sy = (v[3] as f32 / height).clamp(0.0, 1.0);
            let tx = (2.0 * v[0] as f32 + v[2] as f32) / width - 1.0;
            let ty = 1.0 - (2.0 * v[1] as f32 + v[3] as f32) / height;
            Mat4::from_translation(Vec3::new(tx, ty, 0.0))
                * Mat4::from_scale(Vec3::new(sx, sy, 1.0))
        });
        placement * jitter * projection * view
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn photo_tile_is_exact_crop_of_cube_projection() {
        let mut camera = Camera::new_with_fov([0., 0., 0.], 0., 90.);
        camera.set_presentation_fov((4.0_f32/3.0).atan().to_degrees()*2.0);
        for pitch in [0., std::f32::consts::FRAC_PI_2, -std::f32::consts::FRAC_PI_2] {
            camera.pitch = pitch;
            let whole = camera.view_projection(8192,8192);
            let mut tile = camera;
            tile.set_photo_tile(8192, 1024-128, 2048-128, 1280);
            let cropped = tile.view_projection(1280,1280);
            let p = camera.forward()*100. + Vec3::new(0., 2., 3.);
            let a = whole * p.extend(1.);
            let b = cropped * p.extend(1.);
            let ax = (a.x/a.w+1.)*4096.;
            let ay = (1.-a.y/a.w)*4096.;
            let bx = (b.x/b.w+1.)*640.;
            let by = (1.-b.y/b.w)*640.;
            assert!((ax-(bx+896.)).abs()<0.01);
            assert!((ay-(by+1920.)).abs()<0.01);
            assert!((a.z/a.w-b.z/b.w).abs()<1e-6);
        }
    }

    #[test]
    fn studio_viewport_projects_center_into_embedded_rectangle() {
        let mut camera = Camera::new_with_fov([0., 0., 0.], 0., 90.);
        camera.set_studio_viewport(Some([320, 120, 640, 360]));
        let center = camera.project_to_screen(1280, 720, Vec3::new(100., 0., 0.)).unwrap();
        assert!((center.x - 640.).abs() < 0.01);
        assert!((center.y - 300.).abs() < 0.01);
        camera.set_studio_viewport(None);
        let fullscreen = camera.project_to_screen(1280, 720, Vec3::new(100., 0., 0.)).unwrap();
        assert!((fullscreen.x - 640.).abs() < 0.01);
        assert!((fullscreen.y - 360.).abs() < 0.01);
    }

    fn bob_input() -> ViewBobInput {
        ViewBobInput {
            angles: [0.0, 0.0, 0.0],
            velocity: [300.0, 0.0, 0.0],
            bob_cycle: 63,
            pm_flags: 0,
            pm_type: 0,
            health: 100,
        }
    }

    #[test]
    fn tayst_view_motion_defaults_zero_and_off_during_intermission() {
        assert_eq!(tayst_view_bob(ViewBobSettings::default(), bob_input()), ViewBobAngles::default());
        let mut settings = ViewBobSettings::default();
        settings.bob_up = 0.005;
        let mut input = bob_input();
        input.pm_type = 7;
        assert_eq!(tayst_view_bob(settings, input), ViewBobAngles::default());
        input.pm_type = 0;
        input.health = 0;
        assert_eq!(tayst_view_bob(settings, input), ViewBobAngles::default());
    }

    #[test]
    fn tayst_bob_height_caps_speed_at_270_and_height_at_six() {
        let input = bob_input();
        let mut settings = ViewBobSettings::default();
        settings.bob_up = 0.005;
        let peak = (63.0f32 / 127.0 * std::f32::consts::PI).sin().abs();
        let bob = tayst_view_bob(settings, input);
        assert!((bob.height - peak * 270.0 * 0.005).abs() < 1e-5);
        settings.bob_up = 1.0;
        assert_eq!(tayst_view_bob(settings, input).height, 6.0);
    }

    #[test]
    fn tayst_footstep_bob_roll_flips_and_ducking_triples_angles() {
        let mut input = bob_input();
        let settings = ViewBobSettings {
            bob_pitch: 0.002, bob_roll: 0.002, ..ViewBobSettings::default()
        };
        let standing = tayst_view_bob(settings, input);
        assert!(standing.pitch < 0.0 && standing.roll > 0.0);
        input.bob_cycle = 63 | 128;
        let other_foot = tayst_view_bob(settings, input);
        assert!((standing.roll + other_foot.roll).abs() < 1e-6);
        assert!((standing.pitch - other_foot.pitch).abs() < 1e-6);
        input.pm_flags = 1; // PMF_DUCKED
        let ducked = tayst_view_bob(settings, input);
        assert!((ducked.pitch - 3.0 * other_foot.pitch).abs() < 1e-6);
        assert!((ducked.roll - 3.0 * other_foot.roll).abs() < 1e-6);
    }

    #[test]
    fn tayst_run_pitch_and_roll_follow_camera_local_velocity() {
        let input = bob_input();
        let settings = ViewBobSettings {
            run_pitch: 0.002, run_roll: 0.005, ..ViewBobSettings::default()
        };
        let forward = tayst_view_bob(settings, input);
        assert!((forward.pitch - (-0.6f32).to_radians()).abs() < 1e-6);
        assert_eq!(forward.roll, 0.0);
        let mut side = input;
        side.velocity = [0.0, -300.0, 0.0]; // native JKA right at yaw 0
        let strafe = tayst_view_bob(settings, side);
        assert!(strafe.pitch.abs() < 1e-6);
        assert!((strafe.roll - (-1.5f32).to_radians()).abs() < 1e-6);
    }

    #[test]
    fn view_roll_affects_projection_and_latched_pitch_retains_bob() {
        let mut camera = Camera::new([0.0, 0.0, 0.0], 0.0);
        let no_roll = camera.view_projection(1280, 720);
        camera.roll = 0.1;
        assert_ne!(camera.view_projection(1280, 720), no_roll);
        camera.apply_first_person_bob(ViewBobSettings {
            bob_pitch: 0.002, ..ViewBobSettings::default()
        }, bob_input());
        let first = camera.pitch;
        assert!((camera.late_latched_pitch(0.0) - first).abs() < 1e-6);
        camera.clear_first_person_bob();
        assert_eq!(camera.late_latched_pitch(0.0), 0.0);
        assert_eq!(camera.roll, 0.0);
    }

    fn third_person_input(view_angles: [f32; 3], velocity: [f32; 3], time: f64) -> ThirdPersonViewInput {
        ThirdPersonViewInput {
            origin: [0.0; 3],
            view_angles,
            velocity,
            view_height: 24,
            health: 100,
            dead_yaw: 0.0,
            client_num: 0,
            time,
            teleported: false,
        }
    }

    #[test]
    fn calibrated_camera_damp_125fps_reference_and_fps_invariance() {
        // At the emulated 125 FPS reference, one 8-ms camera step applies
        // the requested coefficient directly. It is still evaluated every
        // render frame using actual elapsed presentation time.
        let strength = 0.3_f32;
        let left = 1.0 - strength;
        let retention = calibrated_125_damping_retention(left, 8.0);
        assert!((retention - 0.7).abs() < 1e-6);
        assert!((1.0 - retention - strength).abs() < 1e-6);

        // After one second, 60/125/500/2000 FPS produce the same retention.
        let expected = left.powf(125.0);
        for fps in [60, 125, 500, 2000] {
            let dt_ms = 1000.0 / fps as f32;
            let mut retained = 1.0_f32;
            for _ in 0..fps {
                retained *= calibrated_125_damping_retention(left, dt_ms);
            }
            assert!((retained - expected).abs() < 1e-5, "FPS={fps}");
        }
        assert_eq!(calibrated_125_damping_retention(1.0, 8.0), 1.0);
        assert_eq!(calibrated_125_damping_retention(0.0, 8.0), 0.0);
    }

    #[test]
    fn taystjk_damping_includes_moving_ideal_at_nonreference_fps() {
        // These are CG_DampPosition's exact 125-FPS equations, with one
        // moving-ideal step. At 1000 FPS, naive interpolation produces
        // ~0.044 units, while TaystJK's moving-ideal recurrence gives ~0.186.
        let mut current = [0.0, 0.0, 0.0];
        let mut current_ideal = [0.0, 0.0, 0.0];
        let mut previous_ideal = [0.0, 0.0, 0.0];
        damp_position(&mut current, &mut current_ideal, &mut previous_ideal, [1.0, 0.0, 0.0], 0.7, 1.0);
        let time_factor = 0.7_f32.powf(0.125);
        let shift = 1.0 / 0.125 * 0.7 / 0.3;
        let expected = 1.0 + time_factor * shift - shift;
        assert!((current[0] - expected).abs() < 1e-6);
        assert_eq!(previous_ideal, [1.0, 0.0, 0.0]);
        assert!((current[0] - (1.0 - time_factor)).abs() > 0.1);

        // At exactly 125 FPS this reduces to the original JKA MP equation.
        let mut current = [0.0; 3];
        let mut current_ideal = [0.0; 3];
        let mut previous_ideal = [0.0; 3];
        damp_position(&mut current, &mut current_ideal, &mut previous_ideal, [8.0, 0.0, 0.0], 0.7, 8.0);
        assert!((current[0] - 2.4).abs() < 1e-5);
    }

    #[test]
    fn taystjk_moving_follow_target_matches_across_render_rates() {
        // Compare a sustained linear player path at 125/500/2000 FPS.
        // Movement-feedforward is necessary for these to converge.
        let mut final_positions = Vec::new();
        for fps in [125, 500, 2000] {
            let mut current = [0.0; 3];
            let mut current_ideal = [0.0; 3];
            let mut previous_ideal = [0.0; 3];
            let dt = 1000.0 / fps as f32;
            for step in 1..=fps {
                let ideal_x = step as f32 * 300.0 / fps as f32;
                damp_position(&mut current, &mut current_ideal, &mut previous_ideal, [ideal_x, 0.0, 0.0], 0.7, dt);
            }
            final_positions.push(current[0]);
        }
        for position in &final_positions[1..] {
            assert!((position - final_positions[0]).abs() < 0.02,
                "125/500/2000 FPS spectator camera diverged: {final_positions:?}");
        }
    }

    #[test]
    fn taystjk_zero_time_frame_does_not_advance_previous_ideal() {
        let mut current = [0.0; 3];
        let mut current_ideal = [0.0; 3];
        let mut previous_ideal = [0.0; 3];
        damp_position(&mut current, &mut current_ideal, &mut previous_ideal,
            [1.0, 0.0, 0.0], 0.7, 0.0);
        assert_eq!(current, [1.0, 0.0, 0.0]);
        assert_eq!(previous_ideal, [0.0; 3]);
        damp_position(&mut current, &mut current_ideal, &mut previous_ideal,
            [2.0, 0.0, 0.0], 0.7, 8.0);
        // prevIdeal was 0 before the 8-ms update, so delta is 2; damp was 0.
        assert!((current[0] - 0.6).abs() < 1e-5);
    }

    #[test]
    fn third_person_horizontal_offset_does_not_accumulate_in_damping_state() {
        struct ClearWorld;
        impl TraceWorld for ClearWorld {
            fn trace(&mut self, query: TraceQuery) -> jka_movement::TraceResult {
                jka_movement::TraceResult::clear(query.end)
            }
            fn point_contents(&mut self, _point: [f32; 3], _pass_entity: i32) -> i32 { 0 }
        }
        let settings = ThirdPersonSettings {
            camera_damp: 0.3, target_damp: 0.5, horz_offset: 12.0,
            ..ThirdPersonSettings::default()
        };
        let mut state = ThirdPersonCameraState::default();
        let initial = offset_third_person_view(
            &mut ClearWorld, settings, &mut state,
            third_person_input([0.0; 3], [0.0; 3], 1000.0),
        );
        assert!((initial.origin[1].abs() - 12.0).abs() < 1e-4);
        assert!(state.current_location[1].abs() < 1e-4);
        for frame in 1..=100 {
            let output = offset_third_person_view(
                &mut ClearWorld, settings, &mut state,
                third_person_input([0.0; 3], [0.0; 3], 1000.0 + 8.0 * frame as f64),
            );
            assert!((output.origin[1] - initial.origin[1]).abs() < 1e-3);
            assert!(state.current_location[1].abs() < 1e-3);
        }
    }

    #[test]
    fn spectator_orbit_starts_from_followed_view_and_owns_mouse_angles() {
        let mut state = SpectatorCameraState::default();
        assert_eq!(state.orbit_angles([10.0, 20.0, 30.0]), [10.0, 20.0, 0.0]);
        state.apply_orbit_mouse(5.0, 7.0, [0.0; 3]);
        assert_eq!(state.orbit_angles([0.0; 3]), [17.0, 15.0, 0.0]);
        state.apply_orbit_mouse(0.0, 500.0, [0.0; 3]);
        assert_eq!(state.orbit_angles([0.0; 3])[0], 80.0);
    }

    #[test]
    fn motion_camera_uses_presented_velocity_directly_and_keeps_view_yaw_when_stopped() {
        let moving = third_person_input([0.0, 45.0, 0.0], [100.0, 0.0, 0.0], 1000.0);
        assert_eq!(motion_direction_yaw(moving), Some(0.0));

        let turned = third_person_input([0.0, 45.0, 0.0], [0.0, 100.0, 0.0], 1000.0);
        assert_eq!(motion_direction_yaw(turned), Some(90.0));

        let stopped = third_person_input([0.0, 90.0, 0.0], [0.0; 3], 1000.0);
        assert_eq!(motion_direction_yaw(stopped), None);
    }

    #[test]
    fn camera_shake_falls_off_and_expires() {
        let start = std::time::Instant::now();
        let shake = CameraShake::new(100.0, start, 1000).unwrap();
        assert_eq!(shake.intensity, MAX_SHAKE_INTENSITY);
        let mut rng = ShakeRng::default();
        let early = shake.sample(start, &mut rng).unwrap();
        assert!(early.position.abs().max_element() <= MAX_SHAKE_INTENSITY);
        assert!(early.position != Vec3::ZERO);
        assert!(shake.sample(start + std::time::Duration::from_millis(1000), &mut rng).is_none());
        assert!(shake.expired(start + std::time::Duration::from_millis(1000)));
        assert!(CameraShake::new(0.0, start, 1000).is_none());
        assert!(CameraShake::new(4.0, start, 0).is_none());
    }

    #[test]
    fn jka_distance_cull_expands_to_far_plane() {
        assert!((far_distance_for_cull(6000.0) - 10392.305).abs() < 0.01);
        assert!((far_distance_for_cull(24000.0) - 41569.22).abs() < 0.05);
    }

    #[test]
    fn jka_distance_cull_keeps_minimum_far_plane() {
        assert_eq!(far_distance_for_cull(100.0), MIN_FAR_DISTANCE);
    }

    #[test]
    fn taystjk_aspect_adjust_is_hor_plus() {
        let camera = Camera::new_with_fov([0.0, 0.0, 0.0], 0.0, 90.0);
        let fov_y_4_3 = camera.fov_y_for_viewport(640, 480);
        let fov_y_16_9 = camera.fov_y_for_viewport(1920, 1080);

        // Aspect-adjusted cg_fov preserves the 4:3 vertical framing while
        // widening the horizontal FOV on widescreen displays.
        assert!((fov_y_4_3 - fov_y_16_9).abs() < 1e-6);
        let widescreen_fov_x =
            2.0 * ((fov_y_16_9 * 0.5).tan() * (1920.0_f32 / 1080.0)).atan();
        assert!(widescreen_fov_x.to_degrees() > 90.0);
    }

    #[test]
    fn gameplay_fov_accepts_160_degrees() {
        let mut camera = Camera::new_with_fov([0.0, 0.0, 0.0], 0.0, 160.0);
        assert_eq!(camera.cg_fov(), 160.0);
        camera.set_cg_fov(170.0);
        assert_eq!(camera.cg_fov(), 160.0);
        for (width, height) in [(640, 480), (1920, 1080), (3440, 1440)] {
            assert!(camera.view_projection(width, height).to_cols_array().iter().all(|v| v.is_finite()));
            let tan_half_x = (camera.fov_y_for_viewport(width, height) * 0.5).tan()
                * width as f32 / height as f32;
            let fov_x = (2.0 * tan_half_x.atan()).to_degrees();
            assert!((160.0 - 0.001..180.0).contains(&fov_x));
        }
    }

    #[test]
    fn reversed_z_maps_near_to_one_and_far_to_zero() {
        let camera = Camera::new([0.0, 0.0, 0.0], 0.0);
        let projection = camera.view_projection(1280, 720);
        let view = glam::camera::rh::view::look_to_mat4(camera.position, camera.forward(), Vec3::Y);
        let projection_only = projection * view.inverse();

        let near_clip = projection_only * Vec3::new(0.0, 0.0, -camera.near).extend(1.0);
        let far_clip = projection_only * Vec3::new(0.0, 0.0, -camera.far).extend(1.0);
        let near_depth = near_clip.z / near_clip.w;
        let far_depth = far_clip.z / far_clip.w;

        assert!((near_depth - 1.0).abs() < 1e-5);
        assert!(far_depth.abs() < 1e-5);
    }
}
