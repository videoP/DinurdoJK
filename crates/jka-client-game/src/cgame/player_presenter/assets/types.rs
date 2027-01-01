//! Assets types.
use crate::cgame::player_presenter::{
    Arc, DynamicModelAlphaMode, Ghoul2GpuVertex, GlaAnimation, GlmModel, JiggleProfile,
    SourceMaterialParams, TcMod, TextureData, Wave,
};

#[derive(Debug)]
pub(in crate::cgame::player_presenter) struct Ghoul2GpuMeshSource {
    pub(in crate::cgame::player_presenter) ao_groups: std::sync::OnceLock<Arc<Vec<crate::renderer::GlmAoGroup>>>,
    /// Original GLM geometry key/topology used whenever jiggle is off.
    pub(in crate::cgame::player_presenter) base_key: crate::renderer::MeshKey,
    pub(in crate::cgame::player_presenter) base_vertices: Arc<Vec<Ghoul2GpuVertex>>,
    pub(in crate::cgame::player_presenter) cpu_indices: Arc<Vec<u32>>,
    /// GPU topology for this authored LOD: two, one, or no local promotion passes.
    pub(in crate::cgame::player_presenter) key: crate::renderer::MeshKey,
    pub(in crate::cgame::player_presenter) vertices: Arc<Vec<Ghoul2GpuVertex>>,
    pub(in crate::cgame::player_presenter) indices: Arc<Vec<u32>>,
    /// The breast or glute size reshaped this surface: `vertices` is the smoother
    /// version of it, also without jiggle.
    pub(in crate::cgame::player_presenter) sized: bool,
}

/// Textures for an authored shader `animMap`/`oneShotAnimMap`, decoded once
/// during model registration. The normal single-image path remains unchanged.
#[derive(Clone)]
pub(in crate::cgame::player_presenter) struct ResolvedAnimation {
    pub(in crate::cgame::player_presenter) fps: f32,
    pub(in crate::cgame::player_presenter) textures: Vec<Option<Arc<TextureData>>>,
    pub(in crate::cgame::player_presenter) one_shot: bool,
}

impl ResolvedAnimation {
    pub(in crate::cgame::player_presenter) fn texture_at(
        &self, seconds: f32,
    ) -> Option<Arc<TextureData>> {
        let count = self.textures.len();
        if count == 0 { return None; }
        self.textures[self.frame_index(seconds)].clone()
    }

    fn frame_index(&self, seconds: f32) -> usize {
        let count = self.textures.len();
        if count == 0 { return 0; }
        let frame = (seconds.max(0.0) * self.fps).floor() as usize;
        if self.one_shot { frame.min(count - 1) } else { frame % count }
    }
}

#[derive(Clone)]
pub(in crate::cgame::player_presenter) struct SurfaceOverlay {
    pub(in crate::cgame::player_presenter) texture: Option<Arc<TextureData>>,
    pub(in crate::cgame::player_presenter) animation: Option<ResolvedAnimation>,
    pub(in crate::cgame::player_presenter) alpha_mode: DynamicModelAlphaMode,
    pub(in crate::cgame::player_presenter) authored_glow: bool,
}

/// One stage of a fully blended (additive/glow) shader, drawn as its own
/// pass over the surface: OpenJK runs every stage of a `trans` player shader, so
/// the first stage alone is usually not the look the author built.
#[derive(Clone)]
pub(in crate::cgame::player_presenter) struct ResolvedStage {
    pub(in crate::cgame::player_presenter) texture: Option<Arc<TextureData>>,
    pub(in crate::cgame::player_presenter) animation: Option<ResolvedAnimation>,
    pub(in crate::cgame::player_presenter) alpha_mode: DynamicModelAlphaMode,
    /// `rgbGen const` colour (white otherwise) and `alphaGen const` alpha.
    pub(in crate::cgame::player_presenter) rgb: [f32; 3],
    pub(in crate::cgame::player_presenter) alpha: f32,
    /// Only lightingDiffuse generators use entity lighting; identity/const/wave
    /// stages preserve their authored color without another light-grid multiply.
    pub(in crate::cgame::player_presenter) unlit: bool,
    /// Stage generators run at shader time, not model-load time.
    pub(in crate::cgame::player_presenter) rgb_wave: Option<Wave>,
    pub(in crate::cgame::player_presenter) alpha_wave: Option<Wave>,
    /// `alphaGen lightingSpecular`: alpha is q3's specular term per vertex.
    pub(in crate::cgame::player_presenter) specular_alpha: bool,
    /// Authored affine tcMods evaluated at the current shader time.
    /// Position-dependent turbulence remains unsupported on this path.
    pub(in crate::cgame::player_presenter) tc_mods: Vec<TcMod>,
    /// `tcGen environment`: reflection-vector coordinates (then `tc_mods`).
    pub(in crate::cgame::player_presenter) env_map: bool,
    pub(in crate::cgame::player_presenter) authored_glow: bool,
}

/// A surface's resolved material: the primary stage plus the entity-tint layers.
pub(in crate::cgame::player_presenter) struct ResolvedMaterial {
    pub(in crate::cgame::player_presenter) texture: Option<Arc<TextureData>>,
    pub(in crate::cgame::player_presenter) animation: Option<ResolvedAnimation>,
    pub(in crate::cgame::player_presenter) alpha_mode: DynamicModelAlphaMode,
    pub(in crate::cgame::player_presenter) entity_tint: bool,
    pub(in crate::cgame::player_presenter) overlay: Option<SurfaceOverlay>,
    /// Non-empty for a blended multi-stage shader; then `texture`/`alpha_mode`
    /// are the first entry's and the surface is drawn once per stage.
    pub(in crate::cgame::player_presenter) stages: Vec<ResolvedStage>,
    /// Authored `cull twosided` / `cull none` / `cull disable`, independent
    /// of alpha test and blend mode. Ghoul2 pipelines cull back faces, so
    /// two-sided meshes receive reversed-winding triangles at load time.
    pub(in crate::cgame::player_presenter) two_sided: bool,
    /// See `PlayerSurfaceAsset::no_passes`.
    pub(in crate::cgame::player_presenter) no_passes: bool,
    /// Exact `glow` marker for the single-stage/base path.
    pub(in crate::cgame::player_presenter) authored_glow: bool,
    /// OpenJK renderer `shader->timeOffset`, in seconds.
    pub(in crate::cgame::player_presenter) shader_time_offset: f32,
    pub(in crate::cgame::player_presenter) shader_clamp_time: Option<f32>,
}

#[derive(Clone)]
pub(in crate::cgame::player_presenter) struct PlayerSurfaceAsset {
    pub(in crate::cgame::player_presenter) surface_index: usize,
    pub(in crate::cgame::player_presenter) scalp_hair: bool,
    /// Ghoul2/skin default state. Dismemberment keeps authored `*off` cap
    /// surfaces resident and force-enables them only after a server sever event.
    pub(in crate::cgame::player_presenter) default_visible: bool,
    /// The authored shader has no stages (`textures/system/nodraw` on a hit box).
    /// TaystJK sorts it SS_FOG: no passes and no shadow, unless the entity's
    /// customShader replaces it. The mesh stays resident for that case.
    pub(in crate::cgame::player_presenter) no_passes: bool,
    /// Ghoul2 hierarchy name. Kept so runtime surface on/off rules such as
    /// TaystJK cg_fpls can be applied without rebuilding the model.
    pub(in crate::cgame::player_presenter) surface_name: String,
    pub(in crate::cgame::player_presenter) texture: Option<Arc<TextureData>>,
    pub(in crate::cgame::player_presenter) animation: Option<ResolvedAnimation>,
    pub(in crate::cgame::player_presenter) alpha_mode: DynamicModelAlphaMode,
    pub(in crate::cgame::player_presenter) authored_glow: bool,
    /// OpenJK renderer `shader->timeOffset`, in seconds.
    pub(in crate::cgame::player_presenter) shader_time_offset: f32,
    pub(in crate::cgame::player_presenter) shader_clamp_time: Option<f32>,
    /// Asset Viewer only: this surface had no usable authored material, so
    /// render it neutral gray instead of disappearing into the black preview.
    pub(in crate::cgame::player_presenter) fallback_gray: bool,
    /// The primary stage is `rgbGen lightingDiffuseEntity`: the entity's
    /// shaderRGBA (`char_color_*`) tints it.
    pub(in crate::cgame::player_presenter) entity_tint: bool,
    /// The later alpha-blended stage of a tinted shader, redrawn untinted over the
    /// base: the base texture's alpha marks the regions that follow `char_color_*`.
    pub(in crate::cgame::player_presenter) overlay: Option<SurfaceOverlay>,
    /// Every drawable stage of a blended multi-stage shader (see `ResolvedStage`).
    pub(in crate::cgame::player_presenter) stages: Vec<ResolvedStage>,
    /// Static bind-pose mesh for each authored GLM LOD. A surface can be
    /// absent from a lower LOD, matching Ghoul2's per-LOD surface tables.
    pub(in crate::cgame::player_presenter) gpu_meshes: Vec<Option<Arc<Ghoul2GpuMeshSource>>>,
    /// Source 1 `$bumpmap`/`$phong` material. `None` for every GLM surface.
    pub(in crate::cgame::player_presenter) source_material: Option<SourceMaterialParams>,
}

// TaystJK CG_ForceFPLSPlayerModel. Every cg_fpls mode hides the head and the
// TIE-pilot face hoses.
const FPLS_HEAD_SURFACES: &[&str] = &[
    "head_eyes_mouth",
    "heada_eyes_mouth",
    "head",
    "heada",
    "heada_face",
    "headb",
    "headb_face",
    "headb_eyes_mouth",
    "torso_l_hose",
    "torso_r_hose",
];

/// Modes 2 and 3, "removes everything but the saber hilt": the arms and legs
/// descend from these.
const FPLS_BODY_SURFACES: &[&str] = &["hips", "hipsa", "torso", "torsoa"];

pub(in crate::cgame::player_presenter) fn fpls_surface_hidden(
    glm: &GlmModel,
    surface_index: usize,
    mode: i32,
) -> bool {
    let body: &[&str] = if matches!(mode, 2 | 3) { FPLS_BODY_SURFACES } else { &[] };
    let named = |name: &str, list: &[&str]| list.iter().any(|entry| name.eq_ignore_ascii_case(entry));
    // Source-converted models have a flat hierarchy without the stock names.
    if !body.is_empty() && !glm.hierarchy.iter().any(|surface| named(&surface.name, body)) {
        return true;
    }
    // Ghoul2 TURN_OFF uses G2SURFACEFLAG_NODESCENDANTS, so exclude children
    // of a hidden surface even if the skin names the child differently.
    let mut index = surface_index;
    for _ in 0..=glm.hierarchy.len() {
        let Some(surface) = glm.hierarchy.get(index) else {
            return false;
        };
        if named(&surface.name, FPLS_HEAD_SURFACES) || named(&surface.name, body) {
            return true;
        }
        let Ok(parent) = usize::try_from(surface.parent_index) else {
            return false;
        };
        if parent == index {
            return false;
        }
        index = parent;
    }
    false
}

#[cfg(test)]
mod fpls_tests {
    use super::*;
    use jka_assets::ghoul2::GlmSurfaceHierarchy;

    #[test]
    fn fpls_modes_hide_the_upstream_surfaces_and_their_descendants() {
        // Model hierarchy: hips -> torso -> arms/hands, head/face and hoses.
        // Mode 1 keeps the arms. Modes 2 and 3 turn hips and torso off, and
        // every surface below them inherits that.
        let nodes = [
            ("hips", -1),
            ("Torso", 0),
            ("r_arm", 1),
            ("r_hand", 2),
            ("head", 1),
            ("face_variant", 4),
            ("torso_l_hose", 1),
            ("hose_detail", 6),
            ("l_arm", 1),
            ("l_hand", 8),
        ];
        let glm = GlmModel {
            name: "fpls-test".into(),
            anim_name: "*default".into(),
            num_bones: 0,
            hierarchy: nodes.iter().map(|(name, parent)| GlmSurfaceHierarchy {
                name: (*name).into(),
                flags: 0,
                shader: String::new(),
                parent_index: *parent,
                children: Vec::new(),
            }).collect(),
            lods: Vec::new(),
        };
        for visible in [0, 1, 2, 3, 8, 9] {
            assert!(!fpls_surface_hidden(&glm, visible, 1), "surface {visible} should remain");
        }
        for hidden in [4, 5, 6, 7] {
            assert!(fpls_surface_hidden(&glm, hidden, 1), "surface {hidden} should be hidden");
        }
        for mode in [2, 3] {
            assert!((0..nodes.len()).all(|surface| fpls_surface_hidden(&glm, surface, mode)));
        }
    }
}

// A circular blob is deliberately a coarse footprint, not a posed silhouette.
// Use visible LOD0 bind geometry in model space, excluding bolt/hidden surfaces.
// The max radial extent covers off-centre meshes as well as wide vehicles.
fn blob_bind_radius(glm: &GlmModel, surfaces: &[PlayerSurfaceAsset]) -> Option<f32> {
    let lod = glm.lods.first()?;
    let mut radius = 0.0_f32;
    for surface in &lod.surfaces {
        if !surfaces.iter().any(|asset| asset.surface_index == surface.surface_index
            && asset.default_visible && !asset.no_passes && matches!(asset.alpha_mode,
                DynamicModelAlphaMode::Opaque | DynamicModelAlphaMode::Mask |
                DynamicModelAlphaMode::MaskBlend | DynamicModelAlphaMode::StageMaskBlend |
                DynamicModelAlphaMode::BlendDepthWrite | DynamicModelAlphaMode::BlendUnlitDepthWrite)) {
            continue;
        }
        for vertex in &surface.vertices {
            let [x, y, _] = vertex.position;
            let r = x.hypot(y);
            if r.is_finite() { radius = radius.max(r); }
        }
    }
    (radius > 0.0).then_some(radius)
}

pub(in crate::cgame::player_presenter) struct PlayerModelAsset {
    pub(in crate::cgame::player_presenter) blob_bind_radius: std::sync::OnceLock<Option<f32>>,
    pub(in crate::cgame::player_presenter) body_shape_available: bool,
    pub(in crate::cgame::player_presenter) body_shape_binding: Option<Arc<jka_assets::body_shape::BodyShapeBinding>>,
    pub(in crate::cgame::player_presenter) key: String,
    pub(in crate::cgame::player_presenter) glm: Arc<GlmModel>,
    pub(in crate::cgame::player_presenter) gla: Arc<GlaAnimation>,
    /// Gameplay evaluator and bone overrides operate on this animation rig.
    /// `gla` above binds the mesh, bolts, ragdolls and GPU skin matrices.
    pub(in crate::cgame::player_presenter) animation_gla: Arc<GlaAnimation>,
    pub(in crate::cgame::player_presenter) retargeter: Option<Arc<jka_assets::skeleton::PoseRetargeter>>,
    /// Anatomical pivots for Source models or shaped native GLM players.
    pub(in crate::cgame::player_presenter) source_native_pivots: Option<Arc<Vec<[f32; 3]>>>,
    /// Set only by the Source/UE import path, NOT by native body shaping.
    /// Affects the secondary saber's attachment frame, never the player pose.
    pub(in crate::cgame::player_presenter) source_imported: bool,
    /// Authored Source or synthesized hair* spring bones appended after GLA matrices.
    pub(in crate::cgame::player_presenter) source_jiggles: Option<Arc<Vec<jka_assets::source1_rig::SourceJiggleBinding>>>,
    pub(in crate::cgame::player_presenter) source_jiggles_enabled: bool,
    pub(in crate::cgame::player_presenter) emote_contacts: std::sync::OnceLock<Vec<GroundMarker>>,
    /// `players/_humanoid/` skeletons use the normal multiplayer animation/angle
    /// path.  Creature skeletons use the model-local tables cached below.
    pub(in crate::cgame::player_presenter) humanoid: bool,
    /// TaystJK `CG_G2SkelForModel`: non-humanoid GLA-adjacent animation.cfg.
    pub(in crate::cgame::player_presenter) animations:
        Option<Arc<jka_assets::animation::AnimationSet>>,
    /// TaystJK NPC registration: model-directory animevents.cfg (including
    /// humanoid NPCs; real players use the shared humanoid event table).
    pub(in crate::cgame::player_presenter) anim_events:
        Option<Arc<jka_assets::animevents::AnimEvents>>,
    pub(in crate::cgame::player_presenter) surfaces: Vec<PlayerSurfaceAsset>,
    /// Optional post-Ghoul2 soft-tissue profile loaded beside model.glm.
    pub(in crate::cgame::player_presenter) jiggle: Option<Arc<JiggleProfile>>,
    /// TaystJK/OpenJK `CG_LoadCISounds` gender derived from this model/skin's
    /// authored `sounds*.cfg`, not from a server-provided userinfo hint.
    pub(in crate::cgame::player_presenter) female: bool,
    /// Looping character particle effects (Unreal `IdleEffectNiagara`).
    pub(in crate::cgame::player_presenter) idle_effects: Vec<IdleEffect>,
}

/// A baked idle effect loop: particles relative to `bone`'s bind origin, in
/// model axes, moved by that bone's skin matrix (see `emote_effects`).
pub(in crate::cgame::player_presenter) struct IdleEffect {
    pub(in crate::cgame::player_presenter) bone: usize,
    pub(in crate::cgame::player_presenter) renderers: Vec<jka_emotes::effects::Renderer>,
    pub(in crate::cgame::player_presenter) track: Arc<jka_emotes::effects::Track>,
    /// Start of the steady-state loop, in seconds; playback stays inside it.
    pub(in crate::cgame::player_presenter) loop_start: f32,
}

impl PlayerModelAsset {
    pub(in crate::cgame::player_presenter) fn blob_bind_radius(&self) -> Option<f32> {
        *self.blob_bind_radius.get_or_init(|| blob_bind_radius(&self.glm, &self.surfaces))
    }

    /// Source/UE model jigglebones are authored, while native GLM jiggle
    /// bindings are the hair* springs synthesized during model registration.
    /// No per-frame surface-name scan or mesh rebuild is necessary.
    pub(in crate::cgame::player_presenter) fn procedural_jiggles_enabled(&self, mode: u8) -> bool {
        self.source_jiggles_enabled
            && if self.source_imported { mode >= 1 } else { mode >= 2 }
    }
    /// Never fails the frame: a correction that cannot be computed or is out
    /// of range leaves the pose as authored and is reported once per emote.
    pub(in crate::cgame::player_presenter) fn correct_emote_ground(&self,active:&crate::emotes::Preview,pose:&mut [crate::cgame::player_presenter::Matrix3x4])->Result<(),String>{
        if let Err(error)=self.try_correct_emote_ground(active,pose){
            EMOTE_GROUND_SHIFT_MAX.fetch_max(f32::INFINITY.to_bits(),std::sync::atomic::Ordering::Relaxed);
            static REPORTED:std::sync::Mutex<Option<std::collections::HashSet<String>>>=std::sync::Mutex::new(None);
            if REPORTED.lock().map(|mut r|r.get_or_insert_with(Default::default).insert(active.emote.id.clone())).unwrap_or(false){
                println!("Emote {}: {error}; drawing it without ground correction",active.emote.id);
            }
        }
        Ok(())
    }
    fn try_correct_emote_ground(&self,active:&crate::emotes::Preview,pose:&mut [crate::cgame::player_presenter::Matrix3x4])->Result<(),String>{
        // Stock/native GLMs already use their compiled ground calibration.
        // Source anatomical pivots need a final correction on the actual mesh.
        if self.source_native_pivots.is_none(){return Ok(())}
        let Some(clip)=&active.emote.contact_pose else{return Ok(())};
        let loop_start=active.emote.loop_start_frame.map(|n|(n-active.emote.first_frame).max(0) as usize).or(active.emote.looping.then_some(0));
        let height=clip.sample_unrooted_interpolated(active.elapsed_ms,active.emote.fps,loop_start,crate::emotes::interpolation())[0][2][3];
        let markers=self.emote_contacts.get_or_init(||{
            let contact=|mut bone:usize|->bool{
                for _ in 0..self.gla.skeleton.len(){
                    let Some(b)=self.gla.skeleton.get(bone) else{return false};
                    if ["ltalus","rtalus","lhand","rhand"].iter().any(|n|b.name.eq_ignore_ascii_case(n)){return true}
                    let Ok(parent)=usize::try_from(b.parent) else{return false};bone=parent;
                }false
            };
            self.glm.lods.first().into_iter().flat_map(|lod|&lod.surfaces).filter(|surface|self.surfaces.iter().any(|s|s.surface_index==surface.surface_index)).flat_map(|surface|surface.vertices.iter().filter_map(|vertex|{
                let weights=vertex.weights.iter().filter_map(|w|surface.bone_references.get(w.local_bone_index).map(|&b|(b,w.weight))).collect::<Vec<_>>();
                (weights.iter().filter(|(b,_)|contact(*b)).map(|(_,w)|w).sum::<f32>()>0.5).then(||GroundMarker{position:vertex.position,weights})
            })).collect()
        });
        ground_source_emote(markers,pose,height)
    }
    /// Bind an emote's rig to this mesh, retaining native JK2 digit references.
    pub(in crate::cgame::player_presenter) fn bind_external_pose(
        &self, source: &Arc<GlaAnimation>, mut pose: Vec<crate::cgame::player_presenter::Matrix3x4>,
    ) -> Result<Vec<crate::cgame::player_presenter::Matrix3x4>, String> {
        let plan = crate::emotes::pose_plan(source, &self.gla)?;
        pose = plan.retarget(jka_assets::skeleton::PoseInput::Ghoul2SkinMatrices(&pose))?;
        self.bind_mesh_pose(pose)
    }
    pub(in crate::cgame::player_presenter) fn shares_mesh_pose_binding(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.gla, &other.gla)
            && self.source_jiggles_enabled == other.source_jiggles_enabled
            && match (&self.source_jiggles, &other.source_jiggles) {
                (None, None) => true,
                (Some(a), Some(b)) => Arc::ptr_eq(a, b),
                _ => false,
            }
            && match (&self.source_native_pivots, &other.source_native_pivots) {
                (None, None) => true,
                (Some(a), Some(b)) => Arc::ptr_eq(a, b),
                _ => false,
            }
    }

    /// Convert once before every consumer of the final mesh pose. The stock
    /// JKA path returns its original matrices without conversion or allocation.
    pub(in crate::cgame::player_presenter) fn bind_animation_pose(
        &self, mut pose: Vec<crate::cgame::player_presenter::Matrix3x4>,
    ) -> Result<Vec<crate::cgame::player_presenter::Matrix3x4>, String> {
        if let Some(plan) = &self.retargeter {
            pose = plan.retarget(jka_assets::skeleton::PoseInput::Ghoul2SkinMatrices(&pose))?;
        }
        self.bind_mesh_pose(pose)
    }

    pub(in crate::cgame::player_presenter) fn bind_mesh_pose(
        &self, pose: Vec<crate::cgame::player_presenter::Matrix3x4>,
    ) -> Result<Vec<crate::cgame::player_presenter::Matrix3x4>, String> {
        let mut pose = if let Some(binding) = &self.body_shape_binding {
            binding.retarget(&self.gla, &pose)?
        } else if let Some(pivots) = &self.source_native_pivots {
            jka_assets::source1_rig::rebase_source_ghoul2_pose(&self.gla, &pose, pivots)?
        } else {
            pose
        };
        // A regular animation never has its own procedural jiggle palette.
        // Copy each extra bone's mapped-parent skin matrix as the neutral
        // fallback for previews, offscreen models, and physics-disabled mode.
        // The per-entity animator later replaces these entries in place.
        if let Some(bindings) = &self.source_jiggles {
            let gla_bones = self.gla.skeleton.len();
            if pose.len() != gla_bones {
                return Err(format!("Player pose has {} bones, expected {gla_bones}", pose.len()));
            }
            for binding in bindings.iter() {
                let matrix = *pose.get(binding.parent_gla)
                    .ok_or("Hair/Source jiggle parent outside GLA")?;
                pose.push(matrix);
            }
        }
        Ok(pose)
    }
}

/// Largest |ground correction| applied since the last reset (f32 bits;
/// infinity when one failed). Read and reset by `emote_gallery` per emote.
pub static EMOTE_GROUND_SHIFT_MAX:std::sync::atomic::AtomicU32=std::sync::atomic::AtomicU32::new(0);

pub(in crate::cgame::player_presenter) struct GroundMarker {pub position:[f32;3],pub weights:Vec<(usize,f32)>}
fn ground_source_emote(markers:&[GroundMarker],pose:&mut [crate::cgame::player_presenter::Matrix3x4],height:f32)->Result<(),String>{
    if markers.is_empty(){return Ok(())}
    let mut floor=f32::INFINITY;
    for marker in markers {
        let mut z=0.;for &(bone,weight) in &marker.weights{let m=pose.get(bone).ok_or("ground marker outside model pose")?;z+=weight*(m[2][0]*marker.position[0]+m[2][1]*marker.position[1]+m[2][2]*marker.position[2]+m[2][3]);}
        floor=floor.min(z);
    }
    let shift=-24.+height-floor;
    if !shift.is_finite()||shift.abs()>256.{return Err(format!("Source emote ground correction outside supported range ({shift:.0})"))}
    // Non-negative f32 bits order like the values (emote_gallery reads this).
    EMOTE_GROUND_SHIFT_MAX.fetch_max(shift.abs().to_bits(),std::sync::atomic::Ordering::Relaxed);
    for m in pose{m[2][3]+=shift;}Ok(())
}

#[cfg(test)]mod emote_ground_tests{
    use super::*;
    #[test]fn source_grounding_preserves_jumps_and_moves_all_attachments_together(){
        let marker=GroundMarker{position:[0.,0.,0.],weights:vec![(0,1.)]};
        let identity=[[1.,0.,0.,0.],[0.,1.,0.,0.],[0.,0.,1.,6.]];
        let mut pose=[identity,identity];ground_source_emote(&[marker],&mut pose,10.).unwrap();
        assert_eq!(pose[0][2][3],-14.);assert_eq!(pose[1][2][3],-14.);
    }
}

pub(in crate::cgame::player_presenter) struct SaberModelAsset {
    pub(in crate::cgame::player_presenter) blob_bind_radius: std::sync::OnceLock<Option<f32>>,
    pub(in crate::cgame::player_presenter) glm: Arc<GlmModel>,
    pub(in crate::cgame::player_presenter) gla: Arc<GlaAnimation>,
    pub(in crate::cgame::player_presenter) animation_gla: Arc<GlaAnimation>,
    pub(in crate::cgame::player_presenter) retargeter: Option<Arc<jka_assets::skeleton::PoseRetargeter>>,
    /// Vehicle Ghoul2 animations are authored in the animation.cfg beside the
    /// GLA (TaystJK CG_G2SkelForModel), not in the humanoid global table.
    /// Non-vehicle static GLMs remain free of this extra asset load.
    pub(in crate::cgame::player_presenter) animations: Option<Arc<jka_assets::animation::AnimationSet>>,
    pub(in crate::cgame::player_presenter) surfaces: Vec<PlayerSurfaceAsset>,
}

impl SaberModelAsset {
    pub(in crate::cgame::player_presenter) fn blob_bind_radius(&self) -> Option<f32> {
        *self.blob_bind_radius.get_or_init(|| blob_bind_radius(&self.glm, &self.surfaces))
    }

    pub(in crate::cgame::player_presenter) fn bind_animation_pose(
        &self, pose: Vec<crate::cgame::player_presenter::Matrix3x4>,
    ) -> Result<Vec<crate::cgame::player_presenter::Matrix3x4>, String> {
        match &self.retargeter {
            Some(plan) => plan.retarget(jka_assets::skeleton::PoseInput::Ghoul2SkinMatrices(&pose)),
            None => Ok(pose),
        }
    }
}

#[cfg(test)]
mod authored_texture_animation_tests {
    use super::*;
    #[test]
    fn looping_and_one_shot_frames_follow_shader_time() {
        // No image data needed: these are absent-image sentinel frames. Confirm
        // frame selection using the index for transparent array members.
        let frames = ResolvedAnimation { fps: 2.0, textures: vec![None; 3], one_shot: false };
        assert_eq!(frames.frame_index(0.49), 0);
        assert_eq!(frames.frame_index(0.51), 1);
        assert_eq!(frames.frame_index(1.51), 0);
        let frozen = ResolvedAnimation { one_shot: true, ..frames };
        assert_eq!(frozen.frame_index(9.0), 2);
    }
}
