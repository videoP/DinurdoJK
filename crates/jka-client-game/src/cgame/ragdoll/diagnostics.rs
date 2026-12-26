//! Repeatable, asset-independent drop and impact scenarios. These use their
//! own floor and fixed ticks, so a check cannot perturb the live simulation.
use super::*;
use jka_assets::skeleton::{humanoid_reference, HumanoidRig};

fn scenario(rig: HumanoidRig, mode: u8, hz: u32) -> Result<RagdollWorld, String> {
    let mut world = RagdollWorld::new();
    world.enable_fixed_reference();
    world.set_config(RagdollConfig {
        enabled: true,
        physics_enabled: true,
        hz,
        joint_model: mode,
        lifetime_seconds: 0.0,
        ..RagdollConfig::default()
    });
    world.set_map_mesh(&PhysicsMapMesh::from_jka_mesh(
        vec![[-512., -512., 0.], [512., -512., 0.], [512., 512., 0.], [-512., 512., 0.]],
        vec![[0, 1, 2], [0, 2, 3]],
    )?)?;
    let gla = humanoid_reference(rig);
    let identity = [[1., 0., 0., 0.], [0., 1., 0., 0.], [0., 0., 1., 0.]];
    world.begin_reference_tick(0);
    world.spawn_test_body(
        "reference",
        &gla,
        &vec![identity; gla.skeleton.len()],
        [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]],
        [-96., 0., 112.],
        [1., 0., 0.],
        0.,
    )?;
    Ok(world)
}

fn velocity(world: &RagdollWorld) -> Vector {
    let mut mass = 0.0;
    let mut momentum = Vector::ZERO;
    for d in &world.instances[&TEST_BODY].driven {
        let b = &world.bodies[d.body];
        mass += b.mass();
        momentum += b.mass() * b.linvel();
    }
    momentum / mass
}

/// These reference skeletons face -Y in their bind pose. Check the
/// actual assembled frames against that independent anatomical landmark.
fn check_anatomy(world: &RagdollWorld) -> Result<(), String> {
    let instance = &world.instances[&TEST_BODY];
    let mut checked = 0;
    for d in &instance.driven {
        let body = &world.bodies[d.body];
        match d.spec.role {
            Role::Foot => {
                let toe = body.center_of_mass() - body.translation();
                if !(toe.y < 0.0 && toe.z < 0.0) {
                    return Err(format!("{} points away from toes", d.spec.name));
                }
            }
            Role::Forearm | Role::Shin | Role::Thigh | Role::UpperArm => {
                let joint = instance
                    .soft_joints
                    .iter()
                    .find(|joint| joint.child == d.body)
                    .ok_or_else(|| format!("Missing joint for {}", d.spec.name))?;
                let parent_frame = *world.bodies[joint.parent].rotation() * joint.frame_p;
                // +X flexion moves a straight +Y link toward frame +Z.
                let flex = parent_frame * Vector::Z;
                let expected = if d.spec.role == Role::Shin { Vector::Y } else { -Vector::Y };
                if !(flex.dot(expected) > 0.75) {
                    return Err(format!("Reversed flexion at {}", d.spec.name));
                }
            }
            _ => continue,
        }
        checked += 1;
    }
    if checked != 10 {
        return Err(format!("Expected 10 limb checks, got {checked}"));
    }
    Ok(())
}

fn check_death_hit(rig: HumanoidRig, hz: u32) -> Result<(), String> {
    let mut world = scenario(rig, 1, hz)?;
    let hand = world.instances[&TEST_BODY]
        .driven
        .iter()
        .find(|d| d.spec.name == "rhand")
        .ok_or("Missing hand")?
        .body;
    let contact = world.bodies[hand].center_of_mass() * RAPIER_TO_JKA;
    let before = velocity(&world);
    world.death_impact(TEST_BODY, contact.to_array(), Vector::X.to_array(), false);
    let kick = world.bodies[hand].linvel().x;
    if !velocity(&world).abs_diff_eq(before, 0.001) || !(0.0 < kick && kick <= 16.001) {
        return Err("Death hit lost focus or changed total momentum".into());
    }
    Ok(())
}

fn run_drop(rig: HumanoidRig, mode: u8, hz: u32) -> Result<String, String> {
    let mut world = scenario(rig, mode, hz)?;
    if mode == 1 {
        check_anatomy(&world)?;
        check_death_hit(rig, hz)?;
    }
    let instance = &world.instances[&TEST_BODY];
    if instance.driven.len() != world.impulse_joints.len() + 1
        || (mode == 1 && instance.soft_joints.is_empty())
    {
        return Err("Incomplete articulation".into());
    }
    let chest = instance.driven.iter().find(|d| d.spec.name == "thoracic").ok_or("Missing chest")?.body;
    let start = world.bodies[chest].center_of_mass().z;
    let mut worst_gap = 0.0_f32;
    let mut lowest = f32::INFINITY;
    let mut peak_spin = 0.0_f32;
    let mut late_speed_sq = 0.0_f32;
    for tick in 1..=2 * hz {
        if tick == hz / 4 {
            if start - world.bodies[chest].center_of_mass().z < 0.2 {
                return Err("Body failed to fall".into());
            }
            let before = velocity(&world);
            let delta = Vector::X * 4.0;
            world.instances[&TEST_BODY].impact(&mut world.bodies, chest, delta, Impact::for_mode(mode));
            if !(velocity(&world) - before).abs_diff_eq(delta, 0.001) {
                return Err("Impact changed total linear momentum incorrectly".into());
            }
        }
        world.begin_reference_tick((tick * 1000 / hz) as i32);
        let mut max_speed = 0.0_f32;
        for d in &world.instances[&TEST_BODY].driven {
            let b = &world.bodies[d.body];
            if !b.translation().is_finite()
                || !b.rotation().is_finite()
                || !b.linvel().is_finite()
                || !b.angvel().is_finite()
            {
                return Err(format!("Nonfinite {} at tick {tick}", d.spec.name));
            }
            peak_spin = peak_spin.max(b.angvel().length());
            max_speed = max_speed.max(b.linvel().length() * RAPIER_TO_JKA);
            for &collider in b.colliders() {
                lowest = lowest.min(world.colliders[collider].compute_aabb().mins.z * RAPIER_TO_JKA);
            }
        }
        if tick > 2 * hz - hz / 2 {
            late_speed_sq += max_speed * max_speed;
        }
        for (_, joint) in world.impulse_joints.iter() {
            let anchor = |handle: RigidBodyHandle, local: Vector| {
                let b = &world.bodies[handle];
                b.translation() + *b.rotation() * local
            };
            let a = anchor(joint.body1(), joint.data.local_anchor1());
            let b = anchor(joint.body2(), joint.data.local_anchor2());
            worst_gap = worst_gap.max(a.distance(b) * RAPIER_TO_JKA);
        }
    }
    let residual = (late_speed_sq / (hz / 2) as f32).sqrt();
    let metrics = format!("gap {worst_gap:.2} u, floor min {lowest:.2} u, peak spin {peak_spin:.1} rad/s, late RMS {residual:.1} u/s");
    // Broad safety bounds in JKA units. Spin and residual motion are
    // comparison metrics, not a universal threshold for natural motion.
    if worst_gap > 4.0 || !(-4.0..=1.0).contains(&lowest) {
        Err(metrics)
    } else {
        Ok(metrics)
    }
}

pub fn ragdoll_checks(hz: u32) -> Vec<String> {
    if !matches!(hz, 30 | 60 | 120 | 240) {
        return vec!["ragdoll check [30|60|120|240]".into()];
    }
    let mut reports = Vec::new();
    for rig in [HumanoidRig::Jka53, HumanoidRig::Jk2_72] {
        for mode in [0, 1] {
            let result = match run_drop(rig, mode, hz) {
                Ok(metrics) => format!("PASS {metrics}"),
                Err(error) => format!("FAIL {error}"),
            };
            reports.push(format!("{rig:?} mode {mode} {hz} Hz {result}"));
        }
    }
    reports
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn release_curve_is_staggered_and_ends_at_zero() {
        assert_eq!(animation_weight(Role::Spine, 0.0), 1.0);
        assert_eq!(animation_weight(Role::Spine, LEG_DELAY_MS), 0.5);
        assert_eq!(animation_weight(Role::Thigh, LEG_DELAY_MS), 1.0);
        assert_eq!(animation_weight(Role::Spine, RELEASE_MS), 0.0);
        assert_eq!(animation_weight(Role::Shin, RELEASE_MS + LEG_DELAY_MS), 0.0);
    }

    #[test]
    fn focused_hit_caps_light_links_and_kicks_arms_opposite_legs() {
        let mut world = scenario(HumanoidRig::Jka53, 1, 60).unwrap();
        let instance = &world.instances[&TEST_BODY];
        let hand = instance.driven.iter().find(|d| d.spec.name == "rhand").unwrap().body;
        let delta = Vector::new(4., 2., 1.);
        instance.impact(&mut world.bodies, hand, delta, Impact::Focused);
        assert!(velocity(&world).abs_diff_eq(delta, 0.001));
        assert!(world.bodies[hand].linvel().length() <= delta.length() + 16.001);
        for d in &instance.driven {
            let b = &world.bodies[d.body];
            let along = b.angvel().cross(b.center_of_mass() - b.translation()).dot(delta);
            match d.spec.role {
                Role::UpperArm => assert!(along > 0.0),
                Role::Thigh => assert!(along < 0.0),
                _ => {}
            }
        }
    }

    #[test]
    fn local_grab_survives_visibility_and_releases_on_removal() {
        let mut world = scenario(HumanoidRig::Jka53, 1, 60).unwrap();
        world.retain_visible(&HashSet::new());
        let root = world.instances[&TEST_BODY].driven[0].body;
        let target = world.bodies[root].center_of_mass() * RAPIER_TO_JKA;
        let eye = target - Vector::X * 96.0;
        world.interact(eye.to_array(), Vector::X.to_array(), None).unwrap();
        let held = world.grab.unwrap().body;
        world.step_grab(1.0 / 60.0);
        assert!(world.bodies[held].linvel().length() > 0.0);
        world.clear_test_body();
        assert!(world.grab.is_none());
        assert!(world.bodies.is_empty() && world.impulse_joints.is_empty());
    }

    #[test]
    fn drop_and_impact_stay_connected_on_both_skeletons() {
        for rig in [HumanoidRig::Jka53, HumanoidRig::Jk2_72] {
            for mode in [0, 1] {
                run_drop(rig, mode, 60).unwrap();
            }
        }
    }
}
