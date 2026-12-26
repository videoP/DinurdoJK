//! Console-driven local ragdoll tools. The test model never enters the
//! entity list, animation runtimes, weapon presentation or event stream.
use super::*;

impl PlayerPresenter {
    pub fn ragdoll_command(
        &mut self,
        args: &[&str],
        eye: [f32; 3],
        forward: [f32; 3],
    ) -> Result<String, String> {
        let value = |default: f32, min: f32, max: f32| -> Result<f32, String> {
            let Some(word) = args.get(1) else {
                return Ok(default);
            };
            word.parse::<f32>()
                .ok()
                .filter(|v| (min..=max).contains(v))
                .ok_or_else(|| format!("Expected a number from {min} to {max}"))
        };
        match args {
            ["spawn"] | ["spawn", _] => {
                let height = value(0.0, 0.0, 512.0)?;
                let model = self.load_model(&crate::cgame::ClientInfo::solo_model("kyle"))?;
                let (first, last, _) = self
                    .profile_preview_animation_span("BOTH_STAND1")
                    .ok_or("Missing humanoid stand animation")?;
                let gla = &model.animation_gla;
                let mut animator = Ghoul2Animator::new(gla);
                animator.set_bone_anim(
                    gla,
                    "model_root",
                    first,
                    last,
                    BONE_ANIM_OVERRIDE_FREEZE,
                    1.0,
                    0,
                    None,
                    0,
                )?;
                let pose = model.bind_animation_pose(animator.evaluate_pose_openjk_root(gla, 0)?)?;
                let yaw = forward[1].atan2(forward[0]).to_degrees() + 180.0;
                self.ragdolls.spawn_test_body(
                    &model.key,
                    &model.gla,
                    &pose,
                    angles_to_axis([0.0, yaw, 0.0]),
                    eye,
                    forward,
                    height,
                )?;
                self.test_body_model = Some(model);
                Ok(format!("Spawned local body with joint model {}", self.ragdolls.config().joint_model))
            }
            ["clear"] => {
                self.ragdolls.clear_test_body();
                self.test_body_model = None;
                Ok("Cleared local test body".into())
            }
            ["hit"] | ["hit", _] => self.ragdolls.interact(eye, forward, Some(value(128.0, 1.0, 480.0)?)),
            ["grab"] => self.ragdolls.interact(eye, forward, None),
            ["drop"] => {
                self.ragdolls.release_grab();
                Ok("Released grab".into())
            }
            _ => Err("ragdoll spawn [height] | hit [speed] | grab | drop | clear | check".into()),
        }
    }

    pub fn update_ragdoll_grab(&mut self, view: Option<Ghoul2PresentationView>) {
        if let Some(view) = view {
            self.ragdolls.update_grab(view.jka_position(), crate::scene::jka_position(view.camera_forward()));
        } else {
            self.ragdolls.release_grab();
        }
    }

    pub fn present_test_body(&mut self) -> Vec<DynamicModelSurface> {
        let Some(model) = self.test_body_model.as_ref() else {
            return Vec::new();
        };
        let Some((pose, axis, origin, light)) = self.ragdolls.test_body_pose(&model.gla) else {
            self.test_body_model = None;
            return Vec::new();
        };
        let model = Arc::clone(model);
        match self.render_glm_surfaces_tinted_selected(
            1023,
            "local_ragdoll",
            &model.glm,
            &model.gla,
            &model.surfaces,
            None,
            &pose,
            0,
            axis,
            origin,
            [1.0; 4],
            [1.0; 3],
            None,
            true,
            None,
            true,
        ) {
            Ok(mut draws) => {
                for draw in &mut draws {
                    draw.lighting_origin = Some(light);
                    if let Some(rt) = &mut draw.rt_skinned_key {
                        *rt = Arc::from(format!("{rt}#local_ragdoll"));
                    }
                }
                draws
            }
            Err(error) => {
                eprintln!("Local ragdoll draw failed: {error}");
                self.ragdolls.clear_test_body();
                self.test_body_model = None;
                Vec::new()
            }
        }
    }
}
