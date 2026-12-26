//! Physics.
use crate::cgame::player_presenter::{
    angles_to_axis, force_grip_target_alive, force_grip_target_still_valid,
    impulse_weapon_is_explosive, infer_force_grip_target, presented_entity_in_knockdown,
    presented_entity_velocity, AnimationSet, Arc, ClothConfig, CollisionWorld, DynamicModelSurface,
    AssetRegistry, DynamicWireframeClass, EntityEvent, FxGpuSprites, Ghoul2PerfStats,
    Ghoul2SkinningMode, HashMap, HashSet, JiggleRemeshTuning, PhysicsMapMesh, PlayerPresenter,
    PresentationEvent, PresentedEntity, RagdollConfig,
    Vec3, EF_DEAD, ET_NPC, ET_PLAYER, FP_GRIP,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::cgame::player_presenter) enum ImpulseRagdollSource {
    Weapon,
    Explosion,
    Force,
}

#[derive(Debug, Clone, Copy)]
pub(in crate::cgame::player_presenter) struct PendingImpulseRagdoll {
    pub(in crate::cgame::player_presenter) source: ImpulseRagdollSource,
    pub(in crate::cgame::player_presenter) expires_at: i32,
    /// World-space point the impulse should move away from (weapon/explosion),
    /// or toward for Force Pull when `toward_origin` is true.
    pub(in crate::cgame::player_presenter) origin: [f32; 3],
    pub(in crate::cgame::player_presenter) toward_origin: bool,
    /// Only EV_MISSILE_HIT identifies a specific victim and contact point.
    pub(super) direct_direction: Option<[f32; 3]>,
}

#[derive(Debug, Clone, Copy)]
pub(in crate::cgame::player_presenter) struct ActiveImpulseRagdoll {
    pub(in crate::cgame::player_presenter) source: ImpulseRagdollSource,
    pub(in crate::cgame::player_presenter) expires_at: i32,
    /// Pre-impact trajectory velocity. Free limbs inherit this while the
    /// thoracic kinematic anchor follows the new authoritative trajectory.
    pub(in crate::cgame::player_presenter) seed_velocity: [f32; 3],
    /// Hit position and confirmed change in velocity, consumed once at takeover.
    pub(super) impact: Option<([f32; 3], [f32; 3])>,
}

#[derive(Debug, Clone, Copy)]
pub(in crate::cgame::player_presenter) struct ExplosionImpulsePulse {
    pub(in crate::cgame::player_presenter) origin: [f32; 3],
    pub(in crate::cgame::player_presenter) expires_at: i32,
}

pub(in crate::cgame::player_presenter) const IMPULSE_RAGDOLL_MS: i32 = 600;

pub(in crate::cgame::player_presenter) const IMPULSE_CANDIDATE_MS: i32 = 250;

pub(in crate::cgame::player_presenter) const IMPULSE_DELTA_MIN: f32 = 48.0;

pub(in crate::cgame::player_presenter) const EXPLOSION_CANDIDATE_RADIUS: f32 = 512.0;

pub(in crate::cgame::player_presenter) const FORCE_CANDIDATE_RADIUS: f32 = 1024.0;

pub(in crate::cgame::player_presenter) const ANIM_TOGGLEBIT: i32 = 2048;

impl PlayerPresenter {
    pub(in crate::cgame::player_presenter) fn observe_impulse_event(
        &mut self,
        event: &PresentationEvent,
    ) {
        const EF_ALT_FIRING: i32 = 1 << 10;
        let state = &event.state;
        let weapon = state.field_i32("weapon").unwrap_or(0);
        let alt = state.field_i32("eFlags").unwrap_or(0) & EF_ALT_FIRING != 0;
        let explosive = impulse_weapon_is_explosive(weapon, alt);

        // Breakables has its own physics mode: don't gate its impulses on
        // r_ragdolls or the separate ragdoll weapon/explosion options.
        if matches!(event.event,
            EntityEvent::EV_MISSILE_HIT | EntityEvent::EV_MISSILE_MISS
                | EntityEvent::EV_MISSILE_MISS_METAL | EntityEvent::EV_CONC_ALT_IMPACT)
        {
            let dir = if event.event == EntityEvent::EV_CONC_ALT_IMPACT {
                crate::cgame::entity_vec3(state, "angles").unwrap_or([0.0; 3])
            } else {
                crate::cgame::entity_vec3(state, "pos.trDelta").unwrap_or([0.0; 3])
            };
            let blast = explosive || event.event == EntityEvent::EV_CONC_ALT_IMPACT;
            self.ragdolls.breakable_impact(event.position, dir, blast);
            self.ragdolls.corpse_impact(event.position, dir, blast);
        }

        match event.event {
            // EV_SABER_HIT means saber contact, not that G_Damage applied
            // knockback. A subsequent motion delta must not convert ordinary
            // saber damage into a living-player ragdoll.
            EntityEvent::EV_SABER_HIT => {}
            EntityEvent::EV_MISSILE_HIT => {
                let source = if explosive {
                    ImpulseRagdollSource::Explosion
                } else {
                    ImpulseRagdollSource::Weapon
                };
                let enabled = match source {
                    ImpulseRagdollSource::Weapon => self.ragdolls.weapon_impulses_enabled(),
                    ImpulseRagdollSource::Explosion => self.ragdolls.explosion_impulses_enabled(),
                    ImpulseRagdollSource::Force => false,
                };
                if enabled {
                    if let Ok(target) =
                        u16::try_from(state.field_i32("otherEntityNum").unwrap_or(-1))
                    {
                        self.queue_impulse_candidate(
                            target,
                            source,
                            event.position,
                            false,
                            Some(crate::cgame::entity_vec3(state, "pos.trDelta").unwrap_or([0.0; 3])),
                            event.server_time,
                        );
                    }
                }
                if explosive && self.ragdolls.explosion_impulses_enabled() {
                    self.explosion_impulse_pulses.push(ExplosionImpulsePulse {
                        origin: event.position,
                        expires_at: event.server_time.saturating_add(IMPULSE_CANDIDATE_MS),
                    });
                }
            }
            EntityEvent::EV_MISSILE_MISS | EntityEvent::EV_MISSILE_MISS_METAL
                if explosive && self.ragdolls.explosion_impulses_enabled() =>
            {
                self.explosion_impulse_pulses.push(ExplosionImpulsePulse {
                    origin: event.position,
                    expires_at: event.server_time.saturating_add(IMPULSE_CANDIDATE_MS),
                });
            }
            _ => {}
        }
    }

    pub(in crate::cgame::player_presenter) fn queue_impulse_candidate(
        &mut self,
        target: u16,
        source: ImpulseRagdollSource,
        origin: [f32; 3],
        toward_origin: bool,
        direct_direction: Option<[f32; 3]>,
        current_time: i32,
    ) {
        // A splash pulse is revisited across frames. Preserve the actual
        // missile contact when both refer to this victim.
        if self.ragdolls.config().joint_model == 1 && direct_direction.is_none()
            && self.pending_impulse_ragdolls.get(&target).is_some_and(|p| p.direct_direction.is_some())
        {
            return;
        }
        self.pending_impulse_ragdolls.insert(
            target,
            PendingImpulseRagdoll {
                source,
                expires_at: current_time.saturating_add(IMPULSE_CANDIDATE_MS),
                origin,
                toward_origin,
                direct_direction,
            },
        );
    }

    pub fn set_skin_gore_enabled(&mut self, enabled: bool) {
        if self.skin_gore_enabled == enabled { return; }
        self.skin_gore_enabled = enabled;
        self.gore.clear();
        self.skin_gore.clear();
        self.pending_gore.clear();
        self.skin_gore_pains.clear();
        self.saber_gore_hits.clear();
        self.saber_gore_blades.clear();
        self.last_gpu.clear();
    }

    pub fn set_gore_limit(&mut self, limit: usize) {
        self.gore_limit = limit.min(64);
        if !self.gore_marks_enabled() {
            self.pending_gore.clear();
            self.saber_gore_hits.clear();
            self.saber_gore_blades.clear();
            self.gore.clear();
            self.last_gpu.clear();
        }
    }

    pub(in crate::cgame::player_presenter) fn gore_marks_enabled(&self) -> bool {
        self.skin_gore_enabled || self.gore_limit > 0
    }

    /// cg_hairPhysics 3 simulates native `hair*` surfaces in the CPU cloth
    /// garment. Without CPU cloth it falls back to mode 2's springs.
    pub(in crate::cgame::player_presenter) fn hair_cloth_active(&self) -> bool {
        self.hair_physics_mode == 3 && self.cloth.enabled() && self.cloth.gpu_tuning().is_none()
    }

    /// Spring mode for `procedural_jiggles_enabled`: mode 3 keeps authored
    /// Source jigglebones but drops the promoted GLM hair springs while cloth
    /// owns those surfaces (their extra palette then follows the head).
    pub(in crate::cgame::player_presenter) fn hair_spring_mode(&self) -> u8 {
        match self.hair_physics_mode {
            3 if self.hair_cloth_active() => 1,
            3 => 2,
            mode => mode,
        }
    }

    pub fn set_hair_physics_mode(&mut self, mode: u8) {
        let mode = mode.min(3);
        if self.hair_physics_mode == mode { return; }
        self.hair_physics_mode = mode;
        // Avoid carrying spring velocity across an Off/Authored/GLM transition.
        // The neutral parent matrices are already present in the model's pose,
        // so toggling doesn't rebuild or re-register any meshes.
        self.preview_source_jiggles.clear();
        for entity in self.entities.values_mut() {
            entity.source_jiggle_sim = None;
        }
    }

    pub fn set_jiggle_config(
        &mut self,
        enabled: bool,
        hz: u32,
        max_substeps: u32,
        tuning: crate::cgame::jiggle::JiggleTuning,
        remesh: JiggleRemeshTuning,
    ) {
        let remesh = remesh.clamped();
        if self.jiggle_remesh != remesh {
            // The async worker caches an immutable profile per model. A new
            // promoted mesh must invalidate that profile and its old results.
            self.jiggle.clear();
            self.jiggle_remesh = remesh;
            self.models.clear();
            self.failed_models.clear();
            // Dropping the registry invalidates queued jobs via AssetRegistry's
            // alive token, so stale topology cannot race back into the cache.
            self.async_models = AssetRegistry::new("player model");
            self.last_gpu.clear();
            // Settled entities reuse their own model Arc and never consult
            // `models`; unsettle them so they re-resolve the rebuilt topology
            // (they keep drawing the old mesh until it is ready).
            for runtime in self.entities.values_mut() {
                runtime.model_settled = false;
            }
            self.prime_default_player_models();
        }
        self.jiggle.set_config(enabled, hz, max_substeps, tuning);
    }

    /// The profile and tuning of one body, unless none of its parts move.
    pub(in crate::cgame::player_presenter) fn active_jiggle_profile<'a>(
        &self,
        profile: Option<&'a crate::cgame::jiggle::JiggleProfile>,
        own: bool,
    ) -> Option<(&'a crate::cgame::jiggle::JiggleProfile, crate::cgame::jiggle::JiggleTuning)> {
        let tuning = self.jiggle.tuning().for_body(own);
        profile.filter(|profile| profile.any_part_moves(tuning)).map(|profile| (profile, tuning))
    }

    pub fn set_cloth_config(&mut self, config: ClothConfig) {
        self.cloth.set_config(config);
    }

    /// r_clothSolver: 0 CPU, 1 Godot PBD, 2 Unified XPBD.
    pub fn set_cloth_gpu_solver(&mut self, solver: u8, unified: crate::renderer::UnifiedClothSettings) {
        self.cloth.set_gpu_solver(solver, unified);
    }

    pub fn set_cloth_wind(&mut self, wind: Option<crate::ocean::AtmosphericWind>) {
        self.cloth_weather_wind = wind;
    }

    pub fn set_ragdoll_config(&mut self, config: RagdollConfig) {
        let previous_dismemberment = self.ragdolls.dismemberment_level();
        let previous_dynamic = self.ragdolls.dynamic_cuts_active();
        let dismemberment = config.dismemberment;
        self.ragdolls.set_config(config);
        if previous_dynamic != self.ragdolls.dynamic_cuts_active() {
            self.dynamic_cuts.clear();
        }
        if previous_dismemberment != dismemberment {
            // Surface mutations are presentation state. Rebuild them from the
            // currently transmitted G2_MODEL_PART entities on the next frame.
            self.dismembered.clear();
            self.dismember_source_snaps.clear();
            self.detached_limb_visuals.clear();
        }
    }

    /// EV_DEBRIS is presentation-only: keep physics in the existing ragdoll
    /// solver and never create a predicted or authoritative game entity.
    pub fn spawn_physics_debris(
        &mut self,
        specs: &[crate::cgame::weapon_fx::ChunkSpec],
        current_time: i32,
    ) -> bool {
        self.ragdolls.spawn_debris(specs, current_time)
    }

    pub fn spawn_breakable_debris(
        &mut self, specs: &[crate::cgame::weapon_fx::ChunkSpec], current_time: i32,
    ) -> bool {
        self.ragdolls.spawn_breakable_debris(specs, current_time)
    }

    pub fn gib_blood_samples(&mut self, time: i32) -> Vec<([f32; 3], [f32; 3])> {
        self.ragdolls.gib_blood_samples(time)
    }

    pub fn physics_gib_blood_samples(&mut self, time: i32) -> Vec<([f32; 3], [f32; 3])> {
        self.ragdolls.gib_blood_samples(time)
    }

    pub fn physics_gib_smear_samples(&mut self, time: i32) -> Vec<crate::ninja_blood::BloodDragSample> {
        self.ragdolls.gib_smear_samples(time)
    }

    pub fn clear_physics_gibs(&mut self) {
        self.ragdolls.clear_gibs();
    }

    pub fn physics_corpse_smear_samples(&mut self, time: i32, duel: Option<(i32, i32)>) -> Vec<crate::ninja_blood::BloodDragSample> {
        self.ragdolls.corpse_smear_samples(time, duel, &self.wounded)
    }

    pub fn physics_debris_models(&self, time: i32) -> Vec<crate::cgame::weapon_fx::ChunkModel> {
        self.ragdolls.debris_models(time)
    }
    pub fn spawn_physics_glass(
        &mut self,
        specs: &[crate::cgame::weapon_fx::ShardSpec],
        current_time: i32,
    ) -> usize {
        self.ragdolls.spawn_glass(specs, current_time)
    }

    pub fn spawn_breakable_glass(
        &mut self, specs: &[crate::cgame::weapon_fx::ShardSpec], current_time: i32,
    ) -> usize {
        self.ragdolls.spawn_breakable_glass(specs, current_time)
    }

    pub fn physics_glass_draws(&self, time: i32) -> Vec<crate::fx::system::FxDraw> {
        self.ragdolls.glass_draws(time)
    }


    pub fn set_physics_map_mesh(&mut self, mesh: &PhysicsMapMesh) -> Result<(), String> {
        self.physics_reference = None;
        self.physics_reference_map = mesh.clone();
        self.ragdolls.set_map_mesh(mesh)
    }

    /// Resolve which living entity is currently being Force-gripped. Vanilla
    /// multiplayer does not send forceGripEntityNum in entityState, so remote
    /// targets are reconstructed from the same information the original server
    /// uses for acquisition: active FP_GRIP, full view angles, and a 256-unit
    /// forward trace. Existing targets are preserved while they stay valid so
    /// level-3 grip can swing the victim without target jitter.
    ///
    /// `local_force_gripped` comes from cg.snap/predicted ps.fd.forceGripCripple
    /// and is exact for the local/followed player.
    pub fn prepare_force_grip_targets(
        &mut self,
        entities: &[PresentedEntity],
        followed: Option<&PresentedEntity>,
        local_force_gripped: bool,
        current_time: i32,
    ) {
        let mut all = entities
            .iter()
            .filter(|entity| entity.entity_type == ET_PLAYER || entity.entity_type == ET_NPC)
            .collect::<Vec<_>>();
        if let Some(followed) = followed {
            if !all.iter().any(|entity| entity.number == followed.number) {
                all.push(followed);
            }
        }

        let by_number = all
            .iter()
            .map(|entity| (entity.number, *entity))
            .collect::<HashMap<_, _>>();
        let active_grippers = all
            .iter()
            .copied()
            .filter(|entity| {
                entity.state.field_i32("eFlags").unwrap_or(0) & EF_DEAD == 0
                    && entity.state.field_i32("forcePowersActive").unwrap_or(0) & (1 << FP_GRIP)
                        != 0
            })
            .collect::<Vec<_>>();

        let mut next_targets = HashMap::new();
        let mut gripped = HashSet::new();

        for gripper in active_grippers {
            let preserved = self
                .force_grip_targets
                .get(&gripper.number)
                .and_then(|target_num| by_number.get(target_num).copied())
                .filter(|target| force_grip_target_still_valid(gripper, target));
            let target = preserved.or_else(|| infer_force_grip_target(gripper, &all));
            if let Some(target) = target {
                next_targets.insert(gripper.number, target.number);
                gripped.insert(target.number);
            }
        }

        if local_force_gripped {
            if let Some(followed) = followed {
                gripped.insert(followed.number);
            }
        }

        let released = self
            .force_gripped_entities
            .difference(&gripped)
            .copied()
            .collect::<Vec<_>>();
        for entity in &released {
            self.ragdolls.begin_living_recovery(*entity, current_time);
        }

        if self.ragdolls.debug_enabled() {
            for entity in gripped.difference(&self.force_gripped_entities) {
                let gripper = next_targets
                    .iter()
                    .find_map(|(gripper, target)| (*target == *entity).then_some(*gripper));
                println!(
                    "RAPIER FORCE GRIP START: victim={} gripper={}",
                    entity,
                    gripper
                        .map_or_else(|| "local-playerstate".to_owned(), |value| value.to_string()),
                );
            }
            for entity in &released {
                println!("RAPIER FORCE GRIP END: victim={entity}");
            }
        }
        self.force_grip_targets = next_targets;
        self.force_gripped_entities = gripped;
    }

    /// Resolve presentation-only impulse ragdolls from authoritative gameplay
    /// evidence. The local/followed player can use PMF_TIME_KNOCKBACK exactly;
    /// remote entityState cannot, so remote activation requires both a known
    /// impact/Force candidate and a matching server trajectory-velocity change.
    pub fn prepare_impulse_ragdolls(
        &mut self,
        entities: &[PresentedEntity],
        followed: Option<&PresentedEntity>,
        local_knockback: bool,
        current_time: i32,
    ) {
        let mut all = entities
            .iter()
            .filter(|entity| entity.entity_type == ET_PLAYER || entity.entity_type == ET_NPC)
            .collect::<Vec<_>>();
        if let Some(followed) = followed {
            if !all.iter().any(|entity| entity.number == followed.number) {
                all.push(followed);
            }
        }
        let live = all
            .iter()
            .map(|entity| entity.number)
            .collect::<HashSet<_>>();
        let followed_num = followed.map(|entity| entity.number);

        if !self.ragdolls.active() {
            self.pending_impulse_ragdolls.clear();
            self.active_impulse_ragdolls.clear();
            self.explosion_impulse_pulses.clear();
            self.previous_impulse_velocity.clear();
            self.previous_impulse_velocity.extend(
                all.iter()
                    .map(|entity| (entity.number, presented_entity_velocity(entity))),
            );
            self.force_gesture_anim.clear();
            self.force_gesture_anim.extend(all.iter().map(|entity| {
                (
                    entity.number,
                    entity.state.field_i32("torsoAnim").unwrap_or(0),
                )
            }));
            return;
        }

        self.pending_impulse_ragdolls.retain(|entity, candidate| {
            live.contains(entity) && current_time <= candidate.expires_at
        });
        self.explosion_impulse_pulses
            .retain(|pulse| current_time <= pulse.expires_at);
        self.previous_impulse_velocity
            .retain(|entity, _| live.contains(entity));
        self.force_gesture_anim
            .retain(|entity, _| live.contains(entity));

        // Explosion events do not enumerate splash victims. Treat nearby living
        // players as candidates only; a trajectory discontinuity is still
        // required below before a ragdoll is activated.
        if self.ragdolls.explosion_impulses_enabled() {
            let pulses = self.explosion_impulse_pulses.clone();
            let mut candidates = Vec::new();
            for pulse in pulses {
                for target in &all {
                    if !force_grip_target_alive(target) {
                        continue;
                    }
                    let delta = Vec3::from_array(target.origin) - Vec3::from_array(pulse.origin);
                    if delta.length_squared() <= EXPLOSION_CANDIDATE_RADIUS.powi(2) {
                        candidates.push((target.number, pulse.origin));
                    }
                }
            }
            for (target, origin) in candidates {
                self.queue_impulse_candidate(
                    target,
                    ImpulseRagdollSource::Explosion,
                    origin,
                    false,
                    None,
                    current_time,
                );
            }
        }

        // ForceThrow itself has no victim event in protocol 26. OpenJK does,
        // however, drive BOTH_FORCEPUSH/BOTH_FORCEPULL through the networked
        // torsoAnim. Use the animation *transition* to open a short candidate
        // window, then require the victim's authoritative velocity to change in
        // the matching push/pull direction.
        if self.ragdolls.force_impulses_enabled() {
            let mut gestures = Vec::new();
            for source in &all {
                let raw = source.state.field_i32("torsoAnim").unwrap_or(0);
                let animation = AnimationSet::name(raw & !ANIM_TOGGLEBIT);
                let previous = self.force_gesture_anim.insert(source.number, raw);
                if previous == Some(raw) {
                    continue;
                }
                let toward_source = match animation {
                    Some("BOTH_FORCEPUSH") => false,
                    Some("BOTH_FORCEPULL") => true,
                    _ => continue,
                };
                gestures.push((source.number, source.origin, source.angles, toward_source));
            }

            let mut candidates = Vec::new();
            for (source_num, source_origin, source_angles, toward_source) in gestures {
                let forward =
                    Vec3::from_array(angles_to_axis(source_angles)[0]).normalize_or_zero();
                for target in &all {
                    if target.number == source_num || !force_grip_target_alive(target) {
                        continue;
                    }
                    let offset = Vec3::from_array(target.origin) - Vec3::from_array(source_origin);
                    let distance = offset.length();
                    if distance <= 1.0 || distance > FORCE_CANDIDATE_RADIUS {
                        continue;
                    }
                    // ForceThrow's broad target pass ultimately requires a
                    // forward dot >= 0.6 for clients. Level-1's exact trace is
                    // narrower, so this remains a candidate rather than proof.
                    if forward.dot(offset / distance) < 0.6 {
                        continue;
                    }
                    candidates.push((target.number, source_origin, toward_source));
                }
            }
            for (target, origin, toward_origin) in candidates {
                self.queue_impulse_candidate(
                    target,
                    ImpulseRagdollSource::Force,
                    origin,
                    toward_origin,
                    None,
                    current_time,
                );
            }
        } else {
            // Still keep transition history current so re-enabling the option
            // doesn't synthesize an old Force gesture.
            for source in &all {
                self.force_gesture_anim.insert(
                    source.number,
                    source.state.field_i32("torsoAnim").unwrap_or(0),
                );
            }
        }

        let mut activations = Vec::new();
        for target in &all {
            if target.state.field_i32("eFlags").unwrap_or(0) & EF_DEAD != 0 {
                self.active_impulse_ragdolls.remove(&target.number);
            }
            let velocity = presented_entity_velocity(target);
            let previous = self.previous_impulse_velocity.get(&target.number).copied();
            let candidate = self.pending_impulse_ragdolls.get(&target.number).copied();
            // Only the local/followed player's playerState carries the
            // authoritative PMF_TIME_KNOCKBACK bit. The remote fallback below
            // is necessary because standard entityState omits pm_flags.
            let has_local_playerstate = followed_num == Some(target.number);

            if !self.force_gripped_entities.contains(&target.number)
                && force_grip_target_alive(target)
            {
                if let (Some(candidate), Some(previous)) = (candidate, previous) {
                    let velocity_delta = Vec3::from_array(velocity) - Vec3::from_array(previous);
                    let delta_len = velocity_delta.length();
                    let target_from_origin =
                        Vec3::from_array(target.origin) - Vec3::from_array(candidate.origin);
                    let expected = if candidate.toward_origin {
                        -target_from_origin
                    } else {
                        target_from_origin
                    }
                    .normalize_or_zero();
                    let direction_matches = expected.length_squared() < 1.0e-6
                        || delta_len < 1.0e-6
                        || velocity_delta.normalize_or_zero().dot(expected) >= 0.20;
                    let has_knockback_evidence = if has_local_playerstate {
                        // Never let the trajectory heuristic override a negative
                        // PMF_TIME_KNOCKBACK reading for the local/followed player.
                        local_knockback
                    } else {
                        delta_len >= IMPULSE_DELTA_MIN && direction_matches
                    };
                    if has_knockback_evidence {
                        activations.push((target.number, candidate, previous, velocity_delta.to_array()));
                    }
                }
            }
            self.previous_impulse_velocity
                .insert(target.number, velocity);
        }

        for (entity, candidate, seed_velocity, delta) in activations {
            let source = candidate.source;
            self.pending_impulse_ragdolls.remove(&entity);
            let expires_at = current_time.saturating_add(IMPULSE_RAGDOLL_MS);
            let was_active = self.active_impulse_ragdolls.contains_key(&entity);
            self.active_impulse_ragdolls
                .entry(entity)
                .and_modify(|active| {
                    active.expires_at = active.expires_at.max(expires_at);
                    active.source = source;
                    // Only a new direct event can kick again during an
                    // existing reaction. Persistent splash hints cannot.
                    if candidate.direct_direction.is_some() {
                        active.impact = Some((candidate.origin, delta));
                    }
                })
                .or_insert(ActiveImpulseRagdoll {
                    source,
                    expires_at,
                    seed_velocity,
                    impact: Some((candidate.origin, delta)),
                });
            if self.ragdolls.debug_enabled() && !was_active {
                println!(
                    "RAPIER IMPULSE START: victim={} source={:?} seedVelocity=[{:.1},{:.1},{:.1}]",
                    entity, source, seed_velocity[0], seed_velocity[1], seed_velocity[2]
                );
            }
        }

        // OpenJK's BG_InKnockDownOnly is BOTH_KNOCKDOWN1..5. Once the
        // authoritative entity enters one of those animations, stop treating
        // the living player as a free impulse reaction and hand the exact
        // rendered Rapier pose into that already-advancing Ghoul2 animation.
        //
        // Require an existing Rapier instance so an impact and knockdown that
        // arrive in the same snapshot still get at least one genuine physics
        // presentation frame before the blend begins.
        let knockdown_handoffs = all
            .iter()
            .filter_map(|entity| {
                (self.active_impulse_ragdolls.contains_key(&entity.number)
                    && presented_entity_in_knockdown(entity)
                    && self.ragdolls.has_instance(entity.number))
                .then_some(entity.number)
            })
            .collect::<Vec<_>>();
        for entity in knockdown_handoffs {
            self.active_impulse_ragdolls.remove(&entity);
            self.pending_impulse_ragdolls.remove(&entity);
            self.ragdolls.begin_knockdown_recovery(entity, current_time);
            if self.ragdolls.debug_enabled() {
                println!("RAPIER IMPULSE -> KNOCKDOWN: victim={entity}");
            }
        }

        let expired = self
            .active_impulse_ragdolls
            .iter()
            .filter_map(|(&entity, active)| {
                (current_time >= active.expires_at || !live.contains(&entity)).then_some(entity)
            })
            .collect::<Vec<_>>();
        for entity in expired {
            self.active_impulse_ragdolls.remove(&entity);
            if live.contains(&entity) && !self.force_gripped_entities.contains(&entity) {
                self.ragdolls.begin_living_recovery(entity, current_time);
            }
            if self.ragdolls.debug_enabled() {
                println!("RAPIER IMPULSE END: victim={entity}");
            }
        }

        // Grip has stricter presentation semantics and always wins immediately.
        for entity in &self.force_gripped_entities {
            self.active_impulse_ragdolls.remove(entity);
            self.pending_impulse_ragdolls.remove(entity);
        }
    }

    /// Sample player hulls before stepping so first-person prediction and remote
    /// interpolation can both push client-side corpses.
    pub fn prepare_corpse_player_contacts(
        &mut self,
        entities: &[PresentedEntity],
        local: Option<&PresentedEntity>,
        local_hull_height: f32,
        local_can_push: bool,
        current_time: i32,
    ) {
        use crate::cgame::ragdoll::PhysicsPlayer;
        let mut players = Vec::new();
        if self.ragdolls.wants_player_contacts() {
            for entity in entities.iter().filter(|entity| Some(entity.number) != local.map(|e| e.number))
                .chain(local.into_iter().filter(|_| local_can_push)) {
                if entity.entity_type != ET_PLAYER || entity.state.field_i32("eFlags").unwrap_or(0) & EF_DEAD != 0
                    || entity.state.field_i32("m_iVehicleNum").unwrap_or(0) != 0 {
                    continue;
                }
                let is_local = Some(entity.number) == local.map(|e| e.number);
                let (mins, maxs) = if is_local {
                    // BG_PlayerStateToEntityState does not encode solid. The
                    // caller supplies playerState's standing/crouched height.
                    ([-15.0, -15.0, -24.0], [15.0, 15.0, local_hull_height])
                } else {
                    let solid = entity.state.field_i32("solid").unwrap_or(0);
                    if solid == 0 || solid == 0xffffff { continue; }
                    let radius = (solid & 255) as f32;
                    let below = ((solid >> 8) & 255) as f32;
                    let above = ((solid >> 16) & 255) as f32 - 32.0;
                    ([-radius, -radius, -below], [radius, radius, above])
                };
                players.push(PhysicsPlayer {
                    entity: entity.number, origin: entity.origin, mins, maxs,
                    teleport_bit: entity.state.field_i32("eFlags").unwrap_or(0) & 8,
                });
            }
        }
        if self.dynamic_cuts.reference_inline { players.sort_unstable_by_key(|p| p.entity); }
        self.ragdolls.set_players(&players, current_time);
        self.ragdolls.observe_breakable_missiles(entities, current_time);
    }

    /// Advance the visual physics world exactly once for this presentation frame.
    /// Ragdolls spawned later in the frame start from the exact current Ghoul2 pose.
    pub fn begin_physics_frame(&mut self, current_time: i32) {
        self.ragdolls.begin_frame(current_time);
    }

    pub fn perf_stats(&self) -> Ghoul2PerfStats {
        self.perf
    }

    pub fn set_capsule_proxy_enabled(&mut self, enabled: bool, geometry: u8) {
        self.capsule_proxy_enabled = enabled && geometry != 2;
        self.capsule_proxy_lowest = geometry == 1;
    }

    pub fn set_skinning_mode(&mut self, mode: Ghoul2SkinningMode) {
        self.skinning_mode = mode;
    }

    pub fn skinning_mode(&self) -> Ghoul2SkinningMode {
        self.skinning_mode
    }

    pub fn set_early_frustum_cull(&mut self, enabled: bool) {
        self.early_frustum_cull = enabled;
    }

    /// Keep auxiliary presentation-only player runtimes alive when the ordinary
    /// snapshot player pass prunes stale centity state.
    pub fn set_external_live_entities(&mut self, entities: impl IntoIterator<Item = u16>) {
        self.external_live_entities.clear();
        self.external_live_entities.extend(entities);
    }

    pub fn set_ao_fields_enabled(&mut self, enabled: bool) {
        self.ao_fields_enabled = enabled;
    }

    pub fn set_rt_shadow_casters_enabled(&mut self, enabled: bool) {
        self.rt_shadow_casters_enabled = enabled;
    }

    /// Listener-eye CONTENTS_WATER test, using the same JKA collision BSP as
    /// footsteps/breath instead of guessing from a rendered water plane.
    pub fn audio_listener_in_bsp_water(&mut self, position: [f32; 3]) -> bool {
        use jka_movement::{TraceWorld, ENTITY_NONE};
        self.collision_world.as_mut().is_some_and(|world|
            world.point_contents(position, ENTITY_NONE) & 0x4 != 0)
    }

    /// CONTENTS_LAVA test, for a player who burns in it.
    pub fn in_bsp_lava(&mut self, position: [f32; 3]) -> bool {
        use jka_movement::{TraceWorld, ENTITY_NONE};
        self.collision_world.as_mut().is_some_and(|world|
            world.point_contents(position, ENTITY_NONE) & 0x2 != 0)
    }

    /// Depth to the first sampled dry interval above a wet listener. Use the
    /// collision BSP (including placed brushes), not a global water plane.
    /// Search only when submerged, then refine the boundary to 1/4 map unit.
    /// Geometric sampling is bounded; very thin intervening air gaps can be
    /// missed, and depths beyond 32768 map units saturate at that limit.
    pub fn audio_listener_bsp_water_depth(&mut self, position: [f32; 3]) -> Option<f32> {
        use jka_movement::{TraceWorld, ENTITY_NONE};
        let world = self.collision_world.as_mut()?;
        let mut wet_at = |dz: f32| {
            let mut p = position;
            p[2] += dz;
            world.point_contents(p, ENTITY_NONE) & 0x4 != 0
        };
        if !wet_at(0.0) {
            self.audio_water_depth_sample = None;
            return None;
        }
        if let Some((at, surface, time)) = self.audio_water_depth_sample {
            let drift_sq = (position[0] - at[0]).powi(2) + (position[1] - at[1]).powi(2);
            if time.elapsed() < std::time::Duration::from_millis(33)
                && drift_sq < 8.0 * 8.0 && (position[2] - at[2]).abs() < 16.0
                && surface >= position[2] {
                return Some((surface - position[2]) / crate::ocean::OCEAN_UNITS_PER_METER);
            }
        }
        let mut lo = 0.0_f32;
        let mut hi = 1.0_f32;
        const MAX_DEPTH: f32 = 32_768.0;
        while wet_at(hi) {
            lo = hi;
            if hi >= MAX_DEPTH {
                self.audio_water_depth_sample = Some((position, position[2] + hi, std::time::Instant::now()));
                return Some(hi / crate::ocean::OCEAN_UNITS_PER_METER);
            }
            // Small near-surface steps; logarithmic search in deep water.
            hi = (hi + hi.clamp(1.0, 40.0).max(hi * 0.25)).min(MAX_DEPTH);
        }
        while hi - lo > 0.25 {
            let mid = (lo + hi) * 0.5;
            if wet_at(mid) { lo = mid; } else { hi = mid; }
        }
        let depth = (lo + hi) * 0.5;
        self.audio_water_depth_sample = Some((position, position[2] + depth, std::time::Instant::now()));
        Some(depth / crate::ocean::OCEAN_UNITS_PER_METER)
    }

    /// Install the current map collision world for OpenJK-style blob traces.
    /// This is map-scoped and must not be rebound every frame.
    pub fn set_collision_world(&mut self, world: Option<CollisionWorld>) {
        self.collision_world = world;
        self.audio_water_depth_sample = None;
        self.blob_shadow_instances.clear();
        self.enemy_ground_marker_instances.clear();
    }

    /// Begin one CG_AddEntities blob-shadow collection pass. All eligible
    /// players/NPCs are packed into one dynamic surface so the OpenJK visual
    /// costs one draw rather than one temporary-poly draw per character.
    pub fn begin_blob_shadow_frame(&mut self, settings: crate::ui::PlayerBlobShadowSettings) {
        self.blob_shadow_opacity = settings.opacity.clamp(0.0, 4.0);
        self.blob_shadow_contact = settings.contact;
        self.blob_shadow_npc_mode = settings.npc_mode.min(2);
        self.enemy_ground_markers = settings.enemy_ground_markers;
        self.blob_shadow_instances.clear();
        self.enemy_ground_marker_instances.clear();
    }

    /// Finish cg_shadows 1. Keep the stock `markShadow` image *and its authored
    /// first-stage blend mode*, while batching all blobs into one surface.
    pub fn finish_blob_shadow_frame(&mut self) -> Option<DynamicModelSurface> {
        if self.blob_shadow_opacity <= 0.0 || self.blob_shadow_instances.is_empty() {
            return None;
        }
        if !self.blob_shadow_texture_resolved {
            let (texture, alpha_mode, _) = self.custom_shader_material("markShadow");
            self.blob_shadow_texture = texture;
            self.blob_shadow_alpha_mode = alpha_mode;
            self.blob_shadow_texture_resolved = true;
        }
        let Some(texture) = self.blob_shadow_texture.as_ref().map(Arc::clone) else {
            if !self.blob_shadow_asset_warned {
                eprintln!("BLOB SHADOW: OpenJK markShadow material/image was not found; suppressing blob draw");
                self.blob_shadow_asset_warned = true;
            }
            self.blob_shadow_instances.clear();
            return None;
        };
        Some(Self::ground_mark_surface(
            texture, self.blob_shadow_alpha_mode,
            std::mem::take(&mut self.blob_shadow_instances), false,
        ))
    }

    /// A generated straight-alpha white ring needs no loose file or PK3.
    /// Color comes from each projected marker instance.
    /// Cache the texture for the process; the existing material cache uploads it lazily.
    pub fn finish_enemy_ground_marker_frame(&mut self) -> Option<DynamicModelSurface> {
        if !self.enemy_ground_markers || self.enemy_ground_marker_instances.is_empty() {
            return None;
        }
        use std::sync::OnceLock;
        static RING: OnceLock<Arc<crate::materials::TextureData>> = OnceLock::new();
        let texture = Arc::clone(RING.get_or_init(|| {
            const SIZE: u32 = 128;
            let mut rgba = Vec::with_capacity((SIZE * SIZE * 4) as usize);
            for y in 0..SIZE {
                for x in 0..SIZE {
                    let dx = (x as f32 + 0.5) / SIZE as f32 * 2.0 - 1.0;
                    let dy = (y as f32 + 0.5) / SIZE as f32 * 2.0 - 1.0;
                    let r = (dx * dx + dy * dy).sqrt();
                    // Softer band than the original hard-edged outline.
                    let ring_center = 0.84;
                    let half_width = 0.085;
                    let distance = ((r - ring_center).abs() / half_width).clamp(0.0, 1.0);
                    let smooth = distance * distance * (3.0 - 2.0 * distance);
                    let alpha = (1.0 - smooth).clamp(0.0, 1.0);
                    rgba.extend_from_slice(&[255, 255, 255, (alpha * 255.0).round() as u8]);
                }
            }
            Arc::new(crate::materials::TextureData {
                label: "dinurdojk/generated/enemy-ground-ring-v3".to_owned(),
                source: None, width: SIZE, height: SIZE, rgba: rgba.into(),
                rgba16f: None, mip_level_count: 1, clamp: true, srgb: true,
            })
        }));
        Some(Self::ground_mark_surface(
            texture, crate::renderer::DynamicModelAlphaMode::BlendUnlit,
            std::mem::take(&mut self.enemy_ground_marker_instances), true,
        ))
    }

    fn ground_mark_surface(
        texture: Arc<crate::materials::TextureData>,
        alpha_mode: crate::renderer::DynamicModelAlphaMode,
        instances: Vec<crate::renderer::FxGpuSpriteInstance>,
        ground_marker: bool,
    ) -> DynamicModelSurface {
        DynamicModelSurface {
            min_light: false,
            geometry_source: crate::renderer::ModelGeometrySource::BlobShadow,
            authored_lighting: false,
            material_trace: None,
            entity_num: u16::MAX,
            wireframe_class: DynamicWireframeClass::Effect,
            raster_visible: true, portal_only: false,
            vertices: Arc::new(Vec::new()),
            indices: Arc::new(Vec::new()),
            lighting_origin: None,
            rt_rigid: None,
            ao_glm: None,
            rt_skinned_key: None,
            ghoul2_gpu: None,
            cloth_gpu: None, fx_gpu_sprites: Some(FxGpuSprites {
                resident: None,
                instances: Arc::new(instances),
                blob_shadow: true, ground_marker, lightning: false, rope: false, saber: false,
            }),
            texture: Some(texture),
            // OpenJK registers `markShadow` as a shader and lets the renderer
            // honor the shader's authored blendFunc; preserve that here.
            alpha_mode,

            authored_glow: false,
        }
    }

    pub fn set_lod_scale(&mut self, lod_scale: f32) {
        self.lod_scale = if lod_scale.is_finite() {
            lod_scale.clamp(crate::fx::LOD_SCALE_MIN, crate::fx::LOD_SCALE_MAX)
        } else {
            crate::fx::LOD_SCALE_DEFAULT
        };
    }

    pub fn set_lod_bias(&mut self, lod_bias: i32) {
        // OpenJK's renderer cvar is not range-checked, but its Ghoul2 path
        // takes max(r_lodbias, modelBias). Our current per-model bias is 0,
        // so negative values have no effect; keep the stored runtime value in
        // the useful non-negative range.
        self.lod_bias = lod_bias.max(0);
    }

    /// `r_ghoul2animsmooth`. jaPRO stores this cvar unclamped and only enables
    /// smoothing when it reads strictly inside `(0, 1)` at use
    /// (`G2_TransformGhoulBones`'s `val>0.0f&&val<1.0f` gate); `1.0` or higher
    /// is therefore a no-op in jaPRO, not "maximum smoothing". Mirror that by
    /// storing the raw value here and gating activation at the call site,
    /// rather than clamping into `[0, 1)` and making `1.0` mean "near-frozen".
    pub fn set_ghoul2_anim_smooth(&mut self, factor: f32) {
        self.ghoul2_anim_smooth = if factor.is_finite() {
            factor.max(0.0)
        } else {
            0.0
        };
    }
}
