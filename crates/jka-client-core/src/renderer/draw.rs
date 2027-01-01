//! Scene-dependent draw submissions shared by gameplay and the renderer.
pub use jka_render_core::draw::*;
use crate::{materials::TextureData, scene};
use bytemuck::{Pod, Zeroable};
use glam::Vec3;
use std::sync::Arc;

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
    /// `r_pbr` model material: the texture in `normal_map` holds the normal's x and y, then roughness and
    /// metalness, and replaces the phong terms above. Build it with `pack_metal_rough`.
    pub metal_rough: bool,
    /// Metal/rough from the map's own kind of textures instead: `normal_map` is then an ordinary `_n` image
    /// and roughness, metalness and occlusion come from here. Needs `metal_rough`.
    pub pbr: Option<ModelPbr>,
}

/// The rest of an `r_pbr` MD3 material (`materials::model_pbr_maps`).
#[derive(Clone, Debug)]
pub struct ModelPbr {
    /// `_rmo`: R roughness, G metalness, B occlusion, linear. `None` uses a plain rough non-metal.
    pub rmo_map: Option<Arc<TextureData>>,
    pub normal_scale: [f32; 2],
    /// A fixed roughness from the shader, in place of the map's.
    pub roughness: Option<f32>,
    /// Reflectance of the non-metal part; 0.04 when the shader has none.
    pub specular_reflectance: Option<[f32; 3]>,
    /// `rmosMap`: the map's alpha scales that reflectance.
    pub specular_alpha: bool,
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

/// The name of a resident mesh, e.g. `models/players/kyle/model.glm#lod0#surface3`,
/// with a number given to it once, where the mesh is made. Draws clone the key, so the
/// renderer finds the mesh by number. Equal names are the same mesh, whatever the number.
#[derive(Clone, Debug)]
pub struct MeshKey {
    number: u64,
    name: Arc<str>,
}

impl MeshKey {
    pub fn new(name: impl Into<Arc<str>>) -> Self {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        Self { number: NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed), name: name.into() }
    }
    pub fn number(&self) -> u64 { self.number }
    pub fn name(&self) -> &Arc<str> { &self.name }
}

impl std::ops::Deref for MeshKey {
    type Target = str;
    fn deref(&self) -> &str { &self.name }
}
impl AsRef<str> for MeshKey {
    fn as_ref(&self) -> &str { &self.name }
}
impl std::fmt::Display for MeshKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { f.write_str(&self.name) }
}
impl PartialEq for MeshKey {
    fn eq(&self, other: &Self) -> bool { self.number == other.number || self.name == other.name }
}
impl Eq for MeshKey {}
impl std::hash::Hash for MeshKey {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) { self.name.hash(state); }
}

#[derive(Clone, Debug)]
pub struct Ghoul2GpuSkinning {
    pub capsule_proxy: Option<Arc<CapsuleProxySource>>,
    pub skin_gore: Option<Ghoul2SkinGore>,
    /// `cg_speedTrail 2`: bones of a moment ago, in this pose's model space. Such a
    /// surface is only the smear behind the body (models/speed_smear.rs).
    pub speed_smear: Option<Arc<Vec<Ghoul2GpuBone>>>,
    /// Also used by rigid MD3 instances routed through the GPU model path.
    pub foliage_wind: bool,
    /// First-person weapon: drawn in front of the world, like `depth_hack` of a CPU model.
    pub view_model: bool,
    /// Stable geometry cache key.
    pub mesh_key: MeshKey,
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DynamicWireframeClass {
    Player,
    Entity,
    Effect,
}

impl DynamicWireframeClass {
    #[inline]
    pub fn mask_bit(self) -> u32 {
        match self {
            Self::Player => wireframe::PLAYERS,
            Self::Entity => wireframe::ENTITIES,
            Self::Effect => wireframe::EFFECTS,
        }
    }
}

#[derive(Clone)]
pub struct RayTracedRigidInstance {
    /// Stable asset identity shared by every instance of this MD3. The RT cache
    /// combines this with surface/frame so one object-space BLAS can be reused
    /// by any number of TLAS instances.
    pub asset_key: Arc<str>,
    pub model: Arc<jka_assets::md3::Model>,
    pub surface_index: u32,
    pub frame: u32,
    /// Object-space JKA MD3 -> renderer world-space affine transform, stored in
    /// wgpu/Vulkan TLAS row-major 3x4 form.
    pub transform: [f32; 12],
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

    pub fn mesh_key(&self, non_opaque: bool) -> RayTracedRigidMeshKey {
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
    pub writes: Arc<Vec<(u32, jka_render_core::effects::GpuSparkGpuState)>>,
    /// The renderer publishes *actually compiled* resident alpha pipelines here.
    /// Never infer readiness from a requested compilation job. The shared mask
    /// is cleared on pipeline rebuild or on disabling GPU residency.
    pub ready_modes: Arc<std::sync::atomic::AtomicU16>,
}

/// Object-space triangles of one AO field caster, wound to face outward (see [`outward_triangle`]).
pub type TriangleList = Arc<Vec<[[f32; 3]; 3]>>;

/// Corner order that makes `(b - a) x (c - a)` point the way the authored normals do.
/// The AO field bake tells the outside of a caster from its inside by this order alone.
pub fn outward_triangle([a, b, c]: [[f32; 3]; 3], normals: [[f32; 3]; 3]) -> [[f32; 3]; 3] {
    let [p, q, r] = [a, b, c].map(Vec3::from_array);
    let authored: Vec3 = normals.into_iter().map(Vec3::from_array).sum();
    if (q - p).cross(r - p).dot(authored) < 0.0 { [a, c, b] } else { [a, b, c] }
}

/// Immutable bind-space triangles assigned to one dominant skinning bone.
/// Blended triangles are a rigid AO proxy, not a replacement for skinning.
/// Shared by all instances of this registered GLM mesh, built only for AO.
#[derive(Clone, Debug)]
pub struct GlmAoGroup {
    pub bone: u32,
    /// From the knee down.
    pub lower_leg: bool,
    pub triangles: TriangleList,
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
    pub fn vertex_translation(&self) -> Option<glam::Vec3> {
        if self.geometry_source == ModelGeometrySource::TranslatedFx {
            return self.lighting_origin.map(|origin| Vec3::from_array(crate::scene::render_position(origin)));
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
    pub fn compiled(model: u32) -> Self {
        Self {
            model,
            origin: [0.0; 3],
            axis: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
            is_portal_entity: false,
        }
    }

    /// Render-space position of a compiled render-space point.
    pub fn transform_point(&self, render: [f32; 3]) -> [f32; 3] {
        let local = scene::jka_position(render);
        let world = self.rotate(local);
        scene::render_position([
            world[0] + self.origin[0],
            world[1] + self.origin[1],
            world[2] + self.origin[2],
        ])
    }

    pub fn transform_normal(&self, render: [f32; 3]) -> [f32; 3] {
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
    pub fn rt_transform(&self) -> [f32; 12] {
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
#[derive(Clone, Debug, PartialEq)]
pub struct TransientLight {
    /// Diagnostic-only provenance copied from the CGame/FX submission.
    pub kind: jka_render_core::effects::FxLightKind,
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
    pub spot: Option<jka_render_core::effects::FxSpotLight>,
    pub segment: Option<[[f32; 3]; 2]>,
    pub blade_segments: Option<Arc<[jka_render_core::effects::FxLightSegment]>>,
}

impl TransientLight {
    /// Shared FX-to-renderer conversion for gameplay and menu scenes.
    pub fn from_fx(light: &jka_render_core::effects::FxLight) -> Option<Self> {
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
            spot: light.spot.map(|spot| jka_render_core::effects::FxSpotLight {
                direction: scene::render_position(spot.direction),
                ..spot
            }),
            segment: light.segment.map(|ends| ends.map(scene::render_position)),
            blade_segments: light.blade_segments.as_ref().map(|blades| {
                blades
                    .iter()
                    .map(|blade| jka_render_core::effects::FxLightSegment {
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
pub const MAX_CLOUD_FOREGROUND_BLADES: usize = 8;
/// Identity of an authored menu view, carried with its actual draw snapshot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrontendSceneToken {
    pub request_id: u64,
    pub generation: u64,
    pub viewport: [u32; 2],
    pub camera: [u32; 6],
}
/// One model's impostor bake (`crate::impostor`, spherical grid): albedo (sRGB, a = coverage) and normal + depth
/// atlases of the same size and mip count. `key` is the bake's content hash.
pub struct StaticImpostorAtlas {
    pub key: u64,
    pub size: u32,
    pub mips: u32,
    /// BC3 levels, largest first.
    pub albedo: Arc<[u8]>,
    /// As `albedo`: rgb = model-space normal * 0.5 + 0.5, a = depth toward the eye.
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScreenshotFormat {
    Jpeg,
    Png,
}
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct RayTracedRigidMeshKey {
    pub asset_key: Arc<str>,
    pub surface_index: u32,
    pub frame: u32,
    pub non_opaque: bool,
}
