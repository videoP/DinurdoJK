//! Lightweight secondary-motion deformation for stock `_humanoid.gla` player meshes.
//!
//! Stock JKA's 53-bone humanoid has no dedicated breast/soft-tissue bones, so this
//! intentionally works after Ghoul2 skinning. `_humanoid` models are classified
//! automatically from Raven helper surfaces or Source-converted joint pivots,
//! plus mesh normals and real GLM skin weights (per-model `.jiggle` files are no
//! longer supported). Masks and spring
//! anchors are compiled once at model registration; runtime
//! work is then only a handful of damped points plus masked offsets.

use crate::renderer::Ghoul2GpuVertex;
use jka_assets::ghoul2::{
    transform_point, GlaAnimation, Ghoul2SkinnedSurface, GlmModel, GlmSurface, GlmVertex,
    Matrix3x4,
};
use std::collections::HashMap;

#[path = "jiggle/tickrate.rs"]
pub mod tickrate;

const RESET_DT: f32 = 0.100;
const TELEPORT_DISTANCE: f32 = 96.0;
/// Reference tick rate for IMPULSE_CAP (JKA units at 60 Hz).
const IMPULSE_REFERENCE_HZ: f32 = 60.0;
/// KawaiiPhysics WorldDampingLocation: the share of the entity's movement that
/// tissue follows at once. The rest drags it behind, also at a steady run.
const WORLD_DAMPING_LOCATION: f32 = 0.8;
/// Dinurdo input extension: maximum locomotion kick magnitude per reference 60 Hz
/// step. Scales with dt to preserve the maximum velocity impulse.
const IMPULSE_CAP: f32 = 0.5;
/// Turn rate at full `JiggleTuning::swirl`, rad/s: about the ~3 Hz natural
/// frequency of the auto profile, where straight bounces open into loops.
const SWIRL_RATE: f32 = 18.0;
/// Dinurdo extension (not KawaiiPhysics): per positive size unit, the region
/// stiffness input is divided by (1 + STIFFNESS * size) and the travel limit
/// grows by (1 + TRAVEL * size). At +3: stiffness / 1.3, travel x1.45.
const SIZE_STIFFNESS_PER_UNIT: f32 = 0.10;
const SIZE_TRAVEL_PER_UNIT: f32 = 0.15;
/// Dinurdo extension: how much of the glute motion the back of the upper thigh
/// follows. It fades in below the glute center, is full at one region radius and
/// gone at two.
const THIGH_SHARE: f32 = 0.35;
/// Dinurdo input extension: how hard a landing foot throws the glute of its own
/// side down, walking and running. Total velocity, in units per 60 Hz step.
const FOOTFALL_KICK: [f32; 2] = [0.7, 1.3];
/// Time a landing takes to come up through the leg.
const FOOTFALL_KICK_SECONDS: f32 = 0.05;
/// Dinurdo input extension: stiffness of a glute whose leg carries the body.
const STANCE_STIFFNESS: f32 = 2.5;
/// Time a glute takes to tense up after its foot lands, and to let go after the
/// other one does.
const STANCE_RAMP_SECONDS: f32 = 0.10;
/// A leg without a later step lets go over this span, so a stop relaxes.
const STANCE_END_SECONDS: [f32; 2] = [0.6, 0.8];
/// Dinurdo input extension: the chest muscle under a breast ends on the upper arm,
/// so raising the arm moves where the breast rests. Height of the upper arm against
/// the chest, -1 hanging to 1 overhead, where that starts and is full. Walking and
/// running stay below the start.
const ARM_RAISE: [f32; 2] = [-0.5, 0.8];
/// Rest shift of a fully raised arm, outward (with the arm straight out) and up, in
/// JKA units before the region response.
const ARM_PULL: [f32; 2] = [0.8, 0.7];
/// Stiffness of a breast under a fully raised arm.
const ARM_STIFFNESS: f32 = 1.4;
/// Glute region center height above the rear-protrusion apex (JKA units).
const GLUTE_APEX_CENTER_OFFSET: f32 = 0.8;
/// Samples within this depth of the most-protruding one define the apex.
const PROTRUSION_APEX_BAND: f32 = 0.75;
pub use crate::cgame_shared::MAX_GPU_JIGGLE_REGIONS;
const NO_GPU_JIGGLE_REGION: u32 = u32::MAX;

#[derive(Debug, Clone, Copy)]
pub struct JiggleTuning {
    /// How far each body part moves; 1 is natural.
    pub breast_amount: f32,
    pub glute_amount: f32,
    pub stomach_amount: f32,
    /// Added to what the body's own fat and muscle give: -1 firmer, 1 softer.
    pub breast_softness: f32,
    pub glute_softness: f32,
    pub stomach_softness: f32,
    /// Dinurdo extension, 0 = KawaiiPhysics. Gyroscopic coupling that bends the
    /// anchor-relative velocity around the model depth axis, mirrored per side,
    /// turning straight bounces into elliptical orbits without adding energy.
    pub swirl: f32,
    /// Dinurdo extension, 0 = KawaiiPhysics. How far movement acts through changes
    /// of speed (start/stop, jump, landing, turn) instead of a steady drag.
    pub move_kick: f32,
    /// Which models move, for breast, glute and stomach: 0 off, 1 female,
    /// 2 male, 3 both.
    pub who: [u8; 3],
    /// What other players take from this: 0 no jiggle, 1 `who` at natural
    /// strength and firmness, 2 everything.
    pub others: u8,
}

/// A player's body, baked into the model when it is registered.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct JiggleRemeshTuning {
    pub body_shape: jka_assets::body_shape::BodyShapeParams,
    /// Zero is the authored body. The values are the slider positions that
    /// `customization/body/shapes.bin` was baked for.
    pub breast_size: f32,
    pub glute_size: f32,
    /// Depth of the rear center seam, from the original fit to form-fitting.
    pub glute_crease: f32,
    /// 0 natural, 0.5 the model's own, 1 round and lifted.
    pub breast_shape: f32,
}

impl Default for JiggleRemeshTuning {
    fn default() -> Self {
        Self { body_shape: Default::default(), breast_size: 0.0, glute_size: 0.0, glute_crease: 0.0, breast_shape: 0.5 }
    }
}

impl JiggleRemeshTuning {
    pub fn clamped(self) -> Self {
        let body_shape = self.body_shape.clamped();
        if body_shape.is_young() {
            return Self { body_shape, ..Self::default() };
        }
        let clamp = |value: f32, low, high| if value.is_finite() { value.clamp(low, high) } else { 0.0 };
        Self {
            body_shape,
            breast_size: clamp(self.breast_size, -2.0, 3.0),
            glute_size: clamp(self.glute_size, -2.0, 4.0),
            glute_crease: clamp(self.glute_crease, 0.0, 1.0),
            breast_shape: if self.breast_shape.is_finite() { self.breast_shape.clamp(0.0, 1.0) } else { 0.5 },
        }
    }

    /// Cache key of the shaped bind pose; `None` for the authored body.
    pub fn fingerprint(self) -> Option<u64> {
        let tuning = self.clamped();
        (tuning != Self::default()).then(|| {
            let shape = tuning.body_shape;
            let bytes = [
                shape.muscle, shape.weight, shape.height, shape.belly, shape.waist, shape.hips, shape.thighs, shape.age,
                shape.shoulders, shape.torso, shape.arms, shape.hands, shape.calves, shape.feet, shape.head,
                tuning.breast_size, tuning.glute_size, tuning.breast_shape, tuning.glute_crease,
            ].into_iter().chain(shape.face).flat_map(f32::to_le_bytes).collect::<Vec<_>>();
            jka_assets::body_shape::model_fingerprint(&bytes)
        })
    }
}
impl Default for JiggleTuning {
    fn default() -> Self {
        Self {
            breast_amount: 1.0,
            glute_amount: 1.0,
            stomach_amount: 1.0,
            breast_softness: 0.0,
            glute_softness: 0.0,
            stomach_softness: 0.0,
            swirl: 0.35,
            move_kick: 1.0,
            who: [3; 3],
            others: 2,
        }
    }
}

impl JiggleTuning {
    /// The tuning of one body: the viewer's own, or another player's.
    pub fn for_body(mut self, own: bool) -> Self {
        if !own {
            match self.others {
                0 => self.who = [0; 3],
                1 => {
                    let natural = Self::default();
                    self.breast_amount = natural.breast_amount;
                    self.glute_amount = natural.glute_amount;
                    self.stomach_amount = natural.stomach_amount;
                    self.breast_softness = natural.breast_softness;
                    self.glute_softness = natural.glute_softness;
                    self.stomach_softness = natural.stomach_softness;
                }
                _ => {}
            }
        }
        self
    }

    fn moves(&self, part: usize, female: bool) -> bool {
        match self.who[part] {
            1 => female,
            2 => !female,
            3 => true,
            _ => false,
        }
    }
}

/// Looseness of a body from its own fat and muscle sliders. The model's own body
/// (0.5 each) is natural, fat softens it and muscle firms it up.
fn body_looseness(shape: jka_assets::body_shape::BodyShapeParams) -> f32 {
    (0.5 + 0.6 * (shape.weight - 0.5) - 0.4 * (shape.muscle - 0.5)).clamp(0.0, 1.0)
}

/// Stiffness, damping and travel multipliers; 0 tight, 0.5 natural, 1 loose.
fn looseness_response(looseness: f32) -> (f32, f32, f32) {
    let loose = (looseness - 0.5) * 2.0;
    (3.0f32.powf(-loose), 2.0f32.powf(-loose), 1.0 + if loose > 0.0 { 0.6 * loose } else { 0.5 * loose })
}

/// A foot coming down, in stage time. `heavy` is a running step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Footfall {
    pub time_ms: i32,
    pub heavy: bool,
}

/// The latest landing of each foot. The solver reads it by time alone, so a
/// landing acts once however often the same gait is sent.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Gait {
    pub left: Option<Footfall>,
    pub right: Option<Footfall>,
}

impl Gait {
    /// The foot under a region, and the other one.
    fn feet(&self, side: RegionSide) -> (Option<Footfall>, Option<Footfall>) {
        match side {
            RegionSide::PositiveX => (self.left, self.right),
            RegionSide::NegativeX => (self.right, self.left),
            RegionSide::Center => (None, None),
        }
    }

    /// Downward travel the landing adds in the step that ends at `end_ms`.
    fn kick(&self, side: RegionSide, end_ms: f64, fixed_step: f32) -> f32 {
        let Some(foot) = self.feet(side).0 else { return 0.0 };
        let since = seconds_since(foot, end_ms);
        let acting = (since.min(FOOTFALL_KICK_SECONDS) - (since - fixed_step).max(0.0)).max(0.0);
        FOOTFALL_KICK[usize::from(foot.heavy)] * tickrate::REFERENCE_HZ / FOOTFALL_KICK_SECONDS * acting * fixed_step
    }

    /// How much of the body the leg under a region carries, 0..1.
    fn load(&self, side: RegionSide, time_ms: f64) -> f32 {
        let (own, other) = self.feet(side);
        let Some(own) = own.map(|foot| seconds_since(foot, time_ms)).filter(|&since| since >= 0.0) else {
            return 0.0;
        };
        let carried = smoothstep(0.0, STANCE_RAMP_SECONDS, own)
            * (1.0 - smoothstep(STANCE_END_SECONDS[0], STANCE_END_SECONDS[1], own));
        match other.map(|foot| seconds_since(foot, time_ms)) {
            Some(other) if other >= 0.0 && other < own => carried * (1.0 - smoothstep(0.0, STANCE_RAMP_SECONDS, other)),
            _ => carried,
        }
    }
}

fn seconds_since(foot: Footfall, time_ms: f64) -> f32 {
    ((time_ms - f64::from(foot.time_ms)) * 0.001) as f32
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RegionSide {
    NegativeX,
    PositiveX,
    Center,
}

#[derive(Debug, Clone, Copy)]
struct AnchorTerm {
    bone_index: usize,
    weight: f32,
    point: [f32; 3],
}

/// The arm that pulls on a breast.
#[derive(Debug, Clone, Copy)]
struct ArmPull {
    chest_bone: usize,
    upper_arm_bone: usize,
    /// Shoulder to elbow in the bind pose.
    bind_direction: [f32; 3],
}

impl ArmPull {
    /// Rest shift in model space, and how far the arm is raised (0..1).
    fn evaluate(&self, side: RegionSide, pose: &[Matrix3x4]) -> Option<([f32; 3], f32)> {
        let (chest, arm) = (pose.get(self.chest_bone)?, pose.get(self.upper_arm_bone)?);
        let rotate = |m: &Matrix3x4, v: [f32; 3]| -> [f32; 3] {
            std::array::from_fn(|row| m[row][0] * v[0] + m[row][1] * v[1] + m[row][2] * v[2])
        };
        // Against the chest, so leaning or aiming the whole torso raises nothing.
        let direction = rotate(arm, self.bind_direction);
        let direction: [f32; 3] = std::array::from_fn(|column| {
            (0..3).map(|row| chest[row][column] * direction[row]).sum()
        });
        let reach = length(direction);
        if !(reach > 0.0001) {
            return None;
        }
        let outward_sign = match side {
            RegionSide::PositiveX => 1.0,
            RegionSide::NegativeX => -1.0,
            RegionSide::Center => 0.0,
        };
        let raised = smoothstep(ARM_RAISE[0], ARM_RAISE[1], direction[2] / reach);
        let outward = (direction[0] / reach * outward_sign).max(0.0) * outward_sign;
        let shift = [ARM_PULL[0] * outward * raised, 0.0, ARM_PULL[1] * raised];
        Some((rotate(chest, shift), raised))
    }
}

#[derive(Debug, Clone)]
struct SemanticMask {
    /// Global `_humanoid.gla` bone indices that are allowed to contribute to the mask.
    allowed_bones: Vec<usize>,
    /// -1 = model-forward (-Y), +1 = model-rear (+Y).
    facing_y: f32,
}

#[derive(Debug, Clone)]
struct RegionSpec {
    name: String,
    surfaces: Vec<String>,
    anchor_terms: Vec<AnchorTerm>,
    center: [f32; 3],
    radius: [f32; 3],
    response: [f32; 3],
    stiffness: f32,
    damping: f32,
    max_offset: f32,
    strength: f32,
    side: RegionSide,
    semantic: SemanticMask,
    /// Motion-only partition; keep authored breast size geometry unchanged.
    motion_split_z: Option<f32>,
    /// Stomach only: the part of a belly that hangs in front of the hips.
    hang: Option<BellyHang>,
    /// Breasts only, on skeletons that have the arm.
    arm: Option<ArmPull>,
}

/// Which skin below the pelvis joint is belly rather than hip or thigh. That
/// skin is told by how far forward it is, whichever way it faces: the underside
/// of a belly points down, or back where it is tucked under.
#[derive(Debug, Clone)]
struct BellyHang {
    pelvis_z: f32,
    /// Height above the pelvis joint over which these rules fade out.
    fade: f32,
    /// Forward depth where belly motion starts, and where it is full.
    depth: [f32; 2],
    thigh_bones: Vec<usize>,
}

impl BellyHang {
    /// 1 below the pelvis joint, 0 where the ordinary stomach rules apply.
    fn share(&self, z: f32) -> f32 {
        1.0 - smoothstep(self.pelvis_z, self.pelvis_z + self.fade, z)
    }

    fn forward(&self, depth: f32) -> f32 {
        smoothstep(self.depth[0], self.depth[1], depth)
    }
}

/// The body part whose sliders a region follows.
enum BodyPart {
    Breast,
    Glute,
    Stomach,
}

impl RegionSpec {
    fn part(&self) -> BodyPart {
        if self.name.contains("glute") {
            BodyPart::Glute
        } else if self.name == "stomach" {
            BodyPart::Stomach
        } else {
            BodyPart::Breast
        }
    }
}

#[derive(Debug, Clone)]
struct SurfaceMask {
    /// One smooth weight array per region. Arrays are the exact GLM vertex count.
    region_weights: Vec<Vec<f32>>,
    /// GPU skinning stores the strongest region per vertex. Auto regions are
    /// deliberately non-overlapping; any overlap keeps exact multi-region
    /// behavior on the CPU skinning path.
    dominant_region: Vec<u32>,
    dominant_weight: Vec<f32>,
}

fn weld_key(position: [f32; 3]) -> [i32; 3] {
    position.map(|v| (v * 4096.0).round() as i32)
}

/// Vertices on edges that only one triangle uses, by index or by position.
fn open_vertices(surface: &GlmSurface, welded: bool) -> Vec<bool> {
    let mut ids = HashMap::<[i32; 3], u32>::new();
    let id_of = surface
        .vertices
        .iter()
        .enumerate()
        .map(|(index, vertex)| {
            let index = index as u32;
            if welded { *ids.entry(weld_key(vertex.position)).or_insert(index) } else { index }
        })
        .collect::<Vec<_>>();
    let mut edge_users = HashMap::<(u32, u32), u32>::new();
    for triangle in &surface.triangles {
        let [a, b, c] = triangle.map(|index| id_of[index as usize]);
        for (a, b) in [(a, b), (b, c), (c, a)] {
            if a != b {
                *edge_users.entry((a.min(b), a.max(b))).or_default() += 1;
            }
        }
    }
    let mut open = vec![false; surface.vertices.len()];
    for ((a, b), users) in edge_users {
        if users == 1 {
            open[a as usize] = true;
            open[b as usize] = true;
        }
    }
    id_of.iter().map(|&id| open[id as usize]).collect()
}

/// Glute motion of one surface. Its real edges stay pinned, because the
/// neighbouring surface may not move. A UV or hard-normal split is not an edge:
/// its copies move together, by the smallest of their weights.
fn glute_motion_weights(region: &RegionSpec, surface: &GlmSurface) -> Vec<f32> {
    let pinned = open_vertices(surface, true);
    let own = surface
        .vertices
        .iter()
        .zip(&pinned)
        .map(|(vertex, &pinned)| if pinned { 0.0 } else { region_vertex_weight(region, surface, vertex) })
        .collect::<Vec<_>>();
    // The thigh only follows on a surface that carries the glute itself.
    if own.iter().all(|&weight| weight <= 0.0001) {
        return own;
    }
    let mut weights = own
        .iter()
        .zip(&surface.vertices)
        .zip(&pinned)
        .map(|((&own, vertex), &pinned)| {
            if pinned {
                return 0.0;
            }
            let nz = (vertex.position[2] - region.center[2]) / region.radius[2].max(0.0001);
            let own = own * smoothstep(-0.70, -0.15, nz);
            own + (1.0 - own) * thigh_weight(region, surface, vertex)
        })
        .collect::<Vec<_>>();
    let mut lowest = HashMap::<[i32; 3], f32>::new();
    for (vertex, &weight) in surface.vertices.iter().zip(&weights) {
        let entry = lowest.entry(weld_key(vertex.position)).or_insert(weight);
        *entry = entry.min(weight);
    }
    for (index, split) in open_vertices(surface, false).into_iter().enumerate() {
        if split {
            weights[index] = lowest[&weld_key(surface.vertices[index].position)];
        }
    }
    weights
}

/// Back of the upper thigh, below the glute region that carries it.
fn thigh_weight(region: &RegionSpec, surface: &GlmSurface, vertex: &GlmVertex) -> f32 {
    let position = vertex.position;
    let nx = (position[0] - region.center[0]) / region.radius[0];
    let nz = (position[2] - region.center[2]) / region.radius[2].max(0.0001);
    let facing = (vertex.normal[1] * region.semantic.facing_y).clamp(0.0, 1.0);
    let bone_weight = semantic_bone_weight(surface, vertex, &region.semantic.allowed_bones);
    if !region_side_matches(region.side, position[0]) || nx.abs() >= 1.0 || facing <= 0.03 || bone_weight <= 0.10 {
        return 0.0;
    }
    let height = smoothstep(-2.0, -1.0, nz) * (1.0 - smoothstep(-0.5, 0.0, nz));
    THIGH_SHARE
        * (1.0 - nx * nx).powi(2)
        * height
        * (0.30 + 0.70 * ((facing - 0.03) / 0.55).clamp(0.0, 1.0))
        * bone_weight
}

/// UV/hard-normal splits and torso/hips material seams are not openings in
/// the abdomen. Weld positions across its surfaces before finding open edges.
fn stomach_boundaries(
    glm: &GlmModel,
    lod_index: usize,
    surfaces: &[String],
) -> HashMap<usize, Vec<bool>> {
    let mut ids = HashMap::<[i32; 3], u32>::new();
    let mut bindings = HashMap::new();
    let mut edges = HashMap::<(u32, u32), usize>::new();
    let Some(lod) = glm.lods.get(lod_index) else {
        return HashMap::new();
    };
    for surface in &lod.surfaces {
        let Some(entry) = glm.hierarchy.get(surface.surface_index) else {
            continue;
        };
        if !surfaces
            .iter()
            .any(|name| name.eq_ignore_ascii_case(&entry.name))
        {
            continue;
        }
        let vertices = surface
            .vertices
            .iter()
            .map(|vertex| {
                let next = ids.len() as u32;
                *ids.entry(weld_key(vertex.position)).or_insert(next)
            })
            .collect::<Vec<_>>();
        for triangle in &surface.triangles {
            let [a, b, c] = triangle.map(|i| vertices[i as usize]);
            for (a, b) in [(a, b), (b, c), (c, a)] {
                if a != b {
                    *edges.entry((a.min(b), a.max(b))).or_default() += 1;
                }
            }
        }
        bindings.insert(surface.surface_index, vertices);
    }
    let mut open = vec![false; ids.len()];
    for ((a, b), uses) in edges {
        if uses == 1 {
            open[a as usize] = true;
            open[b as usize] = true;
        }
    }
    bindings
        .into_iter()
        .map(|(surface, vertices)| {
            (
                surface,
                vertices.into_iter().map(|id| open[id as usize]).collect(),
            )
        })
        .collect()
}

/// Where a `_humanoid` model gets its anatomical search landmarks.
/// The soft-tissue fit and its physics are identical for both variants.
#[derive(Clone, Copy)]
enum AnatomyReference<'a> {
    Raven { native_pivots: Option<&'a [[f32; 3]]> },
    Source { native_pivots: Option<&'a [[f32; 3]]> },
}

#[derive(Debug, Clone)]
pub struct JiggleProfile {
    /// Unique per build. A rebuilt body keeps its model key, so the worker tells
    /// profiles apart by this.
    id: u64,
    /// Breast and glute size this body was built with; see
    /// SIZE_STIFFNESS_PER_UNIT / SIZE_TRAVEL_PER_UNIT.
    breast_size: f32,
    glute_size: f32,
    /// `body_looseness` of this body.
    looseness: f32,
    /// Authored sex of the model, for `JiggleTuning::who`.
    female: bool,
    regions: Vec<RegionSpec>,
    /// LOD -> surface index -> compiled region masks.
    lod_masks: Vec<HashMap<usize, SurfaceMask>>,
    /// The compact GPU vertex payload stores one region per vertex. Profiles
    /// with overlapping regions retain exact behavior through the CPU fallback.
    gpu_compatible: bool,
}

fn next_profile_id() -> u64 {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

impl JiggleProfile {
    pub fn id(&self) -> u64 {
        self.id
    }

    /// Fat and size soften, muscle firms up. They belong to this body, not to the
    /// viewer's own sliders.
    pub fn with_body(mut self, female: bool, tuning: JiggleRemeshTuning) -> Self {
        let tuning = tuning.clamped();
        self.female = female;
        self.breast_size = tuning.breast_size;
        self.glute_size = tuning.glute_size;
        self.looseness = body_looseness(tuning.body_shape);
        self
    }

    #[cfg(test)]
    pub fn worker_test_profile() -> Self {
        Self {
            id: next_profile_id(), breast_size: 0.0, glute_size: 0.0, looseness: 0.5, female: false,
            regions: vec![RegionSpec {
                name: "breast".into(), surfaces: vec![],
                anchor_terms: vec![AnchorTerm { bone_index: 0, weight: 1.0, point: [1.0, 0.0, 0.0] }],
                center: [1.0, 0.0, 0.0], radius: [1.0; 3],
                response: [1.0; 3], stiffness: 0.2, damping: 0.1, max_offset: 4.0,
                strength: 1.0, side: RegionSide::PositiveX,
                motion_split_z: None,
                hang: None,
                arm: None,
                semantic: SemanticMask { allowed_bones: vec![0], facing_y: -1.0 },
            }],
            lod_masks: vec![], gpu_compatible: true,
        }
    }

    /// Build the stock `_humanoid` profile from Raven's chest/hip helpers.
    /// `body_fat` is the body shape slider: above 0.5 the stomach jiggles too.
    pub fn auto_humanoid(
        glm: &GlmModel,
        gla: &GlaAnimation,
        native_pivots: Option<&[[f32; 3]]>,
        body_fat: f32,
    ) -> Result<Option<Self>, String> {
        Self::auto_refined_humanoid(glm, gla, native_pivots, body_fat, &[])
    }

    /// Counts are in LOD0 surface order before abdominal subdivision. The
    /// additional vertices participate in sizing and motion, but must not
    /// pull the fitted chest centre down towards the belt.
    pub(crate) fn auto_refined_humanoid(
        glm: &GlmModel,
        gla: &GlaAnimation,
        native_pivots: Option<&[[f32; 3]]>,
        body_fat: f32,
        authored_counts: &[usize],
    ) -> Result<Option<Self>, String> {
        Self::auto_anatomical(glm, gla, AnatomyReference::Raven { native_pivots }, body_fat, authored_counts)
    }

    /// Source meshes have the same rebound `_humanoid` skin weights but no
    /// Raven anatomical helper surfaces. Use their converted joint pivots and
    /// all non-bolt meshes for *the same* fitting and mask compilation path.
    /// No Source jiggle bones are required or synthesized.
    pub fn auto_source_humanoid(
        glm: &GlmModel,
        gla: &GlaAnimation,
        native_pivots: Option<&[[f32; 3]]>,
        body_fat: f32,
    ) -> Result<Option<Self>, String> {
        Self::auto_anatomical(glm, gla, AnatomyReference::Source { native_pivots }, body_fat, &[])
    }

    /// Common anatomical fitting for stock JKA and Source-rebound GLMs.
    /// Only mesh selection and search landmarks differ; semantic weights,
    /// region physics, symmetry, masks and spring anchors stay shared.
    fn auto_anatomical(
        glm: &GlmModel,
        gla: &GlaAnimation,
        reference: AnatomyReference<'_>,
        body_fat: f32,
        authored_counts: &[usize],
    ) -> Result<Option<Self>, String> {
        if !glm.anim_name.to_ascii_lowercase().contains("_humanoid") {
            return Ok(None);
        }
        let (chest_surfaces, hip_surfaces) = match reference {
            AnatomyReference::Raven { .. } => (surface_family(glm, "torso"), surface_family(glm, "hips")),
            AnatomyReference::Source { .. } => {
                // Generated Source bodypart names are arbitrary. Skin weights,
                // facing normals and search height reject other anatomy.
                // Never deform borrowed JKA attachment/bolt surfaces.
                let surfaces = glm.hierarchy.iter()
                    .filter(|surface| !surface.name.starts_with('*'))
                    .map(|surface| surface.name.to_ascii_lowercase())
                    .collect::<Vec<_>>();
                (surfaces.clone(), surfaces)
            }
        };
        if chest_surfaces.is_empty() && hip_surfaces.is_empty() {
            return Ok(None);
        }
        if matches!(reference, AnatomyReference::Source { .. }) && glm.lods.is_empty() {
            return Ok(None);
        }

        let lower_lumbar = find_bone(gla, "lower_lumbar");
        let upper_lumbar = find_bone(gla, "upper_lumbar");
        let thoracic = find_bone(gla, "thoracic");
        let pelvis = find_bone(gla, "pelvis");
        let lclavical = find_bone(gla, "lclavical");
        let rclavical = find_bone(gla, "rclavical");
        let lfemur_yz = find_bone(gla, "lfemurYZ");
        let lfemur_x = find_bone(gla, "lfemurX");
        let rfemur_yz = find_bone(gla, "rfemurYZ");
        let rfemur_x = find_bone(gla, "rfemurX");

        // Source detection needs a complete central spine to place search
        // windows. Raven profiles retain partial-region fallback semantics.
        let source_heights = match reference {
            AnatomyReference::Raven { .. } => None,
            AnatomyReference::Source { native_pivots } => {
                let (Some(_), Some(upper), Some(chest), Some(hips)) =
                    (lower_lumbar, upper_lumbar, thoracic, pelvis) else {
                        return Ok(None);
                    };
                let heights = (
                    source_joint_z(gla, native_pivots, upper),
                    source_joint_z(gla, native_pivots, chest),
                    source_joint_z(gla, native_pivots, hips),
                );
                if !heights.0.is_finite() || !heights.1.is_finite() || !heights.2.is_finite() {
                    return Ok(None);
                }
                Some(heights)
            }
        };

        let mut regions = Vec::with_capacity(MAX_GPU_JIGGLE_REGIONS);
        let mut lower_chest = f32::INFINITY;
        if let (Some(lower_lumbar), Some(upper_lumbar), Some(thoracic)) =
            (lower_lumbar, upper_lumbar, thoracic)
        {
            let pivots = match reference {
                AnatomyReference::Raven { native_pivots } | AnatomyReference::Source { native_pivots } => native_pivots,
            };
            let joint = |bone: usize| {
                pivots.and_then(|pivots| pivots.get(bone).copied())
                    .filter(|pivot| pivot.iter().all(|value| value.is_finite()))
                    .unwrap_or_else(|| gla.skeleton[bone].base_pose.map(|row| row[3]))
            };
            for (name, side, lower_marker, upper_marker, clavicle, shoulder, elbow) in [
                ("breast_left", RegionSide::PositiveX, "*lchest_l", "*uchest_l", lclavical, "lhumerus", "lradius"),
                ("breast_right", RegionSide::NegativeX, "*lchest_r", "*uchest_r", rclavical, "rhumerus", "rradius"),
            ] {
                let Some(clavicle) = clavicle else { continue };
                // Only the reference points and (stock-tuned) footprint caps
                // differ. The actual flesh fitting is exactly the same.
                let (z_min, z_max, lateral, max_radius) = match reference {
                    AnatomyReference::Raven { .. } => {
                        let (Some(lower), Some(upper)) =
                            (marker_centroid(glm, lower_marker), marker_centroid(glm, upper_marker))
                        else { continue };
                        lower_chest = lower_chest.min(lower[2].min(upper[2]));
                        let x = (lower[0] + upper[0]) * 0.5;
                        (lower[2].min(upper[2]) - 1.5,
                         lower[2].max(upper[2]) + 2.5,
                         Some((x, (x.abs() * 1.18).clamp(3.2, 4.0))),
                         [4.8, 5.5])
                    }
                    AnatomyReference::Source { native_pivots } => {
                        let Some((lumbar_z, chest_z, pelvis_z)) = source_heights else {
                            continue;
                        };
                        let collar_z = source_joint_z(gla, native_pivots, clavicle);
                        let waist_z = (lumbar_z + pelvis_z) * 0.5;
                        let z_min = (lumbar_z.min(chest_z) - 2.0).max(waist_z + 0.5);
                        let z_max = collar_z.max(chest_z) + 2.0;
                        if z_max <= z_min + 1.0 { continue }
                        (z_min, z_max, None, [5.0, 6.5])
                    }
                };
                let semantic = SemanticMask {
                    allowed_bones: vec![lower_lumbar, upper_lumbar, thoracic, clavicle],
                    facing_y: -1.0,
                };
                if let Some((mut center, mut radius, _)) = fit_semantic_region(
                    glm, authored_counts, &chest_surfaces, side, &semantic, z_min, z_max,
                    [2.8, 3.8], max_radius,
                ) {
                    if let Some((x, rx)) = lateral {
                        center[0] = x;
                        radius[0] = rx;
                    }
                    regions.push(RegionSpec {
                        name: name.into(),
                        surfaces: chest_surfaces.clone(),
                        anchor_terms: Vec::new(),
                        center, radius,
                        response: [0.45, 0.80, 1.00],
                        stiffness: 0.10, damping: 0.18, max_offset: 1.15,
                        strength: 1.0, side, semantic,
                        motion_split_z: None,
                        hang: None,
                        arm: find_bone(gla, shoulder).zip(find_bone(gla, elbow)).map(|(shoulder, elbow)| ArmPull {
                            chest_bone: thoracic,
                            upper_arm_bone: shoulder,
                            bind_direction: sub(joint(elbow), joint(shoulder)),
                        }),
                    });
                }
            }
        }

        if let Some(pelvis) = pelvis {
            for (name, side, back_marker, femur_yz, femur_x) in [
                ("glute_left", RegionSide::PositiveX, "*hip_bl", lfemur_yz, lfemur_x),
                ("glute_right", RegionSide::NegativeX, "*hip_br", rfemur_yz, rfemur_x),
            ] {
                let (Some(femur_yz), Some(femur_x)) = (femur_yz, femur_x) else { continue };
                let (z_min, z_max, lateral) = match reference {
                    AnatomyReference::Raven { .. } => {
                        let Some(back) = marker_centroid(glm, back_marker) else { continue };
                        (back[2] - 11.5, back[2] + 1.2,
                         Some((back[0] * 0.85, (back[0].abs() * 1.35).clamp(4.0, 5.5))))
                    }
                    AnatomyReference::Source { native_pivots } => {
                        let Some((lumbar_z, _, pelvis_z)) = source_heights else {
                            continue;
                        };
                        let waist_z = (lumbar_z + pelvis_z) * 0.5;
                        let z_min = (pelvis_z - 11.5)
                            .min(source_joint_z(gla, native_pivots, femur_yz) - 2.0);
                        let z_max = (pelvis_z + 2.5).min(waist_z - 0.5);
                        if z_max <= z_min + 1.0 { continue }
                        (z_min, z_max, None)
                    }
                };
                let mut allowed_bones = vec![pelvis, femur_yz, femur_x];
                if let Some(lower_lumbar) = lower_lumbar {
                    allowed_bones.push(lower_lumbar);
                }
                let semantic = SemanticMask { allowed_bones, facing_y: 1.0 };
                if let Some((mut center, mut radius, apex_z)) = fit_semantic_region(
                    glm, authored_counts, &hip_surfaces, side, &semantic, z_min, z_max,
                    [3.4, 5.0], [6.0, 7.5],
                ) {
                    if let Some((x, rx)) = lateral {
                        center[0] = x;
                        radius[0] = rx;
                    }
                    // Use the rear-protrusion apex, not the mean of belt or
                    // garment vertices. Both model formats share this rule.
                    center[2] = apex_z.map_or(center[2] + 0.35,
                        |z| z + GLUTE_APEX_CENTER_OFFSET);
                    radius[2] = (radius[2] * 0.88).clamp(4.6, 6.4);
                    regions.push(RegionSpec {
                        name: name.into(),
                        surfaces: hip_surfaces.clone(),
                        anchor_terms: Vec::new(),
                        center, radius,
                        response: [0.30, 0.80, 1.00],
                        // Above the ~3 Hz bounce of a run, which a softer spring
                        // amplifies on both sides at once.
                        stiffness: 0.22, damping: 0.20, max_offset: 1.5,
                        strength: 1.0, side, semantic,
                        motion_split_z: None,
                        hang: None,
                        arm: None,
                    });
                }
            }
        }

        // Raven helpers can be asymmetrical; both formats use one correction.
        symmetrize_pair(&mut regions, "breast_left", "breast_right");
        symmetrize_pair(&mut regions, "glute_left", "glute_right");

        // Fit the whole abdomen up to the lower rib cage, not just the pelvis
        // to upper-lumbar interval (which omits the upper belly). The
        // stomach is one centered particle rather than two mirrored halves.
        if let (Some(pelvis), Some(lower), Some(upper)) = (pelvis, lower_lumbar, upper_lumbar) {
            let pivots = match reference {
                AnatomyReference::Source { native_pivots } => native_pivots,
                AnatomyReference::Raven { native_pivots } => native_pivots,
            };
            let bottom = source_joint_z(gla, pivots, pelvis);
            let top = thoracic.map_or(source_joint_z(gla, pivots, upper), |bone| source_joint_z(gla, pivots, bone));
            let mut surfaces = chest_surfaces.clone();
            for surface in &hip_surfaces {
                if !surfaces.contains(surface) {
                    surfaces.push(surface.clone());
                }
            }
            surfaces.retain(|name| !name.contains("_cap_") && !name.ends_with("_off"));
            let mut allowed_bones = vec![pelvis, lower, upper];
            if let Some(thoracic) = thoracic { allowed_bones.push(thoracic); }
            let thigh_bones = [lfemur_yz, lfemur_x, rfemur_yz, rfemur_x].into_iter().flatten().collect();
            if let Some(mut region) = fit_stomach_region(
                glm,
                surfaces,
                allowed_bones,
                thigh_bones,
                bottom,
                top,
                body_fat,
            ) {
                // On Kyle the thoracic pivot is above the breast apex. Split
                // motion at the lower chest helpers instead. Keep the full
                // abdominal search window and the Source pivot fallback.
                let split = top.min(lower_chest);
                if split < top {
                    region.motion_split_z = Some(split);
                }
                let boundaries = stomach_boundaries(glm, 0, &region.surfaces);
                let has_interior = glm.lods[0].surfaces.iter().any(|surface| {
                    let name = &glm.hierarchy[surface.surface_index].name;
                    if !region
                        .surfaces
                        .iter()
                        .any(|candidate| candidate.eq_ignore_ascii_case(name))
                    {
                        return false;
                    }
                    let Some(boundary) = boundaries.get(&surface.surface_index) else { return false; };
                    surface.vertices.iter().enumerate().any(|(i, vertex)| {
                        !boundary[i] && region_vertex_weight(&region, surface, vertex) > 0.0001
                    })
                });
                if has_interior {
                    // Fullness can pull the chest fitter downward on merged
                    // Source meshes. Reserve the abdomen for its own particle,
                    // keeping disjoint GPU masks and the chest's upper extent.
                    for chest in regions.iter_mut().filter(|r| r.name.contains("breast")) {
                        chest.motion_split_z = Some(split);
                    }
                    regions.push(region);
                }
            }
        }

        if regions.is_empty() { return Ok(None) }
        if matches!(reference, AnatomyReference::Source { .. })
            || regions.iter().any(|region| region.name == "stomach") {
            // Discard empty masks on low-poly bodyparts or after reserving
            // abdominal geometry for the stomach particle.
            regions.retain(|region| {
                let stomach = (region.name == "stomach").then(|| stomach_boundaries(glm, 0, &region.surfaces));
                glm.lods.first().is_some_and(|lod| lod.surfaces.iter().any(|surface| {
                    glm.hierarchy.get(surface.surface_index).is_some_and(|entry| {
                        region.surfaces.iter().any(|name| entry.name.eq_ignore_ascii_case(name))
                    }) && {
                        let boundary = region.name.contains("glute")
                            .then(|| open_vertices(surface, true));
                        surface.vertices.iter().enumerate().any(|(index, vertex)| {
                            !boundary.as_ref().is_some_and(|boundary| boundary[index])
                                && !stomach.as_ref().and_then(|masks| masks.get(&surface.surface_index)).is_some_and(|mask| mask[index])
                                && region_vertex_weight(region, surface, vertex) > 0.0001
                        })
                    }
                }))
            });
            if regions.is_empty() { return Ok(None) }
        }
        Self::compile(regions, glm, gla).map(Some)
    }

    fn compile(
        mut regions: Vec<RegionSpec>,
        glm: &GlmModel,
        gla: &GlaAnimation,
    ) -> Result<Self, String> {
        let mut lod_masks = Vec::with_capacity(glm.lods.len());
        let mut gpu_compatible = regions.len() <= MAX_GPU_JIGGLE_REGIONS;
        let mut region_selected = vec![false; regions.len()];
        for (lod_index, lod) in glm.lods.iter().enumerate() {
            let stomach = regions.iter().find(|region| region.name == "stomach")
                .map(|region| stomach_boundaries(glm, lod_index, &region.surfaces));
            let mut masks = HashMap::<usize, SurfaceMask>::new();
            for surface in &lod.surfaces {
                let Some(hierarchy) = glm.hierarchy.get(surface.surface_index) else {
                    continue;
                };
                let surface_name = hierarchy.name.to_ascii_lowercase();
                let mut region_weights = Vec::with_capacity(regions.len());
                let mut any_surface_weight = false;

                for (region_index, region) in regions.iter().enumerate() {
                    let enabled = region.surfaces.iter().any(|name| name == &surface_name);
                    let weights = if !enabled {
                        vec![0.0f32; surface.vertices.len()]
                    } else if region.name.contains("glute") {
                        glute_motion_weights(region, surface)
                    } else {
                        let pinned = (region.name == "stomach")
                            .then(|| stomach.as_ref()?.get(&surface.surface_index))
                            .flatten();
                        surface
                            .vertices
                            .iter()
                            .enumerate()
                            .map(|(index, vertex)| {
                                if pinned.is_some_and(|mask| mask[index]) { 0.0 } else { region_vertex_weight(region, surface, vertex) }
                            })
                            .collect()
                    };
                    if weights.iter().any(|&weight| weight > 0.0001) {
                        any_surface_weight = true;
                        region_selected[region_index] = true;
                    }
                    region_weights.push(weights);
                }
                // The tucked underside of a belly faces back like a glute does.
                // It is belly, and one region per vertex keeps the GPU path.
                if let Some(belly) = regions.iter().position(|region| region.hang.is_some()) {
                    let belly = region_weights[belly].clone();
                    for (region, weights) in regions.iter().zip(&mut region_weights) {
                        if region.name.contains("glute") {
                            for (weight, &belly) in weights.iter_mut().zip(&belly) {
                                if belly > 0.0001 {
                                    *weight = 0.0;
                                }
                            }
                        }
                    }
                }

                if any_surface_weight {
                    let mut dominant_region = vec![NO_GPU_JIGGLE_REGION; surface.vertices.len()];
                    let mut dominant_weight = vec![0.0f32; surface.vertices.len()];
                    for vertex_index in 0..surface.vertices.len() {
                        let mut contributors = 0usize;
                        for (region_index, weights) in region_weights.iter().enumerate() {
                            let weight = weights[vertex_index];
                            if weight > 0.0001 {
                                contributors += 1;
                            }
                            if weight > dominant_weight[vertex_index] {
                                dominant_weight[vertex_index] = weight;
                                dominant_region[vertex_index] = region_index as u32;
                            }
                        }
                        if contributors > 1 {
                            gpu_compatible = false;
                        }
                    }
                    masks.insert(
                        surface.surface_index,
                        SurfaceMask {
                            region_weights,
                            dominant_region,
                            dominant_weight,
                        },
                    );
                }
            }
            lod_masks.push(masks);
        }

        if lod_masks.iter().all(|masks| masks.is_empty()) {
            return Err("jiggle profile did not select any GLM vertices".into());
        }
        if let Some((index, _)) = region_selected
            .iter()
            .enumerate()
            .find(|(_, selected)| !**selected)
        {
            return Err(format!(
                "region `{}` did not select any GLM vertices",
                regions[index].name
            ));
        }

        for region in &mut regions {
            region.anchor_terms = compile_region_anchor(glm, gla, region)?;
        }

        Ok(Self { id: next_profile_id(), breast_size: 0.0, glute_size: 0.0, looseness: 0.5, female: false, regions, lod_masks, gpu_compatible })
    }

    /// How much a vertex belongs to the chest and to the hips (0..1 each), from
    /// its skeleton bones and weights. Size shapes reach further than the motion
    /// mask, but must never reshape a hand or arm that merely overlaps them in the
    /// bind pose. The fade avoids a hard split where skin weights are mixed.
    pub fn size_shares(&self, influences: impl Iterator<Item = (usize, f32)>) -> (f32, f32) {
        let (mut breast, mut glute) = (0.0, 0.0);
        for (bone, weight) in influences {
            let belongs = |part: &str| {
                self.regions
                    .iter()
                    .any(|region| region.name.contains(part) && region.semantic.allowed_bones.contains(&bone))
            };
            let weight = weight.max(0.0);
            breast += if belongs("breast") { weight } else { 0.0 };
            glute += if belongs("glute") { weight } else { 0.0 };
        }
        (smoothstep(0.08, 0.40, breast), smoothstep(0.08, 0.40, glute))
    }

    pub fn glm_size_shares(&self, surface: &GlmSurface, vertex: usize) -> (f32, f32) {
        self.size_shares(surface.vertices[vertex].weights.iter().filter_map(|weight| {
            Some((*surface.bone_references.get(weight.local_bone_index)?, weight.weight))
        }))
    }

    /// Where the breast and glute size shapes attach on this model. `visible`
    /// tells which surfaces are drawn.
    pub fn size_landmarks(
        &self,
        glm: &GlmModel,
        gla: &GlaAnimation,
        native_pivots: Option<&[[f32; 3]]>,
        visible: impl Fn(usize) -> bool,
    ) -> jka_assets::body_shape::shapes::SizeLandmarks {
        let points = |hips: bool| {
            let visible = &visible;
            glm.lods.iter().take(1).flat_map(move |lod| &lod.surfaces).flat_map(move |surface| {
                let named = glm
                    .hierarchy
                    .get(surface.surface_index)
                    .is_some_and(|entry| !entry.name.starts_with('*') && !entry.name.contains("_cap_"));
                let count = if named && visible(surface.surface_index) { surface.vertices.len() } else { 0 };
                (0..count).filter_map(move |index| {
                    let (chest, hip) = self.glm_size_shares(surface, index);
                    ((if hips { hip } else { chest }) > 0.5).then_some(surface.vertices[index].position)
                })
            })
        };
        let breast = self.regions.iter().find(|region| region.name.contains("breast")).and_then(|region| {
            let [x, _, z] = region.center;
            let front = points(false)
                .filter(|p| (p[2] - z).abs() < 0.8)
                .map(|p| p[1])
                .fold(f32::INFINITY, f32::min);
            front.is_finite().then_some([x.abs(), front, z])
        });
        let glute = self.regions.iter().any(|region| region.name.contains("glute")).then(|| {
            let thigh = source_joint_z(gla, native_pivots, find_bone(gla, "lfemurYZ")?);
            let rear = points(true)
                .filter(|p| (p[2] - thigh).abs() < 5.0 && p[0] > 0.74 && p[0] < 6.0)
                .max_by(|a, b| a[1].total_cmp(&b[1]))?;
            let width = points(true)
                .filter(|p| (p[2] - rear[2]).abs() < 1.2)
                .map(|p| p[0].abs())
                .fold(0.0, f32::max);
            Some([width, rear[1], rear[2]])
        });
        jka_assets::body_shape::shapes::SizeLandmarks { breast, glute: glute.flatten() }
    }

    pub fn affects_surface(&self, lod_index: usize, surface_index: usize) -> bool {
        self.lod_masks
            .get(lod_index)
            .is_some_and(|lod| lod.contains_key(&surface_index))
    }

    /// GPU skinning keeps one dominant region per vertex so the existing
    /// 80-byte Ghoul2 vertex can reuse its padding without growing every player
    /// vertex. Five regions cover paired breasts/glutes and a centered stomach.
    pub fn gpu_vertex_binding(
        &self,
        lod_index: usize,
        surface_index: usize,
        vertex_index: usize,
    ) -> (u32, f32) {
        if !self.gpu_compatible {
            return (NO_GPU_JIGGLE_REGION, 0.0);
        }
        let Some(mask) = self
            .lod_masks
            .get(lod_index)
            .and_then(|lod| lod.get(&surface_index))
        else {
            return (NO_GPU_JIGGLE_REGION, 0.0);
        };
        let region = mask
            .dominant_region
            .get(vertex_index)
            .copied()
            .unwrap_or(NO_GPU_JIGGLE_REGION);
        let weight = mask.dominant_weight.get(vertex_index).copied().unwrap_or(0.0);
        (region, weight)
    }

    /// Mesh detail extends from the moving glute around the sides of the same hip surface.
    pub(super) fn remesh_detail(
        &self,
        lod_index: usize,
        surface_index: usize,
    ) -> impl Fn(&Ghoul2GpuVertex) -> f32 + '_ {
        let hip_regions = self.lod_masks.get(lod_index)
            .and_then(|lod| lod.get(&surface_index))
            .into_iter()
            .flat_map(|mask| self.regions.iter().zip(&mask.region_weights))
            .filter(|(region, weights)| {
                matches!(region.part(), BodyPart::Glute) && weights.iter().any(|&weight| weight > 0.0001)
            })
            .map(|(region, _)| region)
            .collect::<Vec<_>>();

        move |vertex| {
            let [x, _, z] = vertex.position;
            let lower = self.lower_glute_remesh_weight(vertex.jiggle_region, vertex.jiggle_weight, z);
            let Some(region) = hip_regions.iter().find(|region| region_side_matches(region.side, x)) else {
                return lower;
            };

            let outward = (x.abs() - region.center[0].abs()) / region.radius[0];
            let lateral = smoothstep(0.25, 0.65, outward) * (1.0 - smoothstep(0.85, 1.3, outward));
            let height = (z - region.center[2]).abs() / region.radius[2];
            let vertical = 1.0 - smoothstep(0.4, 1.0, height);
            // Include outward-facing skin and taper out before the front of the hip.
            let side_facing = smoothstep(0.15, 0.65, vertex.normal[0] * x.signum());
            let rear_facing = smoothstep(-0.45, 0.0, vertex.normal[1]);
            let hip_weight = (0..vertex.weight_count.min(4) as usize)
                .filter(|&index| region.semantic.allowed_bones.contains(&(vertex.bone_indices[index] as usize)))
                .map(|index| vertex.weights[index])
                .sum::<f32>();
            let side = 0.5 * lateral * vertical * side_facing * rear_facing * smoothstep(0.1, 0.55, hip_weight);
            lower.max(side)
        }
    }

    /// Keep more mesh detail through the lower glute and ease it out into the thigh.
    fn lower_glute_remesh_weight(&self, region_index: u32, weight: f32, z: f32) -> f32 {
        let Some(region) = self.regions.get(region_index as usize) else {
            return weight;
        };
        if !matches!(region.part(), BodyPart::Glute) {
            return weight;
        }
        let height = (z - region.center[2]) / region.radius[2];
        let lower_glute = smoothstep(-1.1, -0.7, height) * (1.0 - smoothstep(-0.35, 0.0, height));
        (weight * (1.0 + 0.5 * lower_glute)).min(1.0)
    }

    pub fn gpu_supported(&self) -> bool {
        self.gpu_compatible
    }

    pub fn gpu_offsets(
        &self,
        offsets: &[[f32; 3]],
        tuning: JiggleTuning,
    ) -> [[f32; 4]; MAX_GPU_JIGGLE_REGIONS] {
        let mut packed = [[0.0f32; 4]; MAX_GPU_JIGGLE_REGIONS];
        for (index, offset) in offsets.iter().take(MAX_GPU_JIGGLE_REGIONS).enumerate() {
            // The .w lanes are unused.
            let strength = self.region_amount(index, tuning);
            packed[index] = [offset[0] * strength, offset[1] * strength, offset[2] * strength, 0.0];
        }
        packed
    }

    fn region_amount(&self, region_index: usize, tuning: JiggleTuning) -> f32 {
        self.regions.get(region_index).map_or(0.0, |region| {
            let (part, amount) = match region.part() {
                BodyPart::Breast => (0, tuning.breast_amount),
                BodyPart::Glute => (1, tuning.glute_amount),
                BodyPart::Stomach => (2, tuning.stomach_amount),
            };
            if tuning.moves(part, self.female) { amount } else { 0.0 }
        })
    }

    /// Whether any part of this body moves at all.
    pub fn any_part_moves(&self, tuning: JiggleTuning) -> bool {
        (0..self.regions.len()).any(|index| self.region_amount(index, tuning) > 0.0)
    }

    pub fn deform_surface(
        &self,
        lod_index: usize,
        surface_index: usize,
        region_offsets: &[[f32; 3]],
        tuning: JiggleTuning,
        skinned: &mut Ghoul2SkinnedSurface,
    ) {
        let Some(mask) = self
            .lod_masks
            .get(lod_index)
            .and_then(|lod| lod.get(&surface_index))
        else {
            return;
        };
        if region_offsets.len() != self.regions.len()
            || mask.region_weights.len() != self.regions.len()
        {
            return;
        }

        for (vertex_index, vertex) in skinned.vertices.iter_mut().enumerate() {
            let mut offset = [0.0f32; 3];
            for (region_index, weights) in mask.region_weights.iter().enumerate() {
                let Some(&weight) = weights.get(vertex_index) else {
                    continue;
                };
                if weight <= 0.0 {
                    continue;
                }
                let region_offset = region_offsets[region_index];
                let effective_weight = weight * self.region_amount(region_index, tuning);
                offset[0] += region_offset[0] * effective_weight;
                offset[1] += region_offset[1] * effective_weight;
                offset[2] += region_offset[2] * effective_weight;
            }
            vertex.position[0] += offset[0];
            vertex.position[1] += offset[1];
            vertex.position[2] += offset[2];
        }
        // Deliberately retain Ghoul2's authored/fast-path normal here.  The initial
        // deformation amplitudes are small, and recomputing triangle normals would
        // destroy hard/smoothed normal choices authored into the GLM.
    }

    pub fn region_count(&self) -> usize {
        self.regions.len()
    }
}

/// The solve runs in a frame that translates with the entity origin but keeps
/// world axes. Damping in world space made constant-velocity running a steady
/// drag (several units of lag at 320 u/s) that pinned every region against
/// `max_offset`, so walking/running showed no oscillation at all. In this frame
/// steady travel cancels; origin *acceleration* re-enters as an inertial kick.
#[derive(Debug, Clone, Copy, Default)]
struct RegionState {
    valid: bool,
    /// Particle and its previous fixed step, origin-relative.
    position: [f32; 3],
    prev_position: [f32; 3],
    /// Origin-relative anchor at the last fixed step.
    last_anchor: [f32; 3],
    /// Anchor motion over the last fixed step; swirl bends only the velocity
    /// relative to it.
    last_anchor_step: [f32; 3],
    /// Origin-relative anchor at the last frame that ran fixed steps.
    latch_anchor: [f32; 3],
    /// Arm pull contained in `latch_anchor`.
    latch_pull: [f32; 3],
    /// Particle minus the animated body at the latest fixed step, arm pull
    /// included. The async presenter interpolates completed snapshots rather
    /// than delaying the solve here.
    offset: [f32; 3],
}

impl RegionState {
    /// `anchor` contains `pull`.
    fn at_rest(anchor: [f32; 3], pull: [f32; 3]) -> Self {
        Self {
            valid: true,
            position: anchor,
            prev_position: anchor,
            last_anchor: anchor,
            latch_anchor: anchor,
            latch_pull: pull,
            offset: pull,
            ..Self::default()
        }
    }
}

#[derive(Debug, Clone, Default)]
struct EntityState {
    initialized: bool,
    last_time_ms: i32,
    solved_time_ms: f64,
    substep_accumulator: f32,
    /// Render time and origin at the last frame that ran fixed steps. Step
    /// targets are placed by real elapsed time, so render-rate jitter in when
    /// steps fire does not read as anchor/origin acceleration.
    latch_time_ms: i32,
    latch_origin: [f32; 3],
    /// Origin at the last fixed step and its per-step motion. `None` until one
    /// step has measured it, so first sight of a running player is calm.
    step_origin: [f32; 3],
    step_origin_delta: Option<[f32; 3]>,
    regions: Vec<RegionState>,
}

pub struct JiggleSystem {
    enabled: bool,
    hz: u32,
    max_substeps: usize,
    tuning: JiggleTuning,
    entities: HashMap<(u16, String), EntityState>,
}

/// Raw fixed-step result. Presentation supplies the only interpolation delay.
pub struct JiggleSnapshot {
    pub time_ms: f64,
    pub offsets: Vec<[f32; 3]>,
}

impl Default for JiggleSystem {
    fn default() -> Self {
        Self {
            enabled: false,
            hz: 60,
            max_substeps: 4,
            tuning: JiggleTuning::default(),
            entities: HashMap::new(),
        }
    }
}

impl JiggleSystem {
    pub fn set_config(
        &mut self,
        enabled: bool,
        hz: u32,
        max_substeps: u32,
        tuning: JiggleTuning,
    ) {
        let hz = hz.clamp(30, 240);
        if (self.enabled && !enabled) || self.hz != hz {
            self.entities.clear();
        }
        self.enabled = enabled;
        self.hz = hz;
        self.max_substeps = tickrate::catch_up_steps(max_substeps, hz);
        self.tuning = JiggleTuning {
            breast_amount: tuning.breast_amount.clamp(0.0, 2.0),
            glute_amount: tuning.glute_amount.clamp(0.0, 2.0),
            stomach_amount: tuning.stomach_amount.clamp(0.0, 2.0),
            breast_softness: tuning.breast_softness.clamp(-1.0, 1.0),
            glute_softness: tuning.glute_softness.clamp(-1.0, 1.0),
            stomach_softness: tuning.stomach_softness.clamp(-1.0, 1.0),
            who: tuning.who.map(|who| who.min(3)),
            others: tuning.others.min(2),
            swirl: tuning.swirl.clamp(0.0, 1.0),
            move_kick: tuning.move_kick.clamp(0.0, 1.0),
        };
    }

    pub fn tuning(&self) -> JiggleTuning {
        self.tuning
    }

    pub fn enabled(&self) -> bool {
        self.enabled
    }

    pub fn clear(&mut self) {
        self.entities.clear();
    }

    pub fn retain_entities(&mut self, live: &std::collections::HashSet<u16>) {
        self.entities
            .retain(|(entity_num, _), _| live.contains(entity_num));
    }

    #[allow(clippy::too_many_arguments)]
    pub fn simulate_snapshot(
        &mut self,
        entity_num: u16,
        model_key: &str,
        profile: &JiggleProfile,
        pose: &[Matrix3x4],
        axis: [[f32; 3]; 3],
        origin: [f32; 3],
        time_ms: i32,
        gait: Gait,
    ) -> JiggleSnapshot {
        let tuning = self.tuning;
        let state = self
            .entities
            .entry((entity_num, model_key.to_owned()))
            .or_default();
        let region_count = profile.region_count();
        let fixed_step = 1.0 / self.hz as f32;
        // World-axis rest shift by the arm, and how far that arm is raised.
        let pulls = profile
            .regions
            .iter()
            .map(|region| {
                region.arm.and_then(|arm| arm.evaluate(region.side, pose)).map_or(([0.0; 3], 0.0), |(shift, raised)| {
                    (mul(model_to_jka_world(shift, axis, [0.0; 3]), tuning.move_kick), raised * tuning.move_kick)
                })
            })
            .collect::<Vec<_>>();
        let anchors = profile
            .regions
            .iter()
            .zip(&pulls)
            .map(|(region, &(pull, _))| region_anchor(region, pose, axis, origin).map(|anchor| add(anchor, pull)))
            .collect::<Vec<_>>();

        let raw_dt = (time_ms - state.last_time_ms) as f32 * 0.001;
        let reset = !state.initialized
            || state.regions.len() != region_count
            || raw_dt < 0.0
            || raw_dt > RESET_DT
            || distance(state.latch_origin, origin) > TELEPORT_DISTANCE
            || state
                .regions
                .iter()
                .zip(&anchors)
                .any(|(region_state, anchor)| {
                    anchor.is_some_and(|anchor| {
                        region_state.valid
                            && distance(region_state.latch_anchor, anchor) > TELEPORT_DISTANCE
                    })
                });
        if reset {
            state.initialized = true;
            state.last_time_ms = time_ms;
            state.solved_time_ms = time_ms as f64;
            state.substep_accumulator = 0.0;
            state.latch_time_ms = time_ms;
            state.latch_origin = origin;
            state.step_origin = origin;
            state.step_origin_delta = None;
            state.regions = anchors
                .iter()
                .zip(&pulls)
                .map(|(anchor, &(pull, _))| {
                    anchor.map_or_else(RegionState::default, |anchor| {
                        RegionState::at_rest(anchor, pull)
                    })
                })
                .collect();
            return JiggleSnapshot { time_ms: time_ms as f64, offsets: model_offsets(profile, &state.regions, axis) };
        }

        // KawaiiPhysics fixed-substep semantics: accumulate real frame time,
        // clamp catch-up to MaxSubsteps, and discard spiral-of-death excess.
        let elapsed = state.substep_accumulator + raw_dt.max(0.0);
        state.substep_accumulator = elapsed.min(self.max_substeps as f32 * fixed_step);
        let dropped = elapsed > state.substep_accumulator;
        let steps = (state.substep_accumulator / fixed_step).floor() as usize;
        state.substep_accumulator -= steps as f32 * fixed_step;
        state.last_time_ms = time_ms;

        if steps > 0 {
            state.solved_time_ms = time_ms as f64 - state.substep_accumulator as f64 * 1000.0;
            // The solve trails render time by the accumulator remainder. Place
            // each step's end on the latch->now segment by real elapsed time:
            // 0 = last latch, 1 = this frame.
            let remainder = state.substep_accumulator;
            let span = ((time_ms - state.latch_time_ms) as f32 * 0.001).max(0.0001);
            let fractions = (0..steps)
                .map(|step| 1.0 - (remainder + (steps - 1 - step) as f32 * fixed_step) / span)
                .collect::<Vec<_>>();
            let step_ends = (0..steps)
                .map(|step| {
                    f64::from(time_ms) - f64::from(remainder + (steps - 1 - step) as f32 * fixed_step) * 1000.0
                })
                .collect::<Vec<_>>();

            // Upstream discards the movement of dropped time too. Without this the
            // first step would read it as one huge acceleration.
            let resume = fractions[0] - fixed_step / span;
            if dropped {
                state.step_origin = lerp(state.latch_origin, origin, resume);
            }

            // Only a change in per-step origin motion (acceleration) disturbs
            // the tissue: start/stop, jumps, landings, direction changes.
            let mut kicks = Vec::with_capacity(steps);
            let mut step_origin = state.step_origin;
            let mut step_origin_delta = state.step_origin_delta;
            for &fraction in &fractions {
                let origin_at = lerp(state.latch_origin, origin, fraction);
                let delta = sub(origin_at, step_origin);
                let (kick, impulse) = step_origin_delta.map_or(([0.0; 3], false), |previous| {
                    locomotion_input(delta, previous, tuning.move_kick, IMPULSE_CAP, fixed_step)
                });
                // KawaiiPhysics Follow World Movement, in this origin-relative frame.
                let drag = mul(delta, -(1.0 - WORLD_DAMPING_LOCATION) * (1.0 - tuning.move_kick));
                kicks.push((kick, impulse, drag));
                step_origin = origin_at;
                step_origin_delta = Some(delta);
            }
            state.step_origin = step_origin;
            state.step_origin_delta = step_origin_delta;
            state.latch_time_ms = time_ms;
            state.latch_origin = origin;

            let depth_axis_length = length(axis[1]);
            let swirl_axis = if depth_axis_length > 0.0001 {
                mul(axis[1], 1.0 / depth_axis_length)
            } else {
                [0.0; 3]
            };
            let up_length = length(axis[2]);
            let down = if up_length > 0.0001 { mul(axis[2], -1.0 / up_length) } else { [0.0, 0.0, -1.0] };

            for ((region, (region_state, anchor)), &(pull, raised)) in profile
                .regions
                .iter()
                .zip(state.regions.iter_mut().zip(&anchors))
                .zip(&pulls)
            {
                let Some(anchor) = *anchor else {
                    continue;
                };
                if !region_state.valid {
                    *region_state = RegionState::at_rest(anchor, pull);
                    continue;
                }
                if dropped {
                    region_state.last_anchor = lerp(region_state.latch_anchor, anchor, resume);
                }
                // Mirrored per side so left/right orbit symmetrically.
                let side_sign = match region.side {
                    RegionSide::PositiveX => 1.0,
                    RegionSide::NegativeX => -1.0,
                    RegionSide::Center => 0.0,
                };
                let swirl_angle = tuning.swirl * SWIRL_RATE * fixed_step * side_sign;
                let (softness, region_size) = match region.part() {
                    BodyPart::Breast => (tuning.breast_softness, profile.breast_size),
                    BodyPart::Glute => (tuning.glute_softness, profile.glute_size),
                    BodyPart::Stomach => (tuning.stomach_softness, 0.0),
                };
                let looseness = (profile.looseness + 0.5 * softness).clamp(0.0, 1.0);
                // Dinurdo extension, not KawaiiPhysics: looseness and added size
                // scale the inputs, leaving the solver step itself untouched.
                let (region_stiffness, region_damping, region_travel) = looseness_response(looseness);
                let added = region_size.max(0.0);
                let region_stiffness = region_stiffness / (1.0 + SIZE_STIFFNESS_PER_UNIT * added);
                let max_offset =
                    region.max_offset * region_travel * (1.0 + SIZE_TRAVEL_PER_UNIT * added);

                // Dinurdo rate conversion: slider inputs describe the existing
                // 60 Hz response. Convert after region/size multipliers, leaving
                // the KawaiiPhysics equations and world-unit travel limits alone.
                let response = |firmness: f32| tickrate::reference_response(
                    (region.stiffness * region_stiffness * firmness).clamp(0.0, 0.999),
                    (region.damping * region_damping).clamp(0.0, 0.999),
                    fixed_step,
                );
                let relaxed = response(1.0 + (ARM_STIFFNESS - 1.0) * raised);
                // Each leg drives the glute above it: its landing throws the
                // tissue down, and carrying the body then tenses it.
                let walks = matches!(region.part(), BodyPart::Glute) && tuning.move_kick > 0.0;

                for ((&fraction, &(kick, impulse, drag)), &step_end) in fractions.iter().zip(&kicks).zip(&step_ends) {
                    let (load, footfall) = if walks {
                        (gait.load(region.side, step_end), gait.kick(region.side, step_end, fixed_step))
                    } else {
                        (0.0, 0.0)
                    };
                    let kawaii = if load > 0.0 {
                        response(1.0 + (STANCE_STIFFNESS - 1.0) * load * tuning.move_kick)
                    } else {
                        relaxed
                    };
                    let input_target = lerp(region_state.latch_anchor, anchor, fraction);
                    let target = tickrate::reference_anchor(
                        input_target,
                        region_state.last_anchor,
                        fixed_step,
                    );
                    let kick = mul(kick, if impulse { kawaii.impulse_scale } else { kawaii.force_scale });
                    // The drag is a distance per step, so it already shrinks with one dt.
                    let kick = add(kick, mul(drag, kawaii.force_scale * tickrate::REFERENCE_HZ * fixed_step));
                    let kick = add(kick, mul(down, footfall * tuning.move_kick * kawaii.force_scale));
                    let previous = region_state.position;
                    let next = {
                        let damping = kawaii.damping;
                        let stiffness = kawaii.stiffness;
                        // KawaiiPhysics Verlet core on one virtual soft point.
                        // Velocity is frame-relative (Kawaii simulates in
                        // component space), damping is raw per-step, and
                        // stiffness keeps the source exponent form.
                        let stiffness_pull =
                            1.0 - (1.0 - stiffness).powf(self.hz as f32 * fixed_step);
                        let velocity = swirl_velocity(
                            sub(region_state.position, region_state.prev_position),
                            region_state.last_anchor_step,
                            swirl_axis,
                            swirl_angle,
                        );
                        let mut next = add(region_state.position, mul(velocity, 1.0 - damping));
                        next = add(next, kick);
                        add(next, mul(sub(target, next), stiffness_pull))
                    };
                    region_state.prev_position = previous;
                    region_state.position = next;

                    let mut offset = sub(next, input_target);
                    let offset_length = length(offset);
                    if offset_length > max_offset {
                        offset = mul(offset, max_offset / offset_length);
                        region_state.position = add(input_target, offset);
                        // Verlet stores velocity implicitly in the previous
                        // position. Collapse only the outward component at the
                        // clamp so the next step does not re-launch past it.
                        let implicit_velocity =
                            sub(region_state.position, region_state.prev_position);
                        let radial =
                            dot(implicit_velocity, offset) / (max_offset * max_offset).max(0.0001);
                        if radial > 0.0 {
                            let corrected = sub(implicit_velocity, mul(offset, radial));
                            region_state.prev_position = sub(region_state.position, corrected);
                        }
                    }

                    region_state.offset = add(offset, lerp(region_state.latch_pull, pull, fraction));
                    region_state.last_anchor_step = sub(input_target, region_state.last_anchor);
                    region_state.last_anchor = input_target;
                }
                region_state.latch_anchor = anchor;
                region_state.latch_pull = pull;
            }
        }

        // Publish the latest actual solve, not an already delayed render pose.
        // Its timestamp excludes time still waiting in the fixed-step accumulator.
        JiggleSnapshot {
            time_ms: state.solved_time_ms,
            offsets: model_offsets(profile, &state.regions, axis),
        }
    }
}

fn model_offsets(profile: &JiggleProfile, states: &[RegionState], axis: [[f32; 3]; 3]) -> Vec<[f32; 3]> {
    profile
        .regions
        .iter()
        .zip(states)
        .map(|(region, state)| {
            if !state.valid {
                return [0.0; 3];
            }
            let offset = world_vector_to_model(state.offset, axis);
            std::array::from_fn(|component| offset[component] * region.response[component])
        })
        .collect()
}

/// Average a left/right region pair (|x|, y, z, radii) and mirror it in X.
fn symmetrize_pair(regions: &mut [RegionSpec], left: &str, right: &str) {
    let (Some(l), Some(r)) = (
        regions.iter().position(|region| region.name == left),
        regions.iter().position(|region| region.name == right),
    ) else {
        return;
    };
    let center_x = (regions[l].center[0].abs() + regions[r].center[0].abs()) * 0.5;
    let center_y = (regions[l].center[1] + regions[r].center[1]) * 0.5;
    let center_z = (regions[l].center[2] + regions[r].center[2]) * 0.5;
    let radius = [
        (regions[l].radius[0] + regions[r].radius[0]) * 0.5,
        (regions[l].radius[1] + regions[r].radius[1]) * 0.5,
        (regions[l].radius[2] + regions[r].radius[2]) * 0.5,
    ];
    for index in [l, r] {
        let sign = match regions[index].side {
            RegionSide::PositiveX => 1.0,
            RegionSide::NegativeX => -1.0,
            RegionSide::Center => 0.0,
        };
        regions[index].center = [center_x * sign, center_y, center_z];
        regions[index].radius = radius;
    }
}

/// Dinurdo input extension, outside the KawaiiPhysics solve equations. A discontinuous
/// step-up can create two large kicks (rise and stop); limit each full vector
/// before the region solve so direction is preserved and steps cannot inject
/// the old maximum response into both breasts and glutes.
fn locomotion_input(
    delta: [f32; 3],
    previous: [f32; 3],
    strength: f32,
    impulse_cap: f32,
    fixed_step: f32,
) -> ([f32; 3], bool) {
    let kick = mul(sub(delta, previous), -strength);
    // This ceiling limits a velocity impulse, not a continuous acceleration:
    // kick/dt has the same upper bound at every r_physicsHz. Smooth origin
    // acceleration already scales with dt^2 before reaching this ceiling.
    let limit = impulse_cap * IMPULSE_REFERENCE_HZ * fixed_step;
    let kick_length = length(kick);
    if kick_length > limit {
        (mul(kick, limit / kick_length), true)
    } else {
        (kick, false)
    }
}

#[cfg(test)]
fn locomotion_kick(
    delta: [f32; 3],
    previous: [f32; 3],
    strength: f32,
    impulse_cap: f32,
    fixed_step: f32,
) -> [f32; 3] {
    locomotion_input(delta, previous, strength, impulse_cap, fixed_step).0
}

/// Origin-relative (world axes) anchor for one region.
fn region_anchor(
    region: &RegionSpec,
    pose: &[Matrix3x4],
    axis: [[f32; 3]; 3],
    origin: [f32; 3],
) -> Option<[f32; 3]> {
    let mut anchor_model = [0.0f32; 3];
    for term in &region.anchor_terms {
        let point = transform_point(pose.get(term.bone_index)?, term.point);
        anchor_model[0] += point[0] * term.weight;
        anchor_model[1] += point[1] * term.weight;
        anchor_model[2] += point[2] * term.weight;
    }
    let anchor = sub(model_to_jka_world(anchor_model, axis, origin), origin);
    Some(anchor)
}

/// Bend only the anchor-relative part of a Verlet velocity around the model
/// depth axis. A pure rotation of velocity is gyroscopic: it curves the
/// bounce into an orbit without adding energy, so damping still settles it.
fn swirl_velocity(
    velocity: [f32; 3],
    anchor_velocity: [f32; 3],
    swirl_axis: [f32; 3],
    angle: f32,
) -> [f32; 3] {
    if angle == 0.0 {
        return velocity;
    }
    add(
        anchor_velocity,
        rotate_about(sub(velocity, anchor_velocity), swirl_axis, angle),
    )
}

/// Rodrigues rotation of `vector` about unit `axis`.
fn rotate_about(vector: [f32; 3], axis: [f32; 3], angle: f32) -> [f32; 3] {
    let (sin, cos) = angle.sin_cos();
    add(
        add(mul(vector, cos), mul(cross(axis, vector), sin)),
        mul(axis, dot(axis, vector) * (1.0 - cos)),
    )
}

fn region_vertex_weight(region: &RegionSpec, surface: &GlmSurface, vertex: &GlmVertex) -> f32 {
    let position = vertex.position;
    if !region_side_matches(region.side, position[0]) {
        return 0.0;
    }

    let semantic = &region.semantic;
    let nx = (position[0] - region.center[0]) / region.radius[0];
    let nz = (position[2] - region.center[2]) / region.radius[2];
    let q = nx * nx + nz * nz;
    if q >= 1.0 {
        return 0.0;
    }
    let mut facing = (vertex.normal[1] * semantic.facing_y).clamp(0.0, 1.0);
    let mut bone_weight = semantic_bone_weight(surface, vertex, &semantic.allowed_bones);
    let mut hanging = 1.0;
    if let Some(hang) = &region.hang {
        let share = hang.share(position[2]);
        let forward = hang.forward(position[1] * semantic.facing_y);
        facing = facing.max(share * forward);
        bone_weight += share * semantic_bone_weight(surface, vertex, &hang.thigh_bones);
        hanging = 1.0 + (forward - 1.0) * share;
    }
    if facing <= 0.03 || bone_weight <= 0.10 {
        return 0.0;
    }
    // Keep rounded side vertices participating while strongly rejecting the
    // opposite side of the torso/hips. The geometry falloff still reaches
    // zero with zero derivative at the region boundary.
    let facing_weight = ((facing - 0.03) / 0.55).clamp(0.0, 1.0);
    let footprint = if region.name == "stomach" {
        // A broad moving volume, with a soft perimeter, rather than a small
        // point of motion centered on the lower abdomen.
        1.0 - smoothstep(0.55, 1.0, q.sqrt())
    } else {
        (1.0 - q).powi(2)
    };
    let partition = match region.motion_split_z {
        Some(z) if region.name == "stomach" => 1.0 - smoothstep(z - 1.0, z, position[2]),
        Some(z) => smoothstep(z, z + 1.0, position[2]),
        None => 1.0,
    };
    (footprint
        * partition
        * hanging
        * (0.30 + 0.70 * facing_weight)
        * bone_weight.clamp(0.0, 1.0)
        * region.strength)
        .clamp(0.0, 1.0)
}

#[derive(Debug, Clone, Copy, Default)]
struct AnchorAccum {
    coefficient: f32,
    weighted_point: [f32; 3],
}

/// Build a pose target from the actual LOD0 GLM skin weights in the selected
/// region.  Because Ghoul2 skinning is linear, one weighted source-point term
/// per contributing bone reproduces the weighted centroid of the selected
/// vertices without re-skinning the region just to drive the spring.
fn compile_region_anchor(
    glm: &GlmModel,
    gla: &GlaAnimation,
    region: &RegionSpec,
) -> Result<Vec<AnchorTerm>, String> {
    let lod = glm
        .lods
        .first()
        .ok_or_else(|| format!("region `{}` cannot build an anchor: GLM has no LOD0", region.name))?;
    let mut accum = HashMap::<usize, AnchorAccum>::new();

    for surface in &lod.surfaces {
        let Some(hierarchy) = glm.hierarchy.get(surface.surface_index) else {
            continue;
        };
        if !region
            .surfaces
            .iter()
            .any(|name| name.eq_ignore_ascii_case(&hierarchy.name))
        {
            continue;
        }

        for vertex in &surface.vertices {
            let mask_weight = region_vertex_weight(region, surface, vertex);
            if mask_weight <= 0.0001 {
                continue;
            }
            for skin_weight in &vertex.weights {
                let Some(&bone_index) = surface.bone_references.get(skin_weight.local_bone_index)
                else {
                    return Err(format!(
                        "region `{}` references an invalid local GLM bone index {}",
                        region.name, skin_weight.local_bone_index
                    ));
                };
                if bone_index >= gla.skeleton.len() {
                    // Source-only native procedural jigglebones are appended
                    // after the GLA skin palette. They are not anatomical
                    // anchor candidates for breast/glute auto-detection.
                    if glm.name.to_ascii_lowercase().ends_with(".mdl") {
                        continue;
                    }
                    return Err(format!(
                        "region `{}` references GLM bone {} but GLA has only {} bones",
                        region.name,
                        bone_index,
                        gla.skeleton.len()
                    ));
                }
                let coefficient = mask_weight * skin_weight.weight;
                if coefficient <= 0.0 {
                    continue;
                }
                let entry = accum.entry(bone_index).or_default();
                entry.coefficient += coefficient;
                for axis in 0..3 {
                    entry.weighted_point[axis] += vertex.position[axis] * coefficient;
                }
            }
        }
    }

    let total = accum.values().map(|entry| entry.coefficient).sum::<f32>();
    if !total.is_finite() || total <= 0.0001 {
        return Err(format!(
            "region `{}` could not derive an automatic skin-weight anchor",
            region.name
        ));
    }

    let mut terms = accum
        .into_iter()
        .filter_map(|(bone_index, entry)| {
            if entry.coefficient <= 0.0001 {
                return None;
            }
            let inv = 1.0 / entry.coefficient;
            Some(AnchorTerm {
                bone_index,
                weight: entry.coefficient / total,
                point: [
                    entry.weighted_point[0] * inv,
                    entry.weighted_point[1] * inv,
                    entry.weighted_point[2] * inv,
                ],
            })
        })
        .collect::<Vec<_>>();
    terms.sort_by_key(|term| term.bone_index);
    Ok(terms)
}

/// Height of a converted Source joint in the bind-pose coordinate system of
/// the generated GLM. The normal Source FK path has model-specific pivots;
/// legacy rebind modes use the generic humanoid GLA rest joints instead.
fn source_joint_z(gla: &GlaAnimation, native_pivots: Option<&[[f32; 3]]>, index: usize) -> f32 {
    native_pivots
        .and_then(|pivots| pivots.get(index))
        .map(|pivot| pivot[2])
        .filter(|height| height.is_finite())
        .unwrap_or(gla.skeleton[index].base_pose[2][3])
}

fn find_bone(gla: &GlaAnimation, name: &str) -> Option<usize> {
    gla.skeleton
        .iter()
        .position(|bone| bone.name.eq_ignore_ascii_case(name))
}

fn surface_family(glm: &GlmModel, prefix: &str) -> Vec<String> {
    let prefix = prefix.to_ascii_lowercase();
    glm.hierarchy
        .iter()
        .filter_map(|surface| {
            let name = surface.name.to_ascii_lowercase();
            (!name.starts_with('*') && name.starts_with(&prefix)).then_some(name)
        })
        .collect()
}

fn marker_centroid(glm: &GlmModel, name: &str) -> Option<[f32; 3]> {
    let surface_index = glm
        .hierarchy
        .iter()
        .position(|surface| surface.name.eq_ignore_ascii_case(name))?;
    let surface = glm
        .lods
        .first()?
        .surfaces
        .iter()
        .find(|surface| surface.surface_index == surface_index)?;
    if surface.vertices.is_empty() {
        return None;
    }
    let mut center = [0.0f32; 3];
    for vertex in &surface.vertices {
        for axis in 0..3 {
            center[axis] += vertex.position[axis];
        }
    }
    let inv = 1.0 / surface.vertices.len() as f32;
    for value in &mut center {
        *value *= inv;
    }
    Some(center)
}

fn semantic_bone_weight(surface: &GlmSurface, vertex: &GlmVertex, allowed: &[usize]) -> f32 {
    vertex
        .weights
        .iter()
        .filter_map(|weight| {
            let bone = *surface.bone_references.get(weight.local_bone_index)?;
            allowed.contains(&bone).then_some(weight.weight.max(0.0))
        })
        .sum::<f32>()
        .clamp(0.0, 1.0)
}

/// Fit a stable X/Z soft-tissue footprint from the actual LOD0 body vertices.
/// The helper surfaces only establish anatomical meaning and a vertical window;
/// facing normals and skin weights decide which rendered vertices participate.
/// Also returns the height of the protrusion apex along `facing_y`: the
/// score/depth-weighted Z of samples within `PROTRUSION_APEX_BAND` of the
/// most-protruding one.
fn fit_semantic_region(
    glm: &GlmModel,
    authored_counts: &[usize],
    surfaces: &[String],
    side: RegionSide,
    semantic: &SemanticMask,
    z_min: f32,
    z_max: f32,
    min_radius: [f32; 2],
    max_radius: [f32; 2],
) -> Option<([f32; 3], [f32; 3], Option<f32>)> {
    let lod = glm.lods.first()?;
    let mut total = 0.0f32;
    let mut mean = [0.0f32; 3];
    let mut samples = Vec::<([f32; 3], f32)>::new();

    for (index, surface) in lod.surfaces.iter().enumerate() {
        let name = glm.hierarchy.get(surface.surface_index)?.name.to_ascii_lowercase();
        if !surfaces.iter().any(|candidate| candidate == &name) {
            continue;
        }
        let count = authored_counts.get(index).copied().unwrap_or(surface.vertices.len());
        for vertex in surface.vertices.iter().take(count) {
            if !region_side_matches(side, vertex.position[0])
                || vertex.position[2] < z_min
                || vertex.position[2] > z_max
            {
                continue;
            }
            let facing = (vertex.normal[1] * semantic.facing_y).clamp(0.0, 1.0);
            if facing <= 0.03 {
                continue;
            }
            let bone_weight = semantic_bone_weight(surface, vertex, &semantic.allowed_bones);
            if bone_weight <= 0.10 {
                continue;
            }
            let score = bone_weight * (0.25 + 0.75 * facing);
            total += score;
            for axis in 0..3 {
                mean[axis] += vertex.position[axis] * score;
            }
            samples.push((vertex.position, score));
        }
    }

    if samples.len() < 6 || total <= 0.0001 {
        return None;
    }
    for value in &mut mean {
        *value /= total;
    }

    let max_protrusion = samples
        .iter()
        .map(|(position, _)| position[1] * semantic.facing_y)
        .fold(f32::NEG_INFINITY, f32::max);
    let apex_floor = max_protrusion - PROTRUSION_APEX_BAND;
    let mut apex_total = 0.0f32;
    let mut apex_z = 0.0f32;
    let mut variance_x = 0.0f32;
    let mut variance_z = 0.0f32;
    for (position, score) in samples {
        variance_x += (position[0] - mean[0]).powi(2) * score;
        variance_z += (position[2] - mean[2]).powi(2) * score;
        let depth = position[1] * semantic.facing_y - apex_floor;
        if depth > 0.0 {
            apex_total += depth * score;
            apex_z += position[2] * depth * score;
        }
    }
    variance_x /= total;
    variance_z /= total;
    let radius_x = (variance_x.sqrt() * 2.75).clamp(min_radius[0], max_radius[0]);
    let radius_z = (variance_z.sqrt() * 2.75).clamp(min_radius[1], max_radius[1]);
    let apex_z = (apex_total > 0.0001).then(|| apex_z / apex_total);
    Some((mean, [radius_x, 1.0, radius_z], apex_z))
}

/// Conservative geometry-only belly detector. Compare central front vertices
/// against a line between lower/upper abdominal bands, so thickness, posture,
/// and a flat or sloping stomach alone cannot enable motion. Require broad
/// fullness on both sides, rather than a single protruding vertex/accessory.
/// Body fat softens any abdomen, however flat it was authored.
fn fit_stomach_region(
    glm: &GlmModel,
    surfaces: Vec<String>,
    allowed_bones: Vec<usize>,
    thigh_bones: Vec<usize>,
    bottom: f32,
    top: f32,
    body_fat: f32,
) -> Option<RegionSpec> {
    // 0 for a lean body, 1 for the authored one, then up to 1 of added softness.
    let lean = (body_fat * 2.0).clamp(0.0, 1.0);
    let softness = (body_fat * 2.0 - 1.0).clamp(0.0, 1.0);
    if lean == 0.0 {
        return None;
    }
    let height = top - bottom;
    if !height.is_finite() || height < 4.0 {
        return None;
    }
    let scale = height / 10.0;
    let width = height * 0.65;
    let semantic = SemanticMask {
        allowed_bones,
        facing_y: -1.0,
    };
    let mut samples = Vec::new();
    for surface in &glm.lods.first()?.surfaces {
        let name = &glm.hierarchy.get(surface.surface_index)?.name;
        if !surfaces
            .iter()
            .any(|candidate| candidate.eq_ignore_ascii_case(name))
        {
            continue;
        }
        for vertex in &surface.vertices {
            let [x, y, z] = vertex.position;
            let t = (z - bottom) / height;
            if !(0.0..=1.0).contains(&t)
                || x.abs() > width * 0.6
                || vertex.normal[1] > -0.25
                || semantic_bone_weight(surface, vertex, &semantic.allowed_bones) < 0.6
            {
                continue;
            }
            samples.push((x, -y, t));
        }
    }
    // Reference the mesh's actual end rows. Low-poly GLMs often have no
    // vertices in the fixed 20% bands of the skeleton's abdominal interval.
    let min_t = samples.iter().map(|s| s.2).fold(f32::INFINITY, f32::min);
    let max_t = samples
        .iter()
        .map(|s| s.2)
        .fold(f32::NEG_INFINITY, f32::max);
    if max_t - min_t < 0.4 {
        return None;
    }
    // Medians tolerate isolated belt buckles and overlapping garment vertices.
    let band = |upper: bool| -> Option<(f32, f32)> {
        let mut values = samples
            .iter()
            .filter(|s| {
                if upper {
                    s.2 >= max_t - 0.18 * (max_t - min_t)
                } else {
                    s.2 <= min_t + 0.18 * (max_t - min_t)
                }
            })
            .map(|s| (s.1, s.2))
            .collect::<Vec<_>>();
        if values.len() < 3 {
            return None;
        }
        values.sort_by(|a, b| a.0.total_cmp(&b.0));
        Some(values[values.len() / 2])
    };
    let (lower_depth, lower_t) = band(false)?;
    let (upper_depth, upper_t) = band(true)?;
    let mut fullness = samples
        .iter()
        .filter_map(|&(x, depth, t)| {
            if !(0.2..0.8).contains(&t) {
                return None;
            }
            let baseline =
                lower_depth + (upper_depth - lower_depth) * (t - lower_t) / (upper_t - lower_t);
            let bulge = depth - baseline;
            (bulge > 0.75 * scale).then_some((x, bulge, depth, t))
        })
        .collect::<Vec<_>>();
    // Sparse stock GLMs may have just two belly rows per side. Require
    // bilateral, vertically distributed fullness rather than six dense points.
    let fullness_min_t = fullness.iter().map(|s| s.3).fold(f32::INFINITY, f32::min);
    let fullness_max_t = fullness
        .iter()
        .map(|s| s.3)
        .fold(f32::NEG_INFINITY, f32::max);
    let full = fullness.len() >= 4
        && fullness_max_t - fullness_min_t >= 0.10
        && fullness.iter().any(|s| s.0 < -scale)
        && fullness.iter().any(|s| s.0 > scale);
    if !full && softness == 0.0 {
        return None;
    }
    // Detection already establishes fullness. Do not almost mute valid
    // sparse bellies a second time at the detection threshold.
    let (depth, authored) = if full {
        fullness.sort_by(|a, b| a.1.total_cmp(&b.1));
        let (_, bulge, depth, _) = fullness[fullness.len() / 2];
        (depth, smoothstep(0.0, 1.5 * scale, bulge))
    } else {
        ((lower_depth + upper_depth) * 0.5, 0.0)
    };
    let apex = samples.iter().map(|s| s.1).fold(f32::NEG_INFINITY, f32::max);
    let (low, hang) = fit_belly_hang(glm, &surfaces, &semantic, thigh_bones, bottom, height, apex)
        .map_or((bottom, None), |(low, hang)| (low, Some(hang)));
    Some(RegionSpec {
        name: "stomach".into(),
        surfaces,
        anchor_terms: Vec::new(),
        center: [0.0, -depth, (low + top) * 0.5],
        radius: [width, 1.0, (top - low) * 0.5],
        response: [0.25, 0.85, 1.0],
        stiffness: 0.12,
        damping: 0.22,
        max_offset: 0.85 * scale,
        strength: (authored * lean).max(softness),
        side: RegionSide::Center,
        semantic,
        motion_split_z: None,
        arm: None,
        hang,
    })
}

/// Follow a protruding belly below the pelvis joint. Returns the height where
/// its motion ends, or nothing when the abdomen is level with the thighs.
fn fit_belly_hang(
    glm: &GlmModel,
    surfaces: &[String],
    semantic: &SemanticMask,
    thigh_bones: Vec<usize>,
    pelvis_z: f32,
    height: f32,
    apex: f32,
) -> Option<(f32, BellyHang)> {
    let bones = semantic.allowed_bones.iter().chain(&thigh_bones).copied().collect::<Vec<_>>();
    // Height and forward depth of the front skin below the pelvis joint, top first.
    let mut below = Vec::new();
    for surface in &glm.lods.first()?.surfaces {
        let name = &glm.hierarchy.get(surface.surface_index)?.name;
        if !surfaces.iter().any(|candidate| candidate.eq_ignore_ascii_case(name)) {
            continue;
        }
        for vertex in &surface.vertices {
            let [x, y, z] = vertex.position;
            if z < pelvis_z
                && z >= pelvis_z - 0.75 * height
                && x.abs() <= height * 0.39
                && vertex.normal[1] <= -0.25
                && semantic_bone_weight(surface, vertex, &bones) >= 0.6
            {
                below.push((z, -y));
            }
        }
    }
    below.sort_by(|a, b| b.0.total_cmp(&a.0));
    let lowest = below.last()?.0;
    if lowest > pelvis_z - 0.15 * height {
        return None;
    }
    // The lowest rows are thigh. The belly is what stands out in front of them.
    let mut thigh = below
        .iter()
        .filter(|row| row.0 <= lowest + 0.25 * (pelvis_z - lowest))
        .map(|row| row.1)
        .collect::<Vec<_>>();
    thigh.sort_by(f32::total_cmp);
    let thigh = thigh[thigh.len() / 2];
    let rise = apex - thigh;
    let reach = smoothstep(0.15 * height, 0.30 * height, rise);
    if reach <= 0.0 {
        return None;
    }
    let depth = [thigh + 0.25 * rise, thigh + 0.60 * rise];
    // A gap ends the belly, so a knee or boot further down cannot extend it.
    let mut low = pelvis_z;
    for &(z, _) in below.iter().filter(|row| row.1 > depth[1]) {
        if low - z > 0.25 * height {
            break;
        }
        low = z;
    }
    let low = pelvis_z - (pelvis_z - low + 0.10 * height) * reach;
    Some((low, BellyHang { pelvis_z, fade: 0.15 * height, depth, thigh_bones }))
}

fn region_side_matches(side: RegionSide, x: f32) -> bool {
    match side {
        RegionSide::NegativeX => x < 0.0,
        RegionSide::PositiveX => x >= 0.0,
        RegionSide::Center => true,
    }
}

fn model_to_jka_world(point: [f32; 3], axis: [[f32; 3]; 3], origin: [f32; 3]) -> [f32; 3] {
    [
        origin[0] + axis[0][0] * point[0] + axis[1][0] * point[1] + axis[2][0] * point[2],
        origin[1] + axis[0][1] * point[0] + axis[1][1] * point[1] + axis[2][1] * point[2],
        origin[2] + axis[0][2] * point[0] + axis[1][2] * point[1] + axis[2][2] * point[2],
    ]
}

fn world_vector_to_model(vector: [f32; 3], axis: [[f32; 3]; 3]) -> [f32; 3] {
    [dot(vector, axis[0]), dot(vector, axis[1]), dot(vector, axis[2])]
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn add(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn mul(value: [f32; 3], scalar: f32) -> [f32; 3] {
    [value[0] * scalar, value[1] * scalar, value[2] * scalar]
}

fn length(value: [f32; 3]) -> f32 {
    dot(value, value).sqrt()
}

fn distance(a: [f32; 3], b: [f32; 3]) -> f32 {
    length(sub(a, b))
}

fn smoothstep(edge0: f32, edge1: f32, value: f32) -> f32 {
    let width = (edge1 - edge0).max(0.0001);
    let t = ((value - edge0) / width).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn lerp(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    // Build a minimal GLA with anatomical bones. This uses the real parser so
    // Source jiggle tests need no external PK3s, models or assets.
    fn synthetic_source_gla() -> GlaAnimation {
        let names_and_z: [(&str, f32); 11] = [
            ("pelvis", 39.0), ("lower_lumbar", 43.0),
            ("upper_lumbar", 49.0), ("thoracic", 53.0),
            ("lclavical", 57.0), ("rclavical", 57.0),
            ("lfemurYZ", 35.0), ("lfemurX", 35.0),
            ("rfemurYZ", 35.0), ("rfemurX", 35.0),
            ("head", 67.0),
        ];
        let count = names_and_z.len();
        let skeleton_start = 100 + count * 4;
        let frame_start = skeleton_start + count * 172;
        let pool_start = frame_start + count * 3;
        let total = pool_start + 14;
        let mut bytes = vec![0u8; total];
        // Fill the MDXA header, then the independent skeleton records.
        bytes[..4].copy_from_slice(b"2LGA");
        let mut put_i32 = |offset: usize, value: i32| {
            bytes[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
        };
        put_i32(4, 6);
        put_i32(76, 1);
        put_i32(80, frame_start as i32);
        put_i32(84, count as i32);
        put_i32(88, pool_start as i32);
        put_i32(92, skeleton_start as i32);
        put_i32(96, total as i32);
        drop(put_i32);
        bytes[8..18].copy_from_slice(b"testsource");
        bytes[72..76].copy_from_slice(&1.0f32.to_le_bytes());
        for (index, (name, z)) in names_and_z.iter().enumerate() {
            let record = skeleton_start + index * 172;
            let relative = (record - 100) as i32;
            bytes[100 + index * 4..104 + index * 4]
                .copy_from_slice(&relative.to_le_bytes());
            bytes[record..record + name.len()].copy_from_slice(name.as_bytes());
            bytes[record + 68..record + 72].copy_from_slice(&(-1i32).to_le_bytes());
            for offset in [72, 120] {
                for row in 0..3 {
                    let start = record + offset + row * 16;
                    bytes[start + row * 4..start + row * 4 + 4]
                        .copy_from_slice(&1.0f32.to_le_bytes());
                    let translation = if row == 2 {
                        if offset == 72 { *z } else { -*z }
                    } else { 0.0 };
                    bytes[start + 12..start + 16]
                        .copy_from_slice(&translation.to_le_bytes());
                }
            }
        }
        jka_assets::ghoul2::parse_gla(&bytes).expect("synthetic test GLA parses")
    }

    // One arbitrary Source bodypart, containing disconnected anatomically
    // weighted pieces. No Raven torso/hips surface names or helper markers.
    fn synthetic_source_glm() -> GlmModel {
        use jka_assets::ghoul2::{GlmLod, GlmSurfaceHierarchy, GlmWeight};
        let mut body = GlmSurface {
            surface_index: 0,
            vertices: Vec::new(),
            texcoords: Vec::new(),
            triangles: Vec::new(),
            bone_references: vec![3, 0], // thoracic and pelvis
        };
        for (x_center, z_center, y, bone, facing) in [
            (3.0, 53.0, -4.0, 0, -1.0),
            (-3.0, 53.0, -4.0, 0, -1.0),
            (3.0, 37.5, 4.0, 1, 1.0),
            (-3.0, 37.5, 4.0, 1, 1.0),
        ] {
            let base = body.vertices.len() as u32;
            for row in 0..4 {
                for col in 0..4 {
                    body.vertices.push(GlmVertex {
                        position: [x_center + (col as f32 - 1.5) * 0.65,
                                   y, z_center + (row as f32 - 1.5) * 0.75],
                        normal: [0.0, facing, 0.0],
                        weights: vec![GlmWeight { local_bone_index: bone, weight: 1.0 }],
                    });
                    body.texcoords.push([col as f32 / 3.0, row as f32 / 3.0]);
                }
            }
            for row in 0..3 {
                for col in 0..3 {
                    let i = base + row * 4 + col;
                    body.triangles.push([i, i + 1, i + 4]);
                    body.triangles.push([i + 1, i + 5, i + 4]);
                }
            }
        }
        let head = GlmSurface {
            surface_index: 1,
            vertices: vec![GlmVertex {
                position: [2.5, -2.0, 67.0], normal: [0.0, -1.0, 0.0],
                // Intentionally torso-weighted: height must reject this vertex.
                weights: vec![GlmWeight { local_bone_index: 0, weight: 1.0 }],
            }],
            texcoords: vec![[0.0, 0.0]],
            triangles: Vec::new(), bone_references: vec![3],
        };
        GlmModel {
            name: "models/players/source/test.mdl".into(),
            anim_name: "models/players/_humanoid/_humanoid".into(),
            num_bones: 11,
            hierarchy: ["body_citizen_mesh_0", "face_head_mesh_1"]
                .into_iter()
                .map(|name| GlmSurfaceHierarchy {
                    name: name.into(), flags: 0, shader: String::new(),
                    parent_index: -1, children: Vec::new(),
                })
                .collect(),
            lods: vec![GlmLod { surfaces: vec![body, head] }],
        }
    }

    // Raven-style fixture with named torso/hips and four anatomical marker
    // surfaces. The common fitter must preserve the original stock marker
    // offsets/caps rather than adopting Source's joint-only placement.
    fn synthetic_raven_glm() -> GlmModel {
        use jka_assets::ghoul2::{GlmLod, GlmSurfaceHierarchy, GlmWeight};
        let source = synthetic_source_glm();
        let mut torso = source.lods[0].surfaces[0].clone();
        torso.surface_index = 0;
        let mut hips = torso.clone();
        hips.surface_index = 1;
        let marker_names_and_centers = [
            ("*lchest_l", [3.0, -2.0, 51.0]),
            ("*uchest_l", [3.0, -2.0, 55.0]),
            ("*lchest_r", [-3.0, -2.0, 51.0]),
            ("*uchest_r", [-3.0, -2.0, 55.0]),
            ("*hip_bl", [3.5, 3.0, 40.0]),
            ("*hip_br", [-3.5, 3.0, 40.0]),
        ];
        let mut hierarchy = ["torso_test", "hips_test"].into_iter()
            .map(|name| GlmSurfaceHierarchy {
                name: name.into(), flags: 0, shader: String::new(),
                parent_index: -1, children: Vec::new(),
            })
            .collect::<Vec<_>>();
        let mut surfaces = vec![torso, hips];
        for (name, center) in marker_names_and_centers {
            let surface_index = hierarchy.len();
            hierarchy.push(GlmSurfaceHierarchy {
                name: name.into(), flags: 0, shader: String::new(),
                parent_index: -1, children: Vec::new(),
            });
            surfaces.push(GlmSurface {
                surface_index,
                vertices: vec![GlmVertex {
                    position: center, normal: [0.0, 1.0, 0.0],
                    weights: vec![GlmWeight { local_bone_index: 0, weight: 1.0 }],
                }],
                texcoords: vec![[0.0, 0.0]],
                triangles: Vec::new(),
                bone_references: vec![0],
            });
        }
        GlmModel {
            name: "models/players/raven/test.glm".into(),
            anim_name: source.anim_name,
            num_bones: source.num_bones,
            hierarchy,
            lods: vec![GlmLod { surfaces }],
        }
    }

    #[test]
    fn stock_jka_still_fits_from_raven_markers() {
        let gla = synthetic_source_gla();
        let glm = synthetic_raven_glm();
        let profile = JiggleProfile::auto_humanoid(&glm, &gla, None, 0.5)
            .unwrap().expect("Raven fixture should have four regions");
        assert_eq!(profile.region_count(), 4);
        assert!(profile.affects_surface(0, 0));
        assert!(profile.affects_surface(0, 1));
        assert!(!profile.affects_surface(0, 2)); // attachment marker
        let breast = profile.regions.iter().find(|r| r.name == "breast_left").unwrap();
        let glute = profile.regions.iter().find(|r| r.name == "glute_left").unwrap();
        assert!((breast.center[0] - 3.0).abs() < 0.001);
        assert!((breast.radius[0] - 3.54).abs() < 0.001);
        assert!((glute.center[0] - 2.975).abs() < 0.001);
        assert!((glute.radius[0] - 4.725).abs() < 0.001);
    }

    fn add_test_abdomen(glm: &mut GlmModel, bulge: f32, slope: f32) -> usize {
        use jka_assets::ghoul2::GlmWeight;
        // The larger anatomical window now includes the lower chest; keep a
        // sloping flat fixture planar there as well as over its abdomen.
        for surface in &mut glm.lods[0].surfaces {
            for vertex in &mut surface.vertices {
                if vertex.normal[1] < 0.0 && vertex.position[2] >= 49.0 {
                    vertex.position[1] -= slope * (vertex.position[2] - 39.0) / 10.0;
                }
            }
        }
        let body = &mut glm.lods[0].surfaces[0];
        let bone = body.bone_references.len();
        body.bone_references.push(1); // lower_lumbar
        let start = body.vertices.len();
        for row in 0..9 {
            let t = row as f32 / 8.0;
            for col in 0..9 {
                let x = col as f32 - 4.0;
                let dome = (std::f32::consts::PI * t).sin().powi(2) * (1.0 - (x / 5.0).powi(2));
                body.vertices.push(GlmVertex {
                    position: [x, -(4.0 + slope * t + bulge * dome), 39.0 + t * 10.0],
                    normal: [0.0, -1.0, 0.0],
                    weights: vec![GlmWeight {
                        local_bone_index: bone,
                        weight: 1.0,
                    }],
                });
                body.texcoords.push([col as f32 / 8.0, t]);
            }
        }
        for row in 0..8 {
            for col in 0..8 {
                let i = (start + row * 9 + col) as u32;
                body.triangles
                    .extend([[i, i + 1, i + 9], [i + 1, i + 10, i + 9]]);
            }
        }
        start
    }

    #[test]
    fn stomach_requires_broad_abdominal_fullness_for_raven_and_source() {
        let gla = synthetic_source_gla();
        for source in [false, true] {
            for (bulge, slope, expected) in [
                (0.0, 0.0, false),
                (0.0, 5.0, false),
                (0.3, 0.0, false),
                (3.0, 0.0, true),
                (3.0, 3.0, true),
            ] {
                let mut glm = if source {
                    synthetic_source_glm()
                } else {
                    synthetic_raven_glm()
                };
                let start = add_test_abdomen(&mut glm, bulge, slope);
                let profile = if source {
                    JiggleProfile::auto_source_humanoid(&glm, &gla, None, 0.5)
                } else {
                    JiggleProfile::auto_humanoid(&glm, &gla, None, 0.5)
                }
                .unwrap()
                .unwrap();
                let stomach = profile.regions.iter().position(|r| r.name == "stomach");
                assert_eq!(
                    stomach.is_some(),
                    expected,
                    "source={source} bulge={bulge} slope={slope}"
                );
                assert!(profile.gpu_supported());
                if let Some(index) = stomach {
                    assert_eq!(index, 4);
                    let (region, weight) = profile.gpu_vertex_binding(0, 0, start + 40);
                    assert_eq!(region, index as u32);
                    assert!(weight > 0.1);
                    assert_eq!(
                        profile.gpu_offsets(&[[1.0; 3]; 5], JiggleTuning::default())[index],
                        [1.0, 1.0, 1.0, 0.0]
                    );
                    assert_eq!(profile.gpu_vertex_binding(0, 0, start).1, 0.0); // open edge pinned
                }
            }
        }
    }

    #[test]
    fn sparse_belly_rows_need_no_vertices_at_skeleton_band_edges() {
        use jka_assets::ghoul2::GlmWeight;
        let gla = synthetic_source_gla();
        let mut glm = synthetic_raven_glm();
        let body = &mut glm.lods[0].surfaces[0];
        let bone = body.bone_references.len();
        body.bone_references.push(1);
        let start = body.vertices.len();
        for row in 0..4 {
            let t = row as f32 / 3.0;
            for x in [-4.0f32, -2.0, 2.0, 4.0] {
                let bulge = 3.0 * (std::f32::consts::PI * t).sin().powi(2) * (1.0 - (x / 5.0).powi(2));
                body.vertices.push(GlmVertex {
                    position: [x, -4.0 - bulge, 41.5 + t * 10.0],
                    normal: [0.0, -1.0, 0.0],
                    weights: vec![GlmWeight {
                        local_bone_index: bone,
                        weight: 1.0,
                    }],
                });
                body.texcoords.push([0.0; 2]);
            }
        }
        for row in 0..3 {
            for col in 0..3 {
                let i = (start + row * 4 + col) as u32;
                body.triangles
                    .extend([[i, i + 1, i + 4], [i + 1, i + 5, i + 4]]);
            }
        }
        let profile = JiggleProfile::auto_humanoid(&glm, &gla, None, 0.5)
            .unwrap()
            .unwrap();
        let stomach = profile
            .regions
            .iter()
            .position(|r| r.name == "stomach")
            .expect("sparse belly should fit");
        assert!(profile.gpu_supported());
        let (index, weight) = profile.gpu_vertex_binding(0, 0, start + 9);
        assert_eq!(index as usize, stomach);
        assert!(
            weight > 0.3,
            "upper belly should have visible motion: {weight}"
        );
    }

    #[test]
    fn refined_belly_preserves_chest_below_thoracic_pivot() {
        let gla = synthetic_source_gla();
        let mut glm = synthetic_raven_glm();
        // Kyle's chest rows lie below the thoracic joint. The lower edge
        // of the chest search window also contains the upper abdomen.
        for surface in &mut glm.lods[0].surfaces {
            let name = &glm.hierarchy[surface.surface_index].name;
            for vertex in &mut surface.vertices {
                if name.starts_with("*lchest") {
                    vertex.position[2] = 47.35;
                } else if name.starts_with("*uchest") {
                    vertex.position[2] = 51.5;
                } else if vertex.normal[1] < 0.0 {
                    vertex.position[2] -= 2.5;
                }
            }
        }
        let original = JiggleProfile::auto_humanoid(&glm, &gla, None, 0.5).unwrap().unwrap();
        let chest = original.size_landmarks(&glm, &gla, None, |_| true).breast.unwrap();
        let counts: Vec<_> = glm.lods[0].surfaces.iter().map(|s| s.vertices.len()).collect();
        let start = add_test_abdomen(&mut glm, 3.0, 0.0);
        let profile = JiggleProfile::auto_refined_humanoid(&glm, &gla, None, 0.7, &counts).unwrap().unwrap();
        assert_eq!(profile.size_landmarks(&glm, &gla, None, |_| true).breast, Some(chest));
        assert!(profile.gpu_supported());
        for (vertex, expected) in [(5, "breast_left"), (21, "breast_right"), (start + 40, "stomach")] {
            let (region, weight) = profile.gpu_vertex_binding(0, 0, vertex);
            assert!(weight > 0.0);
            assert_eq!(profile.regions[region as usize].name, expected);
        }
    }

    #[test]
    fn stomach_motion_crosses_uv_and_material_seams_without_changing_breast_shape() {
        let gla = synthetic_source_gla();
        let mut glm = synthetic_raven_glm();
        let baseline = JiggleProfile::auto_humanoid(&glm, &gla, None, 0.5)
            .unwrap()
            .unwrap();
        add_test_abdomen(&mut glm, 3.0, 0.0);
        let original = glm.lods[0].surfaces[0].clone();
        let mut lower = original.clone();
        lower.vertices.clear();
        lower.texcoords.clear();
        lower.triangles.clear();
        let mut upper = lower.clone();
        upper.surface_index = glm.hierarchy.len();
        let mut hierarchy = glm.hierarchy[0].clone();
        hierarchy.name = "torso_material_seam".into();
        glm.hierarchy.push(hierarchy);
        // Separate every triangle's vertices, then split across two materials.
        for triangle in &original.triangles {
            let mean_z = triangle
                .iter()
                .map(|&i| original.vertices[i as usize].position[2])
                .sum::<f32>()
                / 3.0;
            let out = if mean_z > 44.0 {
                &mut upper
            } else {
                &mut lower
            };
            let first = out.vertices.len() as u32;
            for &index in triangle {
                out.vertices.push(original.vertices[index as usize].clone());
                out.texcoords.push(original.texcoords[index as usize]);
            }
            out.triangles.push([first, first + 1, first + 2]);
        }
        glm.lods[0].surfaces[0] = lower;
        glm.lods[0].surfaces.push(upper);
        let profile = JiggleProfile::auto_humanoid(&glm, &gla, None, 0.5)
            .unwrap()
            .unwrap();
        let stomach = profile
            .regions
            .iter()
            .position(|r| r.name == "stomach")
            .unwrap();
        let mut seam_weights = Vec::new();
        for surface in &glm.lods[0].surfaces {
            for (i, v) in surface.vertices.iter().enumerate() {
                if v.position[0] == 0.0 && v.position[2] == 44.0 {
                    let (region, weight) = profile.gpu_vertex_binding(0, surface.surface_index, i);
                    assert_eq!(region as usize, stomach);
                    seam_weights.push(weight);
                }
            }
        }
        assert!(seam_weights.len() > 2);
        assert!(seam_weights.iter().all(|w| *w > 0.5));
        for breast in baseline
            .regions
            .iter()
            .filter(|r| r.name.contains("breast"))
        {
            let fitted = profile
                .regions
                .iter()
                .find(|r| r.name == breast.name)
                .unwrap();
            assert_eq!(fitted.center, breast.center);
            assert_eq!(fitted.radius, breast.radius);
        }
    }

    #[test]
    fn stomach_fit_tracks_shaped_raven_and_source_pivots() {
        let gla = synthetic_source_gla();
        for source in [false, true] {
            let mut glm = if source {
                synthetic_source_glm()
            } else {
                synthetic_raven_glm()
            };
            add_test_abdomen(&mut glm, 3.0, 0.0);
            for surface in &mut glm.lods[0].surfaces {
                for vertex in &mut surface.vertices {
                    vertex.position[2] += 20.0;
                }
            }
            let pivots = gla
                .skeleton
                .iter()
                .map(|bone| [0.0, 0.0, bone.base_pose[2][3] + 20.0])
                .collect::<Vec<_>>();
            let profile = if source {
                JiggleProfile::auto_source_humanoid(&glm, &gla, Some(&pivots), 0.5)
            } else {
                JiggleProfile::auto_humanoid(&glm, &gla, Some(&pivots), 0.5)
            }
            .unwrap()
            .unwrap();
            let stomach = profile
                .regions
                .iter()
                .find(|region| region.name == "stomach")
                .unwrap();
            assert!((stomach.center[2] - 66.0).abs() < 0.001);
            assert!(profile.gpu_supported());
        }
    }

    #[test]
    fn stomach_rejects_back_unrelated_skin_and_isolated_protrusions() {
        let gla = synthetic_source_gla();
        for rejection in 0..3 {
            let mut glm = synthetic_source_glm();
            let start = add_test_abdomen(&mut glm, 3.0, 0.0);
            let body = &mut glm.lods[0].surfaces[0];
            body.bone_references.push(10); // unrelated head/appendage
            for (i, vertex) in body.vertices[start..].iter_mut().enumerate() {
                match rejection {
                    0 => vertex.normal = [0.0, 1.0, 0.0],
                    1 => vertex.weights[0].local_bone_index = 3,
                    _ if i != 40 => vertex.position[1] = -4.0,
                    _ => vertex.position[1] = -15.0,
                }
            }
            let profile = JiggleProfile::auto_source_humanoid(&glm, &gla, None, 0.5)
                .unwrap()
                .unwrap();
            assert!(!profile.regions.iter().any(|r| r.name == "stomach"));
        }
    }

    #[test]
    fn stomach_kawaii_respond_to_acceleration_and_pack_cpu_gpu_equally() {
        let gla = synthetic_source_gla();
        let mut glm = synthetic_source_glm();
        let start = add_test_abdomen(&mut glm, 3.0, 0.0);
        let profile = JiggleProfile::auto_source_humanoid(&glm, &gla, None, 0.5)
            .unwrap()
            .unwrap();
        let identity = [
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
        ];
        let pose = vec![identity; gla.skeleton.len()];
        let axis = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        {
            let tuning = JiggleTuning { stomach_amount: 1.25, stomach_softness: 0.6, ..Default::default() };
            let mut system = JiggleSystem::default();
            system.set_config(true, 60, 4, tuning);
            for (time, x) in [(0, 0.0), (17, 0.0), (34, 1.0)] {
                system.simulate_snapshot(1, "belly", &profile, &pose, axis, [x, 0.0, 0.0], time, Gait::default());
            }
            let snapshot =
                system.simulate_snapshot(1, "belly", &profile, &pose, axis, [3.0, 0.0, 0.0], 51, Gait::default());
            assert!(length(snapshot.offsets[4]) > 0.001);
            assert!(snapshot.offsets.iter().flatten().all(|v| v.is_finite()));
            let surface = &glm.lods[0].surfaces[0];
            let mut skinned = jka_assets::ghoul2::skin_glm_surface(surface, &pose).unwrap();
            let original = skinned.vertices[start + 40].position;
            profile.deform_surface(0, 0, &snapshot.offsets, tuning, &mut skinned);
            let (region, weight) = profile.gpu_vertex_binding(0, 0, start + 40);
            let packed = profile.gpu_offsets(&snapshot.offsets, tuning);
            let expected = add(
                original,
                mul(
                    [
                        packed[region as usize][0],
                        packed[region as usize][1],
                        packed[region as usize][2],
                    ],
                    weight,
                ),
            );
            assert!(distance(skinned.vertices[start + 40].position, expected) < 0.00001);
        }
    }

    #[test]
    fn source_and_raven_share_anatomical_motion_parameters() {
        let gla = synthetic_source_gla();
        let raven = JiggleProfile::auto_humanoid(&synthetic_raven_glm(), &gla, None, 0.5)
            .unwrap().unwrap();
        let source = JiggleProfile::auto_source_humanoid(&synthetic_source_glm(), &gla, None, 0.5)
            .unwrap().unwrap();
        for source_region in &source.regions {
            let stock = raven.regions.iter()
                .find(|r| r.name == source_region.name).unwrap();
            assert_eq!(source_region.response, stock.response);
            assert_eq!(source_region.stiffness, stock.stiffness);
            assert_eq!(source_region.damping, stock.damping);
            assert_eq!(source_region.max_offset, stock.max_offset);
            assert_eq!(source_region.strength, stock.strength);
        }
    }

    #[test]
    fn source_jiggle_uses_geometry_not_raven_surface_names() {
        let gla = synthetic_source_gla();
        let glm = synthetic_source_glm();
        assert!(JiggleProfile::auto_humanoid(&glm, &gla, None, 0.5).unwrap().is_none());
        let profile = JiggleProfile::auto_source_humanoid(&glm, &gla, None, 0.5)
            .expect("Source profile compilation")
            .expect("Source profile should detect weighted torso and hips");
        assert_eq!(profile.region_count(), 4);
        assert!(profile.gpu_supported());
        assert!(profile.affects_surface(0, 0));
        assert!(!profile.affects_surface(0, 1));
        for start in [0, 16, 32, 48] {
            let (region, weight) = profile.gpu_vertex_binding(0, 0, start + 5);
            assert!(region < 4 && weight > 0.01,
                "Source body quadrant {start} should receive jiggle, got {region} {weight}");
        }
        assert_eq!(profile.gpu_vertex_binding(0, 1, 0).1, 0.0);
    }

    #[test]
    fn size_shares_reject_unrelated_bones_in_a_shared_body_mesh() {
        let gla = synthetic_source_gla();
        let source = JiggleProfile::auto_source_humanoid(&synthetic_source_glm(), &gla, None, 0.5)
            .unwrap().unwrap();
        let stock = JiggleProfile::auto_humanoid(&synthetic_raven_glm(), &gla, None, 0.5)
            .unwrap().unwrap();
        for profile in [source, stock] {
            // Pelvis (0) and thoracic (3) share one mesh with unrelated
            // vertices (10 stands in for a hand bone).
            assert_eq!(profile.size_shares([(0, 1.0)].into_iter()), (0.0, 1.0));
            assert_eq!(profile.size_shares([(3, 1.0)].into_iter()), (1.0, 0.0));
            assert_eq!(profile.size_shares([(10, 1.0)].into_iter()), (0.0, 0.0));
            // A partial hip influence fades instead of splitting the surface.
            let (_, midway) = profile.size_shares([(0, 0.24), (10, 0.76)].into_iter());
            assert!(midway > 0.0 && midway < 1.0);
        }
    }

    #[test]
    fn body_fat_softens_a_flat_stomach_and_a_lean_body_keeps_it_still() {
        let gla = synthetic_source_gla();
        let stomach = |bulge: f32, body_fat: f32| {
            let mut glm = synthetic_raven_glm();
            add_test_abdomen(&mut glm, bulge, 0.0);
            JiggleProfile::auto_humanoid(&glm, &gla, None, body_fat).unwrap().unwrap()
                .regions.iter().find(|region| region.name == "stomach").map(|region| region.strength)
        };
        assert_eq!(stomach(0.0, 0.5), None);
        assert_eq!(stomach(0.0, 1.0), Some(1.0));
        assert!((stomach(0.0, 0.75).unwrap() - 0.5).abs() < 0.001);
        assert_eq!(stomach(3.0, 0.0), None);
        assert!(stomach(3.0, 0.25).unwrap() < stomach(3.0, 0.5).unwrap());
    }

    #[test]
    fn middle_looseness_keeps_the_natural_response() {
        assert_eq!(looseness_response(0.5), (1.0, 1.0, 1.0));
        let (tight, loose) = (looseness_response(0.0), looseness_response(1.0));
        assert!(tight.0 > 1.0 && tight.1 > 1.0 && tight.2 < 1.0);
        assert!(loose.0 < 1.0 && loose.1 < 1.0 && loose.2 > 1.0);
    }

    #[test]
    fn source_jiggle_rebased_pivots_are_used_for_anatomical_search() {
        let gla = synthetic_source_gla();
        let mut glm = synthetic_source_glm();
        // A taller Source rest skeleton, expressed in its own converted GLM
        // coordinates. Without pivots the model's tissue is outside the GLA
        // chest/hip windows; with pivots it has valid search windows.
        for surface in &mut glm.lods[0].surfaces {
            for vertex in &mut surface.vertices {
                vertex.position[2] += 20.0;
            }
        }
        assert!(JiggleProfile::auto_source_humanoid(&glm, &gla, None, 0.5).unwrap().is_none());
        let pivots = gla.skeleton.iter().map(|bone| {
            [bone.base_pose[0][3], bone.base_pose[1][3], bone.base_pose[2][3] + 20.0]
        }).collect::<Vec<_>>();
        let profile = JiggleProfile::auto_source_humanoid(&glm, &gla, Some(&pivots), 0.5)
            .unwrap().expect("native pivots must track shifted anatomy");
        assert_eq!(profile.region_count(), 4);
    }

    #[test]
    fn worker_snapshot_contains_raw_offset_at_actual_solve_time() {
        let profile = JiggleProfile::worker_test_profile();
        let pose = [[[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0]]];
        let axis = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        let mut solver = JiggleSystem::default();
        solver.set_config(true, 60, 4, JiggleTuning::default());
        solver.simulate_snapshot(7, "jan", &profile, &pose, axis, [0.0; 3], 0, Gait::default());
        // No fixed step will run at 8ms. A presentation interpolation inside
        // the solver would incorrectly blend this known offset toward rest.
        solver.entities.get_mut(&(7, "jan".into())).unwrap().regions[0].offset = [2.0, 0.0, 0.0];
        let snapshot = solver.simulate_snapshot(7, "jan", &profile, &pose, axis, [0.0; 3], 8, Gait::default());
        assert_eq!(snapshot.offsets, vec![[2.0, 0.0, 0.0]]);
        assert!(snapshot.time_ms.abs() < 0.00001);
    }

    #[test]
    fn a_raised_arm_lifts_its_own_breast_and_a_hanging_or_tilted_one_does_not() {
        let arm = ArmPull { chest_bone: 0, upper_arm_bone: 1, bind_direction: [0.0, 0.0, -2.0] };
        let identity = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0]];
        let flipped = [[1.0, 0.0, 0.0, 0.0], [0.0, -1.0, 0.0, 0.0], [0.0, 0.0, -1.0, 0.0]];
        let sideways = [[0.0, 0.0, -1.0, 0.0], [0.0, 1.0, 0.0, 0.0], [1.0, 0.0, 0.0, 0.0]];
        let pull = |pose: [Matrix3x4; 2], side| arm.evaluate(side, &pose).unwrap();
        assert_eq!(pull([identity, identity], RegionSide::PositiveX), ([0.0; 3], 0.0));
        assert_eq!(pull([flipped, flipped], RegionSide::PositiveX).1, 0.0);
        assert_eq!(pull([identity, flipped], RegionSide::PositiveX), ([0.0, 0.0, ARM_PULL[1]], 1.0));
        // Straight out to +X: outward for the left side, across the body for the right.
        let (shift, raised) = pull([identity, sideways], RegionSide::PositiveX);
        assert!(raised > 0.0 && raised < 1.0 && shift[0] > 0.0);
        assert_eq!(pull([identity, sideways], RegionSide::NegativeX).0[0], 0.0);
        assert!(arm.evaluate(RegionSide::PositiveX, &[identity]).is_none());
    }

    #[test]
    fn a_landing_kicks_its_own_side_once_at_each_rate() {
        let gait = Gait { left: Some(Footfall { time_ms: 100, heavy: true }), right: None };
        for hz in [30.0_f32, 60.0, 120.0, 240.0] {
            let dt = 1.0 / hz;
            let total = |side| (1..=hz as usize)
                .map(|step| gait.kick(side, step as f64 * 1000.0 / f64::from(hz), dt) / dt)
                .sum::<f32>();
            assert!((total(RegionSide::PositiveX) - FOOTFALL_KICK[1] * 60.0).abs() < 0.01);
            assert_eq!(total(RegionSide::NegativeX), 0.0);
            assert_eq!(total(RegionSide::Center), 0.0);
        }
    }

    #[test]
    fn the_leg_that_landed_last_carries_the_body_until_the_other_does() {
        let step = |time_ms| Some(Footfall { time_ms, heavy: false });
        let gait = Gait { left: step(0), right: step(400) };
        let load = |time| (gait.load(RegionSide::PositiveX, time), gait.load(RegionSide::NegativeX, time));
        assert_eq!(load(0.0), (0.0, 0.0));
        assert_eq!(load(300.0), (1.0, 0.0));
        assert_eq!(load(550.0), (0.0, 1.0));
        // Standing still relaxes both.
        assert_eq!(load(1300.0), (0.0, 0.0));
        assert_eq!(Gait::default().load(RegionSide::PositiveX, 300.0), 0.0);
    }

    #[test]
    fn locomotion_impulse_cap_bounds_step_rise_and_stop_at_each_rate() {
        for hz in [30.0, 60.0, 120.0, 240.0] {
            let dt = 1.0 / hz;
            let rise = locomotion_kick([0.0, 0.0, 18.0], [0.0; 3], 1.0, 0.75, dt);
            let stop = locomotion_kick([0.0; 3], [0.0, 0.0, 18.0], 1.0, 0.75, dt);
            assert!((length(rise) / dt - 0.75 * 60.0).abs() < 0.001);
            assert_eq!(stop, mul(rise, -1.0));
            assert_eq!(
                locomotion_kick([0.0, 0.0, 18.0], [0.0; 3], 1.0, 0.0, dt),
                [0.0; 3]
            );
        }
    }

    #[test]
    fn locomotion_impulse_cap_preserves_small_inputs_direction_and_steady_travel() {
        let dt = 1.0 / 60.0;
        assert_eq!(
            locomotion_kick([0.2, 0.0, 0.0], [0.0; 3], 1.0, 0.75, dt),
            [-0.2, 0.0, 0.0]
        );
        let steady = [320.0 * dt, 0.0, 0.0];
        assert_eq!(locomotion_kick(steady, steady, 1.0, 0.75, dt), [0.0; 3]);
        let diagonal = locomotion_kick([30.0, 40.0, 0.0], [0.0; 3], 1.0, 0.75, dt);
        assert!((diagonal[0] + 0.45).abs() < 0.00001);
        assert!((diagonal[1] + 0.6).abs() < 0.00001);
    }

    #[test]
    fn ellipsoid_side_split_is_stable() {
        assert!(region_side_matches(RegionSide::NegativeX, -0.1));
        assert!(!region_side_matches(RegionSide::NegativeX, 0.1));
        assert!(region_side_matches(RegionSide::PositiveX, 0.1));
        assert!(!region_side_matches(RegionSide::PositiveX, -0.1));
    }

    #[test]
    fn world_model_round_trip_for_identity_axis() {
        let axis = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        let point = [1.0, 2.0, 3.0];
        assert_eq!(model_to_jka_world(point, axis, [10.0, 20.0, 30.0]), [11.0, 22.0, 33.0]);
        assert_eq!(world_vector_to_model(point, axis), point);
    }
}
