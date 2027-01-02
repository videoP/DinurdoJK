//! Presentation.
use crate::cgame::player_presenter::{
    angles_to_axis, bg_g2_player_angles, jk2_g2_player_angles, dismember_source_entity, dismember_source_ready,
    find_siege_class_visual, flatten_matrix3x4, foot_bolts_timed, footsteps,
    fpls_surface_hidden, ghoul2_entity_radius, ghoul2_lod_for_view, ghoul2_model_scale,
    ghoul2_render_origin, ghoul2_render_transform, model_bolt_matrix_timed,
    model_bolt_origin_timed, multiply_3x4, openjk_look_target_origin,
    openjk_player_entity_needs_reset, openjk_vectoangles, player_angle_entity, player_entity_rgb,
    record_motion_pose_eval, record_pose_eval, presented_entity_velocity, reset_remote_player_saber_attachment,
    smooth_ghoul2_pose, smooth_head_look_yaw, source_dismember_surface_set, suppressed_during_intermission,
    transform_jka_model_point, transform_jka_model_vector, saber_hand_bolt_matrix_timed, SaberGrip, FishAnchor, update_weapon_attachment, viewer_style_from, weapon_world_model,
    swim_tilt, move_lean::MoveLeanState, Arc, ClientGameState, DismemberPart, DismemberSourceSnap, DynamicModelAlphaMode,
    DynamicModelSurface, EntityPlayerState, FootstepStages, ForcedPlayerModels, Ghoul2Animator, CloakState, CloakVisual,
    Ghoul2PresentationView, HashMap, HashSet, Instant, Matrix3x4, ModelResolution, PlayerAngleState,
    PlayerAnimationState, PlayerPresenter, PresentedEntity, MindTrickFade, RagdollMode, SaberBladeLengthKey,
    SaberBladeLengthState, ViewerAnimDebug, BONE_ANGLES_POSTMULT, DEFAULT_SABER_BLADE_LENGTH_MAX,
    EF2_SHIP_DEATH, EF_DEAD, EF_DISINTEGRATION, EF_JETPACK, EF_NODRAW, EF_RAG, ET_BODY, ET_NPC, ET_PLAYER, GT_SIEGE,
    entity_is_mind_tricked,
    MAX_CLIENTS, MAX_SABER_BLADES, TEAM_SPECTATOR, WP_SABER, FP_SEE, PW_CLOAKED,
};

/// A swim-tilted head reaches past the player's hull and can be drawn inside a wall: stop short of it.
fn head_clear_of_walls(world: &mut jka_movement::CollisionWorld, entity: &PresentedEntity, head: [f32; 3]) -> [f32; 3] {
    use jka_movement::{TraceQuery, TraceWorld};
    /// Half-size of the box kept out of walls: small, so the point stays close to the drawn head.
    const CLEARANCE: f32 = 4.0;
    const MASK_SOLID: i32 = 0x0000_0001 | 0x0000_1000; // CONTENTS_SOLID | CONTENTS_TERRAIN
    let trace = world.trace(TraceQuery {
        start: entity.origin, mins: [-CLEARANCE; 3], maxs: [CLEARANCE; 3], end: head,
        pass_entity: i32::from(entity.number), mask: MASK_SOLID,
    });
    if trace.start_solid != 0 { head } else { trace.end }
}

/// River tracker filter. Exact named source joints where present, otherwise
/// the corresponding native Ghoul2 joint. Reuse the already evaluated pose;
/// the source sizes each tracked point by its actual parent-bone distance.
fn river_ninja_pose(gla: &jka_assets::ghoul2::GlaAnimation, pose: &[Matrix3x4],
    axis: [[f32; 3]; 3], origin: [f32; 3]) -> [Option<jka_river::river_ninja::RiverBone>; jka_river::river_ninja::RIVER_BONE_COUNT] {
    use jka_river::river_ninja::{RiverBone, RIVER_BONE_COUNT};
    const JOINTS: [(&str, &str); RIVER_BONE_COUNT] = [
        ("foot_l", "ltalus"), ("foot_r", "rtalus"),
        ("calf_l", "ltibia"), ("calf_r", "rtibia"),
        ("hand_l", "lhand"), ("hand_r", "rhand"),
        ("pelvis", "pelvis"), ("head", "cranium"),
        ("spine_03", "upper_lumbar"), ("spine_05", "thoracic"),
        ("upperarm_l", "lhumerus"), ("upperarm_r", "rhumerus"),
        ("index_01_l", "l_d2_j1"), ("index_01_r", "r_d2_j1"),
    ];
    let point = |i: usize| {
        let base = &gla.skeleton.get(i)?.base_pose;
        let pivot = [base[0][3], base[1][3], base[2][3]];
        let p = jka_assets::ghoul2::transform_point(pose.get(i)?, pivot);
        Some(transform_jka_model_point(p, axis, origin))
    };
    JOINTS.map(|(name, native)| {
        let i = Ghoul2Animator::bone_index(gla, name).or_else(|| Ghoul2Animator::bone_index(gla, native))?;
        let parent = usize::try_from(gla.skeleton.get(i)?.parent).ok()?;
        let p = point(i)?;
        let q = point(parent)?;
        let d = (p[0]-q[0]).hypot(p[1]-q[1]).hypot(p[2]-q[2]);
        (d.is_finite() && d > 0.0 && p.iter().all(|x| x.is_finite())).then_some(RiverBone { position_map: p, parent_distance_map: d })
    })
}

/// Follow a joint in the current rendered pose, in render coordinates.
pub(super) fn posed_joint(
    gla: &jka_assets::ghoul2::GlaAnimation, pose: &[Matrix3x4], axis: [[f32; 3]; 3],
    origin: [f32; 3], original: &str, fallback: Option<&str>,
) -> Option<glam::Vec3> {
    let index = Ghoul2Animator::bone_index(gla, original)
        .or_else(|| fallback.and_then(|name| Ghoul2Animator::bone_index(gla, name)))?;
    let base = &gla.skeleton[index].base_pose;
    let pivot = [base[0][3], base[1][3], base[2][3]];
    let point = jka_assets::ghoul2::transform_point(pose.get(index)?, pivot);
    Some(glam::Vec3::from_array(crate::scene::render_position(
        transform_jka_model_point(point, axis, origin),
    )))
}

/// Stage 13's named skeletal filter, with native Ghoul2 equivalents for the
/// shared humanoid joints. Missing joints are skipped with their slot intact.
fn burning_man_pose(
    id: u64, time_ms: i32, gla: &jka_assets::ghoul2::GlaAnimation, pose: &[Matrix3x4],
    axis: [[f32; 3]; 3], origin: [f32; 3], velocity: [f32; 3], scale: f32,
) -> crate::ninja_fire_debug::PlayerPose {
    const JOINTS: [(&str, Option<&str>); jka_ninja::FLAME_BODY_JOINTS] = [
        ("head", Some("cranium")),
        ("neck_01", Some("cervical")),
        ("neck_02", None),
        ("spine_01", Some("lower_lumbar")),
        ("spine_03", Some("upper_lumbar")),
        ("spine_04", None),
        ("spine_05", Some("thoracic")),
        ("upperarm_twist_01_l", Some("lhumerusX")),
        ("upperarm_twist_01_r", Some("rhumerusX")),
        ("lowerarm_twist_01_l", Some("lradiusX")),
        ("lowerarm_twist_01_r", Some("rradiusX")),
        // _humanoid.gla has no middle digit: d1, d2 and d4 only. The second
        // d2 joint is the nearest finger bone (the old lfinger21 never existed).
        ("middle_02_l", Some("l_d2_j2")),
        ("middle_02_r", Some("r_d2_j2")),
        ("calf_l", Some("ltibia")),
        ("calf_r", Some("rtibia")),
        // No tarsal bones either: the foot chain ends at the talus.
        ("ball_l", Some("ltalus")),
        ("ball_r", Some("rtalus")),
    ];
    let joints = JOINTS.map(|(original, fallback)| {
        posed_joint(gla, pose, axis, origin, original, fallback)
    });
    let mut base = origin;
    base[2] += super::DEFAULT_PLAYER_MINS[2] * scale;
    let mut forward = glam::Vec3::from_array(crate::scene::render_position(axis[0]));
    forward.y = 0.0;
    crate::ninja_fire_debug::PlayerPose {
        id, time_ms, origin: glam::Vec3::from_array(crate::scene::render_position(base)),
        forward: forward.normalize_or_zero(),
        velocity: glam::Vec3::from_array(crate::scene::render_position(velocity)),
        emitting: true, suppress_wind: false, joints, scale,
    }
}

/// One 1x1 material per resolved player skin variant, uploaded through the
/// existing dynamic-model material cache. The caller already applied OpenJK's
/// BG_ValidateSkinForTeam (and cg_forceModel) before choosing this override.
/// Do not derive the visual variant from a gametype/team a second time: FFA
/// players can explicitly select model/red and model/blue too.
fn collision_world_player_texture(
    skin_name: &str, color_override: Option<[u8; 3]>,
) -> Arc<crate::materials::TextureData> {
    use std::sync::OnceLock;
    fn solid(label: &str, rgb: [u8; 3]) -> Arc<crate::materials::TextureData> {
        Arc::new(crate::materials::TextureData {
            label: label.to_owned(),
            source: None,
            width: 1,
            height: 1,
            rgba: vec![rgb[0], rgb[1], rgb[2], 255].into(),
            rgba16f: None,
            mip_level_count: 1,
            clamp: true,
            srgb: true,
        })
    }
    static GREEN: OnceLock<Arc<crate::materials::TextureData>> = OnceLock::new();
    static RED: OnceLock<Arc<crate::materials::TextureData>> = OnceLock::new();
    static BLUE: OnceLock<Arc<crate::materials::TextureData>> = OnceLock::new();
    // Resolved model_red / model_blue skins and custom _red/_blue team
    // variants follow the same model-selection decision as the normal path.
    // The colorOverride is how OpenJK represents special Jedi/RGB team skins.
    let variant = skin_name.rsplit('_').next().unwrap_or(skin_name);
    let red = color_override.is_some_and(|rgb| rgb[0] > rgb[2])
        || variant.eq_ignore_ascii_case("red");
    let blue = color_override.is_some_and(|rgb| rgb[2] > rgb[0])
        || variant.eq_ignore_ascii_case("blue");
    if red {
        Arc::clone(RED.get_or_init(|| solid("collision-world-player-red", [158, 43, 39])))
    } else if blue {
        Arc::clone(BLUE.get_or_init(|| solid("collision-world-player-blue", [43, 83, 158])))
    } else {
        Arc::clone(GREEN.get_or_init(|| solid("collision-world-player-green", [43, 158, 73])))
    }
}

/// All equipped Ghoul2 weapons and saber hilts reuse one opaque gunmetal
/// texel in collision-world mode.  It is created only on first use, and the
/// ordinary renderer's material cache shares it across players/models.
pub fn collision_world_equipment_texture() -> Arc<crate::materials::TextureData> {
    use std::sync::OnceLock;
    static GUNMETAL: OnceLock<Arc<crate::materials::TextureData>> = OnceLock::new();
    Arc::clone(GUNMETAL.get_or_init(|| Arc::new(crate::materials::TextureData {
        label: "collision-world-equipment-gunmetal".to_owned(),
        source: None,
        width: 1,
        height: 1,
        rgba: vec![53, 61, 71, 255].into(),
        rgba16f: None,
        mip_level_count: 1,
        clamp: true,
        srgb: true,
    })))
}

/// MVSDK CG_FootstepForSurface + JK2MV G2API_GetBoltMatrix (MP path).
/// This ports the public matrix conversion, not the NoReconstruct cache lifetime.
fn jk2_lumbar_footstep_ray(
    bolt: Matrix3x4,
    lerp_angles: [f32; 3],
    lerp_origin: [f32; 3],
    model_scale: [f32; 3],
) -> ([f32; 3], [f32; 3]) {
    let world_axis = angles_to_axis([0.0, lerp_angles[1], lerp_angles[2]]);
    // The MP API scales only translation; zero scale components mean unchanged.
    let mut point = [bolt[0][3], bolt[1][3], bolt[2][3]];
    for (component, scale) in point.iter_mut().zip(model_scale) {
        if scale != 0.0 {
            *component *= scale;
        }
    }
    // G2API_GetBoltMatrix postmultiplies world*bolt by Create_Matrix(0,270,0).
    // Only its negative Y column is needed; the postrotation leaves origin alone.
    let post_y = angles_to_axis([0.0, 270.0, 0.0])[1];
    let mut local = [0.0; 3];
    for (j, out) in local.iter_mut().enumerate() {
        *out = -(bolt[j][0] * post_y[0]
            + bolt[j][1] * post_y[1]
            + bolt[j][2] * post_y[2]);
    }
    let mut down = [0.0; 3];
    for (j, out) in down.iter_mut().enumerate() {
        *out = world_axis[0][j] * local[0]
            + world_axis[1][j] * local[1]
            + world_axis[2][j] * local[2];
    }
    // The multiplayer bolt API does not normalize this direction.
    (transform_jka_model_point(point, world_axis, lerp_origin), down)
}

/// TaystJK `CG_Player` (`cg_players.c`): `EF_NODRAW` and
/// `EF2_SHIP_DEATH` suppress *all* Ghoul2 presentation, not just shadows.
/// Use this for both packet entities and the separately synthesized local
/// playerState entity: pilots in enclosed fighters are EF_NODRAW.
pub(super) fn cg_player_hidden_by_server_flags(e_flags: i32, e_flags2: i32) -> bool {
    (e_flags & EF_NODRAW != 0) || (e_flags2 & EF2_SHIP_DEATH != 0)
}

/// Keep local profile deformation attached to the connection-owned ET_PLAYER
/// only, not the spectated target, NPCs, corpses, or demo actors.
pub(super) fn local_body_for_entity(
    entity_type: i32,
    entity_number: u16,
    client_num: usize,
    owner_override: Option<Option<usize>>,
    viewer_client: i32,
) -> bool {
    entity_type == ET_PLAYER
        && usize::from(entity_number) == client_num
        && match owner_override {
            Some(owner) => owner == Some(client_num),
            None if viewer_client < 0 => client_num == 0, // standalone/offline fallback
            None => usize::try_from(viewer_client).ok() == Some(client_num),
        }
}

/// `CS_PLAYERS` metadata as this client presents it: `cg_forceModel` first, then
/// the Siege class model, which stays authoritative. `viewer` is only needed
/// with forced models.
pub(super) fn presented_client_info(
    game: &ClientGameState,
    client_num: usize,
    siege_classes: &[jka_assets::siege::SiegeClassVisual],
    forced_models: Option<&ForcedPlayerModels>,
    viewer: Option<&crate::cgame::ClientInfo>,
) -> Option<crate::cgame::ClientInfo> {
    let mut info = game.client_info(client_num, siege_classes)?;
    if let Some(forced) = forced_models {
        forced.apply_to(&mut info, viewer);
        // TaystJK applies Siege class forcedModel/forcedSkin after
        // cg_forceModel, so class-required visuals remain authoritative.
        if info.gametype == GT_SIEGE {
            if let Some(class) = find_siege_class_visual(siege_classes, &info.siege_class) {
                if !class.forced_model.is_empty() {
                    info.model_name.clone_from(&class.forced_model);
                }
                if !class.forced_skin.is_empty() {
                    info.skin_name.clone_from(&class.forced_skin);
                }
            }
        }
    }
    Some(info)
}

impl PlayerPresenter {
    /// CG_NewClientInfo/CG_RegisterClientModelname normalize team presentation
    /// before model registration. Runs after any cg_forceModel rewrite, so model
    /// caching and async requests see the final team skin.
    pub(super) fn normalize_team_skin(&self, info: &mut crate::cgame::ClientInfo) {
        info.team_color_override = if info.gametype >= crate::cgame::GT_TEAM
            && info.gametype != crate::cgame::GT_SIEGE
            && !info.jedi_v_merc
        {
            crate::cgame::validate_skin_for_team(
                &info.model_name,
                &mut info.skin_name,
                info.team,
                |qpath| self.assets.contains_qpath(qpath),
            )
        } else {
            None
        };
    }

    /// TaystJK CG_Player: PW_CLOAKED drives a per-centity 2000ms transition.
    /// Update this even for the first-person body (which isn't rasterized).
    fn cloak_visual(&mut self, entity: &PresentedEntity, current_time: i32) -> CloakVisual {
        if entity.entity_type != ET_PLAYER && entity.entity_type != ET_NPC {
            return CloakVisual::Normal;
        }
        let cloaked = entity.state.field_i32("powerups").unwrap_or(0)
            & (1 << PW_CLOAKED) != 0;
        let previous = self.cloak_states.get(&entity.number).copied();
        let (state, visual) = if (2..=5).contains(&self.japro.render_to_texture_fx) {
            CloakState::advance_predator(previous, cloaked, current_time)
        } else {
            CloakState::advance(previous, cloaked, current_time)
        };
        self.cloak_states.insert(entity.number, state);
        // CG_Player: FP_SEE reveals OTHER players, not the viewer's own cloak.
        if self.viewer_force_see && i32::from(entity.number) != self.viewer_client {
            CloakVisual::Normal
        } else {
            visual
        }
    }

    /// Right-hand attachment evaluated from the current player animation pose.
    pub fn grapple_hand(&self, owner: u16) -> Option<[f32; 3]> {
        self.grapple_hands.get(&owner).copied()
    }

    /// Presentation only. No network weapon change or mutation of the attached
    /// weapon slots. The local owner alone gets a fishing grip capture.
    pub fn set_fishing_owner(&mut self, owner: Option<u16>) {
        self.fishing_owner = owner;
        self.fishing_hand = None;
    }

    pub fn set_fishing_torso(&mut self,animation:Option<&'static str>){self.fishing_torso=animation;}
    pub fn set_fishing_portrait(&mut self,enabled:bool){self.fishing_portrait=enabled;self.fishing_portrait_hand=None;}
    pub fn fishing_portrait_hand(&self)->Option<[f32;3]>{self.fishing_portrait_hand}

    pub fn set_remote_fishing_owners(&mut self,mask:u32){self.remote_fishing_owners=mask;self.remote_fishing_hands.clear();}
    pub fn remote_fishing_hands(&self)->&HashMap<u16,(SaberGrip,[f32;3],i32)>{&self.remote_fishing_hands}
    pub fn set_fish_sling(&mut self, local:Option<(u16,crate::profile_wire::FishSling)>, remote:bool){
        self.fish_sling_local=local;self.fish_sling_remote=remote;self.fish_sling_anchors.clear();
    }
    pub fn fish_sling_anchors(&self)->&HashMap<u16,FishAnchor>{&self.fish_sling_anchors}
    pub fn fishing_hand(&self) -> Option<SaberGrip> {
        self.fishing_hand
    }

    pub fn present_snapshot_players(
        &mut self,
        entities: &[PresentedEntity],
        game: &ClientGameState,
        siege_classes: &[jka_assets::siege::SiegeClassVisual],
        current_time: i32,
        preserve_entity: Option<u16>,
        hidden_first_person_entity: Option<u16>,
        view: Option<Ghoul2PresentationView>,
        forced_models: Option<&ForcedPlayerModels>,
    ) -> Vec<DynamicModelSurface> {
        self.stage_time_ms = current_time;
        self.retain_dynamic_gib_sources(current_time);
        self.ninja_fire_pose = None;
        self.rage_flames.clear();
        if jka_river::river_ninja::wake_joints_requested() {
            self.river_ninja_bones.get_or_insert_with(HashMap::new).clear();
        } else {
            self.river_ninja_bones = None;
        }
        self.grapple_owners.clear();
        self.grapple_hands.clear();
        self.monster_holds.clear();
        self.monster_holds.extend(entities.iter()
            .filter(|entity| entity.entity_type != ET_BODY)
            .filter_map(|entity| crate::cgame::monster_holder(|name| entity.state.field_i32(name)))
            .chain(game.current_snapshot().and_then(|snapshot|
                crate::cgame::monster_holder(|name| snapshot.player_state.field_i32(name))))
            .map(|holder| (holder, None)));
        self.fishing_hand = None;
        self.fishing_portrait_hand=None;
        self.remote_fishing_hands.clear();
        self.fish_sling_anchors.clear();
        // Network missiles identify grapple owners in jaPRO / JA+. Reusing
        // this set later in present_player keeps Ghoul2 bolt work strictly
        // limited to actively grappling characters.
        if game.is_japro() || game.is_japlus() {
            for ent in entities.iter().filter(|ent| ent.entity_type == crate::cgame::ET_MISSILE) {
                if game.duel_hides_missile(ent) { continue; }
                if let Some(owner) = crate::cgame::grapple::grapple_owner(ent, game) {
                    self.grapple_owners.insert(owner);
                }
            }
        }
        self.studio_bones.clear();
        self.studio_saber_tips.clear();
        if !self.dynamic_cuts.reference_inline { crate::emotes::network::set_render_time(current_time); }
        self.japro_cinfo2 = game.japro_cinfo2();
        self.cold_breath_effects = game.cold_breath_effects();
        let breath_view = view.filter(|_| self.breath_due(entities, preserve_entity, current_time));
        self.cloth.begin_frame(current_time);
        self.stage_view_position = view.map(|view| view.position.to_array());
        // JK2 MVSDK's CG_FootstepForSurface ALWAYS uses CG_Trace (brush models
        // and solid entities included). Preserve the original allocation-free
        // JKA world-only path unless its diagnostic cg_footstepTrace is enabled.
        self.expire_saber_gore_hits(current_time);
        if breath_view.is_some()
            || !self.saber_gore_hits.is_empty()
            || self.pending_gore.iter().any(|hit| hit.trace && hit.time <= current_time)
            || self.footstep_trace
            || (jka_assets::pk3::active_jk2().is_some() && self.footstep_stages.sounds)
        {
            crate::net::solid_entities_into(entities, current_time, &mut self.presentation_solids);
        }
        self.breath_view_contents = breath_view.map_or(0, |view| self.breath_contents(view));
        // TaystJK CG_Player reads the viewing player's authoritative snapshot.
        // Never use the target's forcePowersActive to decide whether we see it.
        self.force_sight_level = 0;
        self.force_sight_team = 0;
        self.force_sight_gametype = game.gametype();
        let japlus_cinfo = game.japlus_cinfo();
        let mut viewer_alt_dim_eflags = 0;
        self.viewer_force_see = false;
        if let Some(snapshot) = game.current_snapshot() {
            viewer_alt_dim_eflags = snapshot.player_state.field_i32("eFlags").unwrap_or(0);
            let ps = &snapshot.player_state;
            if ps.field_i32("fd.forcePowersActive").unwrap_or(0) & (1 << FP_SEE) != 0 {
                self.force_sight_level = ps.field_i32("fd.forcePowerLevel[FP_SEE]")
                    .unwrap_or(1).clamp(1, 3);
            }
            self.force_sight_team = ps.persistant[3]; // PERS_TEAM
            let viewer_client = snapshot.player_state.field_i32("clientNum").unwrap_or(-1);
            if viewer_client != self.viewer_client {
                self.viewer_foot_bolts = None;
                self.viewer_anim_debug = None;
            }
            self.viewer_client = viewer_client;
            self.viewer_dueling = snapshot
                .player_state
                .field_i32("duelInProgress")
                .unwrap_or(0)
                != 0;
            self.viewer_force_see = snapshot.player_state
                .field_i32("fd.forcePowersActive")
                .unwrap_or(0) & (1 << FP_SEE) != 0; // TaystJK FP_SEE=14
            self.viewer_style = viewer_style_from(
                &snapshot.player_state,
                game.is_japro(),
                game.is_japlus(),
                game.japlus_duel_alpha().unwrap_or(0),
                game.plugin_disable(),
                self.japro.style_player,
            );
        }
        // Keep the disabled path effectively free: only parse the viewer's
        // ClientInfo when a force-model override is actually enabled.
        let viewer_info = forced_models.and_then(|_| {
            usize::try_from(self.viewer_client)
                .ok()
                .and_then(|client| game.client_info(client, siege_classes))
        });
        let mut draws = Vec::new();
        let mut live_entities = HashSet::new();
        let mut live_ragdolls = HashSet::new();
        let mut live_detached_limbs = HashSet::new();
        let mut limb_diagnostics = HashSet::new();
        let mut detached_entities = Vec::new();
        if let Some(entity_num) = preserve_entity {
            // The local/followed player is presented separately just like
            // OpenJK's predictedPlayerEntity, but it still owns persistent
            // centity/playerEntity state across frames.
            live_entities.insert(entity_num);
        }
        live_entities.extend(self.external_live_entities.iter().copied());
        // CG_Player resolves lookTarget against cg_entities before BG_G2PlayerAngles.
        let entity_origins = entities
            .iter()
            .map(|entity| (entity.number, entity.origin))
            .collect::<HashMap<_, _>>();
        self.duel_shell_gray = self.duel_shell_brightness(game, &entity_origins, preserve_entity);
        // TaystJK: base_enhanced servers do not get the held Absorb shell.
        self.show_held_absorb = self.always_show_absorb && !game.is_base_enhanced();

        // Authoritative dismemberment is transmitted as ET_GENERAL/G2_MODEL_PART.
        // Apply the source surface mutation before CG_Player draws the corpse,
        // then draw the detached copies after source poses have been evaluated.
        let dismemberment_level = self.ragdolls.dismemberment_level();
        // cg_dismemberStyle 1 replaces the server's G2_MODEL_PART limbs with
        // client saber cuts; the authored sever path then stays idle.
        if dismemberment_level == 0 || self.dynamic_cuts_on() {
            self.dismembered.clear();
            self.dismember_source_snaps.clear();
            self.detached_limb_visuals.clear();
        } else {
            // OpenJK CG_ReattachLimb restores a living client instance.
            for entity in entities
                .iter()
                .filter(|entity| entity.entity_type == ET_PLAYER || entity.entity_type == ET_NPC)
            {
                if entity.state.field_i32("eFlags").unwrap_or(0) & EF_DEAD == 0 {
                    self.dismembered.remove(&entity.number);
                }
            }
            for entity in entities {
                let Some(source) = dismember_source_entity(entity) else {
                    continue;
                };
                let Some(part) = DismemberPart::from_model_part(
                    entity.state.field_i32("modelGhoul2").unwrap_or(0),
                ) else {
                    continue;
                };
                limb_diagnostics.insert(entity.number);
                if !part.allowed_at_level(dismemberment_level) {
                    self.report_player_status(entity.number, format!(
                        "dismember owner={source} part={part:?} blocked by cg_dismember={dismemberment_level}"
                    ));
                    continue;
                }
                // CG_General checks the owner/death pose only when creating
                // the Ghoul2 copy. Existing limbs survive the owner's removal
                // or respawn and must not sever the new living instance.
                let generation = super::bodies::dismemberment::dismember_generation(entity, source, part);
                if self.detached_limb_visuals.get(&entity.number)
                    .is_some_and(|visual| visual.generation == generation)
                {
                    live_detached_limbs.insert(entity.number);
                    detached_entities.push(entity);
                    continue;
                }
                let Some(source_entity) =
                    entities.iter().find(|candidate| candidate.number == source)
                else {
                    self.report_player_status(entity.number, format!(
                        "dismember owner={source} part={part:?} waiting for source entity"
                    ));
                    continue;
                };
                // Match CG_General's creation gate before mutating the source
                // surfaces. At this prepass point the cached torso animation is
                // from the last presented frame; if no runtime exists yet, wait
                // rather than cutting a source before its death pose is valid.
                let presented_torso_anim = self
                    .entities
                    .get(&source)
                    .map(|runtime| runtime.animation.torso.animation_number);
                if !dismember_source_ready(source_entity, presented_torso_anim) {
                    self.report_player_status(entity.number, format!(
                        "dismember owner={source} type={} part={part:?} waiting for death pose flags={:#x} torso={} presented={presented_torso_anim:?}",
                        source_entity.entity_type,
                        source_entity.state.field_i32("eFlags").unwrap_or(0),
                        source_entity.state.field_i32("torsoAnim").unwrap_or(0),
                    ));
                    continue;
                }
                self.dismembered.entry(source).or_default().insert(part);
                live_detached_limbs.insert(entity.number);
                detached_entities.push(entity);
            }
        }

        // ET_PLAYER uses CG_Player and ET_NPC uses CG_G2Animated. ET_BODY is
        // CG_General in OpenJK; this Rust presenter still owns the shared body
        // mesh/ragdoll submission, but its weapon state comes only from ircg.
        // NPCs resolve `ci = cent->npcClient` instead of cgs.clientinfo[].
        let intermission = game.rendering_intermission();
        // TaystJK CG_AddPacketEntities submits each vehicle before its pilot
        // (cg_ents.c). Stable two-pass ordering also covers the separately
        // presented local player and prevents a one-frame-old *driver bolt.
        // Do not reorder non-vehicle players, corpses or unrelated NPCs.
        let player_entities = entities.iter().filter(|entity| {
            entity.entity_type == ET_PLAYER
                || entity.entity_type == ET_NPC
                || entity.entity_type == ET_BODY
        });
        // Players held by a monster come last, as they need its posed bolt.
        let presentation_order = |entity: &PresentedEntity| {
            if entity.entity_type == ET_NPC
                && entity.state.field_i32("NPC_class").unwrap_or(0) == crate::cgame::CLASS_VEHICLE
            {
                0
            } else if entity.entity_type != ET_BODY
                && crate::cgame::monster_holder(|name| entity.state.field_i32(name)).is_some()
            {
                2
            } else {
                1
            }
        };
        let ordered_entities = (0..3).flat_map(|pass| player_entities.clone()
            .filter(move |entity| presentation_order(entity) == pass));
        for entity in ordered_entities {
            // Hidden intermission entities remain live centities in TaystJK;
            // only their CG_AddCEntity presentation is skipped. Preserve the
            // cached Ghoul2 owner while withholding its draw/update work.
            live_entities.insert(entity.number);
            // TaystJK CG_AddCEntity suppresses ET_PLAYER outright during
            // intermission and suppresses ET_NPC only for vehicles. ET_BODY
            // intentionally remains eligible, matching the original switch.
            if suppressed_during_intermission(intermission, entity) {
                continue;
            }
            let entity_eflags = entity.state.field_i32("eFlags").unwrap_or(0);
            if entity.entity_type == ET_BODY
                || entity_eflags & (EF_DEAD | EF_RAG) != 0
                || self.force_gripped_entities.contains(&entity.number)
            {
                live_ragdolls.insert(entity.number);
            }

            // OpenJK CG_AddPacketEntities first synthesizes/adds the predicted
            // player from playerState, then explicitly skips that same client
            // number while walking snapshot entities. `preserve_entity` is our
            // separately-presented local/followed player, so presenting the
            // snapshot copy here as well queues a second SaberBlade for the same
            // (entity,saber,blade) key. If the two poses disagree about wall
            // contact, the later copy clears haveOldPos every frame and saber
            // marks can never connect. Keep it live, but do not present it twice.
            if preserve_entity == Some(entity.number) {
                continue;
            }

            // CG_Player returns before animating or submitting anything for
            // EF_NODRAW (e.g. NPCs a spawner is still holding, parked with
            // anim 0) and EF2_SHIP_DEATH; the centity itself stays alive.
            if cg_player_hidden_by_server_flags(
                entity.state.field_i32("eFlags").unwrap_or(0),
                entity.state.field_i32("eFlags2").unwrap_or(0),
            ) {
                continue;
            }
            self.look = crate::japro_cg::Appearance::NORMAL;
            if entity.entity_type == ET_PLAYER {
                self.look = crate::japro_cg::classify(
                    &self.viewer_style,
                    i32::from(entity.number),
                    entity.state.field_i32("bolt1").unwrap_or(0),
                    entity_eflags & EF_DEAD != 0,
                );
                if self.look.ghost == crate::japro_cg::Ghost::None
                    && crate::japro_cg::ja_plus_other_dimension(
                        japlus_cinfo,
                        self.viewer_client,
                        viewer_alt_dim_eflags,
                        i32::from(entity.number),
                        entity_eflags,
                    )
                {
                    // TaystJK RF_FORCE_ENT_ALPHA: apply cp_altDimAlpha only
                    // when drawing the normal player skin, not custom ghosts.
                    self.look.force_alpha = Some(self.japro.alt_dim_alpha.clamp(1, 255));
                }
                if !self.look.visible {
                    // CG_Player returns before animating, shadowing or adding
                    // sprites: dueling/racing bystanders simply do not exist.
                    continue;
                }
            } else if entity.entity_type == ET_BODY
                && self.viewer_style.dueling
                && self.viewer_style.japro
            {
                // CG_General hides corpses from a jaPRO duelist's view.
                continue;
            }
            // TaystJK CG_Player checks the viewer's bit in the four
            // `trickedentindex` masks before submitting the Ghoul2 body.
            // JA+ can also send these masks; the old port only
            // applied that check to sprites/cosmetics/shadows, leaving the
            // entire player visible. This recorded JA+ demo has client 31 set
            // in entity 8's trickedentindex2 and no EF_ALT_DIM capability bit.
            let mut body_alpha = 1.0_f32;
            if entity.entity_type == ET_PLAYER {
                let tricked = entity_is_mind_tricked(entity, self.viewer_client);
                let previous = self.mind_trick_fades.get(&entity.number).copied();
                let fade = MindTrickFade::advance(previous, current_time, tricked);
                if tricked || fade.alpha < 255.0 {
                    self.mind_trick_fades.insert(entity.number, fade);
                } else {
                    self.mind_trick_fades.remove(&entity.number);
                }
                if tricked && fade.alpha <= 1.0 {
                    self.report_player_status(entity.number,
                        "submitted=0 reason=CG_IsMindTricked(viewer)".to_owned());
                    // Do not draw an orphan saber or player effects either.
                    continue;
                }
                body_alpha = fade.alpha / 255.0;
            }
            if entity.entity_type == ET_PLAYER && entity_eflags & EF_DISINTEGRATION == 0 {
                self.queue_blob_shadow(entity, None);
            }
            if entity.entity_type == ET_NPC
                && entity.state.field_i32("NPC_class").unwrap_or(0) == crate::cgame::CLASS_VEHICLE
            {
                match self.present_vehicle_static(entity, game, current_time, view) {
                    Ok(mut vehicle_draws) => {
                        self.report_player_status(
                            entity.number,
                            format!(
                                "vehicle submitted={}",
                                usize::from(!vehicle_draws.is_empty())
                            ),
                        );
                        draws.append(&mut vehicle_draws);
                    }
                    Err(error) => self.report_player_status(
                        entity.number,
                        format!("vehicle submitted=0 reason={error}"),
                    ),
                }
                continue;
            }

            let (client_num, info, npc_model_request) = if entity.entity_type == ET_NPC {
                match game.npc_model_request(&entity.state) {
                    Ok(request) => (
                        usize::from(entity.number),
                        request.client_info.clone(),
                        Some(request),
                    ),
                    Err(reason) => {
                        self.report_player_status(
                            entity.number,
                            format!("npc submitted=0 reason={reason}"),
                        );
                        continue;
                    }
                }
            } else {
                let client_num = entity
                    .state
                    .field_i32("clientNum")
                    .unwrap_or(i32::from(entity.number));
                let Ok(client_num) = usize::try_from(client_num) else {
                    self.report_player_status(
                        entity.number,
                        format!("clientNum={client_num} submitted=0 reason=invalid-client"),
                    );
                    continue;
                };
                let Some(info) = presented_client_info(
                    game, client_num, siege_classes, forced_models, viewer_info.as_ref(),
                ) else {
                    self.report_player_status(
                        entity.number,
                        format!("clientNum={client_num} submitted=0 reason=missing-client-info"),
                    );
                    continue;
                };
                (client_num, info, None)
            };

            let look_target_origin = openjk_look_target_origin(entity, &entity_origins);
            let hidden = hidden_first_person_entity == Some(entity.number);
            // cg_fpls for first-person demo follow/Studio views: keep the
            // Ghoul2 instance and its saber, turn the body surfaces off.
            let weapon = entity.state.field_i32("weapon").unwrap_or(0);
            let fpls = hidden && self.studio_fpls && matches!(weapon, 2 | 3);
            if entity_eflags & EF_DISINTEGRATION == 0 {
                self.queue_player_sprites(entity, game, current_time, !hidden);
            }
            match self.present_player(
                entity,
                &info,
                npc_model_request.as_ref(),
                current_time,
                body_alpha,
                look_target_origin,
                false,
                !hidden || fpls,
                fpls,
                view,
                false, // Snapshot entityState does not contain authoritative pm_type.
            ) {
                Ok(mut player_draws) => {
                    if !hidden && !player_draws.is_empty()
                        && self.enemy_ground_marker_eligible(entity, info.team)
                    {
                        self.queue_ground_mark(entity, None, true, info.team);
                    }
                    draws.append(&mut player_draws);
                }
                Err(error) => {
                    self.report_player_status(
                        entity.number,
                        format!(
                            "clientNum={client_num} requested={}/{} submitted=0 reason={error}",
                            info.model_name, info.skin_name,
                        ),
                    );
                }
            }

            self.look = crate::japro_cg::Appearance::NORMAL;
            if entity.entity_type != ET_BODY && entity_eflags & EF_DISINTEGRATION == 0 {
                match self.present_thrown_saber_for_player(
                    entity,
                    &info,
                    entities,
                    game,
                    current_time,
                    body_alpha,
                ) {
                    Ok(mut saber_draws) => draws.append(&mut saber_draws),
                    Err(error) => self.report_saber_warning_once(entity.number, &error),
                }
            }
        }

        // G2_MODEL_PART is created by the server, but its old ExPhys motion is
        // only 20 Hz. Clone the exact posed Ghoul2 subtree and hand one compact
        // rigid body to Rapier; the server entity still decides that the sever
        // happened and which part it was.
        for limb in detached_entities {
            let source_num = dismember_source_entity(limb);
            let source = source_num
                .and_then(|source| entities.iter().find(|entity| entity.number == source));
            match self.present_detached_limb(limb, source, current_time, view) {
                Ok(mut limb_draws) => {
                    self.report_player_status(limb.number, format!(
                        "dismember owner={source_num:?} submitted={} surfaces={}",
                        usize::from(!limb_draws.is_empty()), limb_draws.len(),
                    ));
                    draws.append(&mut limb_draws);
                }
                Err(error) => self.report_player_status(
                    limb.number,
                    format!("dismember submitted=0 reason={error}"),
                ),
            }
        }
        self.ragdolls.retain_detached_limbs(&live_detached_limbs);
        self.detached_limb_visuals
            .retain(|entity, _| live_detached_limbs.contains(entity));
        // cg_dismemberStyle 1 pieces have no entity; each owns a sub-ragdoll.
        draws.append(&mut self.present_dynamic_cut_pieces(current_time));

        // The followed/local player may not exist in packet entities but can
        // still be an exact forceGripCripple victim. Keep that live ragdoll
        // until present_player_entity runs later in the frame.
        live_ragdolls.extend(self.force_gripped_entities.iter().copied());
        live_ragdolls.extend(self.active_impulse_ragdolls.keys().copied());
        self.entities
            .retain(|entity_num, _| live_entities.contains(entity_num));
        if self.assets.jk2_version().is_some() {
            // The Rust presenter drops out-of-PVS instances. Do not let an
            // old body handoff survive after its corresponding instance dies.
            self.body_queue_copies.retain(|entity_num, _| live_entities.contains(entity_num));
        }
        self.breath_puff_times
            .retain(|entity_num, _| live_entities.contains(entity_num));
        self.vehicle_animations
            .retain(|entity_num, _| live_entities.contains(entity_num));
        self.vehicle_snaps
            .retain(|entity_num, _| live_entities.contains(entity_num));
        self.jiggle.retain_entities(&live_entities);
        let mut live_dismember_sources = live_entities.clone();
        live_dismember_sources.extend(
            self.detached_limb_visuals
                .values()
                .map(|visual| visual.source_entity),
        );
        self.dismember_source_snaps
            .retain(|entity_num, _| live_dismember_sources.contains(entity_num));
        self.dismembered
            .retain(|entity_num, _| live_dismember_sources.contains(entity_num));
        self.ragdolls.retain_visible(&live_ragdolls);
        self.thrown_sabers
            .retain(|entity_num, _| live_entities.contains(entity_num));
        self.player_diagnostics
            .retain(|entity_num, _| live_entities.contains(entity_num) || limb_diagnostics.contains(entity_num));
        self.mind_trick_fades
            .retain(|entity_num, _| live_entities.contains(entity_num));
        self.cloak_states
            .retain(|entity_num, _| live_entities.contains(entity_num));
        self.force_refractions
            .retain(|entity_num, _| live_entities.contains(entity_num));
        self.speed_trail_history
            .retain(|entity_num, _| live_entities.contains(entity_num));
        self.speed_smear_history
            .retain(|entity_num, _| live_entities.contains(entity_num));
        self.protect_shells
            .retain(|entity_num, _| live_entities.contains(entity_num));
        self.rage_pulses
            .retain(|entity_num, _| live_entities.contains(entity_num));
        if !self.logged_first_draw && !draws.is_empty() {
            devprintln!(
                1,
                "PLAYER DRAW READY: players={} surfaces={}",
                live_entities.len(),
                draws.len(),
            );
            self.logged_first_draw = true;
        }
        draws
    }

    /// True only after the requested model or its terminal OpenJK fallback has
    /// resolved, rather than while a temporary async placeholder is visible.
    pub fn player_model_settled(&self, entity_number: u16) -> bool {
        self.entities
            .get(&entity_number)
            .is_some_and(|runtime| runtime.model_settled)
    }

    /// Present one local/followed player through the same Ghoul2/model/animation
    /// path used for snapshot players. This is deliberately not a second
    /// third-person renderer.
    /// The eyes of player `entity` at `origin`, as posed on screen (animation and client-only swim
    /// tilt included), stopped short of walls. None when it has not been posed alive or its model
    /// has no eye bolt.
    pub fn drawn_head(&self, entity: u16, origin: [f32; 3]) -> Option<[f32; 3]> {
        let offset = self.entities.get(&entity)?.head_offset?;
        Some(std::array::from_fn(|i| origin[i] + offset[i]))
    }

    /// TaystJK CG_Player under cg_fpls 1 and 2: `cg.refdef.vieworg` is the posed head bolt.
    /// The player drawn that way this frame, with the bolt in JKA coordinates.
    pub fn take_fpls_view_origin(&mut self) -> Option<(u16, [f32; 3])> {
        self.fpls_view_origin.take()
    }

    pub fn present_player_entity(
        &mut self,
        entity: &PresentedEntity,
        info: &crate::cgame::ClientInfo,
        current_time: i32,
        entity_alpha: f32,
        look_target_origin: Option<[f32; 3]>,
        force_reset: bool,
        submit_geometry: bool,
        first_person_saber: bool,
        view: Option<Ghoul2PresentationView>,
        normal_pm_movement: bool,
    ) -> Result<Vec<DynamicModelSurface>, String> {
        // The outer session dispatches ET_INVISIBLE away from CG_Player,
        // matching TaystJK CG_AddCEntity. Keep the presenter itself safe from
        // accidental direct local-player calls with an invisible entity too.
        // ET_BODY remains a separate supported corpse presentation path.
        if entity.entity_type != ET_PLAYER && entity.entity_type != ET_BODY {
            self.report_player_status(
                entity.number,
                format!("submitted=0 reason=eType={}", entity.entity_type),
            );
            return Ok(Vec::new());
        }
        // The snapshot-player loop already applies TaystJK's CG_Player
        // EF_NODRAW/EF2_SHIP_DEATH early-return. The local/followed player
        // comes from playerState instead and bypasses that loop. In the supplied
        // TIE fighter demo its playerState has eFlags=264 (EF_NODRAW | 8), so
        // missing this guard rendered a floating pilot despite the server's
        // explicit no-draw flag. Do not submit effects or advance Ghoul2 while
        // hidden: CG_Player returns before those operations too.
        if entity.entity_type != ET_BODY && cg_player_hidden_by_server_flags(
            entity.state.field_i32("eFlags").unwrap_or(0),
            entity.state.field_i32("eFlags2").unwrap_or(0),
        ) {
            self.report_player_status(entity.number, "submitted=0 reason=EF_NODRAW/EF2_SHIP_DEATH".to_owned());
            return Ok(Vec::new());
        }
        // CG_Player / CG_General: EF_DISINTEGRATION takes precedence over
        // EV_BODYFADE. A newly reused body-queue slot starts with a clean timer.
        let disintegrating = entity.state.field_i32("eFlags").unwrap_or(0)
            & EF_DISINTEGRATION != 0;
        if disintegrating {
            let started = self.disintegration_start.entry(entity.number).or_insert(current_time);
            if current_time < *started { *started = current_time; }
            if current_time.saturating_sub(*started) > 1500 {
                return Ok(Vec::new());
            }
        } else {
            self.disintegration_start.remove(&entity.number);
            self.disintegration_smoke_last.remove(&entity.number);
        }
        self.look = crate::japro_cg::Appearance::NORMAL;
        if entity.entity_type != ET_BODY && !disintegrating
            && entity.state.field_i32("eFlags").unwrap_or(0) & EF_NODRAW == 0
            && entity.state.field_i32("eFlags2").unwrap_or(0) & EF2_SHIP_DEATH == 0
        {
            self.queue_blob_shadow(entity, None);
        }
        if entity.entity_type == ET_PLAYER && i32::from(entity.number) == self.viewer_client {
            self.viewer_anim_debug = None;
        }
        let mut result = self.present_player(
            entity,
            info,
            None,
            current_time,
            entity_alpha,
            look_target_origin,
            force_reset,
            submit_geometry,
            first_person_saber,
            view,
            normal_pm_movement,
        );
        if let Err(error) = &result {
            if error.starts_with("Ghoul2 ") {
                // A visual pose failure must not escape GameSession::advance
                // and tear down a live connection. Recreate this entity's
                // animation state next frame; retain its cached model/assets.
                log::warn!("player {} pose skipped: {error}", entity.number);
                self.entities.remove(&entity.number);
                result = Ok(Vec::new());
            }
        }
        if entity.entity_type == ET_PLAYER && i32::from(entity.number) == self.viewer_client {
            let surfaces = result.as_ref().map_or(0, |draws| draws.len() as u32);
            let debug = self
                .viewer_anim_debug
                .get_or_insert_with(ViewerAnimDebug::default);
            debug.call_time = current_time;
            debug.submit_geometry = submit_geometry;
            debug.surfaces = surfaces;
        }
        result
    }

    /// Present a visual-only race ghost through the same player model/animation
    /// path without player sprites, blob shadows, gameplay classification, or RT
    /// shadow casting. Geometry still uses the normal depth test and view culling.
    pub fn present_race_ghost_entity(
        &mut self,
        entity: &PresentedEntity,
        info: &crate::cgame::ClientInfo,
        current_time: i32,
        entity_alpha: f32,
        force_reset: bool,
        view: Option<Ghoul2PresentationView>,
        studio_sabers: bool,
        studio_audio: bool,
    ) -> Result<Vec<DynamicModelSurface>, String> {
        let previous_look = self.look;
        self.look = crate::japro_cg::Appearance::NORMAL;
        let footstep_count = self.footsteps.len();
        let jk2_footstep_count = self.jk2_footsteps.len();
        let fx_request_count = self.fx_requests.len();
        let footstep_stages = self.footstep_stages;
        self.footstep_stages = FootstepStages {
            sounds: studio_audio,
            effects: false,
            marks: false,
        };
        let result = self.present_player(
            entity,
            info,
            None,
            current_time,
            entity_alpha.clamp(0.02, 1.0),
            None,
            force_reset,
            true,
            false,
            view,
            false, // Race-ghost entityState does not carry authoritative pm_type.
        );
        self.look = previous_look;
        // The ghost is deliberately silent and visual-only. Do not even run
        // footstep ground traces, and let no animation/force FX escape to the
        // shared event/audio/WeaponFx queues. Cosmetic model draws are retained.
        self.footstep_stages = footstep_stages;
        if !studio_audio {
            self.footsteps.truncate(footstep_count);
            self.jk2_footsteps.truncate(jk2_footstep_count);
        }
        let ghost_fx=self.fx_requests.split_off(fx_request_count);
        if studio_sabers {
            self.fx_requests.extend(ghost_fx.into_iter().filter(|fx|matches!(fx,crate::cgame::player_presenter::PlayerFxRequest::SaberBlade{..})));
        }
        let mut draws = result?;
        for draw in &mut draws {
            draw.rt_rigid = None;
            draw.ao_glm = None;
            draw.rt_skinned_key = None;
        }
        Ok(draws)
    }

    pub(in crate::cgame::player_presenter) fn present_player(
        &mut self,
        entity: &PresentedEntity,
        info: &crate::cgame::ClientInfo,
        npc_model_request: Option<&crate::cgame::NpcModelRequest>,
        current_time: i32,
        entity_alpha: f32,
        look_target_origin: Option<[f32; 3]>,
        force_reset: bool,
        submit_geometry: bool,
        first_person_saber: bool,
        view: Option<Ghoul2PresentationView>,
        normal_pm_movement: bool,
    ) -> Result<Vec<DynamicModelSurface>, String> {
        // CG_Player adjusts the rider's lerpOrigin and yaw from the vehicle
        // before CG_G2PlayerAngles and before any attachment/skin submissions.
        let held_entity = self.monster_held_entity(entity);
        let held_by_monster = held_entity.is_some();
        let attached_entity = match held_entity {
            Some(held) => Some(held),
            None => self.vehicle_attached_entity(entity, current_time)?,
        };
        let entity = attached_entity.as_ref().unwrap_or(entity);
        // Snapshot entities call present_player directly, bypassing
        // present_player_entity. Keep the TaystJK timers and corpse fade at
        // the shared Ghoul2 entry so *remote* corpses animate as well.
        let disintegrating = matches!(entity.entity_type, ET_PLAYER | ET_BODY)
            && entity.state.field_i32("eFlags").unwrap_or(0) & EF_DISINTEGRATION != 0;
        if disintegrating {
            let started = self.disintegration_start.entry(entity.number).or_insert(current_time);
            if current_time < *started { *started = current_time; }
            if current_time.saturating_sub(*started) > 1500 {
                return Ok(Vec::new());
            }
        } else {
            self.disintegration_start.remove(&entity.number);
            self.disintegration_smoke_last.remove(&entity.number);
        }
        let mut entity_alpha = entity_alpha;
        if entity.entity_type == ET_BODY && !disintegrating {
            if let Some(&started) = self.body_fade.get(&entity.number) {
                // TaystJK CG_General: alpha = 254 - elapsed * 0.08.
                let byte = 254.0 - current_time.saturating_sub(started).max(0) as f32 * 0.08;
                if byte < 1.0 { return Ok(Vec::new()); }
                entity_alpha *= byte / 255.0;
            }
        }
        self.poll_asset_completions();

        let mut team_info = info.clone();
        if npc_model_request.is_none() {
            self.normalize_team_skin(&mut team_info);
        } else {
            team_info.team_color_override = None;
        }
        // EntityState.clientNum and the current camera/viewed client are not
        // proof of local ownership. In particular, following someone while
        // spectating must not attach this client's sliders to their body.
        team_info.local_body = npc_model_request.is_none()
            && local_body_for_entity(
                entity.entity_type,
                entity.number,
                team_info.client_num,
                self.local_body_owner,
                self.viewer_client,
            );
        let info = &team_info;

        let requested_model_name = npc_model_request
            .map(|request| request.model_qpath.as_str())
            .unwrap_or(info.model_name.as_str());
        let requested_skin_name = npc_model_request
            .and_then(|request| request.skin_qpath.as_deref())
            .unwrap_or(info.skin_name.as_str());
        let cached_model = self
            .entities
            .get(&entity.number)
            .filter(|runtime| {
                runtime.model_settled
                    && (npc_model_request.is_some() || runtime.model_key == self.player_model_key(info))
                    && runtime
                        .requested_model_name
                        .eq_ignore_ascii_case(requested_model_name)
                    && runtime
                        .requested_skin_name
                        .eq_ignore_ascii_case(requested_skin_name)
            })
            .map(|runtime| Arc::clone(&runtime.model));
        let (model, model_settled) = if let Some(model) = cached_model {
            (model, true)
        } else if !self.async_loading_enabled() {
            if let Some(request) = npc_model_request {
                (self.load_npc_model(request)?, true)
            } else {
                (self.load_model(info)?, true)
            }
        } else {
            let resolution = if let Some(request) = npc_model_request {
                self.resolve_npc_model_async(request)
            } else {
                self.resolve_player_model_async(info)
            };
            match resolution {
                ModelResolution::Ready(model) => (model, true),
                ModelResolution::Provisional(model) => match self.entities.get(&entity.number) {
                    Some(runtime) => (Arc::clone(&runtime.model), false),
                    None => (model, false),
                },
                ModelResolution::Loading => match self.entities.get(&entity.number) {
                    // Async NPC model changes may keep their own last exact body
                    // while the new model loads, but never borrow a player
                    // fallback/runtime (Kyle/Jan) from this entity slot.
                    Some(runtime)
                        if npc_model_request.is_none() || runtime.model.key.starts_with("npc:") =>
                    {
                        (Arc::clone(&runtime.model), false)
                    }
                    _ => return Ok(Vec::new()),
                },
                ModelResolution::Failed(error) => match self.entities.get(&entity.number) {
                    Some(runtime)
                        if npc_model_request.is_none() || runtime.model.key.starts_with("npc:") =>
                    {
                        (Arc::clone(&runtime.model), true)
                    }
                    _ => return Err(error),
                },
            }
        };
        // NPC blobs need the actual model chosen by registration, not the
        // player-sized guess formerly emitted before model lookup. Race ghosts
        // do not carry an NPC model request and cannot enter this path.
        if npc_model_request.is_some() && self.npc_blob_shadow_enabled(entity) {
            if let Some(radius) = model.blob_bind_radius() {
                self.queue_blob_shadow(entity, Some(radius));
            }
        }
        let local_emote = if entity.entity_type == ET_PLAYER
            && npc_model_request.is_none()
        {
            if let Some(active) = (!self.dynamic_cuts.reference_inline).then(|| crate::emotes::network::player_preview(entity.number, self.viewer_client, current_time)).flatten() {
                match self.load_emote_gla(&active.emote.gla) {
                    Ok(gla) if crate::emotes::pose_plan(&gla, &model.gla).is_ok()
                        && active.emote.end_frame as usize <= active.emote.pose.as_ref().map_or(gla.num_frames, |p| p.frames) => Some((active, gla)),
                    _ => None,
                }
            } else { None }
        } else { None };
        // OpenJK loads a client's selected saber definitions/models as part of
        // client/Ghoul2 setup, not only on the first frame the saber happens to
        // be visible. Keep the assets cached up front and let currentState.weapon
        // decide whether they are actually attached/rendered this frame. Server
        // weapon-disable rules affect what the server grants; they must not hide
        // a weapon that is explicitly present in a snapshot.
        self.register_client_saber_assets(info, entity.number);

        let mut recreate = self
            .entities
            .get(&entity.number)
            .is_none_or(|runtime| runtime.model_key != model.key);
        if recreate {
            // A model swap using the same animation source keeps the running
            // animation/angle state instead of restarting the player.
            if let Some(runtime) = self
                .entities
                .get_mut(&entity.number)
                .filter(|runtime| Arc::ptr_eq(&runtime.model.animation_gla, &model.animation_gla))
            {
                if !runtime.model.shares_mesh_pose_binding(&model) {
                    runtime.bone_smooth_history = None;
                    runtime.source_jiggle_sim = None;
                }
                runtime.model_key.clone_from(&model.key);
                runtime.model = Arc::clone(&model);
                recreate = false;
            }
        }
        if !recreate {
            // Same key, different asset: a rebuilt model (jiggle remesh bounds
            // changed) shares its key with the one it replaces.
            if let Some(runtime) = self
                .entities
                .get_mut(&entity.number)
                .filter(|runtime| !Arc::ptr_eq(&runtime.model, &model))
            {
                if !runtime.model.shares_mesh_pose_binding(&model) {
                    runtime.bone_smooth_history = None;
                    runtime.source_jiggle_sim = None;
                }
                runtime.model = Arc::clone(&model);
            }
        }
        if recreate {
            let animation = PlayerAnimationState::new(&model.animation_gla, current_time)?;
            self.entities.insert(
                entity.number,
                EntityPlayerState {
                    model_key: model.key.clone(),
                    model_settled,
                    requested_model_name: requested_model_name.to_owned(),
                    requested_skin_name: requested_skin_name.to_owned(),
                    model: Arc::clone(&model),
                    animation,
                    emote_taunt: Default::default(),
                    player_angles: PlayerAngleState::reset_from_angles(entity.angles),
                    last_angle_time: current_time,
                    spine_transition: Default::default(),
                    head_look_yaw: None,
                    swim_angles: [0.0; 2],
                    swim_bank_angle: 0.0,
                    swim_angle_time: current_time,
                    swim_turn_motion: swim_tilt::SwimTurnMotion::default(),
                    head_offset: None,
                    move_lean: MoveLeanState::default(),
                    last_e_flags: entity.state.field_i32("eFlags").unwrap_or(0),
                    last_client_num: entity
                        .state
                        .field_i32("clientNum")
                        .unwrap_or(i32::from(entity.number)),
                    ghoul2_weapon: None,
                    cent_weapon: 0,
                    attached_weapon: None,
                    primary_saber_attached: false,
                    secondary_saber_attached: false,
                    saber_names: [info.saber_name.clone(), info.saber2_name.clone()],
                    bone_smooth_history: None,
                    bone_smooth_time: current_time,
                    source_jiggle_sim: None,
                },
            );
        }

        let body_copy = if entity.entity_type == ET_BODY {
            self.body_queue_copies
                .get(&entity.number)
                .copied()
                .filter(|copy| usize::from(copy.source_client) == info.client_num)
        } else {
            None
        };

        let e_flags = entity.state.field_i32("eFlags").unwrap_or(0);
        let client_num = entity
            .state
            .field_i32("clientNum")
            .unwrap_or(i32::from(entity.number));
        let head_look_mode = self.head_look_mode;
        let swim_tilt_strength = self.swim_tilt;
        let swim_bank_strength = self.swim_turn_bank;
        let move_lean_strength = self.move_lean;
        let jk2_lean_fix = self.jk2_lean_fix;
        let hair_spring_mode = self.hair_spring_mode();
        let cut_hand_detached = self.dynamic_cut_hand_detached(entity.number);
        let runtime = self
            .entities
            .get_mut(&entity.number)
            .ok_or_else(|| "player animation state disappeared".to_owned())?;
        if runtime.model_settled != model_settled
            || !runtime
                .requested_model_name
                .eq_ignore_ascii_case(requested_model_name)
            || !runtime
                .requested_skin_name
                .eq_ignore_ascii_case(requested_skin_name)
        {
            runtime.model_settled = model_settled;
            runtime.requested_model_name = requested_model_name.to_owned();
            runtime.requested_skin_name = requested_skin_name.to_owned();
        }
        let previous_e_flags = runtime.last_e_flags;
        let time_rewound = current_time < runtime.last_angle_time;
        // CG_SetInitialSnapshot calls CG_ResetEntity for every entity, and
        // CG_TransitionEntity does the same whenever interpolation breaks. A
        // newly-created Rust runtime is the initial-snapshot/PVS equivalent.
        let jk2_version = self.assets.jk2_version();
        let jk2_body = jk2_version.is_some() && entity.entity_type == ET_BODY && model.humanoid;
        let copied_dead_source = !recreate && body_copy.is_some() && previous_e_flags & EF_DEAD != 0;
        let reset_player_entity = recreate
            || (jk2_body && time_rewound)
            || (!jk2_body && openjk_player_entity_needs_reset(
                previous_e_flags,
                runtime.last_client_num,
                e_flags,
                client_num,
                force_reset,
                time_rewound,
            ));
        if reset_player_entity {
            self.rage_pulses.remove(&entity.number);
            if jk2_version.is_some() && entity.entity_type != ET_BODY {
                self.jk2_footstep_diag.line(current_time, || format!(
                    "ent={} RESET recreate={} force_reset={} rewind={} prev_client={} client={} old_flags={:#x} flags={:#x}",
                    entity.number, recreate, force_reset, time_rewound, runtime.last_client_num, client_num, previous_e_flags, e_flags,
                ));
            }
            // OpenJK CG_TransitionEntity -> CG_ResetEntity ->
            // CG_ResetPlayerEntity when interpolation is broken.  This resets
            // the lerp frames and the persistent torso/legs angle swing state.
            runtime.animation.reset_player_entity();
            runtime.spine_transition = Default::default();
            runtime.emote_taunt = Default::default();
            // OpenJK CG_ResetPlayerEntity clears/reseeds cent->pe torso/legs
            // swing state, but preserves clientInfo corrTime/lookTime/
            // lastHeadAngles. Only superSmoothTime is reset there.
            runtime
                .player_angles
                .reset_entity_swing_from_angles(entity.angles);
            // OpenJK does not zero cg.frametime on ordinary entity
            // teleports/resets. Only guard an actual local time rewind
            // from producing a negative/huge bridge frametime.
            if time_rewound {
                runtime.last_angle_time = current_time;
            }
            runtime.head_look_yaw = None;
            runtime.swim_angles = [0.0; 2];
            runtime.swim_bank_angle = 0.0;
            runtime.swim_angle_time = current_time;
            runtime.swim_turn_motion.reset();
            runtime.move_lean.reset(current_time);
        }
        runtime.last_e_flags = e_flags;
        runtime.last_client_num = client_num;

        let weapon = entity.state.field_i32("weapon").unwrap_or(0);
        // WP_SetSaber: "none"/"remove" and the two-handed rules decide which
        // clientInfo_t::saber[] slots actually hold a saber.
        let [has_primary_saber, has_secondary_saber] = self.saber_definitions.equipped_slots(
            [&info.saber_name, &info.saber2_name],
            info.client_num < MAX_CLIENTS,
        );
        // CG_NewClientInfo: when a saber name changes the new saberInfo_t and
        // Ghoul2 hilt instance replace the old ones, and the centity's weapon
        // bookkeeping is cleared ("force a refresh") so the next CG_Player /
        // CG_CheckPlayerG2Weapons recopies BOTH hilts and relights the blades.
        // Without this a second saber selected at runtime (`saber kyle kyle`)
        // stays unattached until the primary is thrown and caught.
        if entity.entity_type != ET_BODY {
            for slot in 0..2 {
                let name = if slot == 0 {
                    &info.saber_name
                } else {
                    &info.saber2_name
                };
                if runtime.saber_names[slot].eq_ignore_ascii_case(name) {
                    continue;
                }
                runtime.saber_names[slot].clone_from(name);
                runtime.ghoul2_weapon = None;
                runtime.cent_weapon = 0;
                // The replacement saberInfo_t starts with zero-length blades
                // that extend gradually toward their desired length.
                for blade in 0..MAX_SABER_BLADES {
                    self.saber_blade_lengths.insert(
                        SaberBladeLengthKey {
                            client_num: if entity.number >= 60000 { usize::from(entity.number) } else { info.client_num },
                            saber_num: slot as u8,
                            blade_num: blade as u8,
                        },
                        SaberBladeLengthState::new(
                            DEFAULT_SABER_BLADE_LENGTH_MAX,
                            0.0,
                            current_time,
                        ),
                    );
                }
            }
        }
        if entity.entity_type == ET_BODY {
            // ET_BODY is CG_General in OpenJK. Never derive its held models from
            // currentState.weapon: `ircg` already captured the duplicated G2
            // model slots and CG_BodyQueueCopy's knownWeapon correction.
            runtime.ghoul2_weapon = None;
            runtime.cent_weapon = 0;
            if let Some(copy) = body_copy {
                // CG_BodyQueueCopy operates on an ET_BODY destination. Its
                // low-tier model-1 replacement therefore goes through
                // CG_G2WeaponInstance(body, knownWeapon): WP_SABER is the
                // default g2WeaponInstances saber, not the client's custom
                // primary hilt. Model index 2 is not replaced and can retain
                // the copied custom second saber.
                runtime.attached_weapon = copy.model1_weapon;
                runtime.primary_saber_attached = false;
                runtime.secondary_saber_attached = copy.model2_saber;
            } else {
                runtime.attached_weapon = None;
                runtime.primary_saber_attached = false;
                runtime.secondary_saber_attached = false;
            }
        } else {
            // CG_ResetPlayerEntity performs this remote-saber copy before the
            // ordinary CG_Player weapon update. In particular, if saber 0 is
            // already in flight when a remote player first appears, this copy
            // creates both model index 1 and model index 2; the later flight
            // path removes only index 1, leaving the second saber in hand.
            if reset_player_entity {
                reset_remote_player_saber_attachment(
                    &mut runtime.ghoul2_weapon,
                    &mut runtime.cent_weapon,
                    &mut runtime.attached_weapon,
                    &mut runtime.primary_saber_attached,
                    &mut runtime.secondary_saber_attached,
                    weapon,
                    i32::from(entity.number) != self.viewer_client,
                    has_primary_saber,
                    has_secondary_saber,
                );
            }

            let dead = e_flags & EF_DEAD != 0;
            let instance = if weapon == WP_SABER && has_primary_saber {
                Some(WP_SABER)
            } else {
                weapon_world_model(weapon).map(|_| weapon)
            };
            update_weapon_attachment(
                &mut runtime.ghoul2_weapon,
                &mut runtime.cent_weapon,
                &mut runtime.attached_weapon,
                &mut runtime.primary_saber_attached,
                &mut runtime.secondary_saber_attached,
                weapon,
                instance,
                entity.state.field_i32("saberInFlight").unwrap_or(0) != 0,
                dead,
                info.team == TEAM_SPECTATOR && entity.entity_type == ET_PLAYER,
                has_primary_saber,
                has_secondary_saber,
            );

            // CG_Player's saber presentation removes model index 1 while the
            // primary saber is in flight and copies it back when held again.
            // This is model-slot state, separate from whether blades are lit.
            if weapon == WP_SABER && runtime.cent_weapon == WP_SABER && has_primary_saber {
                if entity.state.field_i32("saberInFlight").unwrap_or(0) != 0 {
                    runtime.primary_saber_attached = false;
                } else {
                    runtime.attached_weapon = None;
                    runtime.primary_saber_attached = true;
                }
            }
        }
        let local_fishing=entity.entity_type==ET_PLAYER && self.fishing_owner==Some(entity.number);
        let remote_fishing=entity.entity_type==ET_PLAYER && entity.number<32 && entity.state.field_i32("eFlags").unwrap_or(0)&EF_DEAD==0
            && self.remote_fishing_owners & (1u32<<entity.number)!=0 && submit_geometry;
        let fishing_owner=local_fishing||remote_fishing;
        let portrait=local_fishing && entity.state.field_i32("eFlags").unwrap_or(0)&EF_DEAD==0 && self.fishing_portrait && model.humanoid && jk2_version.is_none() && local_emote.is_none();
        // Preserve model slot 1 before applying CG_General's source-instance
        // mutations. The detached Ghoul2 copy is made after slot 2/3 are
        // removed but before slot 1 is removed for weapon-arm/waist severs.
        let detached_model1_weapon = runtime.attached_weapon;
        let detached_model1_primary_saber = runtime.primary_saber_attached;
        let mut attached_weapon = runtime.attached_weapon;
        let mut attached_sabers = [
            runtime.primary_saber_attached,
            runtime.secondary_saber_attached,
        ];
        if let Some(parts) = self.dismembered.get(&entity.number) {
            // OpenJK removes Ghoul2 model index 2 from the source before every
            // limb duplicate (and model index 3/jetpack as well). The duplicate
            // therefore never contains the second saber.
            attached_sabers[1] = false;
            // After duplicating, model index 1 is removed from the source only
            // when its weapon-holding subtree was actually severed.
            if parts.iter().copied().any(DismemberPart::removes_weapon) {
                attached_weapon = None;
                attached_sabers[0] = false;
            }
        }
        if cut_hand_detached {
            // The weapon hand left with a dynamic-cut piece.
            attached_weapon = None;
            attached_sabers = [false, false];
        }

        // OpenJK renders ET_BODY through CG_General using the Ghoul2 instance
        // copied at respawn. Our renderer still owns the equivalent corpse pose
        // and Rapier handoff here; once ragging, preserve the existing yaw-only
        // corpse orientation used by this port.
        if !jk2_body {
            runtime.animation.animator.clear_bone_angle_overrides();
        }
        // Match OpenJK CG_G2PlayerAngles/CG_G2Animated: dead entities and
        // explicit EF_RAG entities enter the ragdoll seam regardless of whether
        // they have already been copied into the ET_BODY queue. This is crucial
        // for NPCs, which can remain ET_NPC while dead.
        // TaystJK CG_RagDoll rejects localAnimIndex != 0 ("don't rag
        // non-humanoids"). Preserve that contract for both the stock corpse
        // seam and this client's optional grip/impulse Rapier handoffs.
        // A body in a monster's mouth stays on its bolt: Rapier corpses are
        // simulated in world space and would drop out of it.
        let can_ragdoll = model.humanoid && !held_by_monster;
        let corpse_ragdoll_requested = can_ragdoll
            && (entity.entity_type == ET_BODY || e_flags & (EF_DEAD | EF_RAG) != 0);
        let force_grip_ragdoll_requested = can_ragdoll
            && !corpse_ragdoll_requested
            && self.force_gripped_entities.contains(&entity.number);
        let impulse_ragdoll = (can_ragdoll
            && !corpse_ragdoll_requested
            && !force_grip_ragdoll_requested)
            .then(|| self.active_impulse_ragdolls.get(&entity.number).copied())
            .flatten()
            .filter(|impulse| current_time < impulse.expires_at);
        let impulse_ragdoll_requested = impulse_ragdoll.is_some();
        let ragdoll_requested =
            corpse_ragdoll_requested || force_grip_ragdoll_requested || impulse_ragdoll_requested;
        // OpenJK's corpse/Broadsword path forces yaw-only orientation. A living
        // Force-grip handoff must instead sample the exact normal player pose on
        // its first frame, then Rapier freezes that skinning pose internally.
        let rapier_corpse = corpse_ragdoll_requested && self.ragdolls.active();
        let anim_blend = super::animation_blend_enabled();
        runtime.animation.animator.set_arm_blend(super::swing_transition::arm_blend());
        runtime.animation.animator.set_keep_unfinished_blend(super::jump_blend_fix());
        let swing_fix = if anim_blend { super::saber_swing_fix() } else { 0 };
        let swing_eligible = jk2_version.is_none() && model.humanoid && entity.entity_type == ET_PLAYER
            && entity.state.field_i32("weapon") == Some(WP_SABER)
            && entity.state.field_i32("forceFrame").unwrap_or(0) == 0
            && entity.state.field_i32("m_iVehicleNum").unwrap_or(0) == 0
            && !ragdoll_requested && local_emote.is_none()
            && e_flags & EF_DEAD == 0;
        let previous_anims = runtime.animation.client_animation_ids();
        let next_anims = (entity.state.field_i32("legsAnim").unwrap_or(0),
            entity.state.field_i32("torsoAnim").unwrap_or(0));
        let spine_switched = runtime.spine_transition.correction_switched(
            super::swing_transition::spine_corrected(previous_anims, next_anims));
        let saber_swing = jka_assets::animation::is_saber_animation(previous_anims.1)
            || jka_assets::animation::is_saber_animation(next_anims.1);
        let swing_boundary = swing_eligible && spine_switched && saber_swing;
        // The same spine jump without a swing, e.g. BOTH_LAND1 ending in mid-air.
        let jump_boundary = runtime.spine_transition.anims_changed(previous_anims, next_anims)
            && swing_eligible && !saber_swing && super::jump_blend_fix();
        let swing_blend_ms = if jka_assets::animation::is_flipping_animation(previous_anims.1)
            || jka_assets::animation::is_flipping_animation(next_anims.1) { 200 } else { 100 };
        if !swing_eligible { runtime.spine_transition = Default::default(); }
        let (mut axis, torso_angles) = if rapier_corpse {
            runtime.last_angle_time = current_time;
            (angles_to_axis([0.0, entity.angles[1], 0.0]), [0.0; 3])
        } else if jk2_body {
            // MVSDK ET_BODY -> CG_General: render the copied Ghoul2 pose
            // with the server's body orientation, not living player angles.
            runtime.last_angle_time = current_time;
            (angles_to_axis(entity.angles), [0.0; 3])
        } else if !model.humanoid {
            // TaystJK's non-humanoid G2 path does not run BG_G2PlayerAngles or
            // require the humanoid Motion/lumbar chain. Ordinary creatures are
            // yaw-oriented; an NPC bolted to a vehicle retains full angles.
            runtime.last_angle_time = current_time;
            let angles = if entity.state.field_i32("m_iVehicleNum").unwrap_or(0) != 0 {
                entity.angles
            } else {
                [0.0, entity.angles[1], 0.0]
            };
            (angles_to_axis(angles), [0.0; 3])
        } else {
            // CG_Player calls CG_G2PlayerAngles (-> BG_G2PlayerAngles) before
            // CG_PlayerAnimation. The Motion bolt and the client's installed
            // legs/torso animation IDs queried here are therefore still last
            // frame's values: BG_G2ClientSpineAngles' entity-vs-client ID guard
            // depends on seeing that one-frame lag to detect an animation
            // change. Evaluate them ahead of `runtime.animation.update` below
            // to keep that ordering, rather than after it.
            let motion_index = Ghoul2Animator::bone_index(&model.animation_gla, "Motion")
                .ok_or_else(|| format!("{} has no Ghoul2 Motion bone", info.model_qpath()))?;
            let pose_started = Instant::now();
            // OpenJK's CBoneCache::Eval is lazy: BG_G2PlayerAngles only needs the
            // pre-angle Motion bolt, so evaluate Motion + its ancestors here rather
            // than materializing all humanoid bones a first time.
            // JK2 reads the bolt through GetBoltMatrix_NoReconstruct /
            // _NoRecNoRot: the skeleton last built, i.e. the previous frame's
            // render time with its installed animations (jk2mv G2_API.cpp).
            let motion_time = if jk2_version.is_some()
                && runtime.last_angle_time > 0
                && runtime.last_angle_time <= current_time
            {
                runtime.last_angle_time
            } else {
                current_time
            };
            let motion_pose = runtime.animation.animator.evaluate_bone_openjk_root(
                &model.animation_gla,
                motion_time,
                motion_index,
            )?;
            record_motion_pose_eval(&mut self.perf, pose_started);
            let motion_bolt =
                multiply_3x4(&motion_pose, &model.animation_gla.skeleton[motion_index].base_pose);
            let motion_matrix = flatten_matrix3x4(&motion_bolt);

            let frametime = current_time.saturating_sub(runtime.last_angle_time);
            let mut look_angles = entity.angles;
            if head_look_mode == 0 {
                // Disable *only* server-provided automatic head targeting. Stop
                // the BG_UpdateLookAngles debounce and its previous target so
                // an immediate Off switch actually returns the head to neutral.
                runtime.player_angles.look_time = current_time;
                runtime.player_angles.last_head_angles = [0.0; 3];
                runtime.head_look_yaw = None;
            } else {
                let mut has_look_target = false;
                if entity.state.field_i32("hasLookTarget").unwrap_or(0) != 0 {
                    if let Some(target_origin) = look_target_origin {
                        look_angles = openjk_vectoangles([
                            target_origin[0] - entity.origin[0],
                            target_origin[1] - entity.origin[1],
                            target_origin[2] - entity.origin[2],
                        ]);
                        runtime.player_angles.look_time = current_time.saturating_add(1000);
                        has_look_target = true;
                    }
                }
                if head_look_mode == 2 && (has_look_target || runtime.player_angles.look_time > current_time) {
                    // World-space yaw, shortest arc, independent of render FPS.
                    // Keep easing toward forward for the normal OpenJK one-second
                    // look debounce after the target disappears. Don't smooth
                    // ordinary player facing when there is no look target.
                    let start = runtime.head_look_yaw.unwrap_or_else(|| {
                        entity.angles[1] + runtime.player_angles.last_head_angles[1]
                    });
                    let yaw = smooth_head_look_yaw(start, look_angles[1], frametime);
                    runtime.head_look_yaw = Some(yaw);
                    look_angles[1] = yaw;
                } else {
                    // Mode 1 remains the exact OpenJK look path. In mode 2
                    // without an active/recent target the head is also neutral.
                    runtime.head_look_yaw = None;
                }
            }
            // Exact CG_Player behavior immediately before BG_G2PlayerAngles:
            // only the cg_fpls player's head follows the view pitch.
            if !first_person_saber {
                look_angles[0] = 0.0;
            }

            let (ci_legs, ci_torso) = runtime.animation.client_animation_ids();
            let model_scale_int = entity.state.field_i32("iModelScale").unwrap_or(0);
            let model_scale = if model_scale_int != 0 {
                let scale = model_scale_int as f32 / 100.0;
                [scale, scale, scale]
            } else {
                [0.0; 3]
            };
            let angle_entity = player_angle_entity(entity);
            let angle_render_origin = ghoul2_render_origin(entity);
            // JK2 1.02 and 1.04 have different CG_G2PlayerAngles math;
            // JKA alone uses OpenJK's BG_G2PlayerAngles. Both produce the
            // same bone-command ABI consumed by our Ghoul2 animator.
            let mut angle_result = if let Some(jk2) = jk2_version {
                // The presented state carries JKA-renumbered IDs; the MVSDK
                // cgame code tests JK2 anim/weapon/saberMove/eFlags values.
                use jka_protocol::jk2::presentation as jk2_ids;
                let anim = |value: i32| jk2_ids::wire_animation(value).unwrap_or(-1);
                let mut jk2_entity = angle_entity;
                // MVSDK's entityState anims carry ANIM_TOGGLEBIT (2048), which
                // 1.02 CG_G2ClientSpineAngles' flip/spin predicates observe.
                let toggle = |flip: &str| if entity.state.field_i32(flip).unwrap_or(0) != 0 { 2048 } else { 0 };
                jk2_entity.legs_anim = anim(angle_entity.legs_anim) | toggle("legsFlip");
                jk2_entity.torso_anim = anim(angle_entity.torso_anim) | toggle("torsoFlip");
                jk2_entity.weapon = jk2_ids::wire_weapon(angle_entity.weapon).unwrap_or(0);
                jk2_entity.saber_move = jk2_ids::wire_saber_move(angle_entity.saber_move).unwrap_or(0);
                jk2_entity.e_flags = jk2_ids::wire_entity_flags(angle_entity.e_flags);
                let result = jk2_g2_player_angles(
                    jk2, &jk2_entity, current_time, angle_render_origin,
                    entity.angles, frametime, anim(ci_legs), anim(ci_torso),
                    Some(&motion_matrix), jk2_lean_fix, &mut runtime.player_angles,
                )?;
                if super::jk2_angle_debug() {
                    let m = &motion_matrix;
                    let spine = result.commands().iter()
                        .map(|c| format!("{}=({:.1},{:.1},{:.1})", c.bone_name(), c.angles[0], c.angles[1], c.angles[2]))
                        .collect::<Vec<_>>().join(" ");
                    log::info!(
                        "[JK2 ANGLES] v{jk2} ent={} t={current_time} ft={frametime} legs={} torso={} ci=({},{}) dir={} gnd={} \
                         vel=({:.0},{:.0},{:.0}) look=({:.1},{:.1}) motionNegY=({:.2},{:.2},{:.2}) motionNegX=({:.2},{:.2},{:.2}) \
                         root=({:.1},{:.1},{:.1}) torsoYaw={:.1} legsYaw={:.1} {spine}",
                        entity.number, jk2_entity.legs_anim, jk2_entity.torso_anim, anim(ci_legs), anim(ci_torso),
                        jk2_entity.movement_dir, jk2_entity.ground_entity_num,
                        jk2_entity.velocity[0], jk2_entity.velocity[1], jk2_entity.velocity[2],
                        entity.angles[0], entity.angles[1],
                        -m[1], -m[5], -m[9], -m[0], -m[4], -m[8],
                        result.legs_angles[0], result.legs_angles[1], result.legs_angles[2],
                        runtime.player_angles.torso_yaw_angle, runtime.player_angles.legs_yaw_angle,
                    );
                }
                result
            } else {
                bg_g2_player_angles(
                    &angle_entity, current_time, angle_render_origin,
                    if portrait {[0.0,entity.angles[1],0.0]}else{entity.angles}, frametime, model_scale, ci_legs, ci_torso,
                    look_angles, Some(&motion_matrix), &mut runtime.player_angles,
                )?
            };
            runtime.spine_transition.apply(&mut angle_result, current_time, swing_fix,
                swing_eligible, swing_boundary || jump_boundary, swing_blend_ms);
            runtime.last_angle_time = current_time;
            let torso_angles = [
                runtime.player_angles.torso_pitch_angle,
                runtime.player_angles.torso_yaw_angle,
                0.0,
            ];

            for command in angle_result.commands() {
                if command.flags & BONE_ANGLES_POSTMULT == 0 {
                    return Err(format!(
                        "G2PlayerAngles emitted unsupported bone-angle flags {:#x} for {}",
                        command.flags,
                        command.bone_name()
                    ));
                }
                runtime.animation.animator.set_bone_angles_postmult(
                    &model.animation_gla,
                    command.bone_name(),
                    command.angles,
                    command.up,
                    command.right,
                    command.forward,
                )?;
            }
            (angle_result.axis(), torso_angles)
        };

        // Presentation-only: preserve BG_G2PlayerAngles, the original GLA swim
        // animations, networked orientation and movement. Remote entityState
        // has no reliable waterlevel; matching BOTH_SWIM legs animations is
        // the authoritative common gate for local, demo and remote players.
        if model.humanoid && entity.entity_type == ET_PLAYER && !ragdoll_requested
            && entity.state.field_i32("m_iVehicleNum").unwrap_or(0) == 0
        {
            if swim_tilt_strength > 0.0 || runtime.swim_angles != [0.0; 2]
                || runtime.swim_bank_angle.abs() > 0.01
            {
                let legs_anim = entity.state.field_i32("legsAnim").unwrap_or(0);
                let yaw = entity.angles[1];
                let velocity = presented_entity_velocity(entity);
                let dt = current_time.saturating_sub(runtime.swim_angle_time);
                let surface_proximity = if swim_tilt_strength > 0.0
                    && swim_tilt::swimming_legs(legs_anim)
                {
                    self.collision_world.as_mut().map_or(0.0, |world| {
                        swim_tilt::swim_surface_proximity(
                            world,
                            entity.origin,
                            i32::from(entity.number),
                        )
                    })
                } else {
                    0.0
                };
                let target = swim_tilt::swim_target_angles(
                    legs_anim, yaw, velocity, swim_tilt_strength, surface_proximity,
                );
                // The stock strafe roll stays at its full original strength.
                // Turn banking is a separate local head-to-feet (axis 2)
                // rotation driven by the curved path of actual swim velocity.
                let turning = runtime.swim_turn_motion.update(
                    current_time, legs_anim, velocity, swim_tilt_strength, swim_bank_strength,
                );
                runtime.swim_angles = swim_tilt::swim_smooth(runtime.swim_angles, target, dt);
                runtime.swim_bank_angle = swim_tilt::swim_smooth(
                    [runtime.swim_bank_angle, 0.0], [turning, 0.0], dt,
                )[0];
                axis = swim_tilt::swim_rotate_axis(axis, runtime.swim_angles);
                axis = swim_tilt::rotate_local_bank(axis, runtime.swim_bank_angle);
            }
            runtime.swim_angle_time = current_time;
        } else {
            runtime.swim_angles = [0.0; 2];
            runtime.swim_bank_angle = 0.0;
            runtime.swim_angle_time = current_time;
            runtime.swim_turn_motion.reset();
        }

        // Airborne strafejump/bunnyhop lean ONLY; grounded run/walk is untouched.
        // The movement pose is cosmetic: only the rendered Ghoul2 axis changes.
        // No collision, aim, prediction, GLA or server entity angles are altered.
        if model.humanoid && entity.entity_type == ET_PLAYER && !ragdoll_requested
            && e_flags & (EF_DEAD | EF_RAG | EF_JETPACK) == 0
            && entity.state.field_i32("m_iVehicleNum").unwrap_or(0) == 0
            && (move_lean_strength > 0.0 || runtime.move_lean.pitch.abs() > 0.01
                || runtime.move_lean.roll.abs() > 0.01)
        {
            let legs_anim = entity.state.field_i32("legsAnim").unwrap_or(0);
            let on_ground = entity.state.field_i32("groundEntityNum").unwrap_or(1023) != 1023;
            let velocity = presented_entity_velocity(entity);
            let tilt = runtime.move_lean.update(
                current_time, legs_anim, on_ground, normal_pm_movement, entity.angles[1], velocity,
                move_lean_strength,
            );
            if tilt[0].abs() > 0.01 || tilt[1].abs() > 0.01 {
                axis = swim_tilt::swim_rotate_axis(axis, tilt);
            }
        } else {
            runtime.move_lean.reset(current_time);
        }

        // CG_G2SkelForModel: creature NPCs use the animation.cfg beside
        // their loaded GLA. Humanoids keep the global multiplayer table.
        let animations = if model.humanoid {
            &self.animations
        } else {
            model
                .animations
                .as_deref()
                .ok_or_else(|| format!("{} has no skeleton-local animation.cfg", model.key))?
        };
        let anim_events = if npc_model_request.is_some() {
            model.anim_events.as_deref()
        } else {
            Some(&self.anim_events)
        };

        // Cosmetic playback can be shorter than the accepted native taunt.
        // Keep that exact taunt instance masked after the clip ends; only this
        // animation input copy changes, never Pmove or the received entity.
        if fishing_owner {let _=runtime.emote_taunt.animation_state(&entity.state,true);}
        let mut emote_animation_state = runtime.emote_taunt.animation_state(&entity.state, local_emote.is_some()&&!fishing_owner);
        // Keep the stock braced torso while carrying a rod. The off-hand
        // hold is reserved for the catch portrait. Legs and network state
        // stay untouched, including on clients watching a remote cast.
        let fishing_anim=if fishing_owner && model.humanoid && jk2_version.is_none()
            && local_emote.is_none() && e_flags&EF_DEAD==0 {
            jka_assets::animation::animation_index(if portrait{"BOTH_FORCEGRIP_HOLD"}else{self.fishing_torso.filter(|_|local_fishing).unwrap_or("BOTH_STAND2")})
                .map(|i|i as i32).filter(|&i|animations.get(i).is_some_and(|a|a.num_frames>0))
        }else{None};
        if let Some(anim)=fishing_anim {
            let state=emote_animation_state.get_or_insert_with(||entity.state.clone());
            if let Some(field)=jka_protocol::gamestate::ENTITY_FIELDS.iter().position(|(name,_)|*name=="torsoAnim") {state.fields[field]=anim as u32;}
        }
        let animation_update = if let Some(version) = jk2_version.filter(|_| jk2_body) {
            runtime.animation.update_jk2_body(
                version,
                entity.state.field_i32("torsoAnim").unwrap_or(0),
                animations,
                &model.animation_gla,
                current_time,
                copied_dead_source,
            )
        } else {
            runtime.animation.update(
                emote_animation_state.as_ref().unwrap_or(&entity.state),
                animations,
                &model.animation_gla,
                info,
                &self.saber_scales,
                current_time,
                // Never blend idle through the hidden native taunt's bone state.
                anim_blend && emote_animation_state.is_none() && !(swing_fix == 1 && swing_boundary),
                model.humanoid,
                jk2_version,
            )
        };
        if let (Err(error), Some(_)) = (&animation_update, jk2_version) {
            // A failed update leaves no frame pair for this frame: say so rather
            // than let it look like a missed footstep.
            self.jk2_footstep_diag.count(footsteps::Jk2Stage::UpdateError);
            self.jk2_footstep_diag.line(current_time, || format!(
                "ent={} animation update failed: {error}", entity.number,
            ));
        }
        animation_update?;

        let anim_debug = ViewerAnimDebug {
            legs_input: entity.state.field_i32("legsAnim").unwrap_or(0),
            torso_input: entity.state.field_i32("torsoAnim").unwrap_or(0),
            legs_anim: runtime.animation.legs.animation_number,
            legs_frame: runtime.animation.legs.frame,
            legs_old_frame: runtime.animation.legs.old_frame,
            legs_backlerp: runtime.animation.legs.backlerp,
            torso_anim: runtime.animation.torso.animation_number,
            torso_frame: runtime.animation.torso.frame,
            torso_old_frame: runtime.animation.torso.old_frame,
            torso_backlerp: runtime.animation.torso.backlerp,
            ..ViewerAnimDebug::default()
        };

        // CG_TriggerAnimSounds: the footsteps the legs bone just stepped onto.
        let mut footsteps = Vec::new();
        // Jedi Outcast has no animevents.cfg: CG_RunLerpFrame hard-codes the step
        // frames and CG_FootStep wants ground under the player (a wall run excepted).
        let jk2 = jka_assets::pk3::active_jk2().is_some();
        let mut jk2_step = false;
        // The JK2 foot on the ground, whether or not it makes a sound: (right, running).
        let mut jk2_landed = None;
        // (anim name, old frame, frame, groundEntityNum) of a due footfall, for cg_footstepDebug.
        let mut jk2_step_info = ("", 0, 0, jka_movement::ENTITY_NONE);
        if jk2 && entity.entity_type != ET_BODY {
            if let Some(step) = runtime.animation.legs_frame_step() {
                use footsteps::Jk2Stage;
                let diag = &mut self.jk2_footstep_diag;
                diag.count(Jk2Stage::Advance);
                match footsteps::jk2_step_due(animations, step.anim, step.old_frame, step.frame) {
                    None => diag.count(Jk2Stage::NotStep),
                    Some(wall_run) => {
                        diag.count(Jk2Stage::Due);
                        let ground = entity.state.field_i32("groundEntityNum")
                            .unwrap_or(jka_movement::ENTITY_NONE);
                        let anim = jka_assets::animation::AnimationSet::name(step.anim).unwrap_or("?");
                        jk2_step_info = (anim, step.old_frame, step.frame, ground);
                        jk2_landed = (wall_run || ground != jka_movement::ENTITY_NONE).then(|| {
                            (footsteps::jk2_step_right(animations, step.anim, step.frame), anim.contains("RUN"))
                        });
                        // CG_FootStep: only a wall run steps without ground under it.
                        // cg_footsteps is not consulted by the animation path in MVSDK
                        // (only the EV_FOOTSTEP handlers read it), but a player who
                        // turned footsteps off still expects silence here.
                        let reason = if !self.footstep_stages.sounds {
                            Some((Jk2Stage::SoundsOff, "REJECTED cg_footsteps 0"))
                        } else if !wall_run && ground == jka_movement::ENTITY_NONE {
                            Some((Jk2Stage::NoGround, "REJECTED groundEntityNum NONE"))
                        } else {
                            None
                        };
                        match reason {
                            Some((stage, text)) => {
                                diag.count(stage);
                                diag.line(current_time, || format!(
                                    "ent={} anim={anim} frames={}->{} ground={ground} => {text}",
                                    entity.number, step.old_frame, step.frame,
                                ));
                            }
                            None => jk2_step = true,
                        }
                    }
                }
            }
        }
        // The glute jiggle follows the feet with cg_footsteps off too.
        if !jk2
            && (self.footstep_stages.any() || self.jiggle.enabled())
            && entity.entity_type != ET_BODY
            && footsteps::npc_class_steps(entity.state.field_i32("NPC_class").unwrap_or(0))
        {
            if let (Some(step), Some(anim_events)) =
                (runtime.animation.legs_frame_step(), anim_events)
            {
                let mut seed = self.footstep_rng;
                footsteps = footsteps::footsteps_between(
                    &anim_events.legs,
                    animations,
                    step.anim,
                    step.old_frame,
                    step.frame,
                    || {
                        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                        ((seed >> 16) % 100) as i32
                    },
                );
                self.footstep_rng = seed;
            }
        }
        // Stock locomotion events are not in sync with a full-body emote.
        if local_emote.is_some() {
            footsteps.clear();
            jk2_step = false;
            jk2_landed = None;
        }
        if let Some((right, heavy)) = jk2_landed {
            self.jiggle.footfall(entity.number, right, heavy, current_time);
        }
        for foot in &footsteps {
            self.jiggle.footfall(entity.number, foot.right_foot(), foot.heavy(), current_time);
        }
        if !self.footstep_stages.any() {
            footsteps.clear();
        }
        let cull_origin = ghoul2_render_origin(entity);
        let mut raster_visible = submit_geometry;

        // Keep the cgame-side player-angle/animation state advancing exactly
        // as it does for a visible entity, then mirror OpenJK's renderer-side
        // whole-Ghoul2 sphere rejection before the expensive final full pose.
        // Culled models therefore pay only the lazy Motion-bone chain above.
        let body_lod = if submit_geometry {
            if let Some(view) = view {
                if self.early_frustum_cull && entity.entity_type != ET_BODY {
                    self.perf.frustum_tests = self.perf.frustum_tests.saturating_add(1);
                    let radius = ghoul2_entity_radius(entity) * ghoul2_model_scale(entity);
                    // A monster holding a player needs its full pose for the bolt.
                    if view.sphere_outside(cull_origin, radius)
                        && !self.monster_holds.contains_key(&entity.number)
                    {
                        self.perf.frustum_culled = self.perf.frustum_culled.saturating_add(1);
                        if !self.rt_shadow_casters_enabled && !self.studio_bone_masks.contains_key(&entity.number) {
                            // MVSDK still uses the animated lower_lumbar bolt when
                            // the player is offscreen. Only evaluate this one bone
                            // (plus ancestors), and only on an actual footfall:
                            // never force a full Ghoul2 pose at raster FPS.
                            if jk2_step {
                                let lumbar = if Arc::ptr_eq(&model.animation_gla, &model.gla)
                                    && local_emote.is_none()
                                {
                                    Ghoul2Animator::bone_index(&model.gla, "lower_lumbar")
                                        .and_then(|index| {
                                            runtime.animation.animator
                                                .evaluate_bone_openjk_root(&model.gla, current_time, index)
                                                .ok()
                                                .map(|skin| multiply_3x4(
                                                    &skin, &model.gla.skeleton[index].base_pose,
                                                ))
                                        })
                                } else {
                                    // Retargeted/imported skeletons need the mesh pose
                                    // binding; this only runs on a due step, not per frame.
                                    runtime.animation.evaluate_pose_openjk_root(
                                        &model.animation_gla, current_time,
                                    ).ok().and_then(|pose| model.bind_animation_pose(pose).ok())
                                        .and_then(|pose| model_bolt_matrix_timed(
                                            &mut self.perf, &model.glm, &model.gla, &pose, "lower_lumbar",
                                        ).ok().flatten())
                                };
                                let bolt_found = lumbar.is_some();
                                let (origin, down) = lumbar.map_or(
                                    (entity.origin, [0.0, 0.0, -1.0]),
                                    |bolt| jk2_lumbar_footstep_ray(bolt, entity.angles, entity.origin, [ghoul2_model_scale(entity); 3]),
                                );
                                if let Some(world) = self.collision_world.as_mut() {
                                    footsteps::jk2_probe_step(
                                        world, &self.presentation_solids, self.viewer_client,
                                        &mut self.jk2_footstep_diag, &mut self.jk2_footsteps,
                                        footsteps::Jk2StepContext {
                                            time: current_time,
                                            anim: jk2_step_info.0,
                                            old_frame: jk2_step_info.1,
                                            frame: jk2_step_info.2,
                                            ground: jk2_step_info.3,
                                            offscreen: true,
                                            bolt_found,
                                        },
                                        entity.number, origin, down,
                                    );
                                } else {
                                    self.jk2_footstep_diag.count(footsteps::Jk2Stage::NoWorld);
                                }
                            }
                            if let (false, Some(world)) =
                                (footsteps.is_empty(), self.collision_world.as_mut())
                            {
                                // Keep world-only A path entirely unchanged.
                                let bolt = |_| footsteps::unposed_foot(entity.origin);
                                if self.footstep_trace {
                                    let mut trace = footsteps::FootstepEntityTrace::new(
                                        world, &self.presentation_solids, self.viewer_client,
                                        i32::from(entity.number),
                                    );
                                    footsteps::push_footsteps(
                                        &mut trace, &mut self.footsteps, entity.number,
                                        runtime.player_angles.legs_yaw_angle, &footsteps, bolt,
                                    );
                                } else {
                                    footsteps::push_footsteps(
                                        world, &mut self.footsteps, entity.number,
                                        runtime.player_angles.legs_yaw_angle, &footsteps, bolt,
                                    );
                                }
                            }
                            return Ok(Vec::new());
                        }
                        // Camera visibility is not shadow visibility: a caster
                        // just outside the viewport may still shadow visible BSP.
                        raster_visible = false;
                    }
                }
                let lod = ghoul2_lod_for_view(
                    view,
                    entity,
                    cull_origin,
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
            }
        } else {
            0
        };

        let pose_started = Instant::now();
        let animation_pose = if !ragdoll_requested {
            if let Some((active, gla)) = local_emote.as_ref() {
                // The compact pose track owns the animation timeline; the
                // skeleton-only GLA must not receive its multi-frame range.
                if let Some(clip) = &active.emote.pose {
                    crate::emotes::sample_body(clip,active)
                } else {
                    let mut animator = Ghoul2Animator::new(gla);
                    for bone in ["model_root", "lower_lumbar", "Motion"] {
                        if Ghoul2Animator::bone_index(gla, bone).is_some() {
                            animator.set_bone_anim(
                                gla, bone, active.emote.first_frame, active.emote.end_frame,
                                if active.emote.looping {
                                    jka_assets::ghoul2::BONE_ANIM_OVERRIDE_LOOP
                                } else {
                                    jka_assets::ghoul2::BONE_ANIM_OVERRIDE_FREEZE
                                },
                                active.emote.fps / 20.0, 0, None, 0,
                            )?;
                        }
                    }
                    animator.evaluate_pose_openjk_root(gla, active.elapsed_ms)?
                }
            } else {
                runtime.animation.evaluate_pose_openjk_root(&model.animation_gla, current_time)?
            }
        } else {
            runtime.animation.evaluate_pose_openjk_root(&model.animation_gla, current_time)?
        };
        let pose_gla = if !ragdoll_requested {
            local_emote.as_ref().map(|(_, gla)| gla).unwrap_or(&model.animation_gla)
        } else { &model.animation_gla };
        let mut pose = if !ragdoll_requested && local_emote.is_some() {
            model.bind_external_pose(pose_gla, animation_pose)?
        } else {
            model.bind_animation_pose(animation_pose)?
        };
        if !ragdoll_requested {if let Some((active,_))=local_emote.as_ref(){model.correct_emote_ground(active,&mut pose)?;}}
        record_pose_eval(&mut self.perf, pose_started);

        if let Some(hold) = self.monster_holds.get_mut(&entity.number) {
            // BG_AttachToRancor: "jaw_bone" once EF2_GENERIC_NPC_FLAG says the
            // player is in the mouth, else "*r_hand", from yaw-only angles and
            // lerpOrigin. A missing bolt is G2's identity: the monster's origin.
            const EF2_GENERIC_NPC_FLAG: i32 = 1 << 3;
            let in_mouth = entity.state.field_i32("eFlags2").unwrap_or(0) & EF2_GENERIC_NPC_FLAG != 0;
            let bolt = model_bolt_matrix_timed(
                &mut self.perf, &model.glm, &model.gla, &pose,
                if in_mouth { "jaw_bone" } else { "*r_hand" },
            )?;
            let scale = ghoul2_model_scale(entity);
            *hold = Some(transform_jka_model_point(
                bolt.map_or([0.0; 3], |bolt| [bolt[0][3], bolt[1][3], bolt[2][3]]),
                angles_to_axis([0.0, entity.angles[1], 0.0]).map(|axis| axis.map(|v| v * scale)),
                entity.origin,
            ));
        }
        let (render_axis, render_origin) = ghoul2_render_transform(entity, axis);
        if self.grapple_owners.contains(&entity.number) {
            // TaystJK uses the Ghoul2 right-hand bolt, not the entity origin.
            // Pose is already evaluated here, so no second skeleton pass.
            if let Ok(Some(hand)) = model_bolt_origin_timed(
                &mut self.perf, &model, &pose, render_axis, render_origin, "*r_hand",
            ) {
                self.grapple_hands.insert(entity.number, hand);
            }
        }
        if !ragdoll_requested {
            if let Some((active,_))=local_emote.as_ref(){
                self.cosmetic_draws.extend(Self::emote_prop_draws(active,&model,&pose,render_axis,render_origin,entity.number));
                let mut fx=Self::emote_effect_frame(active,&model,&pose,render_axis,render_origin,entity.number);
                self.cosmetic_draws.append(&mut fx.meshes);
                self.emote_fx.draws.append(&mut fx.draws);
                self.emote_fx.lights.append(&mut fx.lights);
            }
            let mut idle=Self::idle_effect_frame(&model,&pose,render_axis,render_origin,entity.number,current_time);
            self.cosmetic_draws.append(&mut idle.meshes);
            self.emote_fx.draws.append(&mut idle.draws);
            self.emote_fx.lights.append(&mut idle.lights);
        }
        if ragdoll_requested {
            // Missile FX are dispatched before presentation. Existing corpses
            // already received the event there. Only a new death can miss it.
            let death_hit = if corpse_ragdoll_requested && e_flags & EF_DEAD != 0
                && entity.entity_type != ET_BODY
            {
                self.pending_impulse_ragdolls.remove(&entity.number).filter(|candidate| {
                    current_time <= candidate.expires_at && !self.ragdolls.has_corpse(entity.number)
                })
            } else { None };
            let solved = self.ragdolls.apply_to_pose(
                entity,
                &model.key,
                &model.gla,
                &mut pose,
                axis,
                render_origin,
                ghoul2_model_scale(entity),
                if corpse_ragdoll_requested {
                    RagdollMode::Corpse
                } else if force_grip_ragdoll_requested {
                    RagdollMode::ForceGrip
                } else {
                    RagdollMode::Impulse
                },
                impulse_ragdoll.map(|impulse| impulse.seed_velocity),
                current_time,
            )?;
            if let Some(hit) = death_hit.filter(|_| solved) {
                if let Some(direction) = hit.direct_direction {
                    let explosive = hit.source == super::physics::ImpulseRagdollSource::Explosion;
                    self.ragdolls.death_impact(entity.number, hit.origin, direction, explosive);
                }
            }
            if solved && impulse_ragdoll_requested {
                if let Some((origin, delta)) = self.active_impulse_ragdolls.get_mut(&entity.number)
                    .and_then(|active| active.impact.take())
                {
                    self.ragdolls.living_impact(entity.number, origin, delta);
                }
            }
            if crate::ninja_blood::enabled() && !jk2_body && self.wounded.contains(&entity.number) {
                // NinjaLive_BloodOrb2 selects calf_l/calf_r from the skeletal mesh.
                let calves = [("calf_l", "ltibia"), ("calf_r", "rtibia")].map(|(name, jka)| {
                    let index = Ghoul2Animator::bone_index(&model.gla, name)
                        .or_else(|| Ghoul2Animator::bone_index(&model.gla, jka))?;
                    let joint = multiply_3x4(pose.get(index)?, &model.gla.skeleton[index].base_pose);
                    Some(transform_jka_model_point(
                        [joint[0][3], joint[1][3], joint[2][3]], render_axis, render_origin,
                    ))
                });
                if calves.iter().any(Option::is_some) {
                    self.fx_requests.push(crate::cgame::player_presenter::PlayerFxRequest::RagdollBlood { calves });
                }
            }
        } else {
            self.ragdolls
                .apply_living_recovery(entity.number, &model.key, &mut pose, current_time);
        }

        // jaPRO `r_ghoul2animsmooth`/`CBoneCache::SmoothLow`: filter the final
        // composed pose against last frame's filtered pose before it reaches
        // GPU skinning, bolt/attachment queries, and the draw pose below, so
        // all three stay consistent with each other. Ragdoll is its own
        // physically continuous pose; skip and reseed rather than blending an
        // animated-pose history across that discontinuity.
        if self.ghoul2_anim_smooth > 0.0 && self.ghoul2_anim_smooth < 1.0 && !ragdoll_requested
            && local_emote.is_none() {
            // A frustum-culled frame returns before this point without
            // touching `bone_smooth_time`, so a long-culled entity reappearing
            // is still caught here even though nothing reset the history above.
            const BONE_SMOOTH_MAX_GAP_MS: i32 = 250;
            if let Some(history) = runtime.bone_smooth_history.as_ref().filter(|history| {
                history.len() == pose.len()
                    && current_time.saturating_sub(runtime.bone_smooth_time)
                        <= BONE_SMOOTH_MAX_GAP_MS
            }) {
                let base_count = model.gla.skeleton.len();
                // Smoothing is defined on GLA joints only. Extra Source
                // jigglebones have no GLA base_pose and are replaced later by
                // their own physical transforms; never index gla.skeleton
                // with their appended palette slots.
                let mut smoothed = smooth_ghoul2_pose(
                    &model.gla, &history[..base_count], &pose[..base_count],
                    self.ghoul2_anim_smooth,
                );
                if let Some(bindings) = model.source_jiggles.as_deref() {
                    for binding in bindings {
                        smoothed.push(smoothed[binding.parent_gla]);
                    }
                }
                pose = smoothed;
            }
            runtime.bone_smooth_history = Some(pose.clone());
            runtime.bone_smooth_time = current_time;
        } else {
            runtime.bone_smooth_history = None;
        }

        // Authored Source and promoted hair springs append extra skin-palette bones,
        // *after* animation, ragdoll and jaPRO smoothing. The original GLA
        // pose and attachments stay untouched; only weighted Source jiggle
        // and hair vertices receive secondary motion. Simulate in world space so
        // footsteps and character turns transfer inertia naturally.
        if model.procedural_jiggles_enabled(hair_spring_mode) {
            if let Some(bindings) = model.source_jiggles.as_deref() {
                let colliders =
                    Self::hair_spring_colliders(&mut self.cloth_body_templates, &model, &pose);
                runtime.source_jiggle_sim.get_or_insert_with(Default::default).update(
                    bindings,
                    model.gla.skeleton.len(),
                    &mut pose,
                    render_axis,
                    render_origin,
                    current_time,
                    &colliders,
                );
            }
        } else {
            runtime.source_jiggle_sim = None;
        }

        // Capture anchors from the exact pose used to render this player,
        // after animation, bone smoothing and procedural deformations. The
        // result is in renderer Y-up space and matches skinning/attachments.
        if fishing_owner {
            // Same internal attachment matrix as append_player_sabers. Do not
            // reconstruct orientation from view angles, or apply model scale a
            // second time: ghoul2_render_transform already scales render_axis.
            let grip = saber_hand_bolt_matrix_timed(&mut self.perf, &model, &pose, "*r_hand")
                .ok().flatten().map(|m| SaberGrip {
                    origin: crate::scene::render_position(transform_jka_model_point(
                        [m[0][3], m[1][3], m[2][3]], render_axis, render_origin)),
                    axes: std::array::from_fn(|i| crate::scene::render_position(
                        transform_jka_model_vector([m[0][i], m[1][i], m[2][i]], render_axis))),
                });
            if local_fishing {self.fishing_hand=grip;}
            if portrait && fishing_anim.is_some() {
                self.fishing_portrait_hand=saber_hand_bolt_matrix_timed(&mut self.perf,&model,&pose,"*l_hand")
                    .ok().flatten().map(|m|crate::scene::render_position(transform_jka_model_point(
                        [m[0][3],m[1][3],m[2][3]],render_axis,render_origin)));
            }
            if remote_fishing {if let Some(grip)=grip{self.remote_fishing_hands.insert(entity.number,(grip,entity.angles,current_time));}}
        }
        if entity.entity_type == ET_PLAYER {
            // NPCs have no joints here on purpose: each is one hull point in the wake.
            if let Some(bones) = &mut self.river_ninja_bones {
                bones.insert(entity.number, river_ninja_pose(&model.gla, &pose, render_axis, render_origin));
            }
            if let Some(&mask)=self.studio_bone_masks.get(&entity.number) {
                let scale=ghoul2_model_scale(entity);
                let points=std::array::from_fn(|i| {
                    if mask&(1<<i)==0 {return None;}
                    model_bolt_matrix_timed(&mut self.perf,&model.glm,&model.gla,&pose,
                        super::studio_camera::DEMO_BONE_NAMES[i]).ok().flatten().map(|m| {
                            crate::scene::render_position(transform_jka_model_point(
                                [m[0][3]*scale,m[1][3]*scale,m[2][3]*scale],render_axis,render_origin))
                        })
                });
                self.studio_bones.insert(entity.number,points);
            }
        }
        if first_person_saber && self.fpls_mode < 3 && entity.entity_type == ET_PLAYER {
            // ci->bolt_head: *head_top, else the ceyebrow bone. No wall trace upstream.
            let mut bolt = |name| model_bolt_matrix_timed(&mut self.perf, &model.glm, &model.gla, &pose, name)
                .ok()
                .flatten();
            // render_axis already carries the model scale.
            self.fpls_view_origin = bolt("*head_top").or_else(|| bolt("ceyebrow")).map(|m| {
                (entity.number, transform_jka_model_point([m[0][3], m[1][3], m[2][3]], render_axis, render_origin))
            });
        }
        // A corpse keeps the last living pose, so a respawn off screen does not start from it.
        if entity.entity_type == ET_PLAYER && e_flags & EF_DEAD == 0 {
            let scale = ghoul2_model_scale(entity);
            let collision = self.collision_world.as_mut();
            runtime.head_offset = model_bolt_matrix_timed(&mut self.perf, &model.glm, &model.gla, &pose, "*head_eyes")
                .ok()
                .flatten()
                .map(|m| {
                    let head = transform_jka_model_point(
                        [m[0][3] * scale, m[1][3] * scale, m[2][3] * scale], render_axis, render_origin);
                    let head = collision.map_or(head, |world| head_clear_of_walls(world, entity, head));
                    std::array::from_fn(|i| head[i] - entity.origin[i])
                });
        }
        if entity.entity_type == ET_PLAYER && i32::from(entity.number) == self.viewer_client {
            if let Some(id) = crate::ninja_fire_debug::pose_id() {
                self.ninja_fire_pose = Some(burning_man_pose(
                    id, current_time, &model.gla, &pose, render_axis, render_origin,
                    presented_entity_velocity(entity), ghoul2_model_scale(entity),
                ));
            }
            self.viewer_foot_bolts =
                foot_bolts_timed(&mut self.perf, &model, &pose, ghoul2_model_scale(entity));
            let key_hash = {
                use std::hash::{Hash, Hasher};
                let mut hasher = std::collections::hash_map::DefaultHasher::new();
                model.key.hash(&mut hasher);
                hasher.finish() as u32
            };
            let mut head_world = None;
            self.viewer_anim_debug = Some(ViewerAnimDebug {
                pose_time: current_time,
                origin: entity.origin,
                angles: entity.angles,
                feet: self.viewer_foot_bolts.unwrap_or_default(),
                bones: {
                    let scale = ghoul2_model_scale(entity);
                    let mut bone = |name| {
                        let matrix = model_bolt_matrix_timed(
                            &mut self.perf,
                            &model.glm,
                            &model.gla,
                            &pose,
                            name,
                        )
                        .ok()
                        .flatten();
                        let point =
                            matrix.map(|m| [m[0][3] * scale, m[1][3] * scale, m[2][3] * scale]);
                        if name == "*head_eyes" {
                            head_world = point.map(|point| {
                                transform_jka_model_point(point, render_axis, render_origin)
                            });
                        }
                        point.unwrap_or([0.0; 3])
                    };
                    [
                        bone("*r_hand"),
                        bone("*l_hand"),
                        bone("*head_eyes"),
                        bone("*chestg"),
                    ]
                },
                head_world,
                render_origin,
                render_yaw: render_axis[0][1].atan2(render_axis[0][0]).to_degrees(),
                model_hash: key_hash,
                model_settled,
                ..anim_debug
            });
        }
        if jk2_step {
            if let Some(world) = self.collision_world.as_mut() {
                // CG_FootstepForSurface: from the lower-lumbar bolt, down its -Y axis.
                let lumbar = model_bolt_matrix_timed(
                    &mut self.perf, &model.glm, &model.gla, &pose, "lower_lumbar",
                ).ok().flatten();
                let bolt_found = lumbar.is_some();
                let (origin, down) = lumbar.map_or(
                    (entity.origin, [0.0, 0.0, -1.0]),
                    |bolt| jk2_lumbar_footstep_ray(bolt, entity.angles, entity.origin, [ghoul2_model_scale(entity); 3]),
                );
                footsteps::jk2_probe_step(
                    world, &self.presentation_solids, self.viewer_client,
                    &mut self.jk2_footstep_diag, &mut self.jk2_footsteps,
                    footsteps::Jk2StepContext {
                        time: current_time,
                        anim: jk2_step_info.0,
                        old_frame: jk2_step_info.1,
                        frame: jk2_step_info.2,
                        ground: jk2_step_info.3,
                        offscreen: false,
                        bolt_found,
                    },
                    entity.number, origin, down,
                );
            } else {
                self.jk2_footstep_diag.count(footsteps::Jk2Stage::NoWorld);
            }
        }
        if let (false, Some(world)) = (footsteps.is_empty(), self.collision_world.as_mut()) {
            // CG_PlayerFootsteps: the foot bolt in the legs' own frame.
            let perf = &mut self.perf;
            let bolt = |foot: jka_assets::animevents::FootstepType| {
                let name = if foot.right_foot() { "*r_leg_foot" } else { "*l_leg_foot" };
                model_bolt_origin_timed(perf, &model, &pose, render_axis, render_origin, name)
                    .ok()
                    .flatten()
                    .unwrap_or_else(|| footsteps::unposed_foot(entity.origin))
            };
            if self.footstep_trace {
                let mut trace = footsteps::FootstepEntityTrace::new(
                    world, &self.presentation_solids, self.viewer_client,
                    i32::from(entity.number),
                );
                footsteps::push_footsteps(
                    &mut trace, &mut self.footsteps, entity.number,
                    runtime.player_angles.legs_yaw_angle, &footsteps, bolt,
                );
            } else {
                footsteps::push_footsteps(
                    world, &mut self.footsteps, entity.number,
                    runtime.player_angles.legs_yaw_angle, &footsteps, bolt,
                );
            }
        }
        // TaystJK CG_BreathPuffs: one mouth-attached EFX emission at the
        // per-entity breath interval, not a continuously drawn smoke quad.
        self.queue_breath_puff(
            entity,
            &model,
            &pose,
            render_axis,
            render_origin,
            current_time,
            submit_geometry,
        )?;
        let grip_hand = self.queue_force_fx(
            entity,
            &model,
            &pose,
            render_axis,
            render_origin,
            torso_angles,
            submit_geometry,
            current_time,
        )?;

        // FPLS keeps the posed local player and attached saber alive, but
        // first-person must not submit body-mounted props (flags, hats/capes,
        // jetpack). The carrier lights/other gameplay effects still run.
        let show_body_attachments = submit_geometry && !first_person_saber;
        self.queue_player_powerups(
            entity,
            info.gametype,
            info.jk2_ctf3,
            &model,
            &pose,
            render_axis,
            render_origin,
            show_body_attachments,
        )?;

        let cloak = self.cloak_visual(entity, current_time);
        if self.dynamic_gibs_enabled && matches!(entity.entity_type, ET_PLAYER | ET_NPC | ET_BODY) {
            let rgb = info.team_color_override.map_or_else(
                || player_entity_rgb(entity), |rgb| rgb.map(|v| f32::from(v) / 255.0),
            );
            self.capture_dynamic_gib_source(entity.number, current_time, entity.origin,
                Arc::clone(&model), &pose, render_axis, render_origin, rgb);
        }
        if !submit_geometry && !self.rt_shadow_casters_enabled {
            // OpenJK still runs CG_Player for the local player in first person
            // and marks the refEntity RF_THIRD_PERSON.  Keep all animation and
            // Ghoul2 state advancing, but suppress geometry submission here.
            self.report_player_status(
                entity.number,
                format!(
                    "clientNum={} requested={}/{} resolved={} submitted=0 reason=first-person-body",
                    info.client_num, info.model_name, info.skin_name, model.key,
                ),
            );
            return Ok(Vec::new());
        }

        // `axis` is the `legs` matrix returned by the actual OpenJK
        // BG_G2PlayerAngles call, matching CG_Player's entity axis.
        // CG_Player: legs.shaderRGBA = cent->currentState.customRGBA (`char_color_*`).
        let look = self.look;
        let (body_rgba, body_rgb, body_custom) = match look.ghost {
            crate::japro_cg::Ghost::None => {
                let mut rgb = info.team_color_override.map_or_else(
                    || player_entity_rgb(entity),
                    |rgb| rgb.map(|channel| f32::from(channel) / 255.0),
                );
                if look.duel_bubble {
                    // Duelists seen from outside: shaderRGBA = 50 with RF_RGB_TINT.
                    rgb = [50.0 / 255.0; 3];
                } else if look.dim {
                    // Bystanders of your duel are drawn at a fifth of the light.
                    rgb = rgb.map(|channel| channel / 5.0);
                }
                // RF_FORCE_ENT_ALPHA replaces ordinary alpha instead of
                // multiplying a distance/third-person fade.
                let alpha = look.force_alpha.map_or(entity_alpha, |v| f32::from(v) / 255.0);
                ([1.0, 1.0, 1.0, alpha], rgb, None)
            }
            ghost => {
                // 50/255 race and 100/255 duel customShader alpha from TaystJK.
                let rgba = crate::japro_cg::ghost_color(ghost);
                (rgba, [1.0; 3], Some(self.ghost_material(ghost)))
            }
        };
        // Cosmetic only, on the exact animated back bolt. Never reveal a
        // hidden, dead, first-person, ghost, cloaked or duel-dimmed player.
        if show_body_attachments && entity.entity_type==ET_PLAYER && e_flags&EF_DEAD==0
            && info.gametype==0 && matches!(&cloak,CloakVisual::Normal)
            && look.visible && matches!(look.ghost,crate::japro_cg::Ghost::None) && !look.dim && !look.duel_bubble
            && body_rgba[3]>=0.99 {
            let slots=match self.fish_sling_local {
                Some((owner,slots)) if owner==entity.number=>slots,
                _ if self.fish_sling_remote=>info.fish_sling,
                _=>Default::default(),
            };
            if slots.iter().any(|&w|w!=0) {
                if let Some(m)=model_bolt_matrix_timed(&mut self.perf,&model.glm,&model.gla,&pose,"*back").ok().flatten(){
                    let p=crate::scene::render_position(transform_jka_model_point([m[0][3],m[1][3],m[2][3]],render_axis,render_origin));
                    // Use the signed bolt axis closest to the model's forward.
                    // Back tag axes can differ across player models.
                    let body=glam::Vec3::from_array(crate::scene::render_position(render_axis[0])).normalize_or_zero();
                    let mut forward=body;
                    let mut best=0.5;
                    for i in 0..3 {
                        let axis=transform_jka_model_vector([m[0][i],m[1][i],m[2][i]],render_axis);
                        let axis=glam::Vec3::from_array(crate::scene::render_position(axis)).normalize_or_zero();
                        let dot=axis.dot(body);
                        if dot.abs()>best {best=dot.abs();forward=axis*dot.signum();}
                    }
                    let speed=glam::Vec3::from_array(presented_entity_velocity(entity)).length();
                    self.fish_sling_anchors.insert(entity.number,FishAnchor{point:p,forward:forward.to_array(),speed,slots});
                }
            }
        }
        let dismember_selection =
            source_dismember_surface_set(&model, self.dismembered.get(&entity.number));
        if rapier_corpse {
            let client = entity.state.field_i32("clientNum").unwrap_or(i32::from(entity.number));
            self.capture_cut_source(entity.number, client, &model, &pose, render_axis, render_origin,
                body_rgba, body_rgb, current_time);
        }
        // A dynamic cut replaces the corpse mesh with its cut root piece.
        let cut_body = self.dynamic_cut_body_model(entity.number);
        if dismember_selection.is_some() {
            self.dismember_source_snaps.insert(
                entity.number,
                DismemberSourceSnap {
                    model: Arc::clone(&model),
                    pose: pose.clone(),
                    axis: render_axis,
                    origin: render_origin,
                    model_scale: ghoul2_model_scale(entity),
                    body_rgba,
                    body_rgb,
                    model1_weapon: detached_model1_weapon,
                    model1_primary_saber: detached_model1_primary_saber,
                    client_info: info.clone(),
                },
            );
        }

        // TaystJK cg_fpls: mode 1 hides the head and hose branches and keeps the
        // posed body; modes 2 and 3 also hide hips and torso, which takes the
        // arms and legs with them. The local Ghoul2 saber stays attached to its hand bolt;
        // the separate CG_AddViewWeapon path remains unchanged.
        let fpls_surfaces;
        let body_surfaces = if first_person_saber {
            fpls_surfaces = model
                .surfaces
                .iter()
                .filter(|surface| !fpls_surface_hidden(&model.glm, surface.surface_index, self.fpls_mode))
                .cloned()
                .collect::<Vec<_>>();
            fpls_surfaces.as_slice()
        } else {
            model.surfaces.as_slice()
        };
        // Flat one-texel player bodies in collision-world mode. Feeding this
        // through the existing custom-material path also suppresses additional
        // authored player material stages and tint overlays, so it removes
        // texture bindings/draws instead of layering a colored pass on top.
        // The override is limited to the body: sabers, held weapons, force FX,
        // cloaking and server-enforced visibility still use their normal paths.
        let flat_body = npc_model_request.is_none()
            && crate::renderer::collision_world_only()
            && look.ghost == crate::japro_cg::Ghost::None;
        let body_custom = if flat_body {
            Some((Some(collision_world_player_texture(&info.skin_name, info.team_color_override)),
                DynamicModelAlphaMode::Opaque, false))
        } else {
            body_custom
        };
        let body_rgba = if flat_body {
            // Preserve JKA's private-duel/bystander dimming even while the
            // original material and rgbGen stages have been bypassed.
            let shade = if look.duel_bubble { 50.0 / 255.0 }
                else if look.dim { 0.2 } else { 1.0 };
            [shade, shade, shade, body_rgba[3]]
        } else {
            body_rgba
        };
        let mut draws = if let Some(cut) = cut_body.as_deref() {
            // One-LOD cut topology; cloth/jiggle stay off on the cut mesh.
            self.render_glm_surfaces_tinted_selected(
                entity.number, &cut.key, &cut.glm, &cut.gla, &cut.surfaces, None, &pose, 0,
                render_axis, render_origin, body_rgba, body_rgb, body_custom, true, None, true,
            )?
        } else {
            self.render_glm_surfaces_tinted_selected(
                entity.number,
                &model.key,
                &model.glm,
                &model.gla,
                body_surfaces,
                self.active_jiggle_profile(model.jiggle.as_deref(), info.local_body),
                &pose,
                body_lod,
                render_axis,
                render_origin,
                body_rgba,
                body_rgb,
                body_custom,
                true,
                dismember_selection.as_ref(),
                false,
            )?
        };

        // TaystJK CG_Disintegration: submit precisely the body, twice, with
        // RF_DISINTEGRATE2 (gfx/effects/burn) then RF_DISINTEGRATE1 (skin).
        // The server's hit position is `origin2`. The 0.045-unit/ms spherical
        // threshold and four burn bands are implemented in both WGPU model
        // shaders; GPU skinned bodies retain their shared mesh and bones.
        if e_flags & EF_DISINTEGRATION != 0 && matches!(entity.entity_type, ET_BODY | ET_PLAYER) {
            if !submit_geometry { return Ok(Vec::new()); }
            let started = self.disintegration_start.get(&entity.number)
                .copied().unwrap_or(current_time);
            let elapsed = current_time.saturating_sub(started);
            self.ragdolls.freeze_for_disintegration(entity.number);
            let hit = crate::cgame::entity_vec3(&entity.state, "origin2").unwrap_or(entity.origin);
            let burn = self.custom_shader_material("gfx/effects/burn").0;
            // `bulge 0 -0.2 0` keeps the glow under the skin except at the rim.
            let burn_deform = self.custom_shader_deform("gfx/effects/burn", self.stage_time_ms as f32 * 0.001);
            let mut draws = super::disintegration::disintegration_body_draws(
                draws, elapsed, hit, burn, burn_deform,
            );
            if !raster_visible {
                for surface in &mut draws { surface.raster_visible = false; }
            }
            // CG_Disintegration uses lower_lumbar and plays the authored smoke
            // effect at most every 50ms during the first second. Keep one
            // emission per entity/period, including at high render frame rates.
            if elapsed < 1000 && self.disintegration_smoke_last.get(&entity.number)
                .is_none_or(|last| current_time.saturating_sub(*last) >= 50)
            {
                self.disintegration_smoke_last.insert(entity.number, current_time);
                let origin = model_bolt_origin_timed(
                    &mut self.perf, &model, &pose, render_axis, render_origin, "lower_lumbar",
                ).ok().flatten().unwrap_or(render_origin);
                self.fx_requests.push(crate::cgame::player_presenter::PlayerFxRequest::EffectDir {
                    name: "disruptor/death_smoke".to_owned(), origin,
                    dir: [0.0, 1.0, 0.0],
                });
            }
            return Ok(draws);
        }
        // TaystJK ET_BODY's ordinary fade is distinct from damage-triggered
        // disintegration: the translucent corpse remains, with a late glowing
        // body pass that begins 2500ms after EV_BODYFADE.
        if entity.entity_type == ET_BODY {
            if let Some(started) = self.body_fade.get(&entity.number).copied() {
                let elapsed = current_time.saturating_sub(started);
                if elapsed > 2500 && elapsed < 3200 && submit_geometry {
                    let light_side = self.body_queue_copies.get(&entity.number)
                        .is_some_and(|copy| copy._light_side);
                    let shader = if light_side { "gfx/misc/personalshield" }
                        else { "gfx/effects/sabers/red_glow" };
                    let glow = self.custom_shader_material(shader).0;
                    let added = super::disintegration::fade_body_glow(
                        &draws, elapsed - 2500, render_origin, glow, light_side,
                    );
                    draws.extend(added);
                }
            }
        }

        // TaystJK CG_Player model index 3: when EF_JETPACK is present, bolt
        // models/weapons2/jetpack/model.glm to the player's *chestg bolt. The
        // same child pose owns torso_ljet/torso_rjet, which are also the
        // authoritative origins/directions for the stock Boba exhaust EFX.
        if e_flags & EF_JETPACK != 0 && e_flags & EF_DEAD == 0 {
            if let Err(error) = self.append_jetpack(
                &mut draws,
                entity,
                &model,
                &pose,
                render_axis,
                render_origin,
                current_time,
                entity_alpha,
                !first_person_saber,
            ) {
                self.report_saber_warning_once(entity.number, &format!("jetpack: {error}"));
            }
        }

        if !fishing_owner && (attached_sabers[0] || attached_sabers[1]) {
            if let Err(error) = self.append_player_sabers(
                &mut draws,
                entity,
                info,
                &model,
                &pose,
                render_axis,
                render_origin,
                current_time,
                entity_alpha,
                attached_sabers,
                entity.entity_type != ET_BODY,
            ) {
                self.report_saber_warning_once(entity.number, &error);
            }
        }
        if let Some(weapon) = attached_weapon.filter(|_| !fishing_owner) {
            if let Err(error) = self.append_held_weapon(
                &mut draws,
                entity,
                weapon,
                &model,
                &pose,
                render_axis,
                render_origin,
                current_time,
                entity_alpha,
                submit_geometry,
            ) {
                self.report_saber_warning_once(
                    entity.number,
                    &format!("held weapon {weapon}: {error}"),
                );
            }
        }

        // TaystJK force-speed trail. After the hilts, held weapon and jetpack:
        // upstream copies the whole refEntity, which owns those models too.
        let speeding = super::speed_trail::under_force_speed(entity);
        let can_trail = entity.entity_type == ET_PLAYER && submit_geometry
            && entity_alpha >= 0.999 && e_flags & EF_DEAD == 0;
        if self.speed_trail == 1 && can_trail && speeding {
            let offsets = self.speed_trail_history.entry(entity.number)
                .or_insert_with(|| super::speed_trail::SpeedTrail::new(render_origin))
                .advance(render_origin, presented_entity_velocity(entity));
            let echoes = super::speed_trail::echo_surfaces(&draws, offsets);
            draws.extend(echoes);
        } else {
            self.speed_trail_history.remove(&entity.number);
        }
        // cg_speedTrail 2 keeps running after Force Speed ends, to fade out.
        if self.speed_trail == 2 && can_trail && matches!(cloak, CloakVisual::Normal)
            && (speeding || self.speed_smear_history.contains_key(&entity.number))
        {
            let smear = self.speed_smear_history.entry(entity.number).or_default();
            let power = self.force_vitals.get(&entity.number).map_or(1.0, |vitals| {
                let failing = vitals.unstable(super::FP_SPEED);
                1.0 - failing * (0.25 + 0.6 * super::force_vitals::stutter(current_time, entity.number))
            });
            let surge = self.force_vitals.get(&entity.number).map_or(0.0, |vitals| vitals.flare());
            let smears = smear.advance(current_time, render_origin, speeding, power, surge, &draws);
            if !speeding && smear.finished() { self.speed_smear_history.remove(&entity.number); }
            draws.extend(smears);
        } else {
            self.speed_smear_history.remove(&entity.number);
        }

        // The cloak replaces CG_Player's normal body refEntity submission. It
        // must not be another pass on top of an opaque body: that would occlude
        // the refractive silhouette and leak a fully visible player.
        let cloak = match cloak {
            CloakVisual::Cloaked if self.japro.render_to_texture_fx == 0 =>
                CloakVisual::Transition { shell: 1.0, skin: 0.0 },
            other => other,
        };
        match cloak {
            CloakVisual::Normal => {}
            CloakVisual::Transition { shell, skin } => {
                let original = std::mem::take(&mut draws);
                draws.extend(self.cloak_shells(&original, shell, render_axis, render_origin));
                for mut base in original {
                    if skin <= 0.0 { continue; }
                    // Both CPU and GPU skinning honor the RF_FORCE_ENT_ALPHA
                    // fade. Make no opaque depth prepass and cast no RT shadow.
                    if let Some(ref mut gpu) = base.ghoul2_gpu {
                        gpu.color[3] *= skin;
                    } else {
                        base.vertices = Arc::new(base.vertices.iter().map(|v| {
                            let mut v = *v;
                            v.color[3] *= skin;
                            v
                        }).collect());
                    }
                    base.alpha_mode = match base.alpha_mode {
                        DynamicModelAlphaMode::Mask => DynamicModelAlphaMode::MaskBlend,
                        _ => DynamicModelAlphaMode::Blend,
                    };
                    base.rt_rigid = None;
                    base.ao_glm = None;
                    base.rt_skinned_key = None;
                    draws.push(base);
                }
            }
            CloakVisual::Predator { progress } => {
                // Source: PredatorMaterial.js buildGridMask() projection indices.
                // Expose *only* the four projection modes authored upstream.
                // 2 = UV (0), 3 = local (1), 4 = world (2), 5 = view (3).
                let source_projection = f32::from(self.japro.render_to_texture_fx.saturating_sub(2).min(3));
                // The source uses one MeshPhysicalNodeMaterial per original mesh,
                // retaining the original diffuse/normal maps. Keep the JKA
                // surface texture attached, and transmit the reference's
                // progress independently of the original base material alpha.
                for surface in &mut draws {
                    // Predator.js applies 40x40 head, 60x65 body and 20x20
                    // helmet grids to its three GLTF meshes. For JKA surface
                    // naming, default to the original body's dimensions;
                    // named Ghoul2 head and helmet meshes use the originals.
                    let name = surface.ghoul2_gpu.as_ref().map(|gpu| gpu.mesh_key.as_ref())
                        .or(surface.material_trace.as_deref()).unwrap_or("");
                    let name = name.to_ascii_lowercase();
                    let grid = if name.contains("helmet") || name.contains("casco") {
                        [20.0, 20.0]
                    } else if name.contains("head") || name.contains("cabeza") {
                        [40.0, 40.0]
                    } else { [60.0, 65.0] };
                    surface.alpha_mode = DynamicModelAlphaMode::Glass;
                    if let Some(ref mut gpu) = surface.ghoul2_gpu {
                        gpu.color = [1.0, 1.0, source_projection, -3.0 - progress];
                        gpu.uv_cross = [grid[0], grid[1], 0.0, 0.0];
                        gpu.uv_xform = [1.0, 1.0, 0.0, 0.0];
                        gpu.specular = None;
                        gpu.env_map = false;
                    } else {
                        // CPU Ghoul2 has already baked the model-to-world
                        // transform into vertex.position. Recover the animated
                        // *model-space* position for TSL's positionLocal node.
                        // This uses the exact inverse of transform_jka_model_point
                        // (the entity axes are orthogonal, including uniform
                        // model scale), not camera-relative coordinates.
                        // These three vertex channels are otherwise unused by
                        // this Glass pass; no vertex format/stride changes.
                        surface.vertices = Arc::new(surface.vertices.iter().map(|vertex| {
                            let mut v = *vertex;
                            let jka_world = [v.position[0], -v.position[2], v.position[1]];
                            let relative: [f32; 3] = std::array::from_fn(|i| jka_world[i] - render_origin[i]);
                            let local_jka: [f32; 3] = std::array::from_fn(|i| {
                                let axis = render_axis[i];
                                let dot: f32 = (0..3).map(|j| relative[j] * axis[j]).sum();
                                let norm: f32 = axis.iter().map(|component| component * component).sum();
                                dot / norm.max(1.0e-10)
                            });
                            // jka_to_render([x,y,z]) = [x,z,-y]. The vertex
                            // shader forwards this as the actual local varying.
                            v.depth_hack = local_jka[0];
                            v.water_wetness = local_jka[2];
                            v.foliage_wind = -local_jka[1];
                            v.color = [grid[0], grid[1], source_projection, -3.0 - progress];
                            v
                        }).collect());
                    }
                    surface.lighting_origin = None;
                    surface.authored_lighting = false;
                    surface.authored_glow = false;
                    surface.rt_rigid = None;
                    surface.ao_glm = None;
                    surface.rt_skinned_key = None;
                }
            }
            CloakVisual::Cloaked => {
                // TaystJK prefers the renderer's refractive path over the old
                // shader. Reuse our existing Ghoul2 scene-transmission pass.
                // This is the geometry-only refractive silhouette, not the
                // regular skin behind an alpha-blended cloak shader.
                for surface in &mut draws {
                    surface.alpha_mode = DynamicModelAlphaMode::Glass;
                    surface.texture = None; // neutral optical tint, no skin leak
                    // The negative alpha is a private marker for fs_glass:
                    // cloak refraction has its own optics, independent of
                    // user-selected glass style, blur and tint settings.
                    if let Some(ref mut gpu) = surface.ghoul2_gpu {
                        gpu.color = [1.0, 1.0, 1.0, -1.0];
                        gpu.source_material = None;
                        gpu.specular = None;
                    } else {
                        surface.vertices = Arc::new(surface.vertices.iter().map(|v| {
                            let mut v = *v;
                            v.color = [1.0, 1.0, 1.0, -1.0];
                            v
                        }).collect());
                    }
                    surface.lighting_origin = None;
                    surface.authored_lighting = false;
                    surface.authored_glow = false;
                    surface.rt_rigid = None;
                    surface.ao_glm = None;
                    surface.rt_skinned_key = None;
                }
            }
        }

        self.report_player_status(
            entity.number,
            format!(
                "clientNum={} requested={}/{} resolved={} bodySurfaces={} submitted={}",
                info.client_num,
                info.model_name,
                info.skin_name,
                model.key,
                draws.len(),
                usize::from(!draws.is_empty()),
            ),
        );
        if self.gore_marks_enabled() {
            let mut snaps = Vec::<crate::cgame::player_gore::GpuSnap>::new();
            for skin in draws.iter().filter_map(|surface| surface.ghoul2_gpu.as_ref()) {
                // Multi-stage materials and player trails can submit the same
                // mesh again. Only the base submission owns the damage.
                if snaps.iter().any(|snap| snap.mesh_key == skin.mesh_key) { continue; }
                snaps.push(crate::cgame::player_gore::GpuSnap {
                    mesh_key: skin.mesh_key.clone(),
                    vertices: Arc::clone(&skin.vertices),
                    indices: Arc::clone(&skin.indices),
                    bones: Arc::clone(&skin.bones),
                    jiggle_offsets: skin.jiggle_offsets,
                    axis: skin.axis,
                    origin: skin.origin,
                });
            }
            if self.skin_gore_enabled { self.skin_gore.retain_entity_surfaces(entity.number, &snaps); }
            self.last_gpu.insert(entity.number, snaps);
            self.append_gore(entity.number, current_time, body_surfaces, body_lod, &mut draws);
        }
        if let Some(age) = self.rage_time(entity, current_time) {
            let scale = ghoul2_model_scale(entity);
            let origin = glam::Vec3::from_array(crate::scene::render_position(render_origin));
            let mut chest = None;
            if can_trail && raster_visible && show_body_attachments && !draws.is_empty()
                && cloak == CloakVisual::Normal && look.visible && !look.dim && !look.duel_bubble
                && look.ghost == crate::japro_cg::Ghost::None && !disintegrating
            {
                if let Some(view) = view {
                    chest = self.rage_flame(entity.number, view.position.distance_squared(origin), age, |id| {
                        burning_man_pose(id, current_time, &model.gla, &pose, render_axis, render_origin,
                            presented_entity_velocity(entity), scale)
                    });
                }
            }
            let chest = chest.or_else(|| posed_joint(&model.gla, &pose, render_axis, render_origin,
                "spine_05", Some("thoracic"))).unwrap_or(origin + glam::Vec3::Y * (10.0 * scale));
            self.append_rage_shell(entity, chest, age, &mut draws);
        }
        let on_screen = raster_visible && show_body_attachments && cloak == CloakVisual::Normal
            && look.visible && look.ghost == crate::japro_cg::Ghost::None;
        self.append_force_shell_surfaces(entity, info.team, render_origin, current_time, on_screen, &mut draws);
        // Keep projected hands out of the body, gore, trails and other Force shells.
        if self.force_grip_style != 0 && raster_visible && show_body_attachments
            && cloak == CloakVisual::Normal && look.visible && look.ghost == crate::japro_cg::Ghost::None
            && e_flags & EF_DEAD == 0
        {
            self.append_force_grip(entity, &model, &pose, render_axis, render_origin, body_lod,
                grip_hand, current_time, &mut draws)?;
        }
        if show_body_attachments {
            self.queue_cosmetics(
                entity,
                info,
                &model,
                &pose,
                render_axis,
                render_origin,
                look.ghost,
                entity_alpha,
            );
        }
        if !raster_visible {
            for surface in &mut draws {
                surface.raster_visible = false;
            }
        }
        Ok(draws)
    }

    /// Submit force shells after gore and before cosmetic requests, using the
    /// same body snapshot and per-shell mesh de-duplication as the main path.
    fn append_force_shell_surfaces(
        &mut self, entity: &PresentedEntity, team: i32, render_origin: [f32; 3], current_time: i32,
        on_screen: bool, draws: &mut Vec<DynamicModelSurface>,
    ) {
        self.append_protect_shell(entity, current_time, draws);
        self.append_absorb_shell(entity, render_origin, current_time, on_screen, draws);
        let shells = self.force_shells(entity, team, current_time);
        if !shells.is_empty() {
            let body = draws.clone();
            let seconds = self.stage_time_ms as f32 * 0.001;
            for (shader, rgba, force_alpha_blend, sight_through_walls) in shells {
                let (texture, mut alpha_mode, authored_glow) = self.custom_shader_material(shader);
                // TaystJK RF_NODEPTH on the sight shell at Force Seeing 2+.
                // This is additive and depth-read-only; it cannot modify the scene Z.
                if sight_through_walls {
                    alpha_mode = DynamicModelAlphaMode::SightShellNoDepth;
                }
                if force_alpha_blend {
                    // RF_FORCE_ENT_ALPHA: the team-power shell draws with
                    // standard alpha blending regardless of its own shader's
                    // (additive) blendFunc.
                    alpha_mode = DynamicModelAlphaMode::BlendUnlit;
                }
                let uv_xform = self.custom_shader_uv_xform(shader, seconds);
                let deform = self.custom_shader_deform(shader, seconds);
                let env_map = self.custom_shader_env_map(shader);
                let overlays =
                    self.custom_shader_overlay_stages(shader, seconds, force_alpha_blend);
                let mut seen = HashSet::new();
                for surface in &body {
                    let key = surface.ghoul2_gpu.as_ref().map_or(
                        ("", Arc::as_ptr(&surface.indices) as usize), |gpu| (gpu.mesh_key.as_ref(), 0));
                    if !seen.insert(key) { continue; }
                    let mut shell = Self::clone_surface_with_material_xform(
                        surface,
                        texture.clone(),
                        alpha_mode,
                        rgba,
                        Some(uv_xform),
                        Some(deform),
                        Some(env_map),
                    );
                    // rgbGen identity/const customShader shells are flat-colored,
                    // scene-light-independent overlays (RF_RGB_TINT forces the
                    // color outright) and never their own shadow casters.
                    shell.lighting_origin = None;
                    self.custom_shell_cpu_geometry(&mut shell, surface, uv_xform, env_map, &deform);
                    shell.authored_glow = authored_glow;
                    shell.rt_rigid = None;
                    shell.ao_glm = None;
                    shell.rt_skinned_key = None;
                    draws.push(shell);
                    for (overlay_texture, overlay_mode, overlay_uv, overlay_glow, overlay_env) in &overlays {
                        let mut overlay = Self::clone_surface_with_material_xform(
                            surface,
                            overlay_texture.clone(),
                            *overlay_mode,
                            rgba,
                            Some(*overlay_uv),
                            Some(deform),
                            Some(*overlay_env),
                        );
                        if sight_through_walls {
                            overlay.alpha_mode = DynamicModelAlphaMode::SightShellNoDepth;
                        }
                        overlay.lighting_origin = None;
                        self.custom_shell_cpu_geometry(&mut overlay, surface, *overlay_uv, *overlay_env, &deform);
                        overlay.authored_glow = *overlay_glow;
                        overlay.rt_rigid = None;
                        overlay.ao_glm = None;
                        overlay.rt_skinned_key = None;
                        draws.push(overlay);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod mindtrick_fade_tests {
    use super::MindTrickFade;

    #[test]
    fn ja_plus_demo_viewer_31_is_masked_for_player_8() {
        // altdim.dm_26 (JA+ 2.5 B0): entity 8 trickedentindex2=43989.
        // CG_IsMindTricked maps viewer 31 -> mask #2, bit 15.
        assert_ne!(43989_i32 & (1 << (31 - 16)), 0);
        assert_eq!(118227_i32 & (1 << 17), 0);
    }

    #[test]
    fn tricked_players_hide_and_fade_back_at_taystjk_rates() {
        let newly_tricked = MindTrickFade::advance(None, 1000, true);
        assert_eq!(newly_tricked.alpha, 1.0);
        // While previously visible, fade by half a byte per millisecond.
        let shown = MindTrickFade::advance(None, 1000, false);
        assert_eq!(MindTrickFade::advance(Some(shown), 1100, true).alpha, 205.0);
        let back = MindTrickFade::advance(Some(newly_tricked), 1100, false);
        assert_eq!(back.alpha, 101.0);
        assert_eq!(MindTrickFade::advance(Some(back), 1300, false).alpha, 255.0);
        // Demo seek backwards must reset time-dependent alpha.
        assert_eq!(MindTrickFade::advance(Some(shown), 500, true).alpha, 1.0);
    }
}

#[cfg(test)]
mod jk2_footstep_ray_tests {
    use super::jk2_lumbar_footstep_ray;

    fn assert_vec_close(actual: [f32; 3], expected: [f32; 3]) {
        for (a, e) in actual.into_iter().zip(expected) {
            assert!((a - e).abs() < 1.0e-4, "actual={actual:?}, expected={expected:?}");
        }
    }

    #[test]
    fn public_negative_y_uses_internal_negative_x_and_translation_only_scale() {
        let bolt = [
            [0.0, 1.0, 0.0, 10.0],
            [0.0, 0.0, 1.0, 20.0],
            [1.0, 0.0, 0.0, 30.0],
        ];
        let (origin, down) = jk2_lumbar_footstep_ray(
            bolt, [35.0, 0.0, 0.0], [1.0, 2.0, 3.0], [2.0, 2.0, 2.0],
        );
        assert_vec_close(origin, [21.0, 42.0, 63.0]);
        assert_vec_close(down, [0.0, 0.0, -1.0]);
    }

    #[test]
    fn preserves_raw_direction_length_and_applies_yaw_to_scaled_origin() {
        let bolt = [
            [0.5, 0.0, 0.0, 10.0],
            [0.0, 1.0, 0.0, 20.0],
            [0.0, 0.0, 1.0, 30.0],
        ];
        let (origin, down) = jk2_lumbar_footstep_ray(
            bolt, [40.0, 90.0, 0.0], [1.0, 2.0, 3.0], [2.0, 0.0, 0.5],
        );
        assert_vec_close(origin, [-19.0, 22.0, 18.0]);
        assert_vec_close(down, [0.0, -0.5, 0.0]);
    }
}

#[cfg(test)]
mod shitter_player_tint_tests {
    use super::collision_world_player_texture;

    #[test]
    fn resolved_skin_controls_color_in_ffa_and_teams() {
        let rgb = |skin, override_rgb| collision_world_player_texture(skin, override_rgb).rgba.to_vec();
        assert_eq!(rgb("default", None), [43, 158, 73, 255]);
        assert_eq!(rgb("red", None), [158, 43, 39, 255]);
        assert_eq!(rgb("blue", None), [43, 83, 158, 255]);
        assert_eq!(rgb("custom_red", None), [158, 43, 39, 255]);
        assert_eq!(rgb("custom_blue", None), [43, 83, 158, 255]);
        assert_eq!(rgb("default", Some([255, 0, 0])), [158, 43, 39, 255]);
        assert_eq!(rgb("default", Some([0, 0, 255])), [43, 83, 158, 255]);
    }
}
