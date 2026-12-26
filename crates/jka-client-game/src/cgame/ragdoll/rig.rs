//! Ghoul2 segment geometry, anatomical frames and response curves.
use super::*;
use Role::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Role {
    Pelvis,
    Spine,
    Head,
    UpperArm,
    Forearm,
    Hand,
    Thigh,
    Shin,
    Foot,
    Toe,
}

fn role(name: &str) -> Option<Role> {
    BODY_SPECS.iter().find(|s| s.name.eq_ignore_ascii_case(name)).map(|s| s.role)
}

// Volko61/better-ragdoll (solver.py Params, GPL-3.0-or-later): exact
// angular spring / damping coefficients, in seconds and SI units.
// Rapier's position solver remains responsible for anchors and collision;
// spring angular XPBD corrections are mapped to equal/opposite impulses.
pub(super) const JOINT_TENSION: f32 = 10.0;
pub(super) const JOINT_TENSION_DAMPING: f32 = 0.35;
pub(super) const JOINT_SOFT_ZONE: f32 = 0.25;
pub(super) const JOINT_SOFT_STRENGTH: f32 = 400.0;
pub(super) const JOINT_SOFT_DAMPING: f32 = 30.0;
pub(super) const JOINT_BASE_DAMPING: f32 = 0.5;

#[derive(Debug)]
pub(super) struct BoneSpec {
    pub(super) role: Role,
    pub(super) name: &'static str,
    pub(super) end: Option<&'static str>,
    pub(super) radius: f32,
    /// Approximate segment mass for a 1.0-scale humanoid. Rapier uses this
    /// to give the articulation human-like inertia instead of the default
    /// 1 kg/m^3 collider density (which makes these small meter-scaled
    /// capsules effectively weightless).
    pub(super) mass_kg: f32,
}

// Use the stock JKA humanoid bones exposed by Broadsword's shared rag-effector
// enum, but only create rigid bodies for the major visible segments. Undriven
// Ghoul2 descendants inherit the solved transform of their nearest driven
// ancestor below.
pub(super) const BODY_SPECS: &[BoneSpec] = &[
    BoneSpec { role: Pelvis, name: "pelvis", end: Some("lower_lumbar"), radius: 7.0, mass_kg: 10.0 },
    BoneSpec { role: Spine, name: "lower_lumbar", end: Some("upper_lumbar"), radius: 7.0, mass_kg: 6.0 },
    BoneSpec { role: Spine, name: "upper_lumbar", end: Some("thoracic"), radius: 6.5, mass_kg: 6.0 },
    BoneSpec { role: Spine, name: "thoracic", end: Some("cranium"), radius: 6.5, mass_kg: 14.0 },
    BoneSpec { role: Head, name: "cranium", end: None, radius: 5.5, mass_kg: 5.0 },
    BoneSpec { role: UpperArm, name: "rhumerus", end: Some("rradius"), radius: 3.2, mass_kg: 2.2 },
    BoneSpec { role: Forearm, name: "rradius", end: Some("rhand"), radius: 2.8, mass_kg: 1.5 },
    BoneSpec { role: Hand, name: "rhand", end: None, radius: 2.8, mass_kg: 0.6 },
    BoneSpec { role: UpperArm, name: "lhumerus", end: Some("lradius"), radius: 3.2, mass_kg: 2.2 },
    BoneSpec { role: Forearm, name: "lradius", end: Some("lhand"), radius: 2.8, mass_kg: 1.5 },
    BoneSpec { role: Hand, name: "lhand", end: None, radius: 2.8, mass_kg: 0.6 },
    BoneSpec { role: Thigh, name: "rfemurYZ", end: Some("rtibia"), radius: 4.2, mass_kg: 7.0 },
    BoneSpec { role: Shin, name: "rtibia", end: Some("rtalus"), radius: 3.4, mass_kg: 4.0 },
    BoneSpec { role: Foot, name: "rtalus", end: Some("rtarsal"), radius: 3.0, mass_kg: 1.0 },
    BoneSpec { role: Toe, name: "rtarsal", end: None, radius: 2.6, mass_kg: 1.0 },
    BoneSpec { role: Thigh, name: "lfemurYZ", end: Some("ltibia"), radius: 4.2, mass_kg: 7.0 },
    BoneSpec { role: Shin, name: "ltibia", end: Some("ltalus"), radius: 3.4, mass_kg: 4.0 },
    BoneSpec { role: Foot, name: "ltalus", end: Some("ltarsal"), radius: 3.0, mass_kg: 1.0 },
    BoneSpec { role: Toe, name: "ltarsal", end: None, radius: 2.6, mass_kg: 1.0 },
];

pub(super) fn joint_limits_for_bone(name: &str) -> [[f32; 2]; 3] {
    fn range(degrees: f32) -> [f32; 2] {
        let radians = degrees.to_radians();
        [-radians, radians]
    }

    // These are intentionally broad Broadsword-style safety limits rather
    // than a pose driver. Their job is to stop 360-degree elbows/spines and
    // other solver-only contortions while preserving the exact death pose as
    // the center of each joint's range.
    let degrees = match role(name) {
        Some(Spine) => [25.0, 20.0, 25.0],
        Some(Head) => [50.0, 40.0, 55.0],
        Some(UpperArm) => [90.0, 90.0, 90.0],
        Some(Forearm) => [75.0, 75.0, 75.0],
        Some(Hand) => [45.0, 45.0, 45.0],
        Some(Thigh) => [70.0, 65.0, 70.0],
        Some(Shin) => [70.0, 70.0, 70.0],
        Some(Foot) | Some(Toe) => [40.0, 35.0, 40.0],
        _ => [60.0, 60.0, 60.0],
    };
    [range(degrees[0]), range(degrees[1]), range(degrees[2])]
}

/// Presets from better_ragdoll/presets.py. Bone names are the JKA/JK2
/// Ghoul2 names. Each triple is (low, high, neutral) in degrees.
pub(super) fn soft_joint_preset(name: &str) -> Option<([[f32; 3]; 3], bool, bool)> {
    let (angles, down, parent_direction) = match role(name) {
        Some(Spine) => ([[-20., 35., 4.], [-20., 20., 0.], [-20., 20., 0.]], false, false),
        Some(Head) => ([[-30., 35., 10.], [-20., 20., 0.], [-35., 35., 0.]], false, false),
        Some(UpperArm) => ([[-50., 170., 38.], [-30., 165., 42.], [-70., 70., 10.]], true, false),
        Some(Forearm) => ([[0., 145., 65.], [-4., 4., 0.], [-80., 80., 0.]], false, true),
        Some(Hand) => ([[-70., 70., 0.], [-20., 30., 5.], [-8., 8., 0.]], false, false),
        Some(Thigh) => ([[-20., 125., 48.], [-20., 45., 10.], [-35., 35., 5.]], true, false),
        Some(Shin) => ([[0., 145., 50.], [-4., 4., 0.], [-8., 8., 0.]], false, true),
        Some(Foot) => ([[-50., 20., -20.], [-15., 15., 0.], [-20., 20., 0.]], false, false),
        // The Blender model merges toes with feet; they keep Classic joints.
        _ => return None,
    };
    let mut ranges: [[f32; 3]; 3] = angles;
    for channel in 0..3 {
        for term in 0..3 {
            ranges[channel][term] = ranges[channel][term].to_radians();
        }
    }
    // Source model._limits mirrors abduction and axial twist, NOT flexion.
    if name.starts_with(['r', 'R']) {
        for range in &mut ranges[1..3] {
            let [lo, hi, mid] = *range;
            *range = [-hi, -lo, -mid];
        }
    }
    Some((ranges, down, parent_direction))
}

fn bind_bone_point(gla: &GlaAnimation, bone: usize) -> Option<Vector> {
    let m = &gla.skeleton.get(bone)?.base_pose;
    Some(Vector::new(m[0][3], m[1][3], m[2][3]))
}

/// The stock bind skeleton faces -Y before Ghoul2's root rotation.
/// With Z up, forward is up cross right. Reversing the operands flips
/// flexion and also sends the mirrored shoulders toward the midline.
fn bind_forward(gla: &GlaAnimation) -> Vector {
    let point = |name| bind_bone_point(gla, bone_index(gla, name)?);
    match (point("rfemurYZ"), point("lfemurYZ")) {
        (Some(right), Some(left)) => Vector::Z.cross(right - left).try_normalize().unwrap_or(-Vector::Y),
        _ => -Vector::Y,
    }
}

/// JKA omits the two tarsals. Approximate JK2's ankle-to-toe vector
/// (4.4 units forward, 3.2 down) in bind space, then rotate with the foot.
fn foot_offset(gla: &GlaAnimation) -> Vector {
    bind_forward(gla) * 4.4 - Vector::Z * 3.2
}

pub(super) fn local_foot_endpoint(gla: &GlaAnimation, index: usize) -> [f32; 3] {
    let bind = matrix_to_pose(&gla.skeleton[index].base_pose);
    (bind.rotation.inverse() * foot_offset(gla)).to_array()
}

/// Port of model.py's zero-direction, flex-direction, and frame construction.
/// JKA bones don't consistently point their local +Y toward the tail, so the
/// already-used Ghoul2 segment endpoints provide the equivalent rest vectors.
pub(super) fn anatomical_soft_joint(
    gla: &GlaAnimation,
    parent: usize,
    child: usize,
    name: &str,
) -> Option<(Rotation, Rotation, [[f32; 3]; 3])> {
    let (ranges, down, continue_parent) = soft_joint_preset(name)?;
    let child_head = bind_bone_point(gla, child)?;
    let end_name = BODY_SPECS.iter().find(|spec| spec.name.eq_ignore_ascii_case(name))?.end;
    let child_bind = matrix_to_pose(&gla.skeleton[child].base_pose).rotation;
    let parent_bind = matrix_to_pose(&gla.skeleton[parent].base_pose).rotation;
    let role = role(name);
    let forward = bind_forward(gla);
    let rest_direction = end_name
        .and_then(|end| bone_index(gla, end))
        .and_then(|end| bind_bone_point(gla, end))
        .map(|tail| (tail - child_head).normalize_or_zero())
        .filter(|d| d.length_squared() > 0.25)
        .unwrap_or_else(|| match role {
            Some(Foot) => foot_offset(gla).normalize(),
            Some(Head) => Vector::Z,
            Some(Hand) => {
                (child_head - bind_bone_point(gla, parent).unwrap_or(child_head)).normalize_or_zero()
            }
            _ => child_bind * Vector::Y,
        });
    if rest_direction.length_squared() < 0.25 {
        return None;
    }
    let y = if down {
        -Vector::Z
    } else if continue_parent {
        (child_head - bind_bone_point(gla, parent)?).normalize_or_zero()
    } else {
        rest_direction
    };
    if y.length_squared() < 0.25 {
        return None;
    }
    let flex_dir = if role == Some(Shin) {
        -forward
    } else if role == Some(Foot) {
        Vector::Z
    } else {
        forward
    };
    let mut x = y.cross(flex_dir);
    if x.length_squared() < 0.0625 {
        let alt = if role == Some(Foot) { forward } else { Vector::Z };
        x = y.cross(alt);
    }
    x = x.normalize_or_zero();
    if x.length_squared() < 0.25 {
        return None;
    }
    let z = x.cross(y).normalize_or_zero();
    let frame_world = Rotation::from_mat3(&Mat3::from_cols(x, y, z));
    let child_world = Rotation::from_rotation_arc(y, rest_direction) * frame_world;
    Some((parent_bind.inverse() * frame_world, child_bind.inverse() * child_world, ranges))
}

/// Equivalent of model.py joint i_eff: all distal body masses and their
/// rotational inertia around the joint anchor (Rapier bodies are SI-scaled).
pub(super) fn subtree_joint_inertia(
    gla: &GlaAnimation,
    child: usize,
    model_scale: f32,
    driven: &[DrivenBone],
    bodies: &RigidBodySet,
) -> f32 {
    // Blender model.py measures all subtree offsets in the REST pose,
    // never from the animation pose sampled at death.
    let Some(anchor) = bind_bone_point(gla, child) else {
        return 1.0e-6;
    };
    let to_meters = model_scale * JKA_TO_RAPIER;
    let mut moment = 0.0;
    for bone in driven {
        let mut current = Some(bone.bone_index);
        let mut distal = false;
        while let Some(index) = current {
            if index == child {
                distal = true;
                break;
            }
            current = jka_assets::skeleton::mesh_pose_parent(&gla.skeleton, index);
        }
        if !distal {
            continue;
        }
        let Some(body) = bodies.get(bone.body) else {
            continue;
        };
        let mass = body.mass();
        let Some(head) = bind_bone_point(gla, bone.bone_index) else {
            continue;
        };
        let end = bone
            .spec
            .end
            .and_then(|name| bone_index(gla, name))
            .and_then(|index| bind_bone_point(gla, index))
            .unwrap_or_else(|| if bone.spec.role == Foot { head + foot_offset(gla) } else { head });
        let rest_com = (head + end) * 0.5;
        let offset = (rest_com - anchor) * to_meters;
        let principal_inv = body.mass_properties().local_mprops.inv_principal_inertia;
        let inv_to_moment = |inv: f32| if inv > 1.0e-8 { 1.0 / inv } else { 0.0 };
        let local_inertia = (inv_to_moment(principal_inv.x)
            + inv_to_moment(principal_inv.y)
            + inv_to_moment(principal_inv.z))
            / 3.0;
        moment += mass * offset.length_squared() + local_inertia;
    }
    moment.max(1.0e-6)
}

// Smoothstep the animation strength out, upper body first. The pelvis
// itself remains free. The two hip joints carry the delayed leg drive.
pub(super) const RELEASE_MS: f32 = 140.0;
pub(super) const LEG_DELAY_MS: f32 = 70.0;

pub(super) fn animation_weight(role: Role, elapsed_ms: f32) -> f32 {
    let delay = if matches!(role, Pelvis | Thigh | Shin | Foot | Toe) { LEG_DELAY_MS } else { 0.0 };
    let t = ((elapsed_ms - delay) / RELEASE_MS).clamp(0.0, 1.0);
    1.0 - t * t * (3.0 - 2.0 * t)
}

impl SoftJoint {
    // Target the last evaluated animation in the parent's anatomical frame.
    // A relative target cannot arrest a fall or fight server translation.
    pub(super) fn sample_animation(&mut self, gla: &GlaAnimation, pose: &[Matrix3x4]) {
        let rotation = |index| posed_bone_matrix(gla, pose, index).map(|m| matrix_to_pose(&m).rotation);
        if let (Some(p), Some(c)) = (rotation(self.parent_index), rotation(self.child_index)) {
            self.animation = (p * self.frame_p).inverse() * (c * self.frame_c);
        }
    }

    pub(super) fn drive(&self, bodies: &mut RigidBodySet, qp: Rotation, qc: Rotation, weight: f32, h: f32) {
        // Implicit, critically damped angular spring. Limit the change in
        // relative speed so a discontinuous animation cannot launch a limb.
        let omega = 32.0 * weight;
        let k = self.effective_inertia * omega * omega;
        let d = self.effective_inertia * 2.0 * omega;
        let error = rotation_vector(qp * self.animation * qc.inverse());
        for axis in [qp * Vector::X, qp * Vector::Y, qp * Vector::Z] {
            let inv = joint_inverse_inertia(bodies, self, axis);
            if inv <= 1.0e-12 {
                continue;
            }
            let speed = (bodies[self.child].angvel() - bodies[self.parent].angvel()).dot(axis);
            let drag = d + h * k;
            let impulse = h * (k * error.dot(axis) - drag * speed) / (1.0 + h * drag * inv);
            let limit = 480.0 * h / inv;
            apply_joint_torque_impulse(bodies, self, axis * impulse.clamp(-limit, limit));
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Impact {
    Uniform,
    Focused,
    Redistribute,
}

impl Impact {
    pub(super) fn for_mode(mode: u8) -> Self {
        if mode == 1 {
            Self::Focused
        } else {
            Self::Uniform
        }
    }
}

impl RagdollInstance {
    pub(super) fn nearest_dynamic(
        &self,
        bodies: &RigidBodySet,
        point: Vector,
    ) -> Option<(RigidBodyHandle, Vector)> {
        self.driven
            .iter()
            .filter_map(|d| {
                let body = bodies.get(d.body)?;
                body.is_dynamic().then(|| (d.body, body.center_of_mass() - point))
            })
            .min_by(|a, b| a.1.length_squared().total_cmp(&b.1.length_squared()))
    }

    /// Split a desired change in COM velocity into a shared push and a
    /// focused hit. Return excess focus to the shared portion for light
    /// targets (hands, feet). Never assign momentum to a kinematic anchor.
    pub(super) fn impact(
        &self,
        bodies: &mut RigidBodySet,
        hit: RigidBodyHandle,
        delta: Vector,
        response: Impact,
    ) {
        let speed = delta.length();
        if !speed.is_finite() || speed < 1.0e-5 {
            return;
        }
        let dir = delta / speed;
        let total: f32 = self
            .driven
            .iter()
            .filter_map(|d| bodies.get(d.body))
            .filter(|b| b.is_dynamic())
            .map(|b| b.mass())
            .sum();
        if total <= 0.0 {
            return;
        }
        let focus = if response != Impact::Uniform {
            0.35_f32.min(16.0 * bodies[hit].mass() / (total * speed))
        } else {
            0.0
        };
        let shared = if response == Impact::Redistribute { -focus } else { 1.0 - focus };
        for driven in &self.driven {
            let Some(body) = bodies.get_mut(driven.body) else {
                continue;
            };
            if !body.is_dynamic() {
                continue;
            }
            let share = body.mass() * shared + if driven.body == hit { total * focus } else { 0.0 };
            body.apply_impulse(delta * share, true);
            if response == Impact::Uniform {
                continue;
            }
            let sign = match driven.spec.role {
                UpperArm => 1.0,
                Thigh => -1.0,
                _ => continue,
            };
            // The body origin is at the proximal end of the capsule.
            // Vary the two sides deterministically, including during replay.
            let limb = (body.center_of_mass() - body.translation()).normalize_or_zero();
            let variation = 0.85 + (driven.bone_index.wrapping_mul(37) % 31) as f32 * 0.01;
            let kick = limb.cross(dir) * (sign * variation * (speed * 1.5).min(6.0));
            body.set_angvel(body.angvel() + kick, true);
        }
    }
}

impl RagdollWorld {
    pub(crate) fn has_corpse(&self, entity: u16) -> bool {
        self.instances.get(&entity).is_some_and(|i| i.kind == RagdollKind::Corpse)
    }

    /// At death the server trajectory already owns linear carry-through.
    /// Redistribute some of it into relative motion without adding any net
    /// velocity. This also keeps a grounded handoff at rest on average.
    pub(crate) fn death_impact(
        &mut self,
        entity: u16,
        origin: [f32; 3],
        direction: [f32; 3],
        explosive: bool,
    ) {
        let enabled = if explosive { self.config.explosion_impulses } else { self.config.weapon_impulses };
        if !enabled || self.config.joint_model != 1 || !self.has_corpse(entity) {
            return;
        }
        let instance = &self.instances[&entity];
        let point = Vector::from_array(origin) * JKA_TO_RAPIER;
        let Some((hit, offset)) = instance.nearest_dynamic(&self.bodies, point) else {
            return;
        };
        // Reject stale contacts after a teleport or entity slot reuse.
        if !offset.is_finite() || offset.length() > 32.0 * JKA_TO_RAPIER * instance.model_scale {
            return;
        }
        let dir = Vector::from_array(direction).try_normalize().unwrap_or_else(|| offset.normalize_or_zero());
        let delta = dir * if explosive { 4.0 } else { 2.5 };
        instance.impact(&mut self.bodies, hit, delta, Impact::Redistribute);
    }

    pub(crate) fn living_impact(&mut self, entity: u16, origin: [f32; 3], delta: [f32; 3]) {
        if self.config.joint_model != 1 {
            return;
        }
        let Some(instance) = self.instances.get(&entity) else {
            return;
        };
        if instance.kind != RagdollKind::Impulse {
            return;
        }
        let point = Vector::from_array(origin) * JKA_TO_RAPIER;
        let Some((hit, _)) = instance.nearest_dynamic(&self.bodies, point) else {
            return;
        };
        let velocity = Vector::from_array(delta) * JKA_TO_RAPIER;
        instance.impact(&mut self.bodies, hit, velocity.clamp_length_max(12.0), Impact::Focused);
    }

    /// Only existing corpses react to local missile FX. A living target
    /// must still pass the presenter's authoritative knockback checks.
    pub(crate) fn corpse_impact(&mut self, origin: [f32; 3], direction: [f32; 3], explosive: bool) {
        if self.config.joint_model != 1
            || !self.active()
            || !(if explosive { self.config.explosion_impulses } else { self.config.weapon_impulses })
            || !origin.iter().chain(&direction).all(|v| v.is_finite())
        {
            return;
        }
        let point = Vector::from_array(origin) * JKA_TO_RAPIER;
        for instance in self.instances.values() {
            if instance.kind != RagdollKind::Corpse {
                continue;
            }
            let Some((hit, offset)) = instance.nearest_dynamic(&self.bodies, point) else {
                continue;
            };
            let distance = offset.length();
            let delta = if explosive && distance < EXPLOSION_RADIUS {
                (offset + Vector::Z * 0.5).normalize_or_zero()
                    * (EXPLOSION_IMPULSE_SPEED * (1.0 - distance / EXPLOSION_RADIUS))
            } else if !explosive && distance < 14.0 * JKA_TO_RAPIER {
                let dir = Vector::from_array(direction).normalize_or_zero();
                (if dir == Vector::ZERO { offset.normalize_or_zero() } else { dir }) * 2.5
            } else {
                continue;
            };
            // An impact on a wall should not move a body on the other side.
            // Cast from the body to avoid starting inside the impact surface.
            if distance > 0.01 {
                let ray = Ray::new(point + offset, -offset / distance);
                if self.clear_distance(&ray, distance) < distance - 0.01 {
                    continue;
                }
            }
            instance.impact(&mut self.bodies, hit, delta, Impact::Focused);
        }
    }
}
