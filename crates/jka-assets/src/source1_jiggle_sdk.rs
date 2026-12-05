//! StudioMDL secondary motion, independently expressed in the existing Rust math.
//! Behavioral reference: Valve Source SDK 2013, public/jigglebones.cpp and studio.h.
//! Only actual MDL bindings enter here. No generated hair parameters or GLM proxies.
use super::{add, cross, dot, from_axis, ident, inverse_similarity, mul, norm, pos, scale, sub, unit};
use crate::ghoul2::Matrix3x4;
use crate::source1::*;
use crate::source1_rig::SourceJiggleBinding;

type V = [f32; 3];
const ZERO: V = [0.; 3];
const Z: V = [0., 0., 1.];
const RESET_MS: i64 = 500;
const CUTOFF_MS: i64 = 50; // SDK default 20 FPS.

fn axes(m: &Matrix3x4) -> [V; 3] {
    std::array::from_fn(|c| [m[0][c], m[1][c], m[2][c]])
}
fn direction(v: V, fallback: V) -> V {
    if norm(v) > 1e-8 { unit(v) } else { fallback }
}
fn components(basis: [V; 3], v: V) -> V { basis.map(|axis| dot(axis, v)) }
fn expand(basis: [V; 3], v: V) -> V {
    add(add(scale(basis[0], v[0]), scale(basis[1], v[1])), scale(basis[2], v[2]))
}
fn integrate(position: &mut V, velocity: &mut V, accel: V, dt: f32) {
    *velocity = add(*velocity, scale(accel, dt));
    *position = add(*position, scale(*velocity, dt));
}
fn finite(m: &Matrix3x4) -> bool { m.iter().flatten().all(|v| v.is_finite()) }

#[derive(Clone)]
struct State {
    last_step: i32,
    last_seen: i32,
    units: f32,
    tip: V,
    tip_vel: V,
    base: V,
    base_vel: V,
    // SDK accumulates base limit friction for the *following* step.
    base_accel: V,
    last_boing_pos: V,
    boing_dir: V,
    boing_vel_dir: V,
    boing_speed: f32,
    boing_time: f32,
    use_goal: u8,
    use_sim: u8,
    suppressed: bool,
}
impl State {
    fn new(now: i32, units: f32, anchor: V, target: V) -> Self {
        Self { last_step: now, last_seen: now, units, tip: target, tip_vel: ZERO,
            base: anchor, base_vel: ZERO, base_accel: ZERO, last_boing_pos: anchor,
            boing_dir: Z, boing_vel_dir: ZERO, boing_speed: 0., boing_time: 0.,
            use_goal: 0, use_sim: 16, suppressed: false }
    }
    // Repeated presentation of the same game timestamp is not an elapsed
    // physics step. This deliberately differs from the SDK's 1 ms minimum.
    fn timestep(&mut self, now: i32) -> f32 {
        if now == self.last_seen { return 0.; }
        self.last_seen = now;
        let elapsed = i64::from(now) - i64::from(self.last_step);
        let mut goal = elapsed > CUTOFF_MS;
        if goal { self.use_goal = 32; }
        else if self.use_goal > 0 { goal = true; self.use_goal -= 1; }
        else { self.use_sim = 32; }
        if self.use_sim > 0 {
            self.use_sim -= 1;
            self.use_goal = 0;
            goal = false;
        }
        self.suppressed = goal;
        if goal { return 0.; }
        self.last_step = now;
        elapsed.max(0) as f32 * 0.001
    }
}

// The SDK clips the tip to a plane at the violated yaw/pitch boundary, not
// to a cone made from independently clamped Euler angles. SDK 2013 zeroes
// tip velocity on contact (its older yaw/pitch friction/bounce was removed).
fn limit_plane(tip: &mut V, velocity: &mut V, anchor: V, basis: [V; 3],
               axis: usize, min: f32, max: f32) {
    let span = sub(*tip, anchor);
    let local = components(basis, span);
    let angle = local[axis].atan2(local[2]);
    let boundary = if angle < min { min } else if angle > max { max } else { return; };
    let (sin, cos) = boundary.sin_cos();
    let normal = sub(scale(basis[axis], cos), scale(basis[2], sin));
    *tip = sub(*tip, scale(normal, dot(span, normal)));
    *velocity = ZERO;
}

fn tip_step(s: &mut State, p: &SourceJiggleParams, anchor: V, target: V,
            basis: [V; 3], length: f32, dt: f32) -> V {
    if dt > 0. {
        let mut accel = [0., 0., -p.tip_mass * s.units];
        if p.flags & JIGGLE_IS_FLEXIBLE != 0 {
            let k = [p.yaw_stiffness, p.pitch_stiffness, p.along_stiffness];
            let d = [p.yaw_damping, p.pitch_damping, p.along_damping];
            let error = components(basis, sub(target, s.tip));
            let v = components(basis, s.tip_vel);
            let mut local = std::array::from_fn(|i| k[i] * error[i] - d[i] * v[i]);
            if p.flags & JIGGLE_HAS_LENGTH_CONSTRAINT != 0 { local[2] = 0.; }
            accel = add(accel, expand(basis, local));
        }
        // Rigid rules receive gravity but no fictitious restoring spring.
        integrate(&mut s.tip, &mut s.tip_vel, accel, dt);
        if p.flags & JIGGLE_HAS_YAW_CONSTRAINT != 0 {
            limit_plane(&mut s.tip, &mut s.tip_vel, anchor, basis, 0, p.min_yaw, p.max_yaw);
        }
        if p.flags & JIGGLE_HAS_PITCH_CONSTRAINT != 0 {
            limit_plane(&mut s.tip, &mut s.tip_vel, anchor, basis, 1, p.min_pitch, p.max_pitch);
        }
    }
    let mut forward = direction(sub(s.tip, anchor), basis[2]);
    if dt > 0. {
        if p.flags & JIGGLE_HAS_ANGLE_CONSTRAINT != 0 {
            let cosine = dot(forward, basis[2]).clamp(-1., 1.);
            let mut angle = cosine.acos();
            if cosine < 0. { angle = std::f32::consts::TAU - angle; }
            if angle > p.angle_limit {
                // The SDK limits displacement from the goal tip, not a
                // geometrically exact cone about the bone's origin.
                let away = direction(sub(s.tip, target), ZERO);
                s.tip = add(target, scale(away, length * p.angle_limit.sin()));
                forward = direction(sub(s.tip, anchor), basis[2]);
            }
        }
        if p.flags & JIGGLE_HAS_LENGTH_CONSTRAINT != 0 {
            s.tip = add(anchor, scale(forward, length));
            s.tip_vel = sub(s.tip_vel, scale(forward, dot(s.tip_vel, forward)));
        }
    }
    forward
}

fn base_step(s: &mut State, p: &SourceJiggleParams, anchor: V, basis: [V; 3], dt: f32) {
    if dt == 0. { return; }
    let previous = s.base;
    let accel = add(s.base_accel, add([0., 0., -p.base_mass * s.units],
        sub(scale(sub(anchor, s.base), p.base_stiffness), scale(s.base_vel, p.base_damping))));
    integrate(&mut s.base, &mut s.base_vel, accel, dt);
    s.base_accel = ZERO;
    let mut local = components(basis, sub(s.base, anchor));
    let vel = components(basis, s.base_vel);
    let min = [p.base_min_left, p.base_min_up, p.base_min_forward];
    let max = [p.base_max_left, p.base_max_up, p.base_max_forward];
    let friction = [p.base_left_friction, p.base_up_friction, p.base_forward_friction];
    for i in 0..3 {
        let lo = min[i] * s.units;
        let hi = max[i] * s.units;
        let bounded = if local[i] < lo { lo } else if local[i] > hi { hi } else { continue; };
        local[i] = bounded;
        let mut tangent = vel;
        tangent[i] = 0.;
        s.base_accel = sub(s.base_accel, scale(expand(basis, tangent), friction[i]));
    }
    s.base = add(anchor, expand(basis, local));
    s.base_vel = scale(sub(s.base, previous), 1. / dt);
}

fn boing(s: &mut State, p: &SourceJiggleParams, goal: &Matrix3x4, dt: f32) -> Matrix3x4 {
    let anchor = pos(goal);
    if dt > 0. {
        let movement = sub(anchor, s.last_boing_pos);
        let speed = norm(movement) / (dt * s.units);
        let velocity_dir = direction(movement, Z);
        s.last_boing_pos = anchor;
        s.boing_time += dt;
        if (speed > 5. || s.boing_speed > 5.) && s.boing_time > 0.5
            && ((s.boing_speed - speed).abs() > p.boing_impact_speed
                || dot(velocity_dir, s.boing_vel_dir) < p.boing_impact_angle) {
            s.boing_time = 0.;
            s.boing_dir = scale(velocity_dir, -1.);
        }
        s.boing_vel_dir = velocity_dir;
        s.boing_speed = speed;
    }
    let envelope = 1. - p.boing_damping_rate * s.boing_time;
    if envelope < 0.01 { return *goal; }
    let flex = p.boing_amplitude * (p.boing_frequency * s.boing_time).cos() * envelope.powi(4);
    let side = unit(cross(s.boing_dir, if s.boing_dir[0].abs() < 0.9 { [1., 0., 0.] } else { Z }));
    let other = cross(s.boing_dir, side);
    // Same ordered products as the SDK (rows are its to-boing basis).
    let q = [side, other, s.boing_dir];
    let factors = [1. + flex, 1. + flex, 1. - flex];
    let mut deform = ident();
    for r in 0..3 { for c in 0..3 {
        deform[r][c] = (0..3).map(|i| q[r][i] * factors[i] * q[c][i]).sum();
    }}
    mul(goal, &deform)
}

fn solve(s: &mut State, p: &SourceJiggleParams, goal: &Matrix3x4,
         length: f32, dt: f32) -> Matrix3x4 {
    let anchor = pos(goal);
    let raw = axes(goal);
    let basis = raw.map(unit);
    let target = add(anchor, scale(basis[2], length));
    let mut result = *goal;
    if p.flags & (JIGGLE_IS_FLEXIBLE | JIGGLE_IS_RIGID) != 0 {
        let forward = tip_step(s, p, anchor, target, basis, length, dt);
        let handed = if dot(cross(basis[0], basis[1]), basis[2]) < 0. { -1. } else { 1. };
        let left = direction(scale(cross(basis[1], forward), handed), basis[0]);
        let up = scale(cross(forward, left), handed);
        // Keep the draw's uniform scale; Valve's unscaled bone columns are unit vectors.
        result = from_axis([left, up, forward].map(|v| scale(v, norm(raw[0]))), anchor);
    }
    if p.flags & JIGGLE_HAS_BASE_SPRING != 0 {
        base_step(s, p, anchor, basis, dt);
        for r in 0..3 { result[r][3] = s.base[r]; }
    } else if p.flags & JIGGLE_IS_BOING != 0 {
        result = boing(s, p, goal, dt);
    }
    result
}

#[derive(Clone, Default)]
pub(super) struct Animator {
    states: Vec<Option<State>>,
    // Full physical deltas relative to the unmodified animated frames.
    deltas: Vec<Matrix3x4>,
}
impl Animator {
    pub(super) fn reset(&mut self) { self.states.clear(); self.deltas.clear(); }
    #[allow(clippy::too_many_arguments)]
    pub(super) fn update(&mut self, bindings: &[SourceJiggleBinding], gla_bones: usize,
        pose: &mut [Matrix3x4], actor_axis: [V; 3], actor_origin: V, now: i32) {
        if self.states.len() != bindings.len() {
            self.reset();
            self.states.resize_with(bindings.len(), || None);
        }
        self.deltas.clear();
        let actor = from_axis(actor_axis, actor_origin);
        let actor_scale = norm(actor_axis[0]);
        if !actor_scale.is_finite() || actor_scale <= 1e-8 { return; }
        let inverse_actor = inverse_similarity(&actor);
        for (i, b) in bindings.iter().enumerate() {
            let animated = mul(&actor, &mul(&pose[b.parent_gla], &b.rest_frame));
            let goal = b.parent_jiggle.and_then(|parent| self.deltas.get(parent))
                .map_or(animated, |delta| mul(delta, &animated));
            let units = b.source_sdk_scale.unwrap_or(1.) * actor_scale;
            if !units.is_finite() || units <= 1e-8 || !finite(&goal) {
                self.states[i] = None;
                self.deltas.push(ident());
                continue;
            }
            let anchor = pos(&goal);
            let length = b.parameters.length * units;
            let target = add(anchor, scale(unit(axes(&goal)[2]), length));
            let entry = &mut self.states[i];
            let reset = entry.as_ref().is_none_or(|s| {
                let elapsed = i64::from(now) - i64::from(s.last_step);
                !(0..=RESET_MS).contains(&elapsed) || now < s.last_seen
                    || (units - s.units).abs() > s.units * 1e-5
            });
            if reset {
                let mut fresh = State::new(now, units, anchor, target);
                // SDK Init resets the physical state but not the FPS hysteresis
                // counters. A true rewind or unit change starts a new simulation.
                if let Some(previous) = entry.as_ref().filter(|s| now >= s.last_seen
                    && (units - s.units).abs() <= s.units * 1e-5) {
                    fresh.use_goal = previous.use_goal;
                    fresh.use_sim = previous.use_sim;
                }
                *entry = Some(fresh);
            }
            let state = entry.as_mut().expect("initialized SDK state");
            let dt = state.timestep(now);
            let mut world = if state.suppressed { goal } else { solve(state, &b.parameters, &goal, length, dt) };
            if !finite(&world) || !state.tip.iter().chain(&state.base).chain(&state.tip_vel)
                .chain(&state.base_vel).chain(&state.base_accel).all(|v| v.is_finite()) {
                *entry = None;
                world = goal;
            }
            pose[gla_bones + i] = mul(&inverse_actor, &mul(&world, &inverse_similarity(&b.rest_frame)));
            self.deltas.push(mul(&world, &inverse_similarity(&animated)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn near(a: f32, b: f32) { assert!((a-b).abs() < 1e-4, "{a} != {b}"); }
    #[test]
    fn rigid_tip_has_authored_gravity_without_restoring_force() {
        let p = SourceJiggleParams { flags: JIGGLE_IS_RIGID, length: 10., tip_mass: 20., ..Default::default() };
        let mut state = State::new(0, 2., ZERO, [0., 0., 20.]);
        state.tip_vel = [10., 0., 0.];
        solve(&mut state, &p, &ident(), 20., 0.02);
        near(state.tip[0], 0.2); near(state.tip[2], 19.984);
        near(state.tip_vel[2], -0.8);
    }
    #[test]
    fn flexible_spring_uses_distinct_directional_coefficients() {
        let p = SourceJiggleParams { flags: JIGGLE_IS_FLEXIBLE, length: 10., yaw_stiffness: 100.,
            pitch_stiffness: 200., along_stiffness: 300., yaw_damping: 2., pitch_damping: 4., along_damping: 6., ..Default::default() };
        let mut s = State::new(0, 1., ZERO, [1., 1., 11.]);
        s.tip_vel = [2., 2., 2.];
        solve(&mut s, &p, &ident(), 10., 0.01);
        for (a,b) in s.tip_vel.into_iter().zip([0.96, -0.08, -1.12]) { near(a,b); }
    }
    #[test]
    fn length_flag_controls_radial_projection() {
        let mut p = SourceJiggleParams { flags: JIGGLE_IS_RIGID, length: 10., ..Default::default() };
        let mut a = State::new(0, 1., ZERO, [0., 0., 12.]);
        a.tip_vel = [0.,0.,1.];
        let mut b = a.clone();
        solve(&mut a, &p, &ident(), 10., 0.01);
        p.flags |= JIGGLE_HAS_LENGTH_CONSTRAINT;
        solve(&mut b, &p, &ident(), 10., 0.01);
        near(a.tip[2], 12.01); near(b.tip[2], 10.); near(b.tip_vel[2], 0.);
    }
    #[test]
    fn base_only_limits_scale_with_model_fit() {
        let p = SourceJiggleParams { flags: JIGGLE_HAS_BASE_SPRING, base_mass: 10.,
            base_min_forward: -1., base_max_forward: 1., ..Default::default() };
        let mut s = State::new(0, 3., ZERO, ZERO);
        s.base = [0.,0.,-9.];
        let m = solve(&mut s, &p, &ident(), 0., 0.01);
        near(m[2][3], -3.); near(m[0][0], 1.);
    }
    #[test]
    fn pitch_plane_uses_positive_local_y_and_zeros_velocity() {
        let mut tip = [1., 4., 4.];
        let mut vel = [1., 2., 3.];
        limit_plane(&mut tip, &mut vel, ZERO, axes(&ident()), 1, -0.1, 0.);
        near(tip[0], 1.); near(tip[1], 0.); near(tip[2], 4.);
        assert_eq!(vel, ZERO);
    }
    #[test]
    fn boing_only_produces_authored_squash_and_stretch() {
        let p = SourceJiggleParams { flags: JIGGLE_IS_BOING, boing_amplitude: 0.2,
            boing_damping_rate: 1., ..Default::default() };
        let mut s = State::new(0, 1., ZERO, ZERO);
        let m = solve(&mut s, &p, &ident(), 0., 0.);
        near(m[0][0], 1.2); near(m[1][1], 1.2); near(m[2][2], 0.8);
        s.boing_time = 1.;
        assert_eq!(solve(&mut s, &p, &ident(), 0., 0.), ident());
    }
    #[test]
    fn same_timestamp_does_not_integrate_twice() {
        let mut s = State::new(100, 1., ZERO, Z);
        near(s.timestep(110), 0.01);
        near(s.timestep(110), 0.);
        assert_eq!(s.last_step, 110);
    }
}
