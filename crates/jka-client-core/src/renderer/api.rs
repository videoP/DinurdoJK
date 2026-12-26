//! Api.
use crate::renderer::{
    scene, ui, Arc, Camera, CloudRenderResolution, CloudType, ColorLutPreset, CullDebugMode,
    DlssMode, DlssModel, DofMode, DofQuality, Duration, DynamicLightsMode, DynamicShadowsMode,
    EntityAmbientLightingMode, FogMode, FootprintMode, Ghoul2BatchMode,
    Ghoul2SkinningMode, Hash, InputLatencySample, Instant, JumpShadeState, PathBuf, PhysicalSize,
    PlanarReflectionDebugMode, Pod, PreparedMap, PuddleQuality, PvsMode, RainIntensity,
    RayTracedRigidMeshKey, ReflectionQuality, SunVisibilityMode, SurfaceDeformationStamp,
    TextureData, TextureFilter, UiSnapshot, Vec3, ViewLatchMode, VsyncMode, Window, Zeroable,
};
use crate::renderer::{GrassDrawStats, ViewSampleMeasurement};
use crate::ui::GlowMode;
use crate::renderer::StudioLens;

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
}

impl DynamicModelAlphaMode {
    pub(in crate::renderer) const COUNT: usize = 17;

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
        }
    }
}

pub(in crate::renderer) const DYNAMIC_MODEL_ALPHA_ORDER: [DynamicModelAlphaMode; DynamicModelAlphaMode::COUNT] = [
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
pub(in crate::renderer) fn dynamic_model_writes_depth(alpha_mode: DynamicModelAlphaMode) -> bool {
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
pub(in crate::renderer) const DYNAMIC_MODEL_VERTEX_WORDS: usize = 15;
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
    /// How fast `jiggle_weight` changes along the bind-pose surface, packed by
    /// `pack_jiggle_slope`. Skinning tilts the normal with it.
    pub jiggle_slope: u32,
}

impl Ghoul2GpuVertex {
    /// Three signed 10-bit lanes, each -1..1 weight per unit.
    pub fn pack_jiggle_slope(slope: [f32; 3]) -> u32 {
        slope.iter().enumerate().fold(0, |packed, (lane, value)| {
            packed | ((((value.clamp(-1.0, 1.0) * 511.0).round() as i32 as u32) & 0x3ff) << (10 * lane))
        })
    }

    pub fn unpacked_jiggle_slope(&self) -> [f32; 3] {
        std::array::from_fn(|lane| ((self.jiggle_slope << (22 - 10 * lane)) as i32 >> 22) as f32 / 511.0)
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
pub(in crate::renderer) struct Ghoul2RtInputVertex {
    pub(in crate::renderer) position_uv_x: [f32; 4],
    pub(in crate::renderer) normal_uv_y: [f32; 4],
    pub(in crate::renderer) bone_indices: [u32; 4],
    pub(in crate::renderer) weights: [f32; 4],
    pub(in crate::renderer) params: [u32; 4],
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

/// A Source 1 `VertexLitGeneric` material's lighting extras: `$bumpmap` plus the
/// `$phong`/`$rimlight`/`$halflambert` block. Present only on surfaces built from
/// a VMT, which is what keeps every JKA model on the cheaper pipeline variant
/// that has no normal-map sample compiled into it at all.
///
/// The scalars are Valve's, already in the form `skin_ps20b.fxc` consumes them;
/// see `jka_client::cgame::player_presenter::source_vtf::VmtPhong`.
#[derive(Clone, Debug)]
pub struct SourceMaterialParams {
    /// Tangent-space normal map, decoded linear. `None` when the VMT declares
    /// phong but no `$bumpmap`: the surface then takes the same pipeline with a
    /// flat normal bound, so the phong still applies to the geometric normal.
    pub normal_map: Option<Arc<TextureData>>,
    /// `$phongboost`; 0 when the material has no `$phong`.
    pub phong_boost: f32,
    /// `$phongexponent`.
    pub phong_exponent: f32,
    /// `$phongfresnelranges`, packed as `((mid-min)*2, mid, (max-mid)*2)`.
    pub phong_fresnel: [f32; 3],
    /// `$rimlightboost`; 0 when the material has no `$rimlight`.
    pub rimlight_boost: f32,
    /// `$rimlightexponent`.
    pub rimlight_exponent: f32,
    /// `$halflambert`: the diffuse term becomes `(N.L * 0.5 + 0.5)^2`.
    pub half_lambert: bool,
    /// Also use the normal map, with a soft reflection, when the irradiance volume lights models. The older
    /// materials keep their geometric normal there.
    pub volume_bump: bool,
}

/// SkinGore UV damage map, kept per (entity, GLM mesh). The renderer
/// updates its dedicated 64x64 GPU mask in place on revision changes.
#[derive(Clone, Debug)]
pub struct Ghoul2SkinGore {
    pub key: Arc<str>,
    pub pixels: Arc<Vec<u8>>,
    pub revision: u64,
}

#[derive(Clone, Debug)]
pub struct CapsuleProxyMesh {
    pub key: Arc<str>,
    pub vertices: Arc<Vec<Ghoul2GpuVertex>>,
    pub indices: Arc<Vec<u32>>,
}
#[derive(Clone, Debug)]
pub struct CapsuleProxySource {
    // Complete visible authored geometry, independent of raster LOD.
    pub lowest: bool,
    pub meshes: Vec<CapsuleProxyMesh>,
}
/// `deformVertexes` steps of one GPU-skinned draw. Empty for ordinary surfaces.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ModelDeform {
    pub steps: jka_assets::shader::VertexDeforms,
    /// Shader time of the caller; `None` uses the renderer's frame time (cached static props).
    pub seconds: Option<f32>,
}

#[derive(Clone, Debug)]
pub struct Ghoul2GpuSkinning {
    pub capsule_proxy: Option<Arc<CapsuleProxySource>>,
    pub skin_gore: Option<Ghoul2SkinGore>,
    /// Also used by rigid MD3 instances routed through the GPU model path.
    pub foliage_wind: bool,
    /// Stable geometry cache key, e.g. `models/players/kyle/model.glm#lod0#surface3`.
    pub mesh_key: Arc<str>,
    pub vertices: Arc<Vec<Ghoul2GpuVertex>>,
    pub indices: Arc<Vec<u32>>,
    /// Shared across all surfaces belonging to one evaluated pose.
    pub bones: Arc<Vec<Ghoul2GpuBone>>,
    /// Index in `bones` of thermal vision's heat-source matrix (chest/head
    /// pivots; see `gpu_bones_with_heat_sources`). 0 = not a warm body.
    pub heat_bone: u32,
    /// JKA entity/model axis and origin. The shader converts the result to the
    /// renderer's [x,z,-y] coordinate convention after skinning.
    pub axis: [[f32; 3]; 3],
    pub origin: [f32; 3],
    pub color: [f32; 4],
    /// Texture-coordinate transform `uv * xy + zw`; [1, 1, 0, 0] is identity.
    pub uv_xform: [f32; 4],
    /// XY: off-diagonal UV coefficients. ZW: turbulence amplitude/phase.
    /// All zero on the ordinary fast path.
    pub uv_cross: [f32; 4],
    /// `alphaGen lightingSpecular`: JKA world-space (light, viewer) points. The
    /// shader multiplies the draw alpha by q3's `(R.V)^4` specular term.
    pub specular: Option<([f32; 3], [f32; 3])>,
    /// `deformVertexes` of the material, applied in model space after skinning.
    pub deform: ModelDeform,
    /// `tcGen environment` (e.g. `gfx/misc/personalshield`'s chrome stage):
    /// replaces `uv_xform`'s mapping of the base mesh UVs with q3's reflection-
    /// vector environment mapping (`RB_CalcEnvironmentTexCoords`).
    pub env_map: bool,
    /// Up to five model-space post-skin region offsets. Ordinary Ghoul2 draws
    /// keep these zero; jiggle vertices select one through `jiggle_region`.
    pub jiggle_offsets: [[f32; 4]; crate::cgame_shared::MAX_GPU_JIGGLE_REGIONS],
    /// Source 1 bump/phong material, if this surface came from a VMT. `None` for
    /// every JKA surface, and the renderer keys its pipeline choice off that.
    pub source_material: Option<SourceMaterialParams>,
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DynamicWireframeClass {
    Player,
    Entity,
    Effect,
}

impl DynamicWireframeClass {
    #[inline]
    pub(in crate::renderer) fn mask_bit(self) -> u32 {
        match self {
            Self::Player => ui::wireframe::PLAYERS,
            Self::Entity => ui::wireframe::ENTITIES,
            Self::Effect => ui::wireframe::EFFECTS,
        }
    }
}

#[derive(Clone)]
pub struct RayTracedRigidInstance {
    /// Stable asset identity shared by every instance of this MD3. The RT cache
    /// combines this with surface/frame so one object-space BLAS can be reused
    /// by any number of TLAS instances.
    pub(in crate::renderer) asset_key: Arc<str>,
    pub(in crate::renderer) model: Arc<jka_assets::md3::Model>,
    pub(in crate::renderer) surface_index: u32,
    pub(in crate::renderer) frame: u32,
    /// Object-space JKA MD3 -> renderer world-space affine transform, stored in
    /// wgpu/Vulkan TLAS row-major 3x4 form.
    pub(in crate::renderer) transform: [f32; 12],
}

impl RayTracedRigidInstance {
    pub fn md3(
        asset_key: Arc<str>,
        model: Arc<jka_assets::md3::Model>,
        surface_index: usize,
        frame: usize,
        axis: [[f32; 3]; 3],
        origin: [f32; 3],
        scale: f32,
    ) -> Self {
        // EntityPresenter's raster path computes:
        // render_position(origin + axis0*x + axis1*y + axis2*z).  Keep the
        // BLAS in native MD3/JKA object space and put that exact linear map in
        // the TLAS instance instead of rebuilding geometry for transform-only
        // motion.
        let c0 =
            scene::render_position([axis[0][0] * scale, axis[0][1] * scale, axis[0][2] * scale]);
        let c1 =
            scene::render_position([axis[1][0] * scale, axis[1][1] * scale, axis[1][2] * scale]);
        let c2 =
            scene::render_position([axis[2][0] * scale, axis[2][1] * scale, axis[2][2] * scale]);
        let translation = scene::render_position(origin);
        Self {
            asset_key,
            model,
            surface_index: u32::try_from(surface_index).unwrap_or(u32::MAX),
            frame: u32::try_from(frame).unwrap_or(u32::MAX),
            transform: [
                c0[0],
                c1[0],
                c2[0],
                translation[0],
                c0[1],
                c1[1],
                c2[1],
                translation[1],
                c0[2],
                c1[2],
                c2[2],
                translation[2],
            ],
        }
    }

    pub(in crate::renderer) fn mesh_key(&self, non_opaque: bool) -> RayTracedRigidMeshKey {
        RayTracedRigidMeshKey {
            asset_key: Arc::clone(&self.asset_key),
            surface_index: self.surface_index,
            frame: self.frame,
            non_opaque,
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct FxGpuSpriteInstance {
    /// Render-space center. W is padding for 16-byte instance attributes.
    pub origin: [f32; 4],
    /// Render-space half-extent vector after JKA billboard rotation.
    pub left: [f32; 4],
    /// Render-space half-extent vector after JKA billboard rotation.
    pub up: [f32; 4],
    /// Final per-stage shaderRGBA after rgbGen/alphaGen.
    pub color: [f32; 4],
}

#[derive(Clone)]
pub struct FxGpuSprites {
    pub instances: Arc<Vec<FxGpuSpriteInstance>>,
    /// Optional GPU-resident spark draw request. `instances` is the
    /// known-correct CPU-generated fallback used during lazy PSO compilation.
    pub resident: Option<FxGpuResidentSprites>,
    /// Instances are player blob-shadow requests, not billboards. The renderer
    /// clips the rendered floor into each request (`Renderer::build_blob_shadow_marks`,
    /// OpenJK R_MarkFragments) and draws the resulting polygons as one ordinary
    /// dynamic mesh. origin = center on the collision plane (w = shade), left/up =
    /// in-plane half axes of length `radius` (left.w = entity number).
    pub blob_shadow: bool,
    /// Separate red-ring material batch; only valid for blob-style floor marks.
    pub ground_marker: bool,
    /// Segmented 24-step bolt; vs_main expands each instance into a ribbon.
    pub lightning: bool,
    /// Joined grappling rope expanded by a separate lazily-created vertex shader.
    /// Deliberately does not use the Force Lightning compute path.
    pub rope: bool,
    /// Modern saber blades: origin = middle (w = opacity, negative for a black blade),
    /// left = half axis towards the tip (w = seed), up = corona radius (w = core radius).
    pub saber: bool,
}

/// One material-stage draw against stable resident slot IDs. Each surface
/// holds an Arc to the once-per-frame spawn delta; the backend applies it only
/// once, irrespective of the number of shader stages.
#[derive(Clone)]
pub struct FxGpuResidentSprites {
    pub frame: Arc<FxGpuResidentFrame>,
    /// Low 30 bits: resident slot; high bits: per-stage identityLight scale.
    pub slots: Arc<Vec<u32>>,
}

#[derive(Clone, Default)]
pub struct FxGpuResidentFrame {
    pub reset: bool,
    pub time_ms: i32,
    pub show_saber_impact: bool,
    /// New or reused slots only; every GPU record is uploaded once per birth.
    pub writes: Arc<Vec<(u32, crate::fx::gpu_sparks::GpuSparkGpuState)>>,
    /// The renderer publishes *actually compiled* resident alpha pipelines here.
    /// Never infer readiness from a requested compilation job. The shared mask
    /// is cleared on pipeline rebuild or on disabling GPU residency.
    pub ready_modes: Arc<std::sync::atomic::AtomicU16>,
}

/// Immutable bind-space triangles assigned to one dominant skinning bone.
/// Blended triangles are a rigid AO proxy, not a replacement for skinning.
/// Shared by all instances of this registered GLM mesh, built only for AO.
#[derive(Clone, Debug)]
pub struct GlmAoGroup {
    pub bone: u32,
    pub triangles: Arc<Vec<[[f32; 3]; 3]>>,
}

/// Independent AO metadata for either CPU or GPU Ghoul2 submission.
#[derive(Clone, Debug)]
pub struct GlmAoSource {
    pub mesh_key: Arc<str>,
    pub groups: Arc<Vec<GlmAoGroup>>,
    pub bones: Arc<Vec<Ghoul2GpuBone>>,
    pub axis: [[f32; 3]; 3],
    pub origin: [f32; 3],
}

/// Presentation provenance and the coordinate space of CPU geometry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum ModelGeometrySource {
    Md3,
    Ghoul2,
    Fx,
    BlobShadow,
    Other,
    /// Baked FX vertices use render axes relative to `lighting_origin`.
    TranslatedFx,
    /// Material animation can replace the vertex allocation every snapshot.
    AnimatedMd3,
    /// Also present in the prop buffer. Retained for order-sensitive compositing.
    BufferedMd3Additive,
}

#[derive(Clone)]
pub struct DynamicModelSurface {
    pub geometry_source: ModelGeometrySource,
    /// Authored `rgbGen lightingDiffuse`: request TaystJK entity lightgrid
    /// for this stage even when the generic ambient-mode shortcut is Off.
    pub authored_lighting: bool,
    /// RF_MINLIGHT: placed weapon/powerup pickups get the original's fixed
    /// blue-tinted ambient add in classic entity lighting.
    pub min_light: bool,
    /// Shared, immutable source-to-shader diagnostic for MD3 surfaces.
    /// Kept separate from runtime material state; cloning is an Arc increment.
    pub material_trace: Option<Arc<str>>,
    /// Presentation identity retained for diagnostics/culling work and dynamic
    /// RT BLAS ownership.
    pub entity_num: u16,
    pub wireframe_class: DynamicWireframeClass,
    /// False for conservative RT-only Ghoul2 casters that were rejected by the
    /// main-camera frustum. They still feed skinning/BLAS but never color/depth.
    pub raster_visible: bool,
    /// Only render into an authored mirror portal; never draw on the primary
    /// first-person camera. Mirrors reuse the predicted player's actual pose.
    pub portal_only: bool,
    pub vertices: Arc<Vec<DynamicModelVertex>>,
    pub indices: Arc<Vec<u32>>,
    /// JKA-space point used for classic BSP entity-lighting lookup. Effects and
    /// other deliberately-unlit transient geometry leave this unset.
    pub lighting_origin: Option<[f32; 3]>,
    /// Transform-only rigid source for hardware RT shadows or localized AO. This is
    /// deliberately absent for FX and deforming/Ghoul2 geometry.
    pub rt_rigid: Option<RayTracedRigidInstance>,
    /// Optional bone-relative AO field source; not used by RT shadows.
    pub ao_glm: Option<Arc<GlmAoSource>>,
    /// Stable deforming GLM surface identity. Present only while RT Shadows is
    /// active so CPU- and GPU-skinned Ghoul2 can share one dynamic BLAS path.
    pub rt_skinned_key: Option<Arc<str>>,
    /// Present only for r_ghoul2Skinning gpu. CPU geometry keeps this None.
    pub ghoul2_gpu: Option<Ghoul2GpuSkinning>,
    /// Instanced RT_SPRITE path used by r_fxGeometry gpu. Non-sprite EFX and
    /// the CPU reference modes leave this unset.
    pub fx_gpu_sprites: Option<FxGpuSprites>,
    /// GPU cloth (r_clothSolver 1): `vertices` stays empty; the cloth compute
    /// pass fills this surface's range of the dynamic vertex buffer.
    pub cloth_gpu: Option<ClothGpuSurface>,
    /// Exact JKA shader-stage `glow` marker. Synthetic/modern FX leave this false.
    pub authored_glow: bool,
    pub texture: Option<Arc<TextureData>>,
    pub alpha_mode: DynamicModelAlphaMode,
}

impl DynamicModelSurface {
    pub(in crate::renderer) fn vertex_translation(&self) -> Option<glam::Vec3> {
        if self.geometry_source == ModelGeometrySource::TranslatedFx {
            return self.lighting_origin.map(|origin| glam::Vec3::from_array(crate::scene::render_position(origin)));
        }
        None
    }

    pub fn vertex_count(&self) -> usize {
        if let Some(sprites) = self.fx_gpu_sprites.as_ref() {
            return sprites.instances.len().saturating_mul(4);
        }
        if let Some(cloth) = self.cloth_gpu.as_ref() {
            return cloth.vertex_count();
        }
        self.ghoul2_gpu
            .as_ref()
            .map_or(self.vertices.len(), |skin| skin.vertices.len())
    }

    pub fn index_count(&self) -> usize {
        if let Some(sprites) = self.fx_gpu_sprites.as_ref() {
            return sprites.instances.len().saturating_mul(6);
        }
        self.ghoul2_gpu
            .as_ref()
            .map_or(self.indices.len(), |skin| skin.indices.len())
    }

}

/// CGame's CG_Mover submission of an inline BSP model: R_AddRefEntityToScene
/// with `hModel = cgs.inlineDrawModel[modelindex]`, in JKA world space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InlineModelInstance {
    pub model: u32,
    pub origin: [f32; 3],
    /// AnglesToAxis(lerpAngles): forward, left, up.
    pub axis: [[f32; 3]; 3],
    /// TaystJK entityState_t.isPortalEnt: this *instance*, not its shared BSP
    /// model handle, is eligible for CG_DrawSkyBoxPortal's entity pass.
    pub is_portal_entity: bool,
}

impl InlineModelInstance {
    /// The compiled pose, used when no CGame snapshot owns the movers.
    pub(in crate::renderer) fn compiled(model: u32) -> Self {
        Self {
            model,
            origin: [0.0; 3],
            axis: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
            is_portal_entity: false,
        }
    }

    /// Render-space position of a compiled render-space point.
    pub(in crate::renderer) fn transform_point(&self, render: [f32; 3]) -> [f32; 3] {
        let local = scene::jka_position(render);
        let world = self.rotate(local);
        scene::render_position([
            world[0] + self.origin[0],
            world[1] + self.origin[1],
            world[2] + self.origin[2],
        ])
    }

    pub(in crate::renderer) fn transform_normal(&self, render: [f32; 3]) -> [f32; 3] {
        // Local editor instances may carry uniform scale in the axis vectors.
        // Normals must remain unit-length regardless of the placement scale.
        let rotated = scene::render_position(self.rotate(scene::jka_position(render)));
        let length_sq = rotated.iter().map(|value| value * value).sum::<f32>();
        if length_sq > 1.0e-20 {
            let inv = length_sq.sqrt().recip();
            rotated.map(|component| component * inv)
        } else {
            rotated
        }
    }

    pub fn rotate(&self, v: [f32; 3]) -> [f32; 3] {
        std::array::from_fn(|i| {
            self.axis[0][i] * v[0] + self.axis[1][i] * v[1] + self.axis[2][i] * v[2]
        })
    }

    /// Affine transform used by a TLAS instance whose BLAS vertices are the
    /// compiled inline-model `base` vertices in renderer space. Derive it from
    /// the same authoritative point transform used by raster movers so the two
    /// representations cannot drift on JKA<->render axis conversion.
    pub(in crate::renderer) fn rt_transform(&self) -> [f32; 12] {
        let p0 = self.transform_point([0.0, 0.0, 0.0]);
        let px = self.transform_point([1.0, 0.0, 0.0]);
        let py = self.transform_point([0.0, 1.0, 0.0]);
        let pz = self.transform_point([0.0, 0.0, 1.0]);
        let c0 = [px[0] - p0[0], px[1] - p0[1], px[2] - p0[2]];
        let c1 = [py[0] - p0[0], py[1] - p0[1], py[2] - p0[2]];
        let c2 = [pz[0] - p0[0], pz[1] - p0[1], pz[2] - p0[2]];
        [
            c0[0], c1[0], c2[0], p0[0], c0[1], c1[1], c2[1], p0[1], c0[2], c1[2], c2[2], p0[2],
        ]
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct ClientFramePerf {
    pub total_ms: f64,
    pub snapshot_ms: f64,
    pub audio_ms: f64,
    pub events_ms: f64,
    /// Side-effect-free event semantic preparation. Included in `events_ms`.
    pub event_prepare_ms: f64,
    pub event_worker_jobs: u32,
    pub event_worker_threads: u32,
    pub event_worker_parallel: bool,
    /// Uncached direct SFX codec work staged from event batches.
    pub event_sound_decode_ms: f64,
    pub event_sound_decode_jobs: u32,
    pub event_sound_decode_parallel: bool,
    pub entity_present_ms: f64,
    pub player_present_ms: f64,
    pub followed_player_ms: f64,
    pub fx_ms: f64,
    /// Main-thread frame send+wait, including queued FX worker commands.
    pub fx_worker_wait_ms: f64,
    /// Actual worker thread FX frame simulation/output work.
    pub fx_worker_update_ms: f64,
    pub fx_worker_ticks: u64,
    pub fx_worker_deferred: u64,
    pub fx_worker_age_ms: i32,
    pub fx_worker_in_flight: bool,
    pub fx_snapshot_clone_ms: f64,
    pub fx_tessellate_ms: f64,
    /// Isolated FX geometry build; fx_tessellate_ms also includes HUD prep.
    pub fx_geometry_ms: f64,
    pub fx_trail_draws: u32,
    pub fx_ghost_trail_draws: u32,
    pub fx_draws: u32,
    pub fx_sprites: u32,
    pub fx_oriented_quads: u32,
    pub fx_lines: u32,
    pub fx_quads: u32,
    pub fx_meshes: u32,
    pub fx_cylinders: u32,
    pub fx_render_surfaces: u32,
    pub fx_cpu_geom_surfaces: u32,
    pub fx_cpu_vertices: u64,
    pub fx_cpu_indices: u64,
    pub fx_gpu_sprite_batches: u32,
    pub fx_gpu_sprite_instances: u32,
    pub ghoul2_pose_ms: f64,
    pub ghoul2_motion_pose_ms: f64,
    pub ghoul2_skin_ms: f64,
    pub ghoul2_skinning_mode: Ghoul2SkinningMode,
    pub ghoul2_bolt_ms: f64,
    pub ghoul2_pose_evals: u32,
    pub ghoul2_motion_pose_evals: u32,
    pub ghoul2_bolt_queries: u32,
    pub ghoul2_surfaces: u32,
    pub ghoul2_vertices: u64,
    pub ghoul2_frustum_tests: u32,
    pub ghoul2_frustum_culled: u32,
    pub ghoul2_lod_counts: [u32; 4],
    pub dynamic_surfaces: u32,
    pub dynamic_vertices: u64,
    pub dynamic_indices: u64,
}

#[derive(Clone, Copy, Debug, Default)]
pub(in crate::renderer) struct LegacyDlightPerfStats {
    pub(in crate::renderer) transient_count: usize,
    pub(in crate::renderer) saber_sources: usize,
    pub(in crate::renderer) authored_fx_sources: usize,
    pub(in crate::renderer) promoted_fx_sources: usize,
    pub(in crate::renderer) saber_mark_sources: usize,
    pub(in crate::renderer) radius_sum: f64,
    pub(in crate::renderer) radius_max: f32,
    pub(in crate::renderer) surfaces_total: usize,
    pub(in crate::renderer) surfaces_eligible: usize,
    pub(in crate::renderer) surfaces_touched: usize,
    pub(in crate::renderer) candidate_pairs: u64,
    pub(in crate::renderer) saber_pairs: u64,
    pub(in crate::renderer) authored_fx_pairs: u64,
    pub(in crate::renderer) promoted_fx_pairs: u64,
    pub(in crate::renderer) saber_mark_pairs: u64,
    pub(in crate::renderer) max_candidates_per_surface: u32,
    pub(in crate::renderer) surface_buckets: [u32; 6],
    pub(in crate::renderer) max_surfaces_per_light: u32,
    pub(in crate::renderer) total_surfaces_per_light: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TransientLight {
    /// Diagnostic-only provenance copied from the CGame/FX submission.
    pub kind: crate::fx::system::FxLightKind,
    pub position: [f32; 3],
    pub color: [f32; 3],
    pub radius: f32,
    /// Physical emitter radius for stochastic hardware-RT soft shadows.
    /// This does not change raster attenuation/range.
    pub source_radius: f32,
    pub intensity: f32,
    /// Optional exponent for (1 - distance? / radius?) ^ exponent.
    pub radial_exponent: Option<f32>,
    /// Local projected-light cone. Direction is in renderer space.
    pub spot: Option<crate::fx::system::FxSpotLight>,
    pub segment: Option<[[f32; 3]; 2]>,
    pub blade_segments: Option<Arc<[crate::fx::system::FxLightSegment]>>,
}

impl TransientLight {
    /// Shared FX-to-renderer conversion for gameplay and menu scenes.
    pub fn from_fx(light: &crate::fx::system::FxLight) -> Option<Self> {
        if !light.radius.is_finite() || light.radius <= 0.0
            || !light.origin.iter().all(|value| value.is_finite())
            || !light.rgb.iter().all(|value| value.is_finite())
        {
            return None;
        }
        Some(Self {
            kind: light.kind,
            position: scene::render_position(light.origin),
            color: light.rgb.map(|value| value.max(0.0)),
            radius: light.radius,
            source_radius: light.source_radius.max(0.0),
            // OpenJK's FX primitive passes RGB plus radius to
            // RE_AddLightToScene; the renderer's point-light intensity
            // scale of 1.0 is the matching neutral source strength.
            intensity: 1.0,
            radial_exponent: None,
            spot: light.spot.map(|spot| crate::fx::system::FxSpotLight {
                direction: scene::render_position(spot.direction),
                ..spot
            }),
            segment: light.segment.map(|ends| ends.map(scene::render_position)),
            blade_segments: light.blade_segments.as_ref().map(|blades| {
                blades
                    .iter()
                    .map(|blade| crate::fx::system::FxLightSegment {
                        endpoints: blade.endpoints.map(scene::render_position),
                        ..*blade
                    })
                    .collect::<Vec<_>>()
                    .into()
            }),
        })
    }
}

/// A lit saber blade in renderer space. The blade is additive FX light that no
/// depth buffer knows about, so the cloud composite is told where it is and
/// keeps its own transmittance and radiance off those pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CloudForegroundBlade {
    pub start: [f32; 3],
    pub end: [f32; 3],
    pub radius: f32,
}

/// Most blades the cloud composite exempts. A saber has up to eight blades, and
/// the nearest ones win when a scene has more.
pub(in crate::renderer) const MAX_CLOUD_FOREGROUND_BLADES: usize = 8;

/// Team colour used by the spectator/demo through-wall outline pass.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpectatorHighlightTeam {
    Red,
    Blue,
    Yellow,
}

/// GPU-ready global illumination for Render Studio's isolated character stage.
/// None means the normal legacy/gameplay shading path, not zero lighting.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StudioSceneLighting {
    pub ambient: [f32;4], // rgb, intensity
    pub sun: [f32;4],     // rgb, intensity
    pub sun_direction: [f32;4], // vector toward sun in render coordinates
}

/// One player entity to outline for spectator/demo viewing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpectatorHighlight {
    pub entity_num: u16,
    pub team: SpectatorHighlightTeam,
}

/// Identity of an authored menu view, carried with its actual draw snapshot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrontendSceneToken {
    pub request_id: u64,
    pub generation: u64,
    pub viewport: [u32; 2],
    pub camera: [u32; 6],
}

/// Connection policy plus saved preferences. Applied at the actual frame
/// boundary after render commands, so menu/config/console paths cannot bypass it.
#[derive(Clone, Copy)]
pub struct VisibilityDebugPolicy {
    pub world_allowed: bool,
    pub wireframe_allowed: bool,
    pub wireframe_mask: u32,
    pub draw_inline_models: bool,
    pub draw_bsp_model_surfaces: bool,
    pub world_stage_probe: u8,
    pub competitive_ab: u32,
    pub debug_world_vertex_alpha_one: bool,
    pub draw_triggers: bool,
    pub draw_clip_brushes: bool,
    pub draw_slicks: bool,
    pub cull_debug: CullDebugMode,
}

#[derive(Clone)]
pub struct RenderSnapshot {
    pub scene_at: Instant,
    pub fishing_wave: Option<crate::ocean::FishingWaveRequest>,
    pub hitch_record: bool,
    pub visibility_debug: VisibilityDebugPolicy,
    pub window_focused: bool,
    pub window_hidden: bool,
    /// Only a remote live map may complete loading without a presented frame.
    pub background_world_ready_request: Option<u64>,
    pub frontend_scene: Option<FrontendSceneToken>,
    /// Presented JKA serverTime, absent outside a live/demo game session.
    pub weather_server_time_ms: Option<i32>,
    /// CGame screen tint time; None outside active gameplay/demo views.
    pub vanilla_water_tint_time_ms: Option<i32>,
    pub river_wake_debug_subject: Option<jka_river::river_ninja::WakeDebugSubject>,
    pub studio_lens: Option<StudioLens>,
    pub studio_environment: Option<StudioSceneLighting>,
    /// Independent Studio scenes. Never references the gameplay session/world.
    pub studio_scene: Option<Arc<StudioSceneFrame>>,
    pub model_frame_source: Option<crate::model_frame_log::FrameSource>,
    pub camera: Camera,
    /// Mapping from latest local-player input orientation to this render camera.
    pub view_latch: ViewLatchMode,
    /// Latest local input yaw/pitch in renderer radians. This is deliberately
    /// separate from `camera`: third-person camera rotation is derived output.
    pub input_view_rotation: Option<[f32; 2]>,
    /// Dynamic-crosshair world endpoint paired with the input orientation.
    /// High-rate subframe updates mirror this into `LatestViewState`.
    pub dynamic_crosshair_world: Option<[f32; 3]>,
    pub player_position: Option<Vec3>,
    /// The viewed player's eye (renderer space) and aim as renderer yaw/pitch radians
    /// (latest input when it is the local player). The Tidewater dive lamp rides on it
    /// only in third person (cg_thirdPerson / spectator mode); None in first person and outside gameplay.
    pub player_view: Option<([f32; 3], [f32; 2])>,
    /// The other living players' eyes and aims, in the same form as `player_view`: their Tidewater
    /// dive lamps. Empty outside gameplay.
    pub other_player_views: Arc<Vec<([f32; 3], [f32; 2])>>,
    /// Detached free-fly spectator (or free demo camera): no player body is in the water, so fish do not
    /// flee the camera and the Tidewater lens does not wet.
    pub free_spectator: bool,
    /// The server's `sv_serverid`. With the server time it decides where every fish is, so all clients agree.
    pub fish_seed: Option<u32>,
    /// Fish that are away from their schools for a fishing line, ours or another player's.
    pub fish_claims: Arc<Vec<crate::renderer::marine_fish::FishClaim>>,
    pub vanilla_wake_mode: u8,
    pub vanilla_wake_contacts: Arc<Vec<crate::ocean::interaction::VanillaWakeContact>>,
    pub ocean_actors: Arc<Vec<crate::ocean::interaction::ActorSample>>,
    pub grass_actors: Arc<Vec<crate::ocean::interaction::ActorSample>>,
    pub grass_impacts: Arc<Vec<crate::grass::interaction::GrassImpact>>,
    /// Recent weapon impacts, for `r_snowMelt`.
    pub snow_impacts: Arc<Vec<crate::weather::melt_impacts::MeltImpact>>,
    pub ninja_entities: Option<Arc<Vec<jka_river::river_ninja::ActorSample>>>,
    /// Current server snapshot portal-area mask. Set bits are areas closed off
    /// by areaportals/doors. `None` for solo/offline scenes with no snapshot.
    pub area_mask: Option<[u8; 32]>,
    pub dynamic_models: Arc<Vec<DynamicModelSurface>>,
    /// misc_model_static billboards for the instanced impostor pass (cgame/static_impostor.rs,
    /// renderer/models/static_impostors.rs). None outside gameplay and in Render Studio.
    pub static_impostors: Option<Arc<StaticImpostorFrame>>,
    /// Resident misc_model_static props (`r_staticMd3Buffer`), drawn in addition to `dynamic_models`.
    /// Present whenever `dynamic_models` is the game session's list.
    pub static_props: Option<Arc<StaticPropFrame>>,
    /// Per-player immersion history sampled on CGame snapshot transitions.
    pub player_water: Arc<std::collections::HashMap<u16, crate::water_wetness::WaterProfile>>,
    /// Players outlined through walls while spectating or watching demos.
    pub spectator_highlights: Arc<Vec<SpectatorHighlight>>,
    /// Short-lived RE_AddLightToScene-style sources submitted by CGame/FX.
    /// These stay separate from map-static lights so moving flashes do not
    /// churn the cached local-shadow selection.
    pub transient_lights: Arc<Vec<TransientLight>>,
    /// Authored CGame screen-space stages, in 640x480 virtual coordinates.
    pub screen_fx: Arc<Vec<crate::fx::draw::ScreenFxDraw>>,
    /// Lit saber blades the volumetric clouds must not composite over.
    pub cloud_foreground: Arc<Vec<CloudForegroundBlade>>,
    /// `None`: no CGame owns the scene (solo/offline), so inline models keep
    /// their compiled pose. `Some`: exactly the movers in the current
    /// snapshot are drawn, as OpenJK only draws bmodels CGame submits.
    pub inline_models: Option<Arc<Vec<InlineModelInstance>>>,
    /// Optional second spectator camera for an auxiliary native surface. It
    /// references only data already present in this snapshot; the renderer does
    /// not perform a second visibility discovery from that camera.
    pub companion_scene: Option<CompanionSceneView>,
    pub dof_focus_target: f32,
    pub input_latency: Option<InputLatencySample>,
    pub client_perf: ClientFramePerf,
    /// Small Copy-only HUD state that changes with simulation/input. This rides
    /// the existing latest-snapshot mailbox instead of the retained UI command
    /// queue, so high-rate HUD updates never clone console/menu state.
    pub hud: Option<ui::HudState>,
    /// CG_DrawVehicleHud inputs: per-frame like `hud` (bars, flashes, timers).
    pub vehicle_hud: Option<ui::VehicleHudState>,
    pub movement_hud: ui::MovementHudState,
    /// World-space TaystJK player labels. Visibility is app-thread sampled;
    /// projection is render-thread late-latched every frame.
    pub player_names: Option<ui::UiWorldPlayerNames>,
    /// jaPRO SP-physics jump-height helper. `Off` costs nothing in the world shader.
    pub jump_shade: JumpShadeState,
    /// Active `EV_SCREENSHAKE`/`CGCam_Shake`; the render thread rolls a fresh
    /// offset each frame so it composes with the late-latched view.
    pub camera_shake: Option<crate::camera::CameraShake>,
    pub ninja_blood: Option<crate::ninja_blood::BloodScene>,
    pub saber_melt: Option<Arc<crate::saber_melt::MeltScene>>,
    pub ninja_fire: Option<crate::ninja_fire_debug::FireScene>,
}

/// One model's impostor bake (`crate::impostor`, spherical grid): albedo (sRGB, a = coverage) and normal + depth
/// atlases of the same size and mip count. `key` is the bake's content hash.
pub struct StaticImpostorAtlas {
    pub key: u64,
    pub albedo: Arc<crate::materials::TextureData>,
    /// RGBA8 levels packed like `albedo.rgba`: rgb = model-space normal * 0.5 + 0.5, a = depth toward the eye.
    pub normal: Arc<[u8]>,
    /// `crate::impostor::outlines` of the bake: the impostor pass's fitted cards.
    pub outline: Arc<[[f32; 4]]>,
}

/// One billboard placement. Model space is renderer space (Y up) as baked.
#[derive(Clone, Copy)]
pub struct StaticImpostorInstance {
    /// Index into the frame's `atlases`.
    pub atlas: u32,
    /// The bake centre in world (renderer) space.
    pub centre: [f32; 3],
    /// Bounding radius of the bake in model units.
    pub radius: f32,
    /// Model-to-world columns (renderer space): rotation times the placement scale.
    pub axes: [[f32; 3]; 3],
    /// JKA lighting origin (the placement origin), for the classic light grid like the prop's meshes.
    pub lighting_origin: [f32; 3],
    /// The prop's surfaces take authored (classic) lighting.
    pub authored_lighting: bool,
}

pub struct StaticImpostorFrame {
    pub atlases: Vec<Arc<StaticImpostorAtlas>>,
    pub instances: Vec<StaticImpostorInstance>,
    /// False while the presenter still drew these props as CPU quads (the pass not ready yet): the renderer then
    /// only prepares (pipelines, atlases) and draws nothing.
    pub draw: bool,
}

/// One `misc_model_static` surface the renderer keeps resident on the GPU.
pub struct StaticPropSurface {
    pub surface: DynamicModelSurface,
    /// 0 = full detail. Only orders the resident vertices, so one LOD is contiguous.
    pub lod: u8,
    /// Render-space bounds of the already placed vertices.
    pub bounds: ([f32; 3], [f32; 3]),
}

/// Resident static prop surfaces of a map (all LODs), opaque and masked before additive.
/// Replaced as a whole when the presenter rebuilds its props.
pub struct StaticPropSet {
    pub surfaces: Vec<StaticPropSurface>,
}

impl StaticPropSet {
    /// The presenter also checks for deferred material animation before admitting a draw.
    pub fn eligible(surface: &DynamicModelSurface) -> bool {
        matches!(surface.alpha_mode, DynamicModelAlphaMode::Opaque | DynamicModelAlphaMode::Mask
            | DynamicModelAlphaMode::AdditiveOne)
            && surface.geometry_source == ModelGeometrySource::Md3
            && surface.ghoul2_gpu.is_none()
            && surface.cloth_gpu.is_none()
            && surface.fx_gpu_sprites.is_none()
            && surface.raster_visible
            && !surface.portal_only
            && !surface.vertices.is_empty()
            && !surface.indices.is_empty()
            && surface.indices.len() % 3 == 0
    }

    pub fn new(surfaces: impl IntoIterator<Item = (DynamicModelSurface, u8)>) -> Self {
        Self {
            surfaces: surfaces.into_iter().map(|(surface, lod)| {
                let (min, max) = surface.vertices.iter().fold(
                    (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY)),
                    |(min, max), vertex| {
                        let position = Vec3::from_array(vertex.position);
                        (min.min(position), max.max(position))
                    },
                );
                StaticPropSurface { surface, lod, bounds: (min.to_array(), max.to_array()) }
            }).collect(),
        }
    }
}

/// The resident props this frame draws (`r_staticMd3Buffer`). The presenter hands out the same
/// Arc while nothing changed, so the renderer can skip all per-surface work.
pub struct StaticPropFrame {
    pub set: Arc<StaticPropSet>,
    /// Opaque/masked indices followed by fixed additive layers grouped by texture.
    pub visible: Vec<u32>,
    /// Additive layers also exist in dynamic_models, so only count the opaque prefix here.
    pub opaque_count: usize,
    pub vertices: u64,
    pub indices: u64,
}

impl StaticPropFrame {
    pub fn new(set: Arc<StaticPropSet>, visible: Vec<u32>) -> Self {
        let (mut vertices, mut indices) = (0, 0);
        let opaque_count = visible.partition_point(|&index|
            set.surfaces[index as usize].surface.alpha_mode != DynamicModelAlphaMode::AdditiveOne);
        for &index in &visible[..opaque_count] {
            let surface = &set.surfaces[index as usize].surface;
            vertices += surface.vertices.len() as u64;
            indices += surface.indices.len() as u64;
        }
        Self { set, visible, opaque_count, vertices, indices }
    }

    /// Supplement dynamic_models without visiting its additive layers twice.
    pub fn visible_surfaces(&self) -> impl Iterator<Item = &StaticPropSurface> {
        self.visible[..self.opaque_count].iter().map(|&index| &self.set.surfaces[index as usize])
    }

    /// The same frame as ordinary surfaces, for paths that need one plain list.
    pub fn expand(&self, others: &[DynamicModelSurface]) -> Vec<DynamicModelSurface> {
        self.visible_surfaces().map(|prop| prop.surface.clone()).chain(others.iter().cloned()).collect()
    }
}

#[derive(Clone)]
pub struct StudioSourceFrame {
    pub shot_camera: Camera,
    pub lens: StudioLens,
    pub environment: Option<StudioSceneLighting>,
    pub id: u64,
    pub revision: u64,
    pub camera: Camera,
    pub time: f32,
    pub player_position: Option<Vec3>,
    pub area_mask: Option<[u8;32]>,
    pub dynamic_models: Arc<Vec<DynamicModelSurface>>,
    pub inline_models: Arc<Vec<InlineModelInstance>>,
    pub lights: Arc<Vec<TransientLight>>,
    pub screen_fx: Arc<Vec<crate::fx::draw::ScreenFxDraw>>,
    pub cloud_foreground: Arc<Vec<CloudForegroundBlade>>,
    pub vanilla_wake_mode: u8,
    pub vanilla_wake_contacts: Arc<Vec<crate::ocean::interaction::VanillaWakeContact>>,
    pub ocean_actors: Arc<Vec<crate::ocean::interaction::ActorSample>>,
    pub ninja_entities: Option<Arc<Vec<jka_river::river_ninja::ActorSample>>>,
    /// Source-owned native HUD; rendered into source color before transitions.
    pub hud: Option<Arc<crate::ui::UiSnapshot>>,
}

#[derive(Clone)]
pub struct StudioSceneFrame {
    pub outgoing: StudioSourceFrame,
    pub incoming: Option<StudioSourceFrame>,
    pub effect: u32,
    pub progress: f32,
    pub video: crate::ui::VideoSettings,
    pub offline_capture: bool,
}

impl PostEffects {
    /// JKA sand weather drawn by the Fluid Ninja Sand level. Snow wins where a
    /// map stacks both.
    pub fn ninja_sand(&self) -> bool {
        jka_ninja::INCLUDED && !self.snow && self.sand_layers > 0
    }

    /// Sand weather runs the snow parts with the `r_sand*` settings.
    pub fn with_weather_level(mut self, sand: &crate::ui::SandWeatherSettings) -> Self {
        if self.ninja_sand() {
            self.snow_drift = 2;
            self.snow_fog = sand.fog;
            self.snow_ground = sand.ground;
            self.snow_weather_light = sand.weather_light;
            self.snow_sky_contribution = sand.sky_contribution;
            self.snow_ground_color = sand.color;
            self.snow_slope_drift = sand.slope_drift;
            self.snow_melt = 0;
            self.snow_cloud_color = sand.color;
            self.snow_flake_density = sand.density;
            self.snow_light_strength = sand.light_strength;
            self.snow_sun_color = sand.sun_color;
            self.snow_sun_scale = sand.sun_scale;
            self.snow_sky_color = sand.sky_color;
        }
        self
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PostEffects {
    pub view_projection: u8,
    pub view_projection_strength: f32,
    pub hdr: bool,
    pub hdr_paper_white: f32,
    pub hdr_peak: f32,
    pub auto_exposure: f32,
    pub tone_mapping: f32,
    pub glow: GlowMode,
    pub halation: bool,
    pub ssao: bool,
    pub ao_fields: bool,
    pub character_shadow_map_size: u16,
    pub character_shadow_softness: f32,
    pub character_shadow_max_tiles: u8,
    pub character_shadow_blur_quality: u8,
    pub capsule_shadow_max_lights: u8,
    pub capsule_shadow_direct_strength: f32,
    pub static_bsp_ao: bool,
    pub static_bsp_ao_texel: u32,
    pub static_bsp_ao_samples: u32,
    pub static_bsp_ao_strength: u32,
    pub static_bsp_ao_range: u32,
    pub static_bsp_ao_current_cell: bool,
    pub fxaa: bool,
    pub smaa: bool,
    pub taa: bool,
    /// NVIDIA DLAA/DLSS, Vulkan or DX12 (cargo feature nvidia-dlss).
    pub dlss: bool,
    pub dlss_mode: DlssMode,
    pub dlss_model: DlssModel,
    pub rt_taa: u32,
    pub contact_shadows: bool,
    pub fog_mode: FogMode,
    pub fog_strength: f32,
    /// `r_fogColorMode` 1: `fog_color` (display-space RGB) replaces the map's fog colours.
    pub fog_color_custom: bool,
    pub fog_color: [f32; 3],
    /// 0 Off, 1 Baked, 2 Realtime. Sky display uses the same mode as relighting.
    pub relighting_mode: u8,
    pub sun_override: bool,
    pub sky_sun_custom: bool,
    pub sun_yaw: f32,
    pub sun_pitch: f32,
    pub sun_intensity: f32,
    pub sun_shadow_strength: f32,
    pub sun_lighting: bool,
    pub sun_light_scale: f32,
    pub sun_color: [f32; 3],
    pub sun_visibility: SunVisibilityMode,
    pub entity_sun_lighting: bool,
    /// 0..1: estimated subtraction of authored direct sunlight from BSP baked lighting.
    pub baked_sun_removal: f32,
    pub baked_sun_removal_auto: bool,
    /// Separate contour-guided direct + conservative bounce removal mode.
    pub baked_sun_removal_contour: bool,
    pub baked_sun_cache: bool,
    pub baked_sun_aa: u8,
    pub baked_local_method: u8,
    pub baked_sky_method: u8,
    /// Apparent full angular diameter in degrees, cached sun/moon only.
    pub baked_sun_angular_diameter: f32,
    pub baked_moon_angular_diameter: f32,
    /// Session diagnostics: lightmap signal view 0..11, receiver normals 0..2,
    /// shadow-terminator ray origins.
    pub lightmap_signal: u8,
    pub sun_receiver_normals: u8,
    pub sun_terminator: bool,
    /// Sky world illumination for lightmapped world: 0 live pass, 1 baked, 2 + sky visibility.
    pub sky_world_bake_ab: u8,
    pub sky_world_light_isolation: bool,
    pub sky_world_gain_mode: u8,
    pub sky_world_lighting_strength: f32,
    pub relight_sun_color_mode: u8,
    pub relight_sky_color_mode: u8,
    pub relight_sky_color: [f32; 3],
    pub baked_sun_shadow_map: bool,
    pub baked_sun_edge_softness: f32,
    pub baked_sun_direct_limit: f32,
    pub baked_indirect_scale: f32,
    pub relight_ambient_auto: bool,
    pub relight_ambient: f32,
    pub baked_indirect_saturation: f32,
    /// Nonlinear dimming of low irradiance: 1.0 = disabled.
    pub baked_indirect_power: f32,
    /// Keep high-luminance baked pools bright (heuristic; no light-source separation).
    pub baked_indirect_highlight_preserve: f32,
    pub sky_fractal_override: bool,
    pub aurora: crate::aurora::Settings,
    pub sky_backend: u8,
    /// Existing effective day clock, also used by cached Ponlai.
    pub ponlai_hour: f32,
    pub blue_water_environment: crate::blue_water_environment::Settings,
    pub cloud_portal_depth: u8,
    pub clouds: bool,
    pub ponlai_clouds: bool,
    pub cloud_type: CloudType,
    pub cloud_quality: f32,
    pub cloud_coverage: f32,
    pub cloud_height: f32,
    pub cloud_thickness: f32,
    pub weather_wind: crate::ocean::AtmosphericWind,
    pub wind_visuals: f32,
    pub cloud_shadows: bool,
    pub cloud_render_resolution: CloudRenderResolution,
    pub cloud_temporal: bool,
    pub cloud_temporal_depth_fix: bool,
    pub cloud_shear: f32,
    pub cloud_base_variation: f32,
    pub cloud_shape_evolution: bool,
    pub cloud_terrain_interaction: bool,
    pub cloud_empty_skip: bool,
    pub cloud_aerial: f32,
    pub cloud_sky_ambient: bool,
    pub cloud_history_blend: f32,
    pub cloud_motion_reject: f32,
    pub cloud_history_depth_reject: bool,
    pub cloud_thickness_variation: f32,
    pub cloud_size: f32,
    pub rain: bool,
    pub rain_intensity: RainIntensity,
    /// Compatibility multiplier for stacked JKA `r_we` rain clouds.
    pub rain_density_scale: f32,
    /// RGB multiplier. Acid rain uses the stock green color; normal rain is 1.
    pub rain_tint: [f32; 3],
    /// `r_we freeze` freezes only renderer world-effect rain, not the saved user rain cvar.
    pub rain_frozen: bool,
    /// Retail renderer-world snow. One density unit corresponds to one 1,000-flake cloud.
    pub snow: bool,
    pub snow_density_scale: f32,
    pub snow_frozen: bool,
    /// `r_we sand` clouds: the density of the Fluid Ninja Sand weather. Zero = no sand.
    pub sand_layers: u32,
    /// Sum of positive `r_we spacedust <count>` cloud requests.
    pub legacy_space_dust_count: u32,
    /// `r_we freeze` also freezes sand and procedural spacedust advection.
    pub legacy_weather_frozen: bool,
    /// 0..1 toxic atmospheric treatment for the selected legacy acid-rain cloud.
    pub legacy_acid_rain: f32,
    /// `r_acidRainFog`: as `snow_fog`, in the acid rain colour.
    pub acid_rain_fog: f32,
    /// `r_acidRainFumes`.
    pub acid_rain_fumes: bool,
    pub rain_glass: bool,
    pub rain_surface_beads: u8,
    // The `snow_*` values below are the `r_sand*` ones in sand weather (`with_weather_level`).
    /// `r_snowDrift`: Fluid Ninja Snow snowdust placement, 0..2.
    pub snow_drift: u8,
    /// `r_snowFog`, see `VideoSettings::snow_fog`.
    pub snow_fog: f32,
    /// `r_snowGround`: exposed ground becomes the Fluid Ninja snow composite while snowing.
    pub snow_ground: bool,
    /// `r_snowWeatherLight` 0..1, see `VideoSettings::snow_weather_light`.
    pub snow_weather_light: u8,
    /// `r_snowSkyContribution`, see `VideoSettings::snow_sky_contribution`.
    pub snow_sky_contribution: f32,
    /// `r_snowGroundColor`, linear RGB.
    pub snow_ground_color: [f32; 3],
    /// `r_snowSlopeDrift`, see `VideoSettings::snow_slope_drift`.
    pub snow_slope_drift: f32,
    /// `r_snowMelt` 0..2, see `VideoSettings::snow_melt`.
    pub snow_melt: u8,
    /// `r_snowCloudColor`, linear RGB.
    pub snow_cloud_color: [f32; 3],
    /// `r_groundFogDensity`, 0 off.
    pub ground_fog: f32,
    /// `r_dustDensity`.
    pub smoke_dust: crate::ui::SmokeDustLook,
    /// `r_snowFlakeDensity` 0..50: falling snowflake count multiplier.
    pub snow_flake_density: f32,
    /// `r_snowFlakeBatch` 1..16: flakes drawn per simulated flake.
    pub snow_flake_batch: u32,
    /// `r_snowLightStrength` 0..1: how far snow weather shifts the sun and sky.
    pub snow_light_strength: f32,
    /// `r_snowSunColor`, linear RGB.
    pub snow_sun_color: [f32; 3],
    /// `r_snowSunScale`: sun intensity multiplier while it snows.
    pub snow_sun_scale: f32,
    /// `r_snowSkyColor`, linear RGB.
    pub snow_sky_color: [f32; 3],
    pub puddle_quality: PuddleQuality,
    pub puddle_scatter: f32,
    pub rain_grade: f32,
    pub reflection_quality: ReflectionQuality,
    pub reflection_debug: bool,
    pub chromatic_aberration: f32,
    pub vignette: bool,
    pub film_grain_strength: f32,
    pub thermal_vision: u8,
    pub motion_blur_strength: f32,
    pub depth_of_field_strength: f32,
    pub dof_mode: DofMode,
    pub crt_scope: ui::CrtScope,
    pub crt_style: ui::CrtStyle,
    pub crt_quality: ui::CrtQuality,
    pub crt_reference: ui::CrtReferenceResolution,
    pub crt_mask: ui::CrtMask,
    pub crt_scanline: f32,
    pub crt_sharpness: f32,
    pub crt_mask_intensity: f32,
    pub crt_curvature: f32,
    pub crt_corner: f32,
    pub dof_quality: DofQuality,
    pub color_lut: ColorLutPreset,
    pub color_lut_strength: f32,
    pub color_grade: crate::color_grading::ColorGradeSettings,
    pub split_toning: crate::color_grading::SplitToningSettings,
}

// Rend2 material profile locked after visual/performance testing. These values
// define the behavior used when the single runtime master switch (`r_pbr`) is ON.
// The individual profile knobs intentionally remain non-configurable.
pub const PBR_PROFILE_MATERIALS: bool = true;

pub const PBR_PROFILE_PARALLAX_OCCLUSION: bool = true;

pub const PBR_PROFILE_SHARED_MATERIAL_EVAL: bool = false;

pub const PBR_PROFILE_SHARED_TANGENT_FRAME: bool = false;

pub const PBR_PROFILE_POM_MIP_AWARE: bool = true;

pub const PBR_PROFILE_POM_ADAPTIVE_STEPS: bool = false;

pub const PBR_PROFILE_COMPANION_SAMPLER_TRILINEAR: bool = false;
// MATCH BASE
// PBR companion compression follows rend2: r_ext_compress_textures >= 1 sends
// normals to two-channel BC5 (LATC2) and other companions to BC1/BC3. See
// texture_compression::CompanionEncoding and Renderer::compress_pbr_companions.

pub const PBR_PROFILE_VERTEX_LIGHTGRID: bool = true;
// FRAGMENT

pub struct EguiRenderData {
    pub paint_jobs: Vec<egui::ClippedPrimitive>,
    pub textures_delta: egui::TexturesDelta,
    pub pixels_per_point: f32,
    /// When set, the render thread reports back (once per distinct token) after
    /// presenting a frame that carried this paint data. Menu fades key their
    /// clock off that event instead of CPU-side frame construction time.
    pub present_token: Option<u64>,
}

impl Drop for EguiRenderData {
    fn drop(&mut self) {
        // A rejected/retired frame (shutdown or a failed send) deliberately
        // discards its updates. Superseded companion frames transfer deltas
        // out first so the presenter still replays them in order.
        self.textures_delta.clear();
    }
}


/// Stable identity for an auxiliary native presentation surface. Phase 1 only
/// exposes one companion window, but the renderer protocol is intentionally
/// multi-window so spectator scene views can be added without another rewrite.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct CompanionId(pub u32);

#[derive(Clone)]
pub struct CompanionSceneView {
    pub id: CompanionId,
    /// Player model hidden from this camera to approximate first-person
    /// spectator presentation. Other current-snapshot entities remain shared.
    pub target_entity: u16,
    pub camera: Camera,
}

#[derive(Clone, Copy, Debug)]
pub struct InspectorEntityHint {
    pub entity_num: u16,
    pub distance: f32,
    pub hit: [f32; 3],
}

/// Render-thread cost of each setting inside a `BatchBegin`..`BatchEnd` window.
pub(in crate::renderer) struct RenderBatchTiming {
    pub(in crate::renderer) title: String,
    pub(in crate::renderer) started: Instant,
    pub(in crate::renderer) current: String,
    pub(in crate::renderer) entries: Vec<(String, f64)>,
}

impl RenderBatchTiming {
    pub(in crate::renderer) fn new(title: String) -> Self {
        Self {
            title,
            started: Instant::now(),
            current: "(unlabelled)".to_owned(),
            entries: Vec::new(),
        }
    }

    pub(in crate::renderer) fn record(&mut self, elapsed: Duration) {
        let ms = elapsed.as_secs_f64() * 1000.0;
        match self
            .entries
            .iter_mut()
            .find(|(label, _)| *label == self.current)
        {
            Some((_, total)) => *total += ms,
            None => self.entries.push((self.current.clone(), ms)),
        }
    }

    pub(in crate::renderer) fn print(mut self) {
        let busy: f64 = self.entries.iter().map(|(_, ms)| ms).sum();
        self.entries.sort_by(|a, b| b.1.total_cmp(&a.1));
        rverbose!(
            2,
            "[BATCH] {}: render thread applied {} setting(s) in {:.2} ms busy ({:.2} ms wall)",
            self.title,
            self.entries.len(),
            busy,
            self.started.elapsed().as_secs_f64() * 1000.0,
        );
        for (label, ms) in self.entries.iter().filter(|(_, ms)| *ms >= 0.05).take(20) {
            rverbose!(2, "[BATCH]   render {label}: {ms:.2} ms");
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScreenshotFormat {
    Jpeg,
    Png,
}

/// `gputilecost` console command: measured per-tile GPU cost.
pub enum TileCostCommand {
    /// Sweep a `cols` x `rows` grid with `samples` timings per tile; write `stem`.csv/.json.
    Start { stem: PathBuf, cols: u32, rows: u32, samples: usize },
    /// Show the finished heatmap of one GPU pass (report label, e.g. `ocean_surface`).
    Show(String),
    /// Hide the heatmap.
    Hide,
    /// Stop a running sweep without a report.
    Cancel,
    /// Log the passes the finished report has data for.
    ListPasses,
}

pub enum RenderCommand {
    /// Map-load barrier: populate normal dynamic material and native HUD caches.
    PreloadCombatMedia { textures: Vec<Arc<crate::materials::TextureData>>, screen: Vec<Arc<crate::materials::TextureData>>,
        icons: bool, cancel: Arc<std::sync::atomic::AtomicBool>, reply: std::sync::mpsc::SyncSender<Result<bool, String>> },
    /// Start blood media for the map being prepared; `LoadMap` takes it over.
    PrepareGameplayBlood,
    PollGameplayBlood { cancel: Arc<std::sync::atomic::AtomicBool>, reply: std::sync::mpsc::SyncSender<Result<bool, String>> },
    /// `modes` are FX materials (rigid model and sprite pipelines), `models` MD3
    /// surfaces and `skins` Ghoul2 surfaces.
    PollGameplayMediaPipelines { modes: Vec<DynamicModelAlphaMode>, models: Vec<DynamicModelAlphaMode>, skins: Vec<DynamicModelAlphaMode>, cancel: Arc<std::sync::atomic::AtomicBool>, reply: std::sync::mpsc::SyncSender<(u32, u32, u32)> },
    LoadStudioSource { id: u64, game: Option<PathBuf>, map: Box<PreparedMap>, video: crate::ui::VideoSettings, progress: Arc<crate::runtime::LoadProgress> },
    ReleaseStudioSources,
    RemoveStudioSource(u64),
    /// On-demand accounting; no polling or resource walking in ordinary frames.
    MemoryInfo,
    /// Arm a bounded, off-by-default per-frame command-encoding capture.
    /// `seconds` makes the capture time-bounded (frames is then only a cap).
    StartPerfCapture { stem: PathBuf, frames: usize, seconds: Option<f64> },
    /// One command: capture the complete CPU/GPU frame breakdown over a
    /// sequence of automatically restored, diagnostic-only world A/B cases.
    StartPerfAudit { stem: PathBuf },
    /// One-command six-phase GPU sky sweep on the existing Unified renderer.
    StartSkyPerfSweep { stem: PathBuf, frames: usize },
    TileCost(TileCostCommand),
    Resize(PhysicalSize<u32>),
    AwaitVideoDisplayPresent(u64),
    SetVsync(VsyncMode),
    SetMaxFrameLatency(u32),
    SetEarlySubmit(bool),
    SetPresentCopy(bool),
    /// Run a bounded, clear-only surface acquisition/presentation diagnostic.
    RunAcquireProbe(u32),
    /// One-command, auto-restored Shitter rendering/presentation path comparison.
    StartShitterSweep { path: PathBuf },
    /// One-shot read-only Vulkan shared-present capability query on the current window.
    ProbeSharedPresent,
    /// Search original BSP shadow gradients for an absent/stale baked sun.
    FindBakedSunDirection,
    /// Reuse the authored sun or the most recent detected direction for removal.
    SelectBakedSunDirection { detected: bool },
    SetInputLateLatch(bool),
    SetMsaa(u32),
    SetTextureFilter(TextureFilter),
    SetPicmip(u32),
    SetTextureCompression(u8),
    SetDetailTextures(bool),
    SetDetailTexture {
        path: String,
        game: Option<PathBuf>,
    },
    /// The asset game changed: forget qpath-keyed model GPU caches.
    ForgetModelAssets,
    SetDetailTextureFade {
        enabled: bool,
        distance: f32,
    },
    /// Optional collision render BSP triangulation: never launched at map load
    /// while r_collisionWorld is off. Workers are map-hash scoped.
    BuildCollisionWorld {
        map_hash: u64,
        root: PathBuf,
        game: Option<PathBuf>,
        source: scene::MapSource,
        allow_asset_overrides: bool,
    },
    SetWireframeMask(u32),
    SetShaderComplexity(bool),
    /// Trigger, clip and slick debug overlays (session-only).
    SetDebugVolumes {
        triggers: bool,
        clips: bool,
        slicks: bool,
    },
    /// `r_drawEntities`: boxes + link lines for every map entity, rebuilt on
    /// the app thread every tick (small vertex counts; see `DebugVolumeRenderer::entities`).
    /// `None` clears the overlay (cvar off or no map entity graph loaded).
    SetEntityMarkers(Option<jka_assets::bsp::DebugVolumeMesh>),
    /// Lazy static collision debug; reject stale worker output by loaded BSP hash.
    SetCollisionDebugMesh { map_hash: u64, xray: bool, mesh: Option<jka_assets::bsp::DebugVolumeMesh> },
    /// `r_coastalDebug`: static Phase 2.5 classification/boundary/cell overlay.
    SetCoastalDebugMesh(Option<jka_assets::bsp::DebugVolumeMesh>),
    /// The map's BSP bed for Blue Water shores, Ninja Coast and Tidewater.
    SetShoreSource(Option<Arc<crate::ocean::upstream_coast::Source>>),
    /// Preview a sun ray; debug modes also colorize BSP baked-sun inputs.
    /// 0 = active sun ray only, 1 = baked removal amount, 2 = authored-sun visibility.
    SetSunRayPreview { enabled: bool, debug_mode: u8 },
    /// Pause expensive static-sun re-tracing while UI sliders are held.
    SetRelightBakeDeferred(bool),
    /// r_skyTimeScale is playing the sky hour.
    SetSkyTimePlaying(bool),
    SetPvsMode(PvsMode),
    SetFacePlaneCull(bool),
    SetWorldFlares { mode: u8, enhanced_intensity: f32, enhanced_core: f32, enhanced_wash: f32, enhanced_locality: f32 },
    SetDrawInlineModels(bool),
    SetInlineTransformMode(ui::InlineTransformMode),
    /// r_fragmentShaderMode: 0 general world fragment program, 1 per-material specialized.
    SetFragmentShaderMode(u8),
    SetWorldSortMode(u8),
    SetPostSpecialize(bool),
    /// r_colorClearMode: 0 always clear, 1 skip under authored sky, 2 force no main-world color clear.
    SetColorClearMode(u8),
    /// Render-only controls for compiled model-path world stages and GPU A/B stage isolation.
    SetWorldStageDebug { draw_bsp_model_surfaces: bool, probe: u8 },
    SetFastSky(u8),
    SetCompetitiveAb(u32),
    SetFpsCap(u32),
    SetGamma(f32),
    SetOverbrightBits { bits: u8, jk2_mode: bool },
    SetGammaMethod(crate::gamma::GammaMethod),
    SetHardwareGammaActive(bool),
    PrepareGammaMethod(u64),
    /// Effective extra multiplier for lit dynamic-model colour (1.0 = neutral).
    SetModelBrightness(f32),
    /// Effective multiplier for runtime (transient) dynamic-light intensity.
    SetDynamicLightBrightness(f32),
    SetPostEffects(PostEffects),
    SetFootprintMode(FootprintMode),
    SetGrassEnabled(bool),
    SetGrassStyle(u8),
    SetGrassQuality(u8),
    SetGrassBurning(bool),
    /// `r_physicsHz`, for what the renderer simulates (flames over burning grass).
    SetPhysicsHz(u32),
    SetGrassPrecompute(bool),
    SetGrassMidLod(bool),
    SetGrassFrontToBack(bool),
    /// Runtime-only rain performance A/B controls.
    SetRainOptimizations {
        fast_post: bool,
        water_field: bool,
        fast_vertex: bool,
        lean_depth: bool,
        static_depth: bool,
        opaque_depth: bool,
        lean_models: bool,
        lean_post: bool,
    },
    SetContactShadowDebug(u8),
    SetSsrDebug(u8),
    SetOceanEnabled(bool),
    /// Phase-1 render-only clipmap continuation at qualifying BSP sky walls.
    SetOceanSkyExtend(u8),
    SetOceanSettings(crate::ocean::OceanSettings),
    /// The map ocean's physics waves (jaPRO `BG_SailingSea`) that replace the
    /// Blue Water FFT's two long tiles; None restores Blue Water's own.
    SetSailingSea(Option<std::sync::Arc<jka_movement::SailingSea>>),
    /// Blue Water ship wake input (hulls, strikes, demo ships); ignored unless `r_oceanWake` is on.
    OceanWake(crate::ocean::WakeCommand),
    /// Developer river patch: source spec plus lazy map collision inputs.
    RiverMaterial(crate::river_authoring::Id, crate::river_settings::Settings),
    RiverSource(crate::river_authoring::Id, crate::river_authoring::LiveControls),
    RiverRemove(crate::river_authoring::Id),
    RiverSpawn(crate::river_authoring::Definition, crate::scene::RiverMapInput),
    RiverClear,
    /// Every developer drain (spawndrain / River menu); applies to all rivers.
    RiverDrains(Vec<crate::river_runtime::LocalDrain>),
    /// `riverdump`: read back each live river, probe the column under `eye`
    /// (map units) and write top-down PNGs into `directory`.
    RiverDump { eye: [f32; 3], directory: std::path::PathBuf },
    SetAuthoredOceans(Vec<crate::ocean::authoring::AuthoredOcean>),
    /// The map's jaPRO whirlpools (empty on disconnect).
    SetOceanVortices(Vec<jka_movement::SailingVortex>),
    SetOceanTime(f32),
    SetPerfTrace(bool),
    SetFoliageWind(bool),
    SetLavaPromotion(bool),
    SetPom(bool),
    /// Live Tesseract hmmdistance / hmmfadedistance for baked HMM relief.
    SetHmmFade { distance: f32, fade: f32 },
    SetGpuTimings(bool),
    /// Blue Water diagnosis: 1 skip sky pixels, 2 skip aerial build/composite,
    /// 4 skip aerial composite only, 8 skip Blue Water scene-light/cloud pass.
    SetBlueSkyDiag(u8),
    SetFxZeroAlphaDiscard(bool),
    /// A/B diagnostic for BSP `alphaGen vertex`, no WGSL runtime branch.
    SetDebugWorldVertexAlphaOne(bool),
    SetGhoul2BatchDraws(Ghoul2BatchMode),
    SetModelStateCache(bool),
    SetDynamicBatchDraws(bool),
    SetWorldCompactMinDraws(u32),
    SetPatchLod { curve_error: f32, no_curves: bool, speeds: i32 },
    /// Shared MD3 `r_lodScale` / `r_lodbias` settings for baked BSP models.
    SetBspModelLod { scale: f32, bias: i32, debug: bool, enabled: bool },
    SetModelPrepareThreads(u32),
    SetMd3GeometryCache(bool),
    SetModelRenderBundles(bool),
    SetSurfaceSpritesGpu(bool),
    SetSurfaceSprites(bool),
    SetEncoderFinishThreads(u32),
    /// Session-only CPU throughput A/B bitmask; zero retains existing settings.
    SetIgpuAbMode(u8),
    SetModelIndexUploadCache(bool),
    SetGhoul2BatchKeyCache(bool),
    SetGpuVisibility {
        gpu_driven: bool,
        hiz_occlusion: bool,
    },
    SetDynamicLighting(DynamicLightsMode),
    SetDynamicLightDebug(bool),
    SetRtSamples(u32),
    SetDynamicLightFalloff(u32),
    SetRtTraceRate(u32),
    SetMapLightSimulation(bool),
    SetClassicWorldLighting {
        fullbright: bool,
        vertex_light: bool,
        lightmap_only: bool,
    },
    /// Sources, strength steps, r_glowLightEstimate mode.
    SetAddedMapLightSources(u32, [u8; 4], u8),
    SetLampShadowSources(u32),
    SetLampShadowDebug(u8),
    SetEntityAmbientLighting(EntityAmbientLightingMode),
    SetLocalLightShadows(bool),
    SetTintedGlass(bool),
    SetTintedGlassDebug(u32),
    SetMaterialMapDebug(u8),
    SetPbrSettings {
        enabled: bool,
        cubemaps: bool,
        deluxe_mapping: bool,
        deluxe_specular: f32,
    },
    SetCascadedShadows(DynamicShadowsMode),
    SetCullDebug(CullDebugMode),
    /// `r_shadowMapSize`: sun cascade array edge in texels.
    SetShadowMapSize(u32),
    SetPlanarReflectionDebug(PlanarReflectionDebugMode),
    SetPuddleDebug(u32),
    SetPuddleSkyBlend {
        window: f32,
        ceiling: f32,
    },
    DumpMaterials {
        filter: Option<String>,
        all: bool,
    },
    InspectSurface {
        x: f32,
        y: f32,
        width: u32,
        height: u32,
        entity_hint: Option<InspectorEntityHint>,
    },
    ClearSurfaceInspection,
    AddSurfaceDeformation(SurfaceDeformationStamp),
    Screenshot {
        directory: PathBuf,
        metadata: crate::screenshot::ScreenshotMetadata,
        format: ScreenshotFormat,
    },
    PhotoCapture(Box<crate::renderer::PhotoCaptureRequest>),
    CopyFrameToClipboard {
        metadata: crate::screenshot::ScreenshotMetadata,
    },
    /// Write the Hybrid wave-classification log and a settings summary to `path`.
    HybridWaveDump { path: PathBuf },
    /// One-shot scene-only readback, before egui/HUD layers.
    CaptureFrontendScene { path: PathBuf, neutral_gamma: bool, token: FrontendSceneToken },
    CaptureVideoFrame { frame_index: u64, depth: bool, alpha: bool },
    SetUi(UiSnapshot),
    /// Reindex newly mounted gfx/emoji PNGs after fs_restart without vid_restart.
    ReloadChatEmojis,
    /// Decode scoreboard portraits again after model packs were downloaded.
    ReloadAvatars,
    /// The set of downloaded model packs changed: reread icon shaders.
    ReloadEnemyIconShaders,
    /// Shader Remaps: decoded RGBA for one thumbnail atlas slot.
    RemapThumb { slot: usize, size: [u32; 2], rgba: Vec<u8> },
    /// Shader Remaps: drop the thumbnail atlas (page state discarded).
    RemapThumbsRelease,
    SetStreamerSettings(crate::streamer::StreamerSettings),
    /// One small update per gameplay tick; Disruptor/zoom state is not a
    /// settings-change or a scoreboard/chat transient.
    SetCombatUi {
        zoom_scope: Option<ui::UiZoomScope>,
        rocket_lock: Option<ui::UiRocketLock>,
        hack_progress: Option<ui::UiHackProgress>,
    },
    /// The renderer-drawn main page; `None` when it is not showing.
    SetNeonMenu(Option<crate::neon_menu::MenuFrame>),
    SetNeonChrome(Option<crate::neon_menu::ChromeFrame>),
    /// Decoded scene still; uploaded on render thread and composited beneath neon.
    SetNeonMenuCache(Option<egui::ColorImage>),
    /// Small independent overlay update; avoids rebuilding the full UiSnapshot.
    SetExtensionHud(Vec<crate::extensions::PlacedHudWidget>, crate::extensions::NativeHudMask,
        Vec<String>, Vec<(String, String)>),
    SetTransientUi {
        falling_death_fade: f32,
        falling_death_active: bool,
        chat_lines: Vec<ui::UiChatLine>,
        console_notify_lines: Vec<ui::UiConsoleNotifyLine>,
        center_print: Option<ui::UiCenterPrint>,
        fishing: Option<ui::fishing::View>,
        demo_timeline: Option<ui::DemoTimelineUi>,
        prediction_debug: Option<ui::PredictionDebugUi>,
        crosshair_target: ui::UiCrosshairTarget,
        force_select: Option<ui::UiForceSelect>,
        weapon_select: Option<ui::UiWeaponSelect>,
        inventory_select: Option<ui::UiInventorySelect>,
        jk2_flags: Vec<ui::Jk2FlagUi>,
        jk2_inventory: Option<ui::Jk2InventoryUi>,
        follow_name: Option<String>,
        game_timer: Option<String>,
        mini_scores: Option<ui::UiMiniScores>,
        hud_score: Option<ui::UiHudScore>,
        enemy_info: Option<ui::UiEnemyInfo>,
        race_timer: Option<crate::japro_cg::RaceTimerUi>,
        vote_line: Option<String>,
        siege_hud: Option<ui::UiSiegeHud>,
        scoreboard: Option<ui::UiScoreboard>,
        scoreboard_focus_client: Option<i32>,
        killfeed: Option<ui::UiKillfeed>,
        chat_anim: ui::UiChatAnim,
        speedometer: Option<crate::speedometer::Ui>,
        lagometer: Option<crate::lagometer::Ui>,
        team_overlay: Option<ui::TeamOverlayUi>,
        spectator_broadcast: Option<ui::SpectatorBroadcastUi>,
    },
    SetUiTelemetry {
        perf: ui::PerfStats,
        threads: std::sync::Arc<[ui::ThreadPerfStats]>,
    },
    SetEgui(Option<EguiRenderData>),
    CreateCompanion {
        id: CompanionId,
        window: Arc<Window>,
        size: PhysicalSize<u32>,
        surface: wgpu::Surface<'static>,
    },
    ConfigureCompanion {
        id: CompanionId,
        surface: std::sync::Weak<wgpu::Surface<'static>>,
        config: wgpu::SurfaceConfiguration,
    },
    DestroyCompanion {
        id: CompanionId,
    },
    ResizeCompanion {
        id: CompanionId,
        size: PhysicalSize<u32>,
    },
    /// Latest-wins companion UI mailbox. The auxiliary worker renders only when
    /// this changes; a static second monitor consumes no recurring CPU/GPU work.
    SetCompanionEgui {
        id: CompanionId,
        frame: EguiRenderData,
    },
    /// Developer Asset Viewer: ignore the loaded BSP and render preview
    /// submissions over a clean black background behind egui.
    SetAssetPreviewMode(bool),
    /// Physical-pixel viewport reserved by egui for the live preview. Keeping
    /// 3D rendering inside this rectangle prevents models/FX/materials from
    /// being drawn underneath translucent browser panes.
    SetAssetPreviewViewport(Option<[u32; 4]>),
    /// Studio world footage is composited from a separate render texture into
    /// this editor-owned pixel rectangle, with no world outside the pane.
    /// The second array is the source resolution, held stable during pane drags.
    SetStudioWorldViewport(Option<([u32; 4], [u32; 2])>),
    /// Render Studio export/still at a fixed output size (offscreen, window
    /// independent); `None` returns sources to the preview viewport size.
    SetStudioExportSize(Option<[u32; 2]>),
    /// Offscreen export/still frame of exactly this scene (requires an export
    /// size). Queued: the app may publish later scenes before it renders.
    CaptureStudioFrame { frame_index: u64, depth: bool, scene: Arc<StudioSceneFrame> },
    /// Decoded installed-map levelshot, uploaded once when selected.
    SetAssetPreviewBackground(Option<([u32;2],Vec<u8>)>),
    /// Preview-only transparency indicator; excluded from clean captures.
    SetAssetPreviewCheckerboard,
    UnloadMap,
    /// Grow private inline render slots from the prepared CPU cache while the
    /// current CGame/collision session continues unchanged.
    GrowInlineInstances { map: Box<PreparedMap> },
    LoadMap {
        request_id: u64,
        started: Instant,
        name: String,
        map: Box<PreparedMap>,
        /// Studio-only resident world identity and material state. Ordinary map
        /// loads clear the Studio cache; request_id still governs completion.
        studio_world: Option<(u64, crate::scene::ShaderRemapState)>,
    },
    /// Same prepared-world pipeline as LoadMap, but reuse safe immutable GPU
    /// images/PSOs from the current map when their cache keys match. Remap only.
    RemapMap {
        request_id: u64,
        started: Instant,
        name: String,
        plan: Box<crate::scene::PreparedRemapPlan>,
        base_texture_count: usize,
        studio_world: Option<(u64, crate::scene::ShaderRemapState)>,
    },
    /// Open a settings batch (quality preset): world pipeline-variant
    /// activation is deferred and per-setting render-thread cost is recorded.
    BatchBegin(String),
    SettingsBatch(Vec<RenderCommand>),
    FinishSettingsUpdate(u64),
    /// Attribute the render-thread cost of the following commands to this cvar.
    BatchLabel(String),
    /// Close the batch: activate the final pipeline variant once and print the
    /// per-setting timing report.
    BatchEnd,
    Shutdown,
}

/// CPU-side calls recorded *at the instrumented call sites* of the main
/// frame functions. These are not driver/API-internal or all-subrenderer totals.
/// In particular each multi-draw call is counted once, not once per GPU draw.
#[derive(Default, Clone, Copy)]
pub(in crate::renderer) struct PerfEncodeCallCounts {
    pub render_passes: u32,
    pub compute_passes: u32,
    pub set_pipeline: u32,
    pub set_bind_group: u32,
    pub set_vertex_buffer: u32,
    pub set_index_buffer: u32,
    pub draw: u32,
    pub draw_indexed: u32,
    pub world_helper_draw_indexed: u32,
    pub draw_indexed_indirect: u32,
    pub multi_draw_indexed_indirect: u32,
    pub multi_draw_indexed_indirect_count: u32,
}

/// Opt-in main-camera BSP draw-batch candidates indexed by material debug ID.
/// Indexed counts are prepared GPU batches, not unique map triangles or the
/// number of authored stages inside an additive fused draw. Disabled capture
/// leaves this allocation/counter work out of the normal frame hot path.
#[derive(Clone, Copy, Default)]
pub(in crate::renderer) struct WorldStagePerf {
    pub(in crate::renderer) stages: u64,
    pub(in crate::renderer) stage_indices: u64,
    /// Authored/resolved stage equivalents represented by these submitted
    /// world-batch candidates (fused batches still count as one draw).
    pub(in crate::renderer) resolved_stage_equivalents: u64,
    /// Real authored-glow draw_indexed calls recorded at the replay draw site.
    pub(in crate::renderer) glow_replay_draws: u64,
    pub(in crate::renderer) distinct_surfaces: u64,
    pub(in crate::renderer) distinct_indices: u64,
    pub(in crate::renderer) inline_stages: u64,
    pub(in crate::renderer) skipped_hidden_stages: u64,
    pub(in crate::renderer) skipped_hidden_indices: u64,
}

#[derive(Default)]
pub(in crate::renderer) struct FrameInfo {
    pub(in crate::renderer) patch_lod: super::world::patch_lod::PatchLodStats,
    pub(in crate::renderer) frame_ms: f64,
    pub(in crate::renderer) cpu_prepare_ms: f64,
    /// First world frame of a new map only: gap-free laps through prepare.
    pub(in crate::renderer) prepare_laps: crate::runtime::LapRecorder,
    pub(in crate::renderer) cpu_acquire_ms: f64,
    pub(in crate::renderer) cpu_encode_ms: f64,
    pub(in crate::renderer) cpu_submit_ms: f64,
    pub(in crate::renderer) cpu_present_ms: f64,
    /// Actual frame presentation plan, including glass/legacy overrides.
    pub(in crate::renderer) effective_post: bool,
    pub(in crate::renderer) scene_copy_forced: bool,
    pub(in crate::renderer) world_glass_pvs: bool,
    pub(in crate::renderer) dynamic_glass: bool,
    pub(in crate::renderer) legacy_blend_scene_copy: bool,
    /// The executed bounded HDR/offscreen legacy encode/decode region, if any.
    /// None means the reference full-frame transfer or no legacy transfer.
    pub(in crate::renderer) legacy_transfer_rect: Option<(u32, u32, u32, u32)>,
    /// Perf-trace only: why the bounded transfer fell back to full-frame.
    pub(in crate::renderer) legacy_transfer_reject: &'static str,
    /// Perf-trace only: legacy-blend-eligible surfaces this frame.
    pub(in crate::renderer) legacy_eligible_surfaces: String,
    /// Opt-in diagnostic. Mutually exclusive encoder intervals; they do not
    /// measure GPU execution. `encode_pre_world` can include RT, shadows,
    /// reflections, and environment work on the unified path.
    /// Actual effective post path, after per-frame glass/model overrides.
    pub(in crate::renderer) perf_effective_post: bool,
    pub(in crate::renderer) perf_forced_post: bool,
    pub(in crate::renderer) perf_forced_post_glass: bool,
    pub(in crate::renderer) perf_forced_post_legacy: bool,
    pub(in crate::renderer) perf_world_clear: bool,
    pub(in crate::renderer) perf_world_skip_clear: bool,
    pub(in crate::renderer) perf_encode_setup_ms: f64,
    pub(in crate::renderer) perf_encode_pre_world_ms: f64,
    /// First-use profiling subdivisions within pre-world command encoding.
    pub(in crate::renderer) perf_pre_world_ocean_ms: f64,
    pub(in crate::renderer) perf_pre_world_shadows_ms: f64,
    pub(in crate::renderer) perf_pre_world_remaining_ms: f64,
    pub(in crate::renderer) perf_encode_scene_ms: f64,
    pub(in crate::renderer) perf_encode_post_ui_ms: f64,
    pub(in crate::renderer) perf_encoder_finish_ms: f64,
    pub(in crate::renderer) perf_encoder_split_active: bool,
    pub(in crate::renderer) perf_encoder_prefix_finish_ms: f64,
    pub(in crate::renderer) perf_encoder_tail_finish_ms: f64,
    pub(in crate::renderer) perf_encoder_dispatch_ms: f64,
    pub(in crate::renderer) perf_encoder_join_wait_ms: f64,
    pub(in crate::renderer) perf_profiler_readback_encode_ms: f64,
    /// Additional opt-in, non-overlapping CPU intervals. These are command
    /// recording times, not GPU execution times. The world branch INCLUDES
    /// models/FX; model draw is additionally reported as a nested interval.
    pub(in crate::renderer) perf_scene_before_world_ms: f64,
    pub(in crate::renderer) perf_scene_world_branch_ms: f64,
    pub(in crate::renderer) perf_scene_after_world_ms: f64,
    pub(in crate::renderer) perf_post_native_ui_ms: f64,
    /// CPU time recording/submitting UI after the primary queue submit.
    pub(in crate::renderer) perf_followup_egui_ms: f64,
    pub(in crate::renderer) perf_followup_native_ui_ms: f64,
    /// Only populated by late-acquire/early-submit frames.
    pub(in crate::renderer) perf_early_present_copy_ms: f64,
    /// Work before scene setup, including sun/menu/weather/model policy checks.
    pub(in crate::renderer) perf_prepare_early_checks_ms: f64,
    /// Isolated first `queue.submit()` API call, not the old `cpu_submit_ms`.
    pub(in crate::renderer) perf_primary_submit_api_ms: f64,
    /// Time AFTER the first queue submit until `cpu_submit_ms` stops. Includes
    /// optional SMAA, CRT, menu, egui, screenshot and related CPU work.
    pub(in crate::renderer) perf_followup_ms: f64,
    pub(in crate::renderer) perf_primary_command_buffers: u32,
    pub(in crate::renderer) perf_encode_calls: PerfEncodeCallCounts,
    pub(in crate::renderer) perf_deferred_bundle_hit: u32,
    pub(in crate::renderer) perf_deferred_bundle_build: u32,
    pub(in crate::renderer) perf_deferred_bundle_draws: u32,
    /// Main-view CPU compaction audit; zero if that path was inactive.
    pub(in crate::renderer) world_cpu_compaction_active: bool,
    pub(in crate::renderer) world_cpu_compact_visible_members: u32,
    pub(in crate::renderer) world_cpu_compact_singleton_groups: u32,
    pub(in crate::renderer) world_cpu_compact_multistage_excluded_batches: u32,
    /// Face-plane rejection in the primary CPU world pass (counts stage submissions).
    pub(in crate::renderer) world_face_plane_rejected_batches: u32,
    pub(in crate::renderer) world_face_plane_partial_batches: u32,
    pub(in crate::renderer) world_face_plane_rejected_triangles: u32,
    pub(in crate::renderer) world_face_plane_direct_draws: u32,
    /// Gameplay world renderer (always "unified").
    pub(in crate::renderer) world_path: &'static str,
    /// Unified-path breakdown of `cpu_prepare_ms`.
    /// whose prepare stage is not split (it stays free of extra timers).
    pub(in crate::renderer) prep_camera_ms: f64,
    pub(in crate::renderer) prep_shadow_ms: f64,
    pub(in crate::renderer) prep_world_ms: f64,
    pub(in crate::renderer) prep_reflection_ms: f64,
    pub(in crate::renderer) submit_call_at: Option<Instant>,
    pub(in crate::renderer) present_call_completed_at: Option<Instant>,
    pub(in crate::renderer) late_latch: Option<ViewSampleMeasurement>,
    /// True when the late-latch sample was intentionally taken after surface
    /// acquisition (camera-dependent early preparation is excluded).
    pub(in crate::renderer) late_latch_after_acquire: bool,
    /// r_earlySubmit applied: recorded offscreen, submitted before acquire.
    pub(in crate::renderer) early_submit: bool,
    /// True only when the offscreen copy-to-swapchain path was actually used.
    pub(in crate::renderer) present_copy: bool,
    pub(in crate::renderer) dynamic_model_prepare_ms: f64,
    pub(in crate::renderer) dynamic_model_surfaces: u32,
    pub(in crate::renderer) dynamic_model_vertices: u64,
    pub(in crate::renderer) dynamic_model_indices: u64,
    pub(in crate::renderer) ghoul2_gpu_instances: u32,
    pub(in crate::renderer) ghoul2_gpu_draw_calls: u32,
    pub(in crate::renderer) gpu_ms: Option<f64>,
    pub(in crate::renderer) cull_visible: u32,
    pub(in crate::renderer) cull_frustum_rejected: u32,
    pub(in crate::renderer) cull_hiz_rejected: u32,
    pub(in crate::renderer) cull_pvs_rejected: u32,
    pub(in crate::renderer) cull_area_rejected: u32,
    /// CPU-side world submission counts for the main camera. These remain
    /// useful when GPU-driven culling is disabled, which is exactly where
    /// OpenJK-style BSP/PVS + frustum rejection prevents command-encoder blowup.
    pub(in crate::renderer) world_pvs_batches: u32,
    pub(in crate::renderer) world_frustum_rejected: u32,
    /// Batches dropped because water absorption hides them (r_oceanUnderwaterCull).
    pub(in crate::renderer) world_ocean_culled: u32,
    pub(in crate::renderer) world_ocean_culled_triangles: u32,
    pub(in crate::renderer) world_encoded_batches: u32,
    /// Triangles of the main camera BSP draws that survived CPU culling.
    pub(in crate::renderer) world_triangles: u64,
    pub(in crate::renderer) world_pvs_culled: u32,
    /// The GPU does the view culling, so the CPU counts stop at the PVS.
    pub(in crate::renderer) world_gpu_culled: bool,
    /// Main world pass base-program binds: specialized (r_fragmentShaderMode 1) vs general.
    pub(in crate::renderer) world_specialized_binds: u32,
    pub(in crate::renderer) world_general_binds: u32,
    pub(in crate::renderer) world_shader_programs: crate::runtime::WorldShaderPrograms,
    /// Active world variant PSOs: general + per-material specialized (not total cache).
    pub(in crate::renderer) world_pipeline_counts: (u32, u32),
    /// Sort A/B: estimated pipeline transitions for eligible runs only.
    /// These are NOT actual bind counts (compaction/fog may change them).
    pub(in crate::renderer) world_sort_candidates: u32,
    pub(in crate::renderer) world_sort_runs: u32,
    pub(in crate::renderer) world_sort_moved: u32,
    pub(in crate::renderer) world_sort_binds_before: u32,
    pub(in crate::renderer) world_sort_binds_after: u32,
    pub(in crate::renderer) world_multidraw_groups: u32,
    pub(in crate::renderer) world_multidraw_batches: u32,
    /// Main-camera authored world stages surviving CPU area/frustum/optical
    /// rejection. These are geometry-submission *candidates* on the GPU-driven
    /// path; after CPU culling, they represent the submitted stage workload.
    pub(in crate::renderer) perf_world_stage_batches: u64,
    pub(in crate::renderer) perf_world_stage_indices: u64,
    pub(in crate::renderer) perf_world_distinct_surfaces: u64,
    pub(in crate::renderer) perf_world_distinct_indices: u64,
    /// Authoritative inline mover state at main-camera submission.
    pub(in crate::renderer) perf_inline_models_active: u64,
    pub(in crate::renderer) perf_inline_models_hidden: u64,
    pub(in crate::renderer) perf_inline_models_uninitialized: u64,
    /// PVS-selected authored stage work suppressed because a particular
    /// inline render instance is absent from the authoritative snapshot.
    pub(in crate::renderer) perf_inline_hidden_stage_batches: u64,
    pub(in crate::renderer) perf_inline_hidden_stage_indices: u64,
    pub(in crate::renderer) perf_world_inline_stages: u64,
    pub(in crate::renderer) perf_world_sky_stages: u64,
    pub(in crate::renderer) perf_world_largest_stage_indices: u64,
    pub(in crate::renderer) perf_world_opaque_indices: u64,
    pub(in crate::renderer) perf_world_mask_indices: u64,
    pub(in crate::renderer) perf_world_transparent_indices: u64,
    pub(in crate::renderer) perf_world_sky_indices: u64,
    /// Non-inline authored glow-stage replays in the main camera only.
    pub(in crate::renderer) perf_world_glow_replay_stages: u64,
    pub(in crate::renderer) perf_world_glow_replay_indices: u64,
    pub(in crate::renderer) perf_world_cpu_visibility: bool,
    pub(in crate::renderer) perf_world_material_stages: Vec<WorldStagePerf>,
    pub(in crate::renderer) grass: GrassDrawStats,
    pub(in crate::renderer) surface_sprites: crate::renderer::environment::surface_sprites::SurfaceSpriteStats,
    pub(in crate::renderer) ocean: crate::ocean::OceanDrawStats,
}

impl FrameInfo {
    pub(in crate::renderer) fn scene_counts(&self) -> crate::performance::SceneCounts {
        crate::performance::SceneCounts {
            world_draws: self.world_encoded_batches,
            world_triangles: self.world_triangles,
            model_triangles: self.dynamic_model_indices / 3,
            culled_pvs: self.world_pvs_culled,
            culled_view: (!self.world_gpu_culled).then(|| self.world_frustum_rejected
                .saturating_add(self.world_face_plane_rejected_batches).saturating_add(self.world_ocean_culled)),
        }
    }

    #[inline]
    pub(in crate::renderer) fn perf_count_hidden_world_stage(&mut self, material_index: u32, indices: u32) {
        self.perf_inline_hidden_stage_batches += 1;
        self.perf_inline_hidden_stage_indices += u64::from(indices);
        if let Some(material) = self.perf_world_material_stages.get_mut(material_index as usize) {
            material.skipped_hidden_stages += 1;
            material.skipped_hidden_indices += u64::from(indices);
        }
    }

    pub(in crate::renderer) fn perf_count_world_stage(
        &mut self, material_index: u32, indices: u32, distinct: bool,
        inline: bool, class: crate::scene::DrawClass, resolved_stage_count: u8,
    ) {
        // An empty vector is the capture-disabled fast path.
        if self.perf_world_material_stages.is_empty() { return; }
        let indices = u64::from(indices);
        self.perf_world_stage_batches += 1;
        self.perf_world_stage_indices += indices;
        self.perf_world_largest_stage_indices = self.perf_world_largest_stage_indices.max(indices);
        self.perf_world_inline_stages += u64::from(inline);
        self.perf_world_sky_stages += u64::from(class == crate::scene::DrawClass::Sky);
        match class {
            crate::scene::DrawClass::Opaque => self.perf_world_opaque_indices += indices,
            crate::scene::DrawClass::Mask => self.perf_world_mask_indices += indices,
            crate::scene::DrawClass::Transparent => self.perf_world_transparent_indices += indices,
            crate::scene::DrawClass::Sky => self.perf_world_sky_indices += indices,
        }
        if distinct {
            self.perf_world_distinct_surfaces += 1;
            self.perf_world_distinct_indices += indices;
        }
        if let Some(mat) = self.perf_world_material_stages.get_mut(material_index as usize) {
            mat.stages += 1;
            mat.stage_indices += indices;
            mat.resolved_stage_equivalents += u64::from(resolved_stage_count.max(1));
            mat.inline_stages += u64::from(inline);
            if distinct {
                mat.distinct_surfaces += 1;
                mat.distinct_indices += indices;
            }
        }
    }
}

#[derive(Debug)]
pub(in crate::renderer) enum RenderError {
    Lost,
    Outdated,
    Timeout,
    Occluded,
    /// Normal frame preparation completed, deliberately without encoding/presenting a frame.
    PreparationOnly,
    Validation,
    /// The WGPU device itself is gone (driver reset/TDR, removed adapter).
    /// Unlike `Lost`, which is a surface that only needs reconfiguring, nothing
    /// can be rendered on this device again.
    DeviceLost,
}


