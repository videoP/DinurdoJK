//! Local-only test body and camera interaction. No snapshot entity or input command.
use super::*;

// Between the protocol entity range and the dynamic-cut key range.
pub(super) const TEST_BODY: u16 = CUT_PIECE_KEY_BASE - 1;

#[derive(Clone, Copy)]
pub(super) struct Grab {
    pub(super) body: RigidBodyHandle,
    target: Vector,
}

fn view_ray(eye: [f32; 3], forward: [f32; 3]) -> Option<Ray> {
    let origin = Vector::from_array(eye) * JKA_TO_RAPIER;
    let dir = Vector::from_array(forward).try_normalize()?;
    origin.is_finite().then(|| Ray::new(origin, dir))
}

impl RagdollWorld {
    pub(super) fn clear_distance(&self, ray: &Ray, range: f32) -> f32 {
        let query = self.broad_phase.as_query_pipeline(
            self.narrow_phase.query_dispatcher(),
            &self.bodies,
            &self.colliders,
            QueryFilter::only_fixed(),
        );
        query.cast_ray(ray, range, true).map_or(range, |(_, t)| t)
    }

    pub(crate) fn spawn_test_body(
        &mut self,
        key: &str,
        gla: &GlaAnimation,
        pose: &[Matrix3x4],
        axis: [[f32; 3]; 3],
        eye: [f32; 3],
        forward: [f32; 3],
        height: f32,
    ) -> Result<(), String> {
        if !self.active() || self.config.max_ragdolls == 0 {
            return Err(
                "Enable r_physics and r_ragdolls with a positive budget and wait for map collision".into()
            );
        }
        if !self.instances.contains_key(&TEST_BODY)
            && self.corpse_instance_count() >= self.config.max_ragdolls as usize
        {
            return Err("Ragdoll budget is full".into());
        }
        let ray = view_ray(eye, forward).ok_or("Invalid camera")?;
        let offset = ray.dir * 96.0 + Vector::Z * height;
        let range = offset.length() * JKA_TO_RAPIER;
        let path = Ray::new(ray.origin, offset.try_normalize().ok_or("Invalid spawn offset")?);
        if self.clear_distance(&path, range + 0.25) < range + 0.25 {
            return Err("Aim at open space to spawn a body".into());
        }
        let origin = (Vector::from_array(eye) + offset).to_array();
        let instance = self.spawn_instance(
            key,
            gla,
            pose,
            axis,
            origin,
            1.0,
            CorpseGeneration { client_num: -1, body_queue_time: 0 },
            RagdollKind::Corpse,
            Vector::ZERO,
            self.last_time.unwrap_or(0),
        )?;
        if instance.driven.len() < 5 {
            for d in instance.driven {
                self.remove_body(d.body);
            }
            return Err("Model lacks a humanoid rig".into());
        }
        self.remove_instance(TEST_BODY);
        self.instances.insert(TEST_BODY, instance);
        Ok(())
    }

    pub(crate) fn clear_test_body(&mut self) {
        self.remove_instance(TEST_BODY);
    }

    pub(crate) fn test_body_pose(
        &self,
        gla: &GlaAnimation,
    ) -> Option<(Vec<Matrix3x4>, [[f32; 3]; 3], [f32; 3], [f32; 3])> {
        let instance = self.instances.get(&TEST_BODY)?;
        let frame = &instance.last_frame;
        let mut pose = vec![[[0.0; 4]; 3]; instance.spawn_pose.len()];
        if !self.solve_pose(TEST_BODY, gla, &inverse_affine(frame)?, &mut pose) {
            return None;
        }
        let axis = std::array::from_fn(|i| [frame[0][i], frame[1][i], frame[2][i]]);
        let light = self.bodies[instance.driven.first()?.body].center_of_mass() * RAPIER_TO_JKA;
        Some((pose, axis, instance.last_authoritative_origin, light.to_array()))
    }

    fn pick_corpse(&self, ray: &Ray) -> Option<(u16, DrivenBone)> {
        let mut range = self.clear_distance(ray, 192.0 * JKA_TO_RAPIER);
        let mut picked = None;
        for (&key, instance) in &self.instances {
            if instance.kind != RagdollKind::Corpse {
                continue;
            }
            for driven in &instance.driven {
                let Some(body) = self.bodies.get(driven.body) else {
                    continue;
                };
                if !body.is_dynamic() {
                    continue;
                }
                for &handle in body.colliders() {
                    let collider = &self.colliders[handle];
                    if let Some(t) = collider.shape().cast_ray(collider.position(), ray, range, true) {
                        range = t;
                        picked = Some((key, *driven));
                    }
                }
            }
        }
        picked
    }

    pub(crate) fn interact(
        &mut self,
        eye: [f32; 3],
        forward: [f32; 3],
        hit_speed: Option<f32>,
    ) -> Result<String, String> {
        let ray = view_ray(eye, forward).ok_or("Invalid camera")?;
        let (key, driven) = self.pick_corpse(&ray).ok_or("Aim at a nearby simulated corpse")?;
        let name = driven.spec.name;
        if let Some(speed) = hit_speed {
            self.instances[&key].impact(
                &mut self.bodies,
                driven.body,
                ray.dir * (speed * JKA_TO_RAPIER),
                Impact::for_mode(self.config.joint_model),
            );
            Ok(format!("Hit {name} at {speed} units/s"))
        } else {
            self.grab = Some(Grab { body: driven.body, target: self.bodies[driven.body].center_of_mass() });
            self.update_grab(eye, forward);
            if self.grab.is_none() {
                return Err("Too close to the wall to hold a body".into());
            }
            Ok(format!("Holding {name}. Use ragdoll drop to release"))
        }
    }

    pub(crate) fn release_grab(&mut self) {
        self.grab = None;
    }

    pub(crate) fn update_grab(&mut self, eye: [f32; 3], forward: [f32; 3]) {
        if self.grab.is_none() {
            return;
        }
        let Some(ray) = view_ray(eye, forward) else {
            self.release_grab();
            return;
        };
        let distance = self.clear_distance(&ray, 80.0 * JKA_TO_RAPIER);
        if distance < 24.0 * JKA_TO_RAPIER {
            self.release_grab();
            return;
        }
        if let Some(grab) = &mut self.grab {
            grab.target = ray.origin + ray.dir * (distance - 8.0 * JKA_TO_RAPIER);
        }
    }

    pub(super) fn step_grab(&mut self, h: f32) {
        let Some(grab) = self.grab else {
            return;
        };
        let Some(body) = self.bodies.get_mut(grab.body) else {
            self.release_grab();
            return;
        };
        let offset = grab.target - body.center_of_mass();
        if !body.is_dynamic() || offset.length() > 160.0 * JKA_TO_RAPIER {
            self.release_grab();
            return;
        }
        // A bounded velocity servo at the picked link's COM. Light limbs
        // can drag along the floor, stronger torso links can lift the body.
        let desired = (offset * 16.0).clamp_length_max(14.0);
        let acceleration = ((desired - body.linvel()) * 32.0).clamp_length_max(240.0);
        body.apply_impulse(acceleration * (h * body.mass()), true);
    }
}
