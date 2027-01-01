//! Vehicles.
use crate::cgame::player_presenter::{
    angles_to_axis, ghoul2_entity_radius, ghoul2_lod_for_view, ghoul2_model_scale,
    ghoul2_render_origin, ghoul2_render_transform, is_asset_pending, record_pose_eval,
    resolve_vehicle_model_request, model_bolt_matrix_timed, transform_jka_model_point,
    Arc, ClientGameState, DynamicModelSurface, Ghoul2Animator,
    Ghoul2PresentationView, Instant, PlayerPresenter, PresentedEntity, VehicleSnap,
    ViewerAnimDebug,
};

use crate::cgame::player_animation::PlayerAnimationState;
use jka_assets::animation::AnimationSet;
use jka_assets::ghoul2::GlaAnimation;

// PlayerAnimationState::update uses the clientInfo fields only for saber
// transition overrides. CLASS_VEHICLE model_root animations do not have any;
// keep the inert value initialized once instead of allocating model strings
// for every mounted animal on every rendered frame.
static VEHICLE_ANIMATION_INFO: std::sync::OnceLock<crate::cgame::ClientInfo> =
    std::sync::OnceLock::new();

pub(in crate::cgame::player_presenter) struct VehicleAnimationRuntime {
    model_request: String,
    animation: PlayerAnimationState,
    // Print an incompatible animation once per state change, not every frame.
    last_rejected_animation: Option<String>,
    pod: PodVisualState,
}

/// Presentation-only state: never read by Pmove or written to playerState.
#[derive(Default)]
struct PodVisualState {
    sample: Option<(i32, f32, f32)>,
    turn: f32,
    accel: f32,
    brake: f32,
    springs: [[f32; 2]; 4],
}
fn pod_spring(state: &mut [f32; 2], target: f32, omega: f32, damping: f32, dt: f32) {
    let steps = (dt * 120.0).ceil().max(1.0) as usize;
    let h = dt / steps as f32;
    for _ in 0..steps {
        state[1] += ((target - state[0]) * omega * omega - 2.0 * damping * omega * state[1]) * h;
        state[0] += state[1] * h;
    }
}
impl PodVisualState {
    fn pose(&mut self, animator: &mut Ghoul2Animator, gla: &GlaAnimation,
        pod: &jka_assets::vehicle::PodracerDefinition, entity: &PresentedEntity, now: i32,
    ) -> Result<(), String> {
        let speed = entity.state.field_f32("speed").unwrap_or(0.0);
        let yaw = entity.angles[1];
        let top = pod.top_speed(entity.state.field_i32("iModelScale").unwrap_or(0));
        if let Some((time, old_yaw, old_speed)) = self.sample {
            let ms = now.saturating_sub(time);
            if ms > 0 && ms <= 500 {
                let dt = ms as f32 * 0.001;
                let delta = (yaw - old_yaw + 180.0).rem_euclid(360.0) - 180.0;
                let turn = (delta / dt / pod.max_turn_rate()).clamp(-1.0, 1.0);
                let accel = ((speed - old_speed) / dt / (top * 0.25)).clamp(-1.0, 1.0);
                let blend = 1.0 - (-dt * 10.0).exp();
                self.turn += (turn - self.turn) * blend;
                self.accel += (accel - self.accel) * blend;
                self.brake += ((-accel).clamp(0.0, 1.0) - self.brake) * (1.0 - (-dt / 0.2).exp());
                let bank = entity.angles[2].to_radians().cos().max(0.0);
                let nose = self.accel.clamp(-0.4, 1.0) * 7.0 + self.turn.abs() * 1.5;
                for (spring, (target, omega, damping)) in self.springs.iter_mut().zip([
                    (self.turn * 2.0, 13.0, 0.35), (-nose * 0.18, 17.0, 0.45),
                    (self.turn * 3.5 * bank, 10.0, 0.75), (self.accel * 6.0, 11.0, 0.4),
                ]) { pod_spring(spring, target, omega, damping, dt.min(0.05)); }
            } else if ms < 0 || ms > 500 {
                *self = Self::default();
            }
        }
        self.sample = Some((now, yaw, speed));
        let frac = (speed.abs() / top).clamp(0.0, 1.0);
        let turn = self.turn;
        let nose = self.accel.clamp(-0.4, 1.0) * 7.0 + turn.abs() * 1.5;
        let phase = now as f32 * 0.004;
        let shudder = now as f32 * 0.043;
        let orbit = -48.0 * entity.angles[2].to_radians().sin();
        let mut bone = |name: &str, angles| {
            if Ghoul2Animator::bone_index(gla, name).is_some() {
                animator.set_bone_angles_postmult(gla, name, angles,
                    jka_movement::G2_POSITIVE_X, jka_movement::G2_NEGATIVE_Y,
                    jka_movement::G2_NEGATIVE_Z)?;
            }
            Ok::<(), String>(())
        };
        for (side, sign, offset) in [("l", -1.0f32, 0.0f32), ("r", 1.0, 1.7)] {
            let wobble = frac * (1.2 * (phase + offset).sin() + 0.6 * (shudder + offset).sin());
            bone(&format!("engine_{side}"), [-turn * 20.0, turn * 3.0 + wobble, -nose])?;
            bone(&format!("engine_arm_{side}"), [self.springs[0][0], 0.0, self.springs[1][0] - sign * orbit])?;
            bone(&format!("engine_surge_{side}"), [0.0, 0.0, self.springs[3][0] * 0.5])?;
            let fins = pod.fins(side == "l");
            for fin in 0..fins {
                let angle = pod.fin_bloom_deg * (sign * turn).max(0.0);
                bone(&format!("fin_{side}{fin}"), [angle, 0.0, 0.0])?;
            }
            bone(&format!("airbrake_{side}"), [sign * 40.0 * self.brake, 0.0, 0.0])?;
        }
        bone("cockpit", [self.springs[2][0], 0.0, 0.0])?;
        Ok(())
    }
}

/// Ghoul2's valid frame indices come from the actual referenced GLA, not from
/// humanoid animation.cfg or the network animation index. TaystJK's vehicle
/// model still draws when `G2_SetBoneAnim` cannot install an invalid override.
/// Check *before* mutating the live lerp state so one bad entry cannot stop
/// the vehicle, muzzle attachments and pilot attachment from rendering.
fn incompatible_vehicle_animation(
    animations: &AnimationSet,
    gla: &GlaAnimation,
    legs_anim: i32,
    force_frame: i32,
) -> Option<String> {
    if force_frame != 0 {
        if force_frame < 0 || (force_frame as usize) >= gla.num_frames {
            return Some(format!("forceFrame={force_frame} outside GLA frames={}", gla.num_frames));
        }
        return None;
    }
    let Some(anim) = animations.get(legs_anim) else {
        return Some(format!("legsAnim={legs_anim} absent from animation table"));
    };
    // Non-humanoid 0/0 entries are intentional no-ops in CG_SetLerpFrameAnimation.
    if anim.first_frame == 0 && anim.num_frames == 0 {
        return None;
    }
    let first = usize::from(anim.first_frame);
    let end = first + usize::from(anim.num_frames);
    if end > gla.num_frames {
        return Some(format!(
            "legsAnim={legs_anim} range={first}..{end} outside GLA frames={}",
            gla.num_frames
        ));
    }
    if Ghoul2Animator::bone_index(gla, "model_root").is_none() {
        return Some(format!("legsAnim={legs_anim}: model_root bone missing"));
    }
    None
}

/// q_math.c vectoangles.
fn vectoangles(value: [f32; 3]) -> [f32; 3] {
    let (yaw, pitch);
    if value[1] == 0.0 && value[0] == 0.0 {
        yaw = 0.0;
        pitch = if value[2] > 0.0 { 90.0 } else { 270.0 };
    } else {
        let mut y = if value[0] != 0.0 {
            value[1].atan2(value[0]).to_degrees()
        } else if value[1] > 0.0 {
            90.0
        } else {
            270.0
        };
        if y < 0.0 {
            y += 360.0;
        }
        yaw = y;
        let forward = (value[0] * value[0] + value[1] * value[1]).sqrt();
        let mut p = value[2].atan2(forward).to_degrees();
        if p < 0.0 {
            p += 360.0;
        }
        pitch = p;
    }
    [-pitch, yaw, 0.0]
}

/// G2API_GetBoltMatrix's world bolt for a model-space bolt `bolt`
/// (G2_GetBoltMatrixLow): translation scaled, rows normalized,
/// `worldMatrix(angles, origin) * bolt * Create_Matrix({0, 270, 0})`.
/// Returns CG_VehicleAttachDroidUnit's origin and angles.
fn g2_world_bolt_transform(
    bolt: &[[f32; 4]; 3],
    angles: [f32; 3],
    origin: [f32; 3],
    scale: f32,
) -> ([f32; 3], [f32; 3]) {
    let axis = angles_to_axis(angles); // forward, left, up: Create_Matrix columns
    let mut rows = [[0.0f32; 3]; 3];
    for (row, source) in rows.iter_mut().zip(bolt) {
        let length = (source[0] * source[0] + source[1] * source[1] + source[2] * source[2]).sqrt();
        if length > 0.0 {
            *row = [source[0] / length, source[1] / length, source[2] / length];
        }
    }
    // Column j of worldMatrix * bolt.
    let world_column = |j: usize| -> [f32; 3] {
        std::array::from_fn(|i| (0..3).map(|k| axis[k][i] * rows[k][j]).sum())
    };
    let world_origin: [f32; 3] = std::array::from_fn(|i| {
        origin[i] + (0..3).map(|k| axis[k][i] * bolt[k][3] * scale).sum::<f32>()
    });
    // The 270 degree post-rotation maps POSITIVE_X to -column1 and
    // NEGATIVE_Y to -column0 of worldMatrix * bolt.
    let positive_x = world_column(1).map(|v| -v);
    let negative_y = world_column(0).map(|v| -v);
    let mut droid_angles = vectoangles(positive_x);
    droid_angles[2] = vectoangles(negative_y)[0];
    (world_origin, droid_angles)
}

/// TaystJK `CG_G2PlayerAngles` (cg_players.c) for non-humanoid Ghoul2.
///
/// The network lerpAngles are NOT the model's world rotation for most
/// vehicles: only fighters use full pitch/yaw/roll; speeders and walkers
/// preserve roll but discard pitch; animals and all other types use yaw only.
/// This applies just as much to unoccupied vehicles as to mounted ones.
pub(super) fn vehicle_render_angles(lerp_angles: [f32; 3], vehicle_type: Option<&str>) -> [f32; 3] {
    match vehicle_type {
        Some(kind) if kind.eq_ignore_ascii_case("VH_FIGHTER") => lerp_angles,
        Some(kind) if kind.eq_ignore_ascii_case("VH_SPEEDER")
            || kind.eq_ignore_ascii_case("VH_WALKER") =>
        {
            [0.0, lerp_angles[1], lerp_angles[2]]
        }
        _ => [0.0, lerp_angles[1], 0.0],
    }
}

/// Exact TaystJK `BG_G2ATSTAngles` (bg_pmove.c): walkers retain yaw/roll
/// on the model axis, while the incoming pitch is applied to `thoracic`.
/// `CG_G2PlayerAngles` calls this before reconstructing the Ghoul2 pose.
///
/// G2_SetBoneAngles returns false when an optional bone is absent. Mirror
/// that behavior rather than rejecting custom walker GLAs without `thoracic`.
fn apply_walker_thoracic_pitch(
    animator: &mut Ghoul2Animator,
    gla: &GlaAnimation,
    lerp_angles: [f32; 3],
) -> Result<(), String> {
    if Ghoul2Animator::bone_index(gla, "thoracic").is_some() {
        animator.set_bone_angles_postmult(
            gla,
            "thoracic",
            [lerp_angles[0], 0.0, 0.0],
            jka_movement::G2_POSITIVE_X,
            jka_movement::G2_NEGATIVE_Y,
            jka_movement::G2_NEGATIVE_Z,
        )?;
    }
    Ok(())
}

impl PlayerPresenter {
    /// OpenJK-compatible Ghoul2 vehicle and animated model_root presentation.
    /// Non-animation vehicle FX and prediction remain separate systems. Vehicle NPCs may send a
    /// `$name` through CS_MODELS/modelindex; resolve that through the winning
    /// ext_data/vehicles definition before registering the Ghoul2 model/skin.
    /// Genuine registration failures still use stock swoop as a visible fallback.
    pub(in crate::cgame::player_presenter) fn present_vehicle_static(
        &mut self,
        entity: &PresentedEntity,
        game: &ClientGameState,
        current_time: i32,
        view: Option<Ghoul2PresentationView>,
    ) -> Result<Vec<DynamicModelSurface>, String> {
        let model_index = entity.state.field_i32("modelindex").unwrap_or(0);
        let requested = game
            .model_qpath(model_index)
            .ok_or_else(|| format!("vehicle modelindex {model_index} has no CS_MODELS entry"))?;
        let resolved = resolve_vehicle_model_request(&self.vehicle_definitions, &requested);
        let model = match resolved {
            Ok((requested_glm, requested_skin, requested_label)) => {
                match self.load_static_glm_in_game(
                    &requested_glm,
                    requested_skin.as_deref(),
                    &requested_label,
                ) {
                    Ok(model) => model,
                    Err(pending) if is_asset_pending(&pending) => return Ok(Vec::new()),
                    Err(primary_error) => self.vehicle_fallback(
                        entity.number,
                        &requested,
                        Some(&requested_glm),
                        requested_skin.as_deref(),
                        &primary_error,
                    )?,
                }
            }
            Err(primary_error) => {
                self.vehicle_fallback(entity.number, &requested, None, None, &primary_error)?
            }
        };

        // Project the ground mark before camera culling: the vehicle itself
        // can be outside the view while its floor shadow is still visible.
        if self.npc_blob_shadow_enabled(entity) {
            if let Some(radius) = model.blob_bind_radius() {
                self.queue_blob_shadow(entity, Some(radius));
            }
        }
        self.note_vehicle_fx(entity, &requested, &model, current_time);
        let render_origin = ghoul2_render_origin(entity);
        let mut raster_visible = true;
        // An optional `*skin` suffix is not part of the `.veh` lookup name.
        let vehicle_name = requested.split('*').next()
            .and_then(|name| name.strip_prefix('$'))
            .map(str::to_ascii_lowercase);
        let lod = if let Some(view) = view {
            if self.early_frustum_cull {
                self.perf.frustum_tests = self.perf.frustum_tests.saturating_add(1);
                let radius = ghoul2_entity_radius(entity) * ghoul2_model_scale(entity);
                if view.sphere_outside(render_origin, radius) {
                    self.perf.frustum_culled = self.perf.frustum_culled.saturating_add(1);
                    if !self.rt_shadow_casters_enabled
                        && !(self.ao_fields_enabled && !view.sphere_outside(render_origin, radius * 3.0)) {
                        // A visible rider can extend outside the vehicle's
                        // sphere. Its *driver bolt still needs the current pose.
                        let owner = entity.state.field_i32("owner").unwrap_or(1023);
                        if !(0..1023).contains(&owner) {
                            return Ok(Vec::new());
                        }
                    }
                    raster_visible = false;
                }
            }
            let lod = ghoul2_lod_for_view(
                view,
                entity,
                render_origin,
                model.glm.lods.len(),
                self.lod_bias,
                self.lod_scale,
            );
            let bucket = lod.min(self.perf.lod_counts.len() - 1);
            self.perf.lod_counts[bucket] = self.perf.lod_counts[bucket].saturating_add(1);
            lod
        } else {
            self.perf.lod_counts[0] = self.perf.lod_counts[0].saturating_add(1);
            0
        };

        // TaystJK CG_G2PlayerAngles -> BG_G2ATSTAngles acts on the VEHICLE's
        // thoracic bone, not the driver's skeleton and not the model axis.
        // Look this up once before mutably borrowing the animation runtime.
        let vehicle_type = self.vehicle_definition_for_model_request(&requested)
            .and_then(|definition| definition.vehicle_type.as_deref());
        let pod = self.vehicle_definition_for_model_request(&requested)
            .and_then(|definition| definition.podracer()).cloned();
        let is_walker = vehicle_type.is_some_and(|kind| kind.eq_ignore_ascii_case("VH_WALKER"));
        let render_angles = vehicle_render_angles(entity.angles, vehicle_type);

        // TaystJK CG_PlayerAnimation -> CG_RunLerpFrame uses the authoritative
        // legsAnim/legsFlip for CLASS_VEHICLE, driving *only* model_root. Reuse
        // our existing direct port of that state machine, not a guessed
        // stand/walk/run animation selected from client-side velocity.
        let pose_started = Instant::now();
        let mut prediction_driver = None;
        let needs_new = self.vehicle_animations.get(&entity.number)
            .is_none_or(|runtime| runtime.model_request != requested);
        if needs_new {
            self.vehicle_animations.insert(entity.number, VehicleAnimationRuntime {
                model_request: requested.clone(),
                animation: PlayerAnimationState::new_vehicle(&model.animation_gla),
                last_rejected_animation: None,
                pod: PodVisualState::default(),
            });
        }
        let runtime = self.vehicle_animations.get_mut(&entity.number).unwrap();
        let pose = if let Some(animations) = model.animations.as_deref() {
            let anim_issue = incompatible_vehicle_animation(
                animations,
                &model.animation_gla,
                entity.state.field_i32("legsAnim").unwrap_or(0),
                entity.state.field_i32("forceFrame").unwrap_or(0),
            );
            if let Some(reason) = anim_issue {
                if runtime.last_rejected_animation.as_deref() != Some(reason.as_str()) {
                    println!(
                        "VEHICLE ANIMATION SKIPPED: entity={} model={} gla={} reason={}; retaining last valid pose",
                        entity.number, requested, model.animation_gla.name, reason,
                    );
                    runtime.last_rejected_animation = Some(reason);
                }
            } else {
                runtime.last_rejected_animation = None;
                runtime.animation.update(
                    &entity.state,
                    animations,
                    &model.animation_gla,
                    VEHICLE_ANIMATION_INFO.get_or_init(crate::cgame::ClientInfo::solo_kyle),
                    &self.saber_scales,
                    current_time,
                    true,
                    false,
                    None,
                )?;
            }
            // Apply the current interpolated pitch EVERY frame, including
            // a return to zero. No stale previous-frame override survives.
            if is_walker {
                apply_walker_thoracic_pitch(
                    &mut runtime.animation.animator,
                    &model.animation_gla,
                    entity.angles,
                )?;
            }
            let base = model.bind_animation_pose(
                runtime.animation.evaluate_pose_openjk_root(&model.animation_gla, current_time)?,
            )?;
            if let Some(pod) = pod.as_ref() {
                prediction_driver = model_bolt_matrix_timed(&mut self.perf, &model.glm, &model.gla, &base, "*driver")?
                    .map(|b| [b[0][3], b[1][3], b[2][3]]);
                let mut animator = runtime.animation.animator.clone();
                runtime.pod.pose(&mut animator, &model.animation_gla, pod, entity, current_time)?;
                model.bind_animation_pose(animator.evaluate_pose_openjk_root(&model.animation_gla, current_time)?)?
            } else { base }
        } else {
            // A non-vehicle fallback/static GLM has no local animation table.
            // The walker pitch override is still applied if its GLA has the bone.
            let mut animator = Ghoul2Animator::new(&model.animation_gla);
            if is_walker {
                apply_walker_thoracic_pitch(&mut animator, &model.animation_gla, entity.angles)?;
            }
            let base = model.bind_animation_pose(
                animator.evaluate_pose_openjk_root(&model.animation_gla, current_time)?,
            )?;
            if let Some(pod) = pod.as_ref() {
                prediction_driver = model_bolt_matrix_timed(&mut self.perf, &model.glm, &model.gla, &base, "*driver")?
                    .map(|b| [b[0][3], b[1][3], b[2][3]]);
                runtime.pod.pose(&mut animator, &model.animation_gla, pod, entity, current_time)?;
                model.bind_animation_pose(animator.evaluate_pose_openjk_root(&model.animation_gla, current_time)?)?
            } else { base }
        };
        record_pose_eval(&mut self.perf, pose_started);
        self.note_vehicle_fx_pose(entity.number, &model, &pose, current_time);
        // CG_G2PlayerAngles does not put the Tauntaun's interpolated pitch
        // on its model root. Previously we fed all three angles to the world
        // axis, leaving an unoccupied Tauntaun tipped backwards on dismount.
        // Use the authored `.veh` type, never infer from the model name or
        // mounting/owner state (which changes while dismounting).
        let axis = angles_to_axis(render_angles);
        let (axis, origin) = ghoul2_render_transform(entity, axis);
        if let Some(vehicle) = vehicle_name {
            self.vehicle_snaps.insert(
                entity.number,
                VehicleSnap {
                    vehicle,
                    podracer: pod.is_some(),
                    prediction_driver,
                    binder_shader: pod.as_ref().and_then(|p| p.binder_shader.as_deref()).map(Arc::from)
                        .filter(|_| entity.state.field_i32("eFlags").unwrap_or(0) & super::EF_DEAD == 0),
                    frame_time: current_time,
                    owner: entity.state.field_i32("owner").unwrap_or(-1),
                    yaw: entity.angles[1],
                    model: Arc::clone(&model),
                    pose: pose.clone(),
                    axis,
                    origin,
                    lerp_angles: entity.angles,
                    lerp_origin: entity.origin,
                    scale: ghoul2_model_scale(entity),
                },
            );
        }
        let mut draws = self.render_glm_surfaces(
            entity.number,
            &requested,
            &model.glm,
            &model.gla,
            &model.surfaces,
            None,
            &pose,
            lod,
            axis,
            origin,
            [1.0, 1.0, 1.0, 1.0],
            None,
            true,
        )?;
        if !raster_visible {
            for surface in &mut draws {
                surface.raster_visible = false;
            }
        }
        Ok(draws)
    }

    /// TaystJK CG_Player -> AttachRidersGeneric: the pilot is placed at the
    /// animated *driver bolt on the vehicle's Ghoul2 instance and its render
    /// yaw follows the vehicle. Only use a pose from the same presentation
    /// frame, never yesterday's cached bolt; check owner just as CG_Player does.
    pub(in crate::cgame::player_presenter) fn vehicle_attached_entity(
        &mut self,
        rider: &PresentedEntity,
        current_time: i32,
    ) -> Result<Option<PresentedEntity>, String> {
        let vehicle_num = rider.state.field_i32("m_iVehicleNum").unwrap_or(0);
        let Ok(vehicle_num) = u16::try_from(vehicle_num) else {
            return Ok(None);
        };
        if vehicle_num == 0 || rider.state.field_i32("NPC_class").unwrap_or(0) == crate::cgame::CLASS_VEHICLE {
            return Ok(None);
        }
        let Some(vehicle) = self.vehicle_snaps.get(&vehicle_num) else {
            return Ok(None);
        };
        let client_num = rider.state.field_i32("clientNum").unwrap_or(i32::from(rider.number));
        if vehicle.frame_time != current_time {
            return Ok(None);
        }
        let mut result = rider.clone();
        // CG_Player copies vehicle lerpAngles[YAW] even when the actual
        // rider attachment cannot run (droid, passenger, predicted local).
        result.angles[1] = vehicle.yaw;
        // TaystJK intentionally does not re-bolt the locally predicted player;
        // BG prediction supplies that position. Non-pilots take the droid/
        // passenger path, which cannot safely use the pilot's *driver bolt.
        if vehicle.owner != client_num {
            // CG_VehicleAttachDroidUnit: an NPC (clientNum >= MAX_CLIENTS)
            // owned by the vehicle sits on its "*droidunit" bolt, oriented by
            // the bolt axes. The vehicle is cg_entities[droid owner].
            let droid_owner = rider.state.field_i32("owner").unwrap_or(0);
            if client_num >= 32 && droid_owner != 0 {
                if let Some(attached) = self.droid_unit_transform(droid_owner, current_time)? {
                    result.origin = attached.0;
                    result.angles = attached.1;
                }
            }
            return Ok(Some(result));
        }
        if client_num == self.viewer_client && !vehicle.podracer {
            return Ok(Some(result));
        }
        if let Some(bolt) = model_bolt_matrix_timed(
            &mut self.perf, &vehicle.model.glm, &vehicle.model.gla,
            &vehicle.pose, "*driver",
        )? {
            result.origin = transform_jka_model_point(
                [bolt[0][3], bolt[1][3], bolt[2][3]],
                vehicle.axis, vehicle.origin,
            );
        }
        Ok(Some(result))
    }

    /// TaystJK CG_Player: a player held by a monster is drawn at its hand or
    /// mouth bolt, not at the networked origin. Only `lerpOrigin` matters here:
    /// CG_G2PlayerAngles has already built the body axis from the view angles.
    pub(in crate::cgame::player_presenter) fn monster_held_entity(
        &self,
        entity: &PresentedEntity,
    ) -> Option<PresentedEntity> {
        if entity.entity_type == super::ET_BODY {
            return None;
        }
        let holder = crate::cgame::monster_holder(|name| entity.state.field_i32(name))?;
        let origin = (*self.monster_holds.get(&holder)?)?;
        let mut result = entity.clone();
        result.origin = origin;
        Some(result)
    }

    /// The "*droidunit" world transform of vehicle `vehicle_num` this frame:
    /// G2API_GetBoltMatrix(lerpAngles, lerpOrigin, modelScale), then
    /// origin, vectoangles(POSITIVE_X) and ROLL = vectoangles(NEGATIVE_Y)[PITCH].
    fn droid_unit_transform(
        &mut self,
        vehicle_num: i32,
        current_time: i32,
    ) -> Result<Option<([f32; 3], [f32; 3])>, String> {
        let Ok(vehicle_num) = u16::try_from(vehicle_num) else { return Ok(None) };
        let Some(vehicle) = self.vehicle_snaps.get(&vehicle_num) else { return Ok(None) };
        if vehicle.frame_time != current_time {
            return Ok(None);
        }
        // m_iDroidUnitTag == -1: no attachment.
        let Some(bolt) = model_bolt_matrix_timed(
            &mut self.perf, &vehicle.model.glm, &vehicle.model.gla, &vehicle.pose, "*droidunit",
        )? else {
            return Ok(None);
        };
        Ok(Some(g2_world_bolt_transform(&bolt, vehicle.lerp_angles, vehicle.lerp_origin, vehicle.scale)))
    }

    /// Current posed muzzle, for CG_CalcVehicleMuzzlePoint passenger aiming.
    /// Use the same Ghoul2 bolt convention as the vehicle muzzle FX path.
    pub fn vehicle_crosshair_muzzle(&self, number: i32, muzzle: i32, kind: i32, time: i32)
        -> Option<([f32; 3], [f32; 3])>
    {
        if !(1..=12).contains(&muzzle) { return None; }
        let vehicle = self.vehicle_snaps.get(&u16::try_from(number).ok()?)?;
        if vehicle.frame_time != time { return None; }
        let bolt = [format!("*muzzle{muzzle}"), format!("*flash{muzzle}")].iter()
            .find_map(|tag| super::model_bolt_matrix(&vehicle.model.glm, &vehicle.model.gla,
                &vehicle.pose, tag).ok().flatten())?;
        // OpenJK CG_CalcVehMuzzle (cg_event.c): animals/walkers use yaw
        // only, speeders retain roll but drop pitch. NoRecNoRot uses the
        // internal bolt axes (no additional G2 postrotation).
        let mut angles = vehicle.lerp_angles;
        if matches!(kind, 1 | 4) { angles[0] = 0.0; angles[2] = 0.0; }
        else if kind == 3 { angles[0] = 0.0; }
        let axis = angles_to_axis(angles);
        let start = transform_jka_model_point([bolt[0][3], bolt[1][3], bolt[2][3]],
            axis.map(|a| a.map(|v| v * vehicle.scale)), vehicle.lerp_origin);
        let dir = super::effects::normalize_vec3(super::effects::transform_jka_model_vector(
            [-bolt[0][1], -bolt[1][1], -bolt[2][1]], axis));
        Some((start, dir))
    }

    /// See `viewer_foot_bolts`; `None` until the viewer's model has been posed.
    pub fn viewer_foot_bolts(&self) -> Option<[[f32; 3]; 2]> {
        self.viewer_foot_bolts
    }

    /// The `*driver` bolt of the vehicle the viewer owns, in model space with
    /// model scale applied, from its last posed frame: the Ghoul2 query
    /// TaystJK AttachRidersGeneric makes during vehicle prediction.
    pub fn viewer_vehicle_driver_bolt(&mut self) -> Option<(i32, [f32; 3])> {
        // Snaps of vehicles no longer presented keep their last owner; the
        // ridden one is the most recently posed. HashMap order is arbitrary.
        let viewer = self.viewer_client;
        let (number, vehicle) = self.vehicle_snaps.iter()
            .filter(|(_, vehicle)| viewer >= 0 && vehicle.owner == viewer)
            .max_by_key(|(number, vehicle)| (vehicle.frame_time, std::cmp::Reverse(**number)))?;
        let number = i32::from(*number);
        let scale = vehicle.axis[0].iter().map(|v| v * v).sum::<f32>().sqrt();
        if vehicle.podracer {
            return Some((number, vehicle.prediction_driver.unwrap_or([0.0; 3]).map(|v| v * scale)));
        }
        // G2API_AddBolt("*driver") is -1 on models without the tag (the
        // X-wing): G2API_GetBoltMatrix then returns worldMatrix * identity,
        // i.e. the vehicle origin, and AttachRidersGeneric still runs.
        let bolt = model_bolt_matrix_timed(
            &mut self.perf, &vehicle.model.glm, &vehicle.model.gla, &vehicle.pose, "*driver",
        ).ok()?;
        Some((number, bolt.map_or([0.0; 3], |bolt| [bolt[0][3] * scale, bolt[1][3] * scale, bolt[2][3] * scale])))
    }

    /// Binder endpoints use the final posed engine bolts, not the base pose.
    pub fn pod_binder_draws(&mut self, now: i32) -> Vec<crate::fx::system::FxDraw> {
        let mut draws = Vec::new();
        for (&number, vehicle) in &self.vehicle_snaps {
            if vehicle.frame_time != now { continue; }
            let Some(shader) = vehicle.binder_shader.as_ref() else { continue; };
            let mut endpoint = |tag| model_bolt_matrix_timed(&mut self.perf, &vehicle.model.glm,
                &vehicle.model.gla, &vehicle.pose, tag).ok().flatten().map(|bolt|
                    transform_jka_model_point([bolt[0][3], bolt[1][3], bolt[2][3]], vehicle.axis, vehicle.origin));
            let (Some(start), Some(end)) = (endpoint("*binder_l"), endpoint("*binder_r")) else { continue; };
            if (0..3).map(|i| (start[i] - end[i]).powi(2)).sum::<f32>() < 1.0 { continue; }
            draws.push(crate::fx::system::FxDraw::Lightning {
                style: 2, // Pod binders keep the original compute look.
                contact: crate::fx::system::LightningContact::Cast(0),
                start, end, width: 2.25, chaos: 0.75,
                seed: f32::from(number) * 17.0 + now as f32 * 0.001,
                rgba: [74, 120, 255, 255], shader: Arc::clone(shader),
            });
        }
        draws
    }

    /// The viewer's animation input and lerp frames from its last posed frame.
    pub fn viewer_anim_debug(&self) -> Option<ViewerAnimDebug> {
        self.viewer_anim_debug
    }
}

#[cfg(test)]
mod tests {
    use super::{apply_walker_thoracic_pitch, incompatible_vehicle_animation, vehicle_render_angles};
    use jka_assets::animation::{Animation, AnimationSet};
    use jka_assets::ghoul2::{openjk_default_gla, Ghoul2Animator};
    use jka_assets::skeleton::{humanoid_reference, HumanoidRig};

    #[test]
    fn two_frame_vehicle_skips_only_out_of_bounds_animation_entries() {
        let mut gla = openjk_default_gla().unwrap();
        gla.skeleton[0].name = "model_root".into();
        gla.num_frames = 2;
        let mut animations = AnimationSet { animations: vec![Animation::default(); 4] };
        assert!(incompatible_vehicle_animation(&animations, &gla, 0, 0).is_none());
        animations.animations[1] = Animation {
            first_frame: 0, num_frames: 2, frame_lerp: 100, loop_frames: -1,
        };
        assert!(incompatible_vehicle_animation(&animations, &gla, 1, 0).is_none());
        animations.animations[2] = Animation {
            first_frame: 1, num_frames: 12, frame_lerp: 100, loop_frames: -1,
        };
        assert!(incompatible_vehicle_animation(&animations, &gla, 2, 0).unwrap().contains("outside GLA"));
        assert!(incompatible_vehicle_animation(&animations, &gla, 5000, 0).is_some());
        assert!(incompatible_vehicle_animation(&animations, &gla, 1, 2).unwrap().contains("forceFrame"));
    }

    #[test]
    fn tauntaun_animal_ignores_pilot_pitch_and_roll_after_dismount() {
        assert_eq!(
            vehicle_render_angles([47.0, 172.0, -18.0], Some("VH_ANIMAL")),
            [0.0, 172.0, 0.0],
        );
    }

    #[test]
    fn walker_pitch_applies_to_thoracic_not_model_root_and_resets_to_zero() {
        let gla = humanoid_reference(HumanoidRig::Jka53);
        let thoracic = Ghoul2Animator::bone_index(&gla, "thoracic").unwrap();
        let mut animator = Ghoul2Animator::new(&gla);
        let neutral = animator.evaluate_pose_openjk_root(&gla, 0).unwrap();
        apply_walker_thoracic_pitch(&mut animator, &gla, [32.0, 140.0, 11.0]).unwrap();
        let pitched = animator.evaluate_pose_openjk_root(&gla, 0).unwrap();
        assert_ne!(pitched[thoracic], neutral[thoracic]);
        // TaystJK BG_G2ATSTAngles supplies just pitch; yaw/roll must not
        // enter the override, even when the vehicle's world axis uses them.
        let mut pitch_only = Ghoul2Animator::new(&gla);
        apply_walker_thoracic_pitch(&mut pitch_only, &gla, [32.0, 0.0, 0.0]).unwrap();
        assert_eq!(pitch_only.evaluate_pose_openjk_root(&gla, 0).unwrap(), pitched);
        apply_walker_thoracic_pitch(&mut animator, &gla, [0.0, 140.0, 11.0]).unwrap();
        let reset = animator.evaluate_pose_openjk_root(&gla, 0).unwrap();
        // The reference zero-degree POSTMULT matrix is the neutral bone
        // transform; account for floating-point bind/inverse multiplication.
        for (a, b) in reset.iter().zip(neutral.iter()) {
            for row in 0..3 {
                for col in 0..4 {
                    assert!((a[row][col] - b[row][col]).abs() < 0.001);
                }
            }
        }
    }

    #[test]
    fn walker_pitch_silently_skips_a_model_without_thoracic() {
        let gla = jka_assets::ghoul2::openjk_default_gla().unwrap();
        let mut animator = Ghoul2Animator::new(&gla);
        apply_walker_thoracic_pitch(&mut animator, &gla, [20.0, 30.0, 0.0]).unwrap();
        animator.evaluate_pose_openjk_root(&gla, 0).unwrap();
    }

    #[test]
    fn vehicle_orientation_matches_cg_g2playerangles_by_type() {
        let angles = [33.0, 121.0, -24.0];
        assert_eq!(vehicle_render_angles(angles, Some("VH_FIGHTER")), angles);
        assert_eq!(vehicle_render_angles(angles, Some("vh_speeder")), [0.0, 121.0, -24.0]);
        assert_eq!(vehicle_render_angles(angles, Some("VH_WALKER")), [0.0, 121.0, -24.0]);
        assert_eq!(vehicle_render_angles(angles, Some("VH_ANIMAL")), [0.0, 121.0, 0.0]);
        assert_eq!(vehicle_render_angles(angles, None), [0.0, 121.0, 0.0]);
        assert_eq!(vehicle_render_angles(angles, Some("VH_UNKNOWN")), [0.0, 121.0, 0.0]);
    }
}
