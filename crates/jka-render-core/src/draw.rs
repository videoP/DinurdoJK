//! Shared vertex layouts, cloth submissions and render status values.
use bytemuck::{Pod, Zeroable};
use std::sync::Arc;

/// Visibility bake status sent from render worker to the native HUD and Relighting UI.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SunBakeStage {
    Off, Preparing, Tracing, Refining, SkyVisibility, Local, Parallel, Uploading, Composing, Ready, Fallback, Failed,
}
/// Report of the original BSP sunlight calibration, independent of the live
/// sun-lightmap bake and the user's saved manual removal multiplier.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BakedSunAutoStatus {
    /// The original authored-sun mask is being prepared or loaded from cache.
    Calibrating,
    /// No reliable multiplier was recovered (including unsupported lightmaps).
    Unavailable,
    /// Map-specific measured sunlight subtraction coefficient.
    Calibrated(f32),
    /// Cached contour-guided per-luxel removal is ready.
    ContourGuided,
}

/// Status of the explicit, CPU-only reverse shadow search (not AUTO strength).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BakedSunDirectionStatus {
    Idle,
    Searching,
    Found { azimuth: f32, elevation: f32, confidence: f32, using_detected: bool },
    Failed,
    Unavailable,
}

impl SunBakeStage {
    pub fn label(self) -> &'static str {
        match self {
            Self::Off => "Not running",
            Self::Preparing => "Preparing geometry",
            Self::Tracing => "Tracing static sun",
            Self::Refining => "Antialiasing shadow edges",
            Self::SkyVisibility => "Tracing sky visibility",
            Self::Local => "Baking map lights",
            Self::Parallel => "Parallel lighting (CPU + GPU)",
            Self::Uploading => "Uploading lightmaps",
            Self::Composing => "Compositing lighting",
            Self::Ready => "Ready",
            Self::Fallback => "Traced, but lightmap compositor unavailable",
            Self::Failed => "Bake failed (see console)",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DynamicModelAlphaMode {
    Opaque,
    Mask,
    Blend,
    /// Authored blended stage with explicit `depthWrite` (TaystJK GLS_DEPTHMASK_TRUE).
    /// Still uses SRC_ALPHA / ONE_MINUS_SRC_ALPHA, but seeds depth in the
    /// see-through pass before ordinary additive overlays.
    BlendDepthWrite,
    /// Depth-writing SRC_ALPHA/ONE_MINUS_SRC_ALPHA stage with unlit rgbGen
    /// (identity, wave, const). Same authored blend/depth as BlendDepthWrite,
    /// but skip dynamic entity lighting.
    BlendUnlitDepthWrite,
    /// Alpha-tested material plus OpenJK RF_FORCE_ENT_ALPHA semantics.
    MaskBlend,
    /// Authored GE128 coverage with source-alpha blending in stage order.
    StageMaskBlend,
    /// Unlit GL_ONE GL_ONE additive stage. Alpha does not scale source RGB.
    AdditiveOne,
    /// Unlit GL_SRC_ALPHA GL_ONE additive presentation primitive.
    Additive,
    /// Unlit GL_SRC_ALPHA GL_ONE_MINUS_SRC_ALPHA (FX smoke, sprites).
    BlendUnlit,
    /// GL_DST_COLOR GL_ZERO: multiplies what is already drawn (FX filters).
    Modulate,
    /// GL_DST_COLOR GL_ONE: source*destination + destination.
    DstColorAdd,
    /// GL_DST_COLOR GL_SRC_COLOR: JKA 2x modulation (2 * source * destination).
    Modulate2x,
    /// GL_ZERO GL_ONE_MINUS_SRC_COLOR.
    Darken,
    /// GL_ONE GL_ONE_MINUS_SRC_COLOR: original OpenJK screen composite.
    Screen,
    /// Promoted `q3map_material Glass`, sampled from the opaque scene capture.
    Glass,
    /// TaystJK RF_NODEPTH for Force Seeing level 2+. An additive overlay
    /// that passes regardless of world/player depth, without writing depth.
    SightShellNoDepth,
    /// Modern Force Protect (Web and Plasma) and Absorb shells share a premultiplied shader
    /// (models/djk_shared/force_protect.slang), with its state in the draw colour.
    ForceProtect,
}

impl DynamicModelAlphaMode {
    pub const COUNT: usize = 18;

    /// Dense index for per-alpha-mode pipeline tables and draw bitmasks.
    pub const fn index(self) -> usize {
        match self {
            Self::Opaque => 0,
            Self::Mask => 1,
            Self::Blend => 2,
            Self::MaskBlend => 3,
            Self::AdditiveOne => 4,
            Self::Additive => 5,
            Self::BlendUnlit => 6,
            Self::Modulate => 7,
            Self::DstColorAdd => 8,
            Self::Modulate2x => 9,
            Self::Darken => 10,
            Self::BlendDepthWrite => 11,
            Self::BlendUnlitDepthWrite => 12,
            Self::Glass => 13,
            Self::SightShellNoDepth => 14,
            Self::Screen => 15,
            Self::StageMaskBlend => 16,
            Self::ForceProtect => 17,
        }
    }
}

pub const DYNAMIC_MODEL_ALPHA_ORDER: [DynamicModelAlphaMode; DynamicModelAlphaMode::COUNT] = [
    DynamicModelAlphaMode::Opaque,
    DynamicModelAlphaMode::Mask,
    DynamicModelAlphaMode::BlendDepthWrite,
    DynamicModelAlphaMode::BlendUnlitDepthWrite,
    DynamicModelAlphaMode::MaskBlend,
    DynamicModelAlphaMode::Modulate,
    DynamicModelAlphaMode::DstColorAdd,
    DynamicModelAlphaMode::Modulate2x,
    DynamicModelAlphaMode::Darken,
    DynamicModelAlphaMode::Screen,
    DynamicModelAlphaMode::ForceProtect,
    DynamicModelAlphaMode::Blend,
    DynamicModelAlphaMode::Glass,
    DynamicModelAlphaMode::BlendUnlit,
    DynamicModelAlphaMode::AdditiveOne,
    DynamicModelAlphaMode::Additive,
    DynamicModelAlphaMode::StageMaskBlend,
    DynamicModelAlphaMode::SightShellNoDepth,
];

/// Dynamic surfaces come from two geometry backends: transient CPU meshes
/// (including FX such as saber blades) and GPU-skinned Ghoul2 meshes. The
/// depth-writing phase must finish across *both* backends before any blended
/// surface is submitted. Otherwise a CPU additive effect drawn first can be
/// overwritten later by an opaque GPU-skinned player even when the effect is
/// physically in front of the player.
#[inline]
pub fn dynamic_model_writes_depth(alpha_mode: DynamicModelAlphaMode) -> bool {
    matches!(
        alpha_mode,
        DynamicModelAlphaMode::Opaque
            | DynamicModelAlphaMode::Mask
            | DynamicModelAlphaMode::BlendDepthWrite
            | DynamicModelAlphaMode::BlendUnlitDepthWrite
    )
}

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct DynamicModelVertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub uv: [f32; 2],
    /// OpenJK refEntity shaderRGBA equivalent. Player presentation currently
    /// uses white RGB and the CG_CheckThirdPersonAlpha alpha channel.
    pub color: [f32; 4],
    /// OpenJK RF_DEPTHHACK: apply the legacy weapon depth-range semantics.
    /// `md3.wgsl` performs the reverse-Z equivalent clip-space remap.
    /// Positive: RF_DEPTHHACK. Negative: classic blob blend compatibility tag.
    pub depth_hack: f32,
    /// CPU/RT skinned per-vertex immersion, interpolated per fragment.
    pub water_wetness: f32,
    /// Zero disables foliage; [1,2) is the stable per-model wind variation tag.
    pub foliage_wind: f32,
}

/// `ghoul2_skin_compute.wgsl` materializes this vertex through a raw `array<u32>`
/// and so hard-codes the stride. Keep the two in step: a desync silently writes
/// every skinned vertex at the wrong offset and leaves the tail of each range
/// zeroed, i.e. collapsed onto the world origin.
pub const DYNAMIC_MODEL_VERTEX_WORDS: usize = 15;
const _: () = assert!(
    std::mem::size_of::<DynamicModelVertex>() == DYNAMIC_MODEL_VERTEX_WORDS * 4,
    "DynamicModelVertex changed size; update write_vertex in ghoul2_skin_compute.wgsl"
);

/// Bind-pose GLM vertex used by the optional GPU Ghoul2 skinning path. Bone
/// indices are GLA/global indices, resolved from the GLM surface-local table at
/// model registration time so the shader does no hierarchy indirection.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct Ghoul2GpuVertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub uv: [f32; 2],
    pub bone_indices: [u32; 4],
    pub weights: [f32; 4],
    pub weight_count: u32,
    /// Strongest post-skin soft-tissue region for this vertex; u32::MAX = none.
    pub jiggle_region: u32,
    pub jiggle_weight: f32,
    /// How fast `jiggle_weight` changes along the bind-pose surface
    /// (`set_jiggle_slope`; skinning tilts the normal with it), and in the top
    /// 5 bits how much a body fold darkens this vertex (`set_fold`).
    pub jiggle_slope: u32,
}

impl Ghoul2GpuVertex {
    const FOLD_SHIFT: u32 = 27;

    /// Three signed 9-bit lanes, each -1..1 weight per unit. Keeps the fold.
    pub fn set_jiggle_slope(&mut self, slope: [f32; 3]) {
        let fold = self.jiggle_slope >> Self::FOLD_SHIFT << Self::FOLD_SHIFT;
        self.jiggle_slope = slope.iter().enumerate().fold(fold, |packed, (lane, value)| {
            packed | ((((value.clamp(-1.0, 1.0) * 255.0).round() as i32 as u32) & 0x1ff) << (9 * lane))
        });
    }

    pub fn unpacked_jiggle_slope(&self) -> [f32; 3] {
        std::array::from_fn(|lane| ((self.jiggle_slope << (23 - 9 * lane)) as i32 >> 23) as f32 / 255.0)
    }

    /// How much of its surroundings a body fold hides from this vertex, 0..1. Keeps the slope.
    pub fn set_fold(&mut self, fold: f32) {
        let fold = (fold.clamp(0.0, 1.0) * 31.0).round() as u32;
        self.jiggle_slope = (self.jiggle_slope & ((1 << Self::FOLD_SHIFT) - 1)) | (fold << Self::FOLD_SHIFT);
    }

    pub fn fold(&self) -> f32 {
        (self.jiggle_slope >> Self::FOLD_SHIFT) as f32 / 31.0
    }

    /// Normal of a surface displaced by `offset` times a weight with this slope;
    /// `jiggle_tilt` in `skin_jiggle_offset.slang`. All in posed model space.
    pub fn jiggle_tilt(normal: [f32; 3], offset: [f32; 3], slope: [f32; 3]) -> [f32; 3] {
        let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        let lean = dot(offset, normal) / (1.0 + dot(offset, slope)).max(0.25);
        let tilted: [f32; 3] = std::array::from_fn(|i| normal[i] - slope[i] * lean);
        let length = dot(tilted, tilted).sqrt();
        if length > 0.0001 { tilted.map(|v| v / length) } else { normal }
    }
}

/// Storage-buffer-safe repack used only by the RT-on compute skinning path.
/// Keeping vec4-sized fields avoids WGSL storage-layout padding ambiguity while
/// the normal RT-off raster path keeps its original compact vertex unchanged.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct Ghoul2RtInputVertex {
    pub position_uv_x: [f32; 4],
    pub normal_uv_y: [f32; 4],
    pub bone_indices: [u32; 4],
    pub weights: [f32; 4],
    pub params: [u32; 4],
}

impl From<&Ghoul2GpuVertex> for Ghoul2RtInputVertex {
    fn from(vertex: &Ghoul2GpuVertex) -> Self {
        Self {
            position_uv_x: [
                vertex.position[0],
                vertex.position[1],
                vertex.position[2],
                vertex.uv[0],
            ],
            normal_uv_y: [
                vertex.normal[0],
                vertex.normal[1],
                vertex.normal[2],
                vertex.uv[1],
            ],
            bone_indices: vertex.bone_indices,
            weights: vertex.weights,
            params: [
                vertex.weight_count,
                vertex.jiggle_region,
                vertex.jiggle_weight.to_bits(),
                vertex.jiggle_slope,
            ],
        }
    }
}

/// One final CPU-evaluated Ghoul2 bone matrix. GPU mode intentionally keeps
/// animation, BG_G2PlayerAngles and bolt semantics on the CPU; only the GLM
/// vertex deformation moves to the vertex shader.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct Ghoul2GpuBone {
    pub row0: [f32; 4],
    pub row1: [f32; 4],
    pub row2: [f32; 4],
}

/// Native settings from Unified Solver's SolverManager / ClothGenerator.
/// Separate from Godot PBD stiffness and CPU bending stiffness.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UnifiedClothSettings {
    pub substeps: u32,
    pub compliance: f32,
    pub constraint_damping: f32,
    pub particle_radius: f32,
    pub self_collision: bool,
    pub particle_collision: bool,
    pub sor: f32,
    pub friction_static: f32,
    pub friction_kinetic: f32,
    pub max_depenetration_speed: f32,
}
impl UnifiedClothSettings {
    pub const DEFAULT: Self = Self {
        substeps: 30, compliance: 0.0, constraint_damping: 0.0,
        particle_radius: 0.1, self_collision: false, particle_collision: true, sor: 1.5,
        friction_static: 0.4, friction_kinetic: 0.2, max_depenetration_speed: 5.0,
    };
}
impl Default for UnifiedClothSettings {
    fn default() -> Self { Self::DEFAULT }
}

/// Parameters of the GPU cloth solver (port of gpu-cloth-sim's
/// `GPUClothSolver` exports), derived from the shared r_cloth* settings.
/// Units are the reference's: metres, seconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClothGpuTuning {
    pub solver: u8,
    pub unified: UnifiedClothSettings,
    pub hz: u32,
    /// Fixed ticks allowed per rendered frame before excess time is dropped.
    pub max_ticks: u32,
    pub solver_iterations: u32,
    pub substeps: u32,
    /// Fraction of a distance error corrected per iteration (reference `stiffness`).
    pub stiffness: f32,
    /// Exponential velocity damping rate, 1/s (r_clothDamping); the solver
    /// converts it to the reference's per-substep multiplier.
    pub damping: f32,
    pub max_speed: f32,
    /// r_clothAnimationInfluence: free fabric follows its sewn attachments at
    /// 0 and the full skeletal animation at 1.
    pub animation_influence: f32,
    pub gravity_strength: f32,
    pub inertia_scale: [f32; 3],
    pub wind_turbulence: f32,
    pub wind_frequency: f32,
}

/// Static, per-garment GPU cloth topology. Built once by cgame from the
/// stitched garment (welds, attachments) and shared by every player wearing
/// that model/LOD.
pub struct ClothGpuGarment {
    /// Unique identity; GPU buffers are cached by this key.
    pub key: Arc<str>,
    /// Every render vertex of every garment surface, surface after surface.
    pub render_vertices: Vec<Ghoul2GpuVertex>,
    /// Per garment surface: (first render vertex, render vertex count).
    pub surface_ranges: Vec<(u32, u32)>,
    /// Flat render vertex -> particle; `u32::MAX` = not simulated (skinned).
    pub render_to_particle: Vec<u32>,
    /// Welded render copies per particle (CSR): offsets has particles + 1 entries.
    pub member_offsets: Vec<u32>,
    pub member_list: Vec<u32>,
    /// gpu-cloth-sim cloth weight: 0 = skeleton-driven, 1 = fully simulated.
    /// Also the attachment freedom of the animated target.
    pub cloth_weights: Vec<f32>,
    /// Bind-pose particle positions in metres.
    pub bind_particles: Vec<[f32; 3]>,
    /// Attachment particles whose skin transforms drive free fabric.
    pub driver_particles: Vec<u32>,
    /// Per particle: up to three (driver, weight) attachments.
    pub attachment_drivers: Vec<Vec<(u32, f32)>>,
    /// Reference max_travel_distance (metres): the garment's runaway reach.
    pub max_travel: f32,
    /// Distance constraints (a, b, rest metres) in graph-colour order.
    pub constraints: Vec<(u32, u32, f32)>,
    /// (offset, count) of each colour group inside `constraints`.
    pub constraint_groups: Vec<(u32, u32)>,
    /// Particle triangles (GLM winding) for the face-normal pass.
    pub triangles: Vec<[u32; 3]>,
    /// Particle -> triangles adjacency (CSR, counts + offsets + list).
    pub vert_tri_counts: Vec<u32>,
    pub vert_tri_offsets: Vec<u32>,
    pub vert_tri_list: Vec<u32>,
}

impl ClothGpuGarment {
    pub fn particle_count(&self) -> usize {
        self.cloth_weights.len()
    }
}

/// gpu-cloth-sim collider in model-local metres: 4 vec4 per collider, the
/// layout `GPUClothCollider.pack_collider_data` writes.
pub type ClothGpuCollider = [[f32; 4]; 4];

/// One player's garment inputs for this frame.
pub struct ClothGpuFrame {
    pub entity_num: u16,
    pub garment: Arc<ClothGpuGarment>,
    /// Same final pose matrices GPU skinning uses (skeleton bone indexed).
    pub bones: Arc<Vec<Ghoul2GpuBone>>,
    pub colliders: Vec<ClothGpuCollider>,
    pub axis: [[f32; 3]; 3],
    pub origin: [f32; 3],
    /// Presentation clock (ms); drives the fixed-rate accumulator and gusts.
    pub time_ms: i32,
    /// Wind (metres/s^2 style vector of the reference `wind` export), JKA world axes.
    pub wind: [f32; 3],
    pub tuning: ClothGpuTuning,
}

/// One render surface of a GPU-simulated garment. Its vertices are written
/// by the cloth compute pass straight into the dynamic model vertex buffer.
#[derive(Clone)]
pub struct ClothGpuSurface {
    pub frame: Arc<ClothGpuFrame>,
    /// Index into `garment.surface_ranges`.
    pub surface: u32,
    pub color: [f32; 4],
    pub uv_xform: [f32; 4],
    pub uv_cross: [f32; 4],
    pub specular: Option<([f32; 3], [f32; 3])>,
}

impl ClothGpuSurface {
    pub fn vertex_count(&self) -> usize {
        self.frame
            .garment
            .surface_ranges
            .get(self.surface as usize)
            .map_or(0, |range| range.1 as usize)
    }
}

/// Atlas layers kept at most (about 2.8 MB each at 512x512 with mips, albedo + normal). The presenter sends at most
/// this many models per frame (the rest keep CPU quads), so a frame's atlases always fit and never force a rebuild
/// every frame.
pub const STATIC_IMPOSTOR_MAX_LAYERS: usize = 64;
/// The fish picked for a claim: its school's name, render units, and its length in metres.
#[derive(Clone, Copy, Debug)]
pub struct FishPick { pub id: u64, pub species: &'static str, pub point: [f32; 3], pub velocity: [f32; 3], pub length: f32 }

/// A nearby animal action. The sound presenter owns recording selection and gain.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MarineCue {
    Dolphin, Humpback, Orca, SpermWhale, CalfDive,
    Wake, Dash, Splash, Turtle, Octopus, SquidSpray, GiantSquid, WhaleSquid,
}

#[derive(Clone, Copy, Debug)]
pub struct MarineSound {
    pub cue: MarineCue,
    pub origin: [f32; 3], // JKA coordinates
    pub strength: f32,
}

/// Bitmask selecting which renderer submission families participate in r_showtris.
/// A zero mask disables wireframe rendering.
pub mod wireframe {
    pub const MAP: u32 = 1 << 0;
    pub const PLAYERS: u32 = 1 << 1;
    pub const ENTITIES: u32 = 1 << 2;
    pub const EFFECTS: u32 = 1 << 3;
    pub const GRASS: u32 = 1 << 4;
    pub const OCEAN: u32 = 1 << 5;
    pub const DEFORMATION: u32 = 1 << 6;
    pub const RIVER: u32 = 1 << 7;
    /// r_lavaPromotion mesh (the chunks drawn this frame, after WPO).
    pub const LAVA: u32 = 1 << 8;
    /// Procedural coral and sponge meshes, using their visible instance LODs.
    pub const REEF: u32 = 1 << 9;
    pub const FISH: u32 = 1 << 10;
    /// The grid that stands for deep snow around the player.
    pub const SNOW: u32 = 1 << 11;
    /// Mesh relief (r_relief 2) only, without the rest of the map.
    pub const RELIEF: u32 = 1 << 12;
    pub const ALL: u32 = MAP | PLAYERS | ENTITIES | EFFECTS | GRASS | OCEAN | DEFORMATION | RIVER | LAVA | REEF | FISH | SNOW | RELIEF;
}
