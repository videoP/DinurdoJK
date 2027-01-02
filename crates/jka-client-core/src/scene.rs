//! scene module facade. Implementations are grouped by responsibility.
// Retain the existing facade API, including entry points used by external callers or tests.
use entities::parse_map_f32;
use lighting::{
    map_world_lighting, Q3MAP_LIGHTMAP_BYTE_SCALE, Q3MAP_LINEAR_SCALE, Q3MAP_POINT_SCALE,
};
use lighting::{q3map_color_normalize, Q3MAP_FALLOFF_TOLERANCE};
use source_map::brushes::FALLBACK_TEXTURE_SIZE;
#[allow(unused_imports)]
pub use source_map::brushes::{ReconstructedBrush, ReconstructedFace};
#[allow(unused_imports)]
pub use source_map::prepare::{prepare_map_asset, prepare_map_file};
#[allow(unused_imports)]
pub use vegetation::SurfaceSpriteEffectTriangle;
pub mod cache;
pub mod collision;
pub mod sub_bsp;
pub mod inline_instances;
pub use sub_bsp::{prepare_source_with_sub_bsps, prepare_source_with_sub_bsps_and_shader_hook, server_bsp_names, sub_bsp_configstring_command};
pub mod entities;
pub mod environment;
pub mod menu_look;
pub use menu_look::{default_fx_placements, default_prop_placements, menu_stage, menu_props_dependency, MenuStage};
pub mod geometry;
pub mod hmm;
pub mod lighting;
pub mod glow_estimate;
pub mod ground_debris;
pub mod ground_layers;
pub mod memory;
pub mod lightmaps;
use lightmaps::{overbright_rgb, shift_lightmap_rgba};
pub mod material_batches;
pub mod prepare;
pub mod deep_snow;
pub mod river_promotion;
pub mod reflections;
pub mod seabed;
pub mod shader_remap;
pub mod source;
pub mod source_map;
pub mod saber_color;
pub mod vegetation;
pub mod surface_sprite_bake;
pub mod visibility;
pub use cache::FoldHasher;
pub use shader_remap::{
    apply_shader_remaps_in_place, apply_reverse_lightmap_collapse_in_place,
    expand_additive_stage_fusion_in_place, fuse_additive_stage_fusion_in_place,
    canonical_shader_name, prepare_remap_plan, ShaderRemapState,
    apply_bsp_diffuse_lighting_in_place,
};
use cache::{map_content_hash, static_bsp_ao_cache_info, StageFingerprint};
pub use cache::sun_caster_texture_mask;
pub use cache::{PrepStageKeys, StaticBspAoCacheInfo};
use collision::bsp_physics_collision_mesh;
pub use collision::{prepare_collision_render_mesh, prepare_physics_collision, river_collision_triangles, RiverMapInput};
pub use collision::{ninja_fire_world_brushes, prepare_collision_debug};
pub use jka_render_core::coordinates::{jka_position, render_position};
pub use entities::SkyPortal;
pub use entities::{append_authored_ocean_planes, bsp_brush_entities};
use entities::{
    bsp_dynamic_lights, bsp_fx_runners, bsp_sky_portal, bsp_world_effect_registrations,
    bsp_worldspawn_distance_cull, load_movement, map_dynamic_lights,
    map_world_effect_registrations, map_worldspawn_distance_cull, parse_light_triplet,
};
#[cfg(test)]
use entities::{dynamic_light_from_values, map_dynamic_light, parse_distance_cull};
use environment::{
    bsp_glow_points, bsp_heat_triangles, bsp_weather_occlusion_source, GRASS_FULL_DENSITY_SPACING, GRASS_MAX_BLADES_PER_TRIANGLE,
    GRASS_MAX_SPACING, GRASS_MIN_SPACING, GRASS_PATCH_SIZE, GRASS_REFERENCE_SPRITE_DENSITY,
};
use geometry::{
    mark_surfaces_from_batches, Geometry, GrassPatchKey, GrassWorkerPatchKey, GroupKey,
    PlanarGroupKey, WorldGeometryChunk,
};
#[cfg(test)]
use lighting::append_surface_light_triangle;
use lighting::{
    append_world_flare_shadow_sources, bsp_surface_lights, prepare_static_light_grid,
    smoothstep_range, ProbeFill, STATIC_BSP_AO_CACHE_VERSION,
};
use lightmaps::{
    embedded_deluxe_mapping, embedded_deluxemap_texture, embedded_lightmap_texture,
    external_lightmap_pages, hdr_lightmap_indexed, load_external_lightmap, neutral_deluxemap,
    try_load_external_deluxemap, try_load_hdr_lightmap,
};
pub use material_batches::append_sky_batches;
pub use material_batches::additive_fusion_rejection_reason;
pub use material_batches::expand_opaque_stacks;
use material_batches::{
    append_material_batches, append_static_lightstyle_batch, static_extra_lightstyle_eligible,
    class_for, material_debug_info,
    material_has_promotable_environment_stage,
    material_render_is_guaranteed_discarded, prepared_stages, resolved_bsp_surface_fog,
    recover_impossible_masked_depth_seed, stage_batch,
};
use material_batches::can_fold_jka_lightmap_pair;
#[cfg(test)]
use material_batches::can_fold_jka_diffuse_lightmap_pair;
#[cfg(test)]
use shader_remap::fold_reverse_lightmap_batches;
#[cfg(test)]
use material_batches::{
    authored_environment_composite, blend_for, can_fold_openjk_reverse_lightmap_modulate_pair,
    effective_world_cull, stage_class, stage_pipeline, stage_audit_class,
};
#[cfg(test)]
pub use prepare::prepare_with_seed;
pub use prepare::{
    prepare, prepare_steam_audio_scene, prepare_with_jobs_options, prepare_with_options,
};
pub use prepare::vercidium_solid_mesh;
#[cfg(test)]
use reflections::planar_batch_plane;
use reflections::{
    assign_planar_reflection_planes, assign_reflection_probes, bsp_portal_surface_anchors,
    cache_reflection_decisions, load_reflection_probes, log_reflection_cache,
    map_portal_surface_anchors, planar_group_key, retain_authored_planar_mirrors,
};
#[cfg(test)]
use source::render_sun;
use source::{authored_sky_light, authored_sun, map_asset_name, validate_map_name};
pub use source_map::brushes::reconstruct_brush;
use source_map::brushes::{
    face_uv, is_utility_shader, map_chunk_key, map_vec, reconstruct_source_brushes,
    shader_is_render_utility, source_collision_brush, MapGeometry, MapGroupKey, MapMaterial,
};
#[cfg(test)]
use source_map::brushes::{
    source_face_collision_flags, SOURCE_CONTENTS_OPAQUE, SOURCE_CONTENTS_PLAYERCLIP,
    SOURCE_CONTENTS_SOLID,
};
use source_map::geometry::{
    add_bounds, canonical_map_shader, map_spawn_points, material_uv_size, push_face_triangles,
};
#[cfg(test)]
use source_map::prepare::prepare_map_document;
pub use source_map::prepare::{prepare_source, prepare_source_with_jobs};
pub use vegetation::{GrassPlanting, SurfaceSpriteEffectEmitter};
use vegetation::{
    collect_grass_emitters, collect_surface_sprite_effect_emitters, grass_ground_albedo_tint,
    grass_lightmap_sources, grass_local_fog_slots,
};
pub use visibility::auto4_audit_lines;
pub use visibility::{auto4_source_bounds, draw_batches_share_state};
use visibility::{build_prepared_portal_draw_plan, order_pvs_pieces, pvs_signature};

// RBSP -> immutable render data. This runs once when a map is loaded.
use crate::{
    lightmap_atlas::Atlas,
    map_jobs::MapJobPool,
    materials::{
        self, BlendFactor, CullMode, MaterialStage, StageTexture, SurfaceMaterial, TextureData,
        Textures,
    },
    thread_activity::Task,
    weather::fog::{
        bsp_fog_params, bsp_global_fog_num, bsp_global_fog_params,
        material_legacy_additive_only,
        stage_fog_color_override, FogColorOverride,
    },
};
use bytemuck::{Pod, Zeroable};
use glam::{DVec3, Vec3};
use jka_assets::{
    bsp::{Bsp, SurfaceKind, Visibility, MAX_FILE_BYTES},
    map::{
        MapBrush, MapDocument, MapFace, Plane as MapPlane, TextureProjection, MAX_MAP_FILE_BYTES,
    },
    pk3::AssetSearchPath,
    shader::{AlphaGen, RgbGen, Shader, Sun as ShaderSun, TcGen, TcMod},
};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    fs,
    ops::Range,
    path::{Path, PathBuf},
    sync::Arc,
    time::Instant,
};

const LIGHTMAP_BY_VERTEX: i32 = -3;
// Surface emitters are expensive when all of them are evaluated as real-time
// clustered lights. Keep a small per-source hot-path budget.
const MAX_REALTIME_SURFACE_LIGHTS: usize = 16;
const MAX_SURFACE_LIGHT_SUBDIVISION_DEPTH: u8 = 8;

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub struct GpuVertex {
    pub position: [f32; 3],
    pub uv: [f32; 2],
    pub lightmap_uv: [f32; 2],
    pub normal: [f32; 3],
    pub color: [f32; 4],
    /// Legacy per-vertex scalar slot. The BSP renderer uses this as cached static AO;
    /// material alpha cutoff is supplied separately in MaterialUniform.
    pub alpha_cutoff: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DrawClass {
    Sky,
    Opaque,
    Mask,
    Transparent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BlendMode {
    Opaque,
    Custom(BlendFactor, BlendFactor),
}

/// Source modulation policy shared by ordinary and fused BSP stages. The
/// renderer selects encoded destination blending separately, preserving the
/// authored source alpha and independent texture-coordinate animations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LegacyRgbCompositing {
    Linear,
    ExactFusedOverlay,
    EncodedAdditiveSource,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PipelineKey {
    /// Shader-specific entry point; ordinary materials compile without legacy conversion.
    pub legacy_srgb_three_stage: bool,
    /// Number of coalesced consecutive additive shader stages (0 = ordinary).
    pub additive_fusion_count: u8,
    /// Dedicated full-camera billboard entry, absent from normal BSP pipelines.
    pub auto_sprite: bool,
    /// Dedicated vertex shader for TaystJK autoSprite2, absent from normal BSP pipelines.
    pub auto_sprite2: bool,
    /// `deformVertexes` vertex entry (`DrawBatch::deforms`); never executes in ordinary PSOs.
    pub deform_move: bool,
    /// True only for a sky outerbox with six authored images. Selects the
    /// minimal, no-discard sky fragment entry point, never a renderer path.
    pub sky_outer: bool,
    pub class: DrawClass,
    pub blend: BlendMode,
    pub cull: CullMode,
    pub offset: bool,
    pub depth_write: bool,
    pub depth_equal: bool,
    /// `depthFunc disable`, specialized only for authored BSP stages.
    pub depth_test_disabled: bool,
}

impl PipelineKey {
    /// Authored ocean batches and the renderer's ocean lookup must use the
    /// same PSO key, including depth, culling and special-stage flags.
    pub fn authored_ocean() -> Self {
        Self {
            legacy_srgb_three_stage: false,
            additive_fusion_count: 0,
            auto_sprite: false,
            auto_sprite2: false,
            deform_move: false,
            sky_outer: false,
            class: DrawClass::Transparent,
            blend: BlendMode::Opaque,
            cull: CullMode::None,
            offset: false,
            depth_write: true,
            depth_equal: false,
            depth_test_disabled: false,
        }
    }
}

impl DrawBatch {
    /// Batch form of `SurfaceMaterial::resolve_exclusive_liquid` (slime > lava > water),
    /// for flags merged after stage batching (shader remaps).
    pub fn resolve_exclusive_liquid(&mut self) {
        if self.acid_slime {
            self.thermal_lava = false;
        }
        if self.acid_slime || self.thermal_lava {
            self.water = false;
            self.water_deformed = false;
            self.water_primary = false;
            self.water_overlay = false;
        }
    }

    /// Cutouts replace covered pixels just like opaque surfaces. Their alpha
    /// test must not disable authored normal/material maps at uniform upload.
    pub fn pbr_eligible(&self) -> bool {
        !self.texture_is_lightmap
            && !self.texture_is_white
            && matches!(self.pipeline.class, DrawClass::Opaque | DrawClass::Mask)
            && self.pipeline.blend == BlendMode::Opaque
            && matches!(self.tc_gen, TcGen::Base)
    }

    /// A non-lightmapped *world* additive stage which consumes a fixed or
    /// animated RGB generator instead of BSP vertex RGB. For baked sky lighting
    /// it may use the cached sky gain without changing its authored rgbGen,
    /// alphaGen, blending, or texture animation. Eligibility of its shared
    /// vertex range and exclusion of inline/actual lightmap users are checked
    /// by the world upload and sun baker, not by this stage predicate alone.
    pub fn baked_sky_additive_stage(&self) -> bool {
        matches!(self.pipeline.class, DrawClass::Transparent)
            && matches!(self.pipeline.blend,
                BlendMode::Custom(BlendFactor::SrcAlpha, BlendFactor::One)
                | BlendMode::Custom(BlendFactor::One, BlendFactor::One))
            && matches!(self.rgb_gen, RgbGen::Const | RgbGen::Wave(_))
            && !self.modulate_lightmap && !self.texture_is_lightmap
            && self.lightstyle_slot == 0
            && !matches!(self.tc_gen, TcGen::Lightmap)
            && self.authored_ocean.is_none()
    }

    /// Whether this resolved BSP stage can affect the scene color or depth.
    ///
    /// A server shader remap to `clear` (`GL_ZERO GL_ONE`, without depthWrite)
    /// changes neither framebuffer color nor depth. A diagnostic wireframe
    /// must not resurrect that invisible stage. Do not suppress fused stages:
    /// their other shader inputs may still contribute visible pixels.
    ///
    /// This is only a submission decision. Keep all BSP vertices/indices in
    /// their immutable map cache, since remaps can be removed at runtime.
    pub fn contributes_to_world_wireframe(&self) -> bool {
        self.pipeline.depth_write
            || !matches!(
                self.pipeline.blend,
                BlendMode::Custom(BlendFactor::Zero, BlendFactor::One)
            )
            || !self.additive_companions.is_empty()
            || self.legacy_srgb_overlay.is_some()
    }

    /// Evaluated when uploading this draw's material uniform, not per frame
    /// pixel. Modern promoted ocean and opaque/PBR stages remain linear.
    pub fn legacy_rgb_compositing(&self) -> LegacyRgbCompositing {
        if self.pipeline.legacy_srgb_three_stage {
            debug_assert!(self.legacy_srgb_overlay.is_some() || self.opaque_stack());
            return LegacyRgbCompositing::ExactFusedOverlay;
        }
        if self.authored_ocean.is_none()
            && matches!(self.pipeline.blend,
                BlendMode::Custom(BlendFactor::SrcAlpha, BlendFactor::One)
                | BlendMode::Custom(BlendFactor::One, BlendFactor::One))
        {
            return LegacyRgbCompositing::EncodedAdditiveSource;
        }
        LegacyRgbCompositing::Linear
    }

    /// TaystJK ComputeColors + GL_MODULATE multiply the stored texel bytes by
    /// the stage's rgbGen bytes (tr_shade.cpp CGEN_VERTEX etc.). For a
    /// non-identity generator that product must be taken in encoded space; a
    /// product of sRGB-decoded factors diverges toward black. Identity stages
    /// are the texel itself and keep the hardware-decoded path.
    /// Stages whose source is substituted (planar/environment, glass, promoted
    /// ocean, lightmap) or composed elsewhere (exact three-stage) stay linear.
    pub fn legacy_encoded_modulation(&self) -> bool {
        let rgb = &self.color[..3];
        let non_identity = match self.rgb_gen {
            RgbGen::Identity | RgbGen::LightingDiffuse | RgbGen::LightingDiffuseEntity => false,
            RgbGen::IdentityLighting | RgbGen::Const => rgb != [1.0; 3],
            RgbGen::Vertex | RgbGen::ExactVertex | RgbGen::OneMinusVertex | RgbGen::Wave(_) => true,
        };
        non_identity
            && self.pipeline.class != DrawClass::Sky
            && !self.texture_is_lightmap
            && !matches!(self.tc_gen, TcGen::Lightmap | TcGen::Environment)
            && !self.planar_reflection
            && !self.planar_environment_candidate
            && !self.glass_primary
            && (!self.pipeline.legacy_srgb_three_stage || self.opaque_stack())
            && self.authored_ocean.is_none()
    }

    /// Opaque stage carrying its following blended stages as companions, which
    /// the fragment shader composites in display space. Shares the three-stage
    /// entry point; that fold uses `legacy_srgb_overlay` instead.
    pub fn opaque_stack(&self) -> bool {
        self.pipeline.legacy_srgb_three_stage && !self.additive_companions.is_empty()
    }

    /// The map's own imitation of water fog: a plain picture blended over the lit surface by
    /// height, stretched over far more units than any surface detail (costadelsol's
    /// `depthfade.tga`). It is unlit, so it glows where the light under water has faded.
    pub fn height_fade(&self) -> bool {
        /// Units one repeat of the picture covers, at least.
        const STRETCH: f32 = 512.0;
        let TcGen::Vector(s, t) = self.tc_gen else { return false; };
        let level = |v: [f32; 3]| v[2] == 0.0;
        let upright = |v: [f32; 3]| v[2] != 0.0 && v[0] == 0.0 && v[1] == 0.0;
        self.lit_overlay
            && self.pipeline.blend == BlendMode::Custom(BlendFactor::SrcAlpha, BlendFactor::OneMinusSrcAlpha)
            && (level(s) && upright(t) || upright(s) && level(t))
            && s.iter().chain(&t).all(|v| v.abs() <= 1.0 / STRETCH)
            && matches!(self.rgb_gen, RgbGen::Identity | RgbGen::IdentityLighting | RgbGen::Const)
            && !self.texture_is_lightmap && !self.authored_glow && self.animation.is_none()
    }

    /// Authored stages this one draw represents.
    pub fn represented_stages(&self) -> usize {
        if self.legacy_srgb_overlay.is_some() { 3 } else { 1 + self.additive_companions.len() }
    }
}

pub const REFLECTION_CACHE_PROBE: u8 = 1 << 0;
pub const REFLECTION_CACHE_SSR: u8 = 1 << 1;
pub const REFLECTION_CACHE_PLANAR: u8 = 1 << 2;

/// Map-authored misc_portal_camera resolved through misc_portal_surface's target.
/// Coordinates and direction are converted to the renderer's Y-up convention.
/// Values are computed once at map preparation, never looked up by texture name.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PortalCamera {
    pub surface_origin: [f32; 3],
    pub camera_origin: [f32; 3],
    pub camera_forward: [f32; 3],
    pub roll_degrees: f32,
    pub rotation_speed: f32,
    pub swing: bool,
}

#[derive(Debug, Clone)]
pub struct DrawBatch {
    pub vertices: Range<u32>,
    /// First prepared stage of an authored surface. Competitive mode keeps this
    /// stage and omits siblings without altering the saved prepared material.
    pub competitive_primary_stage: bool,
    /// Shitter-prepared world only (`MapPrepareOptions::shitter_world`): 1 for
    /// the orange wall material, 2 for the gray walkable one, 0 for authored.
    pub shitter_grid: u8,
    /// Exact BSP shader-table index that produced this draw. Kept only as
    /// developer/debug metadata so the surface inspector never has to infer a
    /// material from the stage texture name.
    /// `u32::MAX` means this came from the source-.map path rather than a BSP.
    pub bsp_shader_index: u32,
    /// Exact material-debug entry for `bsp_shader_index`; `u32::MAX` when absent.
    /// Two packed u32s keep this developer metadata to 8 bytes per draw batch.
    pub material_debug_index: u32,
    pub surface_material: u8,
    /// Only render with Force Seeing; also isolates AUTO/PVS merged batches.
    pub force_sight_only: bool,
    pub thermal_lava: bool,
    pub acid_slime: bool,
    pub thermal_emission: u8,
    /// This *stage*, not the whole surface, has additive/screen emission.
    /// Distinct from authored_glow: regular JKA bloom never picks it up.
    pub thermal_source_stage: bool,
    /// Alpha or `$lightmap` stage over an opaque base that takes weather snow: it fades
    /// where snow lies. On the opaque base itself: a `$lightmap` stage follows.
    pub weather_ground_overlay: bool,
    /// Ground color (the opaque base or an alpha stage over it) that a later `$lightmap` stage lights.
    pub under_lightmap: bool,
    /// Some of this shader's ground lies on the bed of the map's ocean (`scene::seabed`): r_seabed can paint it.
    pub seabed: bool,
    /// `q3map_dinurdoSnowDepth`: this shader's ground was raised to the snow's depth and takes tracks (`scene::deep_snow`).
    pub deep_snow: bool,
    /// First and only pass of an explicitly authored Glass material.
    pub glass_primary: bool,
    pub glass_tint: [f32; 3],
    pub glass_reflectance: f32,
    /// Map-load classification: all stages of an opaque, depth-seeding
    /// material must finish before fullscreen cloud attenuation. A blended
    /// sibling stage does not make the *whole* material transparent.
    pub opaque_composite_before_clouds: bool,
    /// Alpha overlay on an already lit opaque surface (see
    /// `lit_overlay_trailing_stages`): drawn behind the cloud multiplier, but
    /// still part of the surface for ocean absorption, so it must not be
    /// deferred past the underwater optics capture.
    pub lit_overlay: bool,
    /// Post-$lightmap environmental overlays that should follow the cached
    /// world sky gain without changing their authored RGB/alpha generators.
    /// Computed from stage order once during material preparation, not per frame.
    pub baked_sky_overlay: bool,
    /// The material's first stage is a depth-writing solid or cutout, whatever its
    /// sort or surfaceparms. Its stages may be deferred, but when the ocean optics
    /// run they must be part of the scene the water copies, absorbs and refracts.
    pub depth_seed: bool,
    /// Explicit TaystJK shader sort at/after SS_SEE_THROUGH (including
    /// `sort additive`). The complete stage chain, even an alpha-tested
    /// depth-writing base, must be presented in the late-sorted world queue.
    pub late_sorted_material: bool,
    /// Complete authored shader sort, fixed-point. Used only for safe reorder bounds.
    pub authored_sort_priority: i32,
    /// Image index when this stage samples a regular texture.
    pub texture: Option<usize>,
    /// For a safely fused authored lightmap/diffuse/vertex-alpha overlay, the
    /// secondary image is sampled through the otherwise unused sky-right slot.
    /// None leaves every original stage and binding unchanged.
    pub legacy_srgb_overlay: Option<usize>,
    /// Authored blended siblings folded into this one draw: an additive run, or
    /// the stages above an opaque base (`opaque_stack`). All retain their exact
    /// per-stage texture coordinates, rgb/alpha generators and shader clock.
    pub additive_companions: Vec<DrawBatch>,
    /// Pre-resolved animMap frame indices (absent for ordinary stages).
    pub animation: Option<materials::MaterialAnimation>,
    /// True when binding 0 should be the BSP lightmap instead of `texture`.
    pub texture_is_lightmap: bool,
    /// True when binding 0 should be the engine's neutral white texture.
    /// Keep this distinct from `texture == None`: the latter means a missing/
    /// unresolved regular image and must continue to use the missing-texture fallback.
    pub texture_is_white: bool,
    /// This stage is a safe receiver for DinurdoJK's optional fallback
    /// close-range detail texture. It is precomputed from authored material
    /// semantics so the fragment shader needs only one packed bit when the
    /// detail pipeline variant is active.
    pub detail_texture_eligible: bool,
    /// Optional linear-data enhancement maps associated with the material base image.
    pub normal_texture: Option<usize>,
    pub roughness_texture: Option<usize>,
    pub height_texture: Option<usize>,
    pub metallic_texture: Option<usize>,
    pub specular_texture: Option<usize>,
    pub emissive_texture: Option<usize>,
    pub height_from_alpha: bool,
    pub rmo_packed: bool,
    pub rmo_specular_alpha: bool,
    pub normal_scale: [f32; 2],
    pub roughness_override: Option<f32>,
    pub specular_reflectance: Option<[f32; 3]>,
    pub parallax_depth: f32,
    /// BSP lightmap page/atlas index for either an explicit `$lightmap` pass or
    /// the compact implicit base-texture Ã— lightmap path.
    pub lightmap: Option<usize>,
    /// 0: original BSP lightmap; 1..3: additive extra normal-style lightmap.
    /// Additional pages are prepared only for eligible multi-lightmap surfaces.
    pub lightstyle_slot: u8,
    /// True only for the compact implicit material path.
    pub modulate_lightmap: bool,
    /// 0=ordinary, 1=first $lightmap stage, 2=second diffuse stage of a
    /// strictly eligible *reverse* OpenJK lightmap modulation pair. Recorded
    /// on the map-preparation worker; the unmodified batches remain the
    /// pristine source for runtime A/B recipe rebuilds.
    pub reverse_lightmap_fold_role: u8,
    /// Detail-eligible *after* stripping the second stage blend. Preserve the
    /// authored-detail exclusion when deriving the optimized runtime recipe.
    pub reverse_lightmap_fold_detail: bool,
    /// Multi-stage material with an explicit `$lightmap` stage and no PBR
    /// companion maps: point/RT local lights are added once in the lightmap
    /// stage (which every other stage is multiplied by) instead of in the base
    /// stage, where later stages would overwrite them.
    pub dlight_in_lightmap_stage: bool,
    /// True when q3map stored this surface's baked lighting in BSP vertex colors
    /// (`LIGHTMAP_BY_VERTEX`), including compiled static-model/MD3 geometry.
    pub vertex_lit: bool,
    pub pipeline: PipelineKey,
    pub tc_gen: TcGen,
    pub tc_mods: Vec<TcMod>,
    pub rgb_gen: RgbGen,
    pub alpha_gen: AlphaGen,
    pub color: [f32; 4],
    pub alpha_cutoff: f32,
    /// BSP-only: recover an 8-bit alpha boundary that would otherwise make a
    /// masked depth-seeding stage impossible, leaving its depth-equal siblings
    /// with no pixels. Set once during map preparation, not in the shader parser.
    pub alpha_test_texture_only: bool,
    /// OpenJK/TaystJK shader remap animation origin. Renderer shader time is
    /// `refdef.floatTime - timeOffset`; zero is the normal authored timeline.
    /// This is resolved on the cold remap path, so normal draw submission has
    /// no shader-name lookup or remap branch.
    pub shader_time_offset: f32,
    pub shader_clamp_time: Option<f32>,
    /// `deformVertexes` steps; resolved once from the shader script.
    pub deforms: jka_assets::shader::VertexDeforms,
    pub no_picmip: bool,
    /// Exact JKA shader-stage `glow` marker.
    pub authored_glow: bool,
    /// Map-authored fog color and distance-to-opaque for the surface.
    pub fog: [f32; 4],
    /// Inward visible plane of the assigned local BSP fog (render space).
    pub fog_plane: [f32; 4],
    /// This surface explicitly references the BSP global-fog record.
    pub fog_is_global: bool,
    /// TaystJK FinishShader: early/see-through shaders or CONTENTS_FOG only.
    pub legacy_fog_pass: bool,
    /// Stageless CONTENTS_FOG face. Only the depth-tested fog pass draws it.
    pub fog_only: bool,
    /// OpenJK fixed-function fog-color override for this individual shader stage.
    pub fog_color_override: FogColorOverride,
    /// A single depth-writing color replacement can blend its local fog before output.
    pub blend_local_fog_in_stage: bool,
    /// Every authored stage adds light without replacing the destination.
    /// Such materials are fogged per stage in both Legacy modes, not redrawn.
    pub legacy_additive_only: bool,
    /// True when this material has a depth-writing stage, allowing its frontmost
    /// pixels to receive Legacy 1 global fog in the display-space post pass.
    pub global_fog_post_eligible: bool,
    /// Authored id Tech 3 portal/mirror surface. `planar_plane` is in renderer
    /// coordinates as xyz normal + plane d (`dot(n, p) + d = 0`).
    pub planar_reflection: bool,
    /// Authored `surfaceparm water`; eligible for FFT-ocean promotion.
    pub water: bool,
    /// Amplitude hint for ordinary water promotion, in map units.
    pub water_amplitude: f32,
    pub water_deformed: bool,
    /// Material-wide promotion; all stages deform identically.
    pub foliage_wind: bool,
    /// q3map2 lighting-only transparency metadata retained for future fidelity
    /// work; runtime sun visibility does not consume these authored compile flags yet.
    #[allow(dead_code)]
    pub alpha_shadow: bool,
    /// Compiler image for authored sunlight transmission, independent of stages.
    pub baked_shadow_texture: Option<usize>,
    #[allow(dead_code)]
    pub light_filter: bool,
    /// First authored stage used as the promoted-water replacement draw.
    pub water_primary: bool,
    /// A water-material sheet that is not itself a body of water (a shore-surf
    /// or foam overlay that fades to zero, or `surfaceparm water` with no water
    /// brush behind it). It is never promoted, and is hidden while it lies over
    /// a promoted ocean, which supplies its own surf and foam.
    pub water_overlay: bool,
    /// Owned by a promoted river (`r_rivers`), so no ocean pool takes it.
    pub river_promoted: bool,
    pub authored_ocean: Option<usize>,
    /// A `tcGen environment` stage whose source geometry is sufficiently planar
    /// to be promoted to the exact planar-reflection path when requested.
    pub planar_environment_candidate: bool,
    /// This authored material has a composite environment/blend effect.
    /// Ultra must not substitute a live planar image for any of its environment
    /// stages, even if another selected reflection plane crosses its triangles.
    pub authored_environment_composite: bool,
    pub planar_plane: [f32; 4],
    /// Origin of the untargeted misc_portal_surface that authorizes this mirror.
    /// id Tech 3 uses this portal entity position as the reflected view's PVS origin.
    pub planar_pvs_origin: [f32; 3],
    /// Resolved remote view for a targeted id Tech 3 portal; None for a mirror.
    pub portal_camera: Option<PortalCamera>,
    pub skybox: Option<[usize; 6]>,
    /// Nearest Rend2 reflection probe selected once at map preparation time.
    pub reflection_probe: Option<usize>,
    /// Probe origin in renderer coordinates and authored parallax radius.
    pub reflection_probe_position_radius: [f32; 4],
    /// Map-load reflection classification. This is deliberately view independent:
    /// realtime selection only spends work among techniques pre-approved here.
    pub reflection_cache_flags: u8,
    /// Cheap map-load roughness estimate used for SSR budgeting/debug. Exact PBR
    /// roughness still comes from the material textures in the shader.
    pub reflection_roughness_hint: f32,
    /// Camera-cluster visibility signature. Bit N is set when this batch may be
    /// visible from BSP cluster N. Empty for sources without compiled PVS.
    /// Shared: one bit per cluster (1.6 KB on 13k-cluster maps), and batches
    /// are cloned ~100k times per large-map upload (AUTO 4 recipes, caches).
    pub pvs_signature: std::sync::Arc<[u64]>,
    /// Portal-area membership. Bit N means some geometry in this batch belongs
    /// to BSP area N. All-zero means unknown/not-applicable and is therefore
    /// treated conservatively as visible.
    pub area_signature: [u64; 4],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PreparedPortalPlanBatchRef {
    /// One FULL PVS piece drawn from its own index range.
    Base(usize),
    /// One collapsed recipe: the visible FULL pieces of one MINIMAL batch.
    Merged(usize),
}

/// AUTO 4 recipe: the FULL pieces of one MINIMAL (coarse) batch that are
/// PVS-visible from some camera cluster, drawn as one physical indexed draw.
#[derive(Debug, Clone)]
pub struct PreparedPortalMergedVariant {
    /// FULL piece whose material/bind state the recipe draws with.
    pub representative: usize,
    /// Visible FULL pieces in vertex (= MINIMAL primitive) order.
    pub members: Vec<usize>,
    /// Physical index recipe. Stages of one surface share one geometry.
    pub geometry: usize,
    /// Union of member area signatures.
    pub area_signature: [u64; 4],
    /// Members carry different area signatures, so a closed areaportal can hide
    /// part of the recipe; the renderer then draws the members individually.
    pub area_mixed: bool,
    pub bounds_min: [f32; 3],
    pub bounds_max: [f32; 3],
}

/// One unique physical index recipe (a list of FULL piece ranges).
#[derive(Debug, Clone)]
pub struct PreparedPortalGeometry {
    pub members: Vec<usize>,
    /// Members are adjacent in vertex order, so FULL's existing index data
    /// already holds this recipe as one run and nothing has to be built.
    pub contiguous: bool,
}

#[derive(Debug, Clone, Default)]
pub struct PreparedPortalDrawPlan {
    pub variants: Vec<PreparedPortalMergedVariant>,
    pub geometries: Vec<PreparedPortalGeometry>,
    /// Unique static-world recipes. `plan_by_cluster` maps every BSP cluster to
    /// one entry here, so identical PVS rows never duplicate recipe storage.
    pub plans: Vec<Vec<PreparedPortalPlanBatchRef>>,
    pub plan_by_cluster: Vec<usize>,
    /// FULL pieces the plan was built over. Pieces appended afterwards (e.g.
    /// networked authored-ocean planes) carry no PVS and draw in every cluster.
    pub piece_count: usize,
    /// Index count of every non-contiguous geometry, i.e. the eager cost of
    /// collapsing all recipes at once. The renderer builds them lazily.
    pub packed_index_count: usize,
    pub reused_variant_hits: usize,
    pub reused_plan_hits: usize,
}

/// Member lists of a plan's recipes and of its geometries.
pub struct PortalPlanMembers {
    pub variants: Vec<Vec<usize>>,
    pub geometries: Vec<Vec<usize>>,
}

impl PreparedPortalDrawPlan {
    pub fn clone_members(&self) -> PortalPlanMembers {
        PortalPlanMembers {
            variants: self.variants.iter().map(|variant| variant.members.clone()).collect(),
            geometries: self.geometries.iter().map(|geometry| geometry.members.clone()).collect(),
        }
    }

    /// Move the member lists out; every count and index stays valid.
    pub fn take_members(&mut self) -> PortalPlanMembers {
        PortalPlanMembers {
            variants: self.variants.iter_mut().map(|variant| std::mem::take(&mut variant.members)).collect(),
            geometries: self.geometries.iter_mut().map(|geometry| std::mem::take(&mut geometry.members)).collect(),
        }
    }

    /// FULL batch a recipe takes its material, pipeline and bind state from.
    /// `static_pieces`: FULL batches ahead of the inline models.
    pub fn recipe_piece(&self, recipe: &PreparedPortalMergedVariant, static_pieces: usize) -> usize {
        if recipe.representative < self.piece_count.min(static_pieces) { recipe.representative } else { 0 }
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct SpawnPoint {
    pub position: [f32; 3],
    pub yaw: f32,
    /// `info_player_deathmatch` spawnflag 1 ("initial").
    pub initial: bool,
    /// `nohumans 1`: bot-only spot.
    pub no_humans: bool,
    /// Synthetic world-bounds spawn when the map has no deathmatch spawn.
    /// Offline JK2 exploration starts in noclip at this potentially solid point.
    pub fallback: bool,
}

/// OpenJK's FFA spawn choice for a human player (`SelectInitialSpawnPoint` /
/// `SelectRandomFurthestSpawnPoint`). `avoid` is the position to stay away
/// from (`ps.origin`; JKA passes the world origin for the initial spawn).
/// Returns an index into `spawns`. `random` yields a value in `[0, 1)`.
///
/// Initial: the first non-`nohumans` spot flagged initial, otherwise the
/// furthest-spot rule. Furthest: rank every usable spot by distance from
/// `avoid` and pick randomly from the furthest half. Spots do not telefrag in
/// solo, so `SpotWouldTelefrag` has nothing to reject.
pub fn select_spawn_index(
    spawns: &[SpawnPoint],
    avoid: [f32; 3],
    initial: bool,
    random: f32,
) -> Option<usize> {
    const MAX_SPAWN_POINTS: usize = 128;
    let usable = |spawn: &SpawnPoint| !spawn.no_humans;
    if initial {
        if let Some(index) = spawns
            .iter()
            .position(|spawn| usable(spawn) && spawn.initial)
        {
            return Some(index);
        }
    }
    let mut ranked: Vec<(f32, usize)> = spawns
        .iter()
        .enumerate()
        .filter(|(_, spawn)| usable(spawn))
        .take(MAX_SPAWN_POINTS)
        .map(|(index, spawn)| {
            let delta = std::array::from_fn::<f32, 3, _>(|axis| spawn.position[axis] - avoid[axis]);
            (
                delta[0] * delta[0] + delta[1] * delta[1] + delta[2] * delta[2],
                index,
            )
        })
        .collect();
    if ranked.is_empty() {
        // JKA falls back to the first spot rather than refusing to spawn.
        return (!spawns.is_empty()).then_some(0);
    }
    ranked.sort_by(|a, b| b.0.total_cmp(&a.0));
    let half = (ranked.len() / 2).max(1);
    let pick = ((random.clamp(0.0, 0.999_999) * half as f32) as usize).min(half - 1);
    Some(ranked[pick].1)
}

/// Server-facing representation of a map-authored `fx_runner`. Values remain
/// in JKA coordinates because the local-server shim publishes them through the
/// same protocol/CGame boundary as a remote game server.
#[derive(Debug, Clone)]
pub struct MapFxRunner {
    /// Untargeted continuous fixtures can supply a stable optional lightmap baseline.
    pub bake_static: bool,
    /// Original BSP entity index. Used only by the local-server shim to preserve
    /// G_EffectIndex registration order with fx_rain/fx_snow/fx_wind.
    pub source_entity_index: usize,
    pub effect: String,
    pub origin: [f32; 3],
    pub angles: [f32; 3],
    pub delay_ms: i32,
    pub random_ms: i32,
    pub spawnflags: i32,
}

/// One server-side map weather registration, retaining the source entity order
/// so the local-server shim can reproduce G_EffectIndex ordering exactly.
#[derive(Debug, Clone)]
pub struct MapWorldEffectRegistration {
    pub source_entity_index: usize,
    pub effect: String,
}

/// A BSP entity whose `model` key names an inline model (`*N`), kept as the
/// spawn variables the game module would see. The local server shim runs its
/// port of the OpenJK spawn functions over these; a remote server sends the
/// resulting ET_MOVER entities in its snapshots instead. The point entities
/// that pass a use along to movers (target_relay, trigger_always, ...) are
/// kept too, with `model` 0 and no bounds.
#[derive(Debug, Clone)]
pub struct MapBrushEntity {
    pub model: u32,
    /// CM_ModelBounds of the inline model in JKA units (`r.mins`/`r.maxs`).
    pub mins: [f32; 3],
    pub maxs: [f32; 3],
    /// A func_train's path: `corners[0]` is the entity named by `target`,
    /// linked like Think_SetupTrainTargets. Empty for every other class.
    pub train_corners: Vec<TrainCorner>,
    pub spawn_vars: Vec<(String, String)>,
}

/// One path_corner of a func_train route (JKA units).
#[derive(Debug, Clone, PartialEq)]
pub struct TrainCorner {
    pub origin: [f32; 3],
    /// `speed` key: 0 means use the train's own speed.
    pub speed: f32,
    /// `wait` key in seconds before moving on.
    pub wait: f32,
    /// Index of the next corner (`nextTrain`); a cycle points back into the list.
    pub next: Option<usize>,
}

#[derive(Debug, Clone)]
pub enum MapSource {
    /// A compiled BSP resolved through the JKA virtual asset search path.
    Bsp(String),
    /// A source .map resolved through the same virtual asset search path.
    Map(String),
    /// Explicit OS path escape hatch for source maps outside GameData search paths.
    MapFile(PathBuf),
    /// Unsaved source-map editor preview. The path remains the real loose .map
    /// identity for materials/debugging, while geometry comes from the editor's
    /// in-memory working text. Never written here.
    MapEditPreview { path: PathBuf, text: Arc<str> },
}

impl MapSource {
    pub fn from_map_argument(argument: &str) -> Result<Self, String> {
        let mut value = argument.trim().replace('\\', "/");
        if value.to_ascii_lowercase().starts_with("maps/") {
            value = value[5..].to_owned();
        }
        let lower = value.to_ascii_lowercase();
        let source = if lower.ends_with(".map") {
            Self::Map(value[..value.len() - 4].to_owned())
        } else if lower.ends_with(".bsp") {
            Self::Bsp(value[..value.len() - 4].to_owned())
        } else if value
            .rsplit('/')
            .next()
            .is_some_and(|leaf| leaf.contains('.'))
        {
            return Err("Map extension must be .bsp or .map".into());
        } else {
            // Preserve classic JKA behavior: an extensionless map command means BSP.
            Self::Bsp(value)
        };
        match &source {
            Self::Bsp(name) | Self::Map(name) => validate_map_name(name)?,
            Self::MapFile(_) | Self::MapEditPreview { .. } => unreachable!(),
        }
        Ok(source)
    }

    pub fn label(&self) -> String {
        match self {
            Self::Bsp(name) => format!("{name}.bsp"),
            Self::Map(name) => format!("{name}.map"),
            Self::MapFile(path) | Self::MapEditPreview { path, .. } => path.display().to_string(),
        }
    }
}

/// Fast path for a completed vote prewarm. Called ONLY on the map-loader
/// thread, after the server has sent its authoritative map request. This
/// validates both the complete asset namespace and the actual BSP bytes.
/// A mismatch uses normal seeded preparation (including stage fingerprints).
pub fn vote_prepared_map_still_current(
    root: &Path,
    game: Option<&Path>,
    source: &MapSource,
    options: MapPrepareOptions,
    prepared: &PreparedMap,
) -> Result<bool, String> {
    let MapSource::Bsp(name) = source else { return Ok(false) };
    let Some(index_at_vote) = prepared.vote_prepared_vfs.as_ref() else { return Ok(false) };
    if !prepared.sub_bsp_names.is_empty() || prepared.map_hash == 0 { return Ok(false) }
    let mut assets = AssetSearchPath::open_game(root, game).map_err(|e| e.to_string())?;
    assets.set_allow_asset_overrides(options.allow_asset_overrides);
    if &assets.index_token() != index_at_vote { return Ok(false) }
    let asset_name = map_asset_name(name, "bsp")?;
    let Some(asset) = assets.read(&asset_name, MAX_FILE_BYTES).map_err(|e| e.to_string())? else {
        return Ok(false);
    };
    Ok(map_content_hash(&asset.bytes) == prepared.map_hash)
}

pub fn verify_map_source_exists(
    root: &Path,
    game: Option<&Path>,
    source: &MapSource,
) -> Result<(), String> {
    match source {
        MapSource::Bsp(name) => {
            let asset_name = map_asset_name(name, "bsp")?;
            let assets =
                AssetSearchPath::open_game(root, game).map_err(|error| error.to_string())?;
            if assets.contains_qpath(&asset_name) {
                Ok(())
            } else {
                Err(format!(
                    "Map {asset_name} not found on the game/base asset search path"
                ))
            }
        }
        MapSource::Map(name) => {
            let asset_name = map_asset_name(name, "map")?;
            let assets =
                AssetSearchPath::open_game(root, game).map_err(|error| error.to_string())?;
            if assets.contains_qpath(&asset_name) {
                Ok(())
            } else {
                Err(format!(
                    "Source map {asset_name} not found on the game/base asset search path"
                ))
            }
        }
        MapSource::MapFile(path) => {
            if path.is_file() {
                Ok(())
            } else {
                Err(format!("Loose map {} not found", path.display()))
            }
        }
        MapSource::MapEditPreview { path, text } => {
            if !path.is_file() {
                return Err(format!("Loose map {} not found", path.display()));
            }
            if text.len() > MAX_MAP_FILE_BYTES {
                return Err(format!(
                    "Edited map preview {} exceeds {} MiB limit",
                    path.display(),
                    MAX_MAP_FILE_BYTES / (1024 * 1024)
                ));
            }
            Ok(())
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct MapFileStats {
    pub entities: usize,
    pub brushes: usize,
    pub world_brushes: usize,
    pub grouped_world_brushes: usize,
    pub rendered_faces: usize,
    pub utility_faces_skipped: usize,
    pub skipped_entity_brushes: usize,
    pub patches_skipped: usize,
    pub degenerate_faces: usize,
    pub skipped_brushes: usize,
    pub spatial_chunks: usize,
    pub geometry_groups: usize,
    pub draw_batches: usize,
    pub collision_brushes: usize,
    pub spatial_batching: bool,
    pub worker_count: usize,
    pub reconstruction_ms: f64,
}

/// One inline BSP model's slice of `PreparedMap::inline_vertices` and
/// `PreparedMap::inline_batches`.
#[derive(Debug, Clone)]
pub struct InlineModelGeometry {
    /// BSP model number, i.e. an ET_MOVER's `modelindex` when solid == SOLID_BMODEL.
    pub model: u32,
    pub vertices: Range<u32>,
    pub batches: Range<usize>,
}

/// First server-imported model handle and lightmap page. Everything before
/// this boundary belongs to the main BSP and its authored lighting context.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SubBspBoundary {
    pub model: u32,
    pub lightmap: usize,
}

#[derive(Debug, Clone, Default)]
pub struct BspMapStats {
    /// OpenJK `cgs.inlineModelMidpoints`, indexed by inline model number
    /// (`*N`, entity `modelindex`). CGame places brush-model loop sounds at
    /// `lerpOrigin + midpoint`, since mover origins are relative offsets.
    pub inline_model_midpoints: std::sync::Arc<[[f32; 3]]>,
    /// `(mins, maxs)` of each inline model, indexed like the midpoints. CGame's
    /// glass shatter tessellates the brush's face from these.
    pub inline_model_bounds: std::sync::Arc<[([f32; 3], [f32; 3])]>,
    /// The dominant authored planar quad of each inline brush model, kept in
    /// BSP world coordinates for CG_GlassShatter / R_GetBModelVerts parity.
    pub inline_model_glass_faces: std::sync::Arc<[Option<[[f32; 3]; 4]>]>,
    pub brushes: usize,
    pub brush_sides: usize,
    pub planes: usize,
    pub surfaces: usize,
    pub vertices: usize,
    pub indices: usize,
    pub collision_nodes: usize,
    pub collision_leaves: usize,
    pub pvs_clusters: usize,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct MapLoadTimings {
    pub prepare_wall_ms: f64,
    pub asset_index_ms: f64,
    pub bsp_read_ms: f64,
    pub bsp_parse_ms: f64,
    pub collision_ms: f64,
    pub movement_ms: f64,
    pub shader_read_ms: f64,
    pub shader_parse_wall_ms: f64,
    pub shader_parse_cpu_ms: f64,
    pub texture_preload_wall_ms: f64,
    pub texture_read_ms: f64,
    pub texture_decode_ms: f64,
    pub texture_mip_ms: f64,
    pub texture_images: usize,
    pub generated_normal_ms: f64,
    pub generated_normals: usize,
    pub lightmap_ms: f64,
    pub material_ms: f64,
    pub geometry_ms: f64,
    pub grass_ms: f64,
    pub grass_cpu_ms: f64,
    /// Native surfaceSprites bake: wall time on the loader, summed worker CPU.
    pub surface_sprites_ms: f64,
    pub surface_sprites_cpu_ms: f64,
    pub ocean_ms: f64,
    pub steam_audio_ms: f64,
    pub portal_plans_ms: f64,
    pub worker_count: usize,
    /// Wall time of each consecutive `prepare_internal` phase on the loader
    /// thread (including any worker joins it blocks on); see `PREP_PHASES`.
    pub phase_ms: [f64; PREP_PHASES.len()],
    /// Inside the geometry phase: dlight surfaces, surface walk (including the
    /// vertex expansion), PVS signatures (part of the walk), piece pack, and
    /// piece ordering (part of the pack).
    pub geometry_detail_ms: [f64; 5],
    /// Preloaded texture count and decode CPU by file type (tga, jpg, png).
    pub texture_format_images: [u32; 3],
    pub texture_format_decode_ms: [f64; 3],
    /// Archive handles opened (not reused from the idle pool) during this
    /// preparation, and the time that took summed over all threads.
    pub archive_opens: u32,
    pub archive_open_ms: f64,
}

/// Labels for `MapLoadTimings::phase_ms`, in execution order. Together they
/// cover the whole of `prepare_internal`, so they sum to `prepare_wall_ms`.
/// `authored_sort_priority` of TaystJK SS_OPAQUE (3); lower sorts draw before opaque.
pub const SS_OPAQUE_SORT_PRIORITY: i32 = 3 * 1024;

pub const PREP_PHASES: [&str; 16] = [
    "startup (index/parse/shaders)",
    "tex submit+collision+meshes+fog",
    "lightmaps",
    "spawns/entities",
    "texture wait",
    "materials",
    "grass setup",
    "geometry+inline",
    "lights/probes/planar",
    "ocean+plan submit",
    "lightmap pages",
    "grass join",
    "gi/audio join",
    "footprints+tex hashes",
    "plan join",
    "debug volumes/final",
];

/// Charge the time since the previous lap to `phase` and restart the clock.
fn phase_lap(timings: &mut MapLoadTimings, phase: usize, clock: &mut Instant) {
    timings.phase_ms[phase] += clock.elapsed().as_secs_f64() * 1000.0;
    *clock = Instant::now();
}

pub use hmm::algorithm::HmmAlgorithm;

/// HMM settings applied when the map is prepared. Strength and distance fade are live
/// in the renderer. Float bits make map preparation cache equality exact.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HmmSettings {
    /// 0 off, 1 authored heightmaps, 2 authored or generated heightmaps.
    pub mode: u8,
    pub algorithm: HmmAlgorithm,
    pub quality: u8,
    pub max_tris: u32,
    pub max_tex_size: u32,
    pub threshold_bits: u32,
    pub seam_fade_bits: u32,
    /// Generation workers; 0 uses every CPU (upstream hmmthreads).
    pub threads: u8,
    /// Weight of the per-material relief table (0 = uniform upstream relief).
    pub material_scale_bits: u32,
    /// r_hmmHeightFromNormal (needs mode 2): materials with an authored normal
    /// map and no authored height get relief integrated from that normal map
    /// instead of the Rend2 diffuse-derived height.
    pub height_from_normal: bool,
}
impl Default for HmmSettings {
    fn default() -> Self {
        Self {
            mode: 0,
            algorithm: HmmAlgorithm::Upstream,
            quality: 2,
            max_tris: 4096,
            max_tex_size: 512,
            threshold_bits: 1.0_f32.to_bits(),
            seam_fade_bits: 4.0_f32.to_bits(),
            threads: 0,
            material_scale_bits: 1.0_f32.to_bits(),
            height_from_normal: false,
        }
    }
}
impl HmmSettings {
    pub fn material_scale(self) -> f32 { f32::from_bits(self.material_scale_bits) }
    pub fn threshold(self) -> f32 { f32::from_bits(self.threshold_bits) }
    pub fn seam_fade(self) -> f32 { f32::from_bits(self.seam_fade_bits) }
}

/// Streamed Tesseract HMM: map-load units and the worker-side builder.
pub use hmm::{HmmBuilder, HmmFadeRecord, HmmMesh, PreparedHmm};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MapPrepareOptions {
    /// BSP scenery only: skip player collision, movement timings and mark indices.
    /// Gameplay loads must use false, even when reusing a menu scene as a seed.
    pub visual_only: bool,
    /// Float bits keep the map-preparation cache key Eq without rounding the cvar.
    pub patch_subdivisions_bits: u32,
    pub patch_stitching: bool,
    /// Renderer upload policy captured with the prepared world so changing
    /// classic `r_picmip` can use the normal Apply Video Settings/map-reload
    /// path without pretending the old GPU textures already changed.
    pub picmip: u32,
    pub grass: bool,
    /// The grass type to plant (`r_grassStyle`). The renderer replants after a style
    /// change, so a map prepared for another type stays valid.
    pub grass_population: crate::grass::GrassPopulation,
    pub ocean: bool,
    /// How rivers are recognised, 0 off, and whether they become Source water instead of simulated rivers
    /// (`river_promotion::requested`).
    pub river_promotion: u8,
    pub river_source: bool,
    /// Raise the snow of `q3map_dinurdoSnowDepth` shaders (`r_deepSnow`).
    pub deep_snow: bool,
    /// `r_deepSnowDrifts` (f32 bits).
    pub deep_snow_drifts: u32,
    /// Build Rapier's static visual-physics world on the map-prep worker.
    pub client_physics: bool,
    /// `r_genNormalMaps`: 0 off, 1 Rend2, 2 VisionJK.
    pub gen_normal_maps: u8,
    pub hmm: HmmSettings,
    /// Heights loaded for parallax relief (`r_relief 1`): 0 none beyond what r_pbr loads,
    /// 1 authored height maps, 2 also heights generated from base images.
    pub relief_heights: u8,
    pub float_lightmap: bool,
    /// Resolved output/map overbright at map load (JK2 auto range tracks
    /// output bits so JK2MV preserves raw BSP lighting bytes at 0 and 1).
    /// This is part of the prep options so a JK2/JKA transition cannot reuse
    /// vertex colors or lightmaps prepared for the other lighting range.
    pub overbright_bits: u8,
    pub map_overbright_bits: u8,
    /// Preserve reflection-plane topology for authored mirrors and tcGen
    /// environment surfaces. When false, those surfaces are free to batch like
    /// ordinary opaque geometry; enabling the planar reflection path therefore
    /// requires a map/renderer restart.
    pub planar_reflections: bool,
    /// Also preserve plane topology for tcGen environment surfaces so they can
    /// be promoted to planar reflections (High/Ultra). Below that only authored
    /// portal mirrors need isolation; splitting every environment-mapped
    /// surface by plane would multiply draw calls for nothing.
    pub planar_environment: bool,
    /// Cold-path material specialization for the absolute lowest reflection
    /// quality. When true, authored tcGen environment stages are omitted while
    /// preparing materials instead of surviving as legacy sphere-map passes.
    pub omit_environment_stages: bool,
    /// Source `.map` only: split ordinary opaque material batches into the
    /// Radiant-style 1024-unit spatial grid. This is only profitable when the
    /// renderer can consume those chunks through its GPU-driven indirect path;
    /// otherwise one global batch per material is cheaper to encode on the CPU.
    pub source_spatial_batches: bool,
    /// Material-library policy captured at map load. When false, Rend2 `.mtr`
    /// files are not parsed as overrides; ordinary JKA `.shader` / implicit
    /// materials remain authoritative until the next map load / vid_restart.
    pub pbr_materials: bool,
    /// Glass shader promotion is resolved when preparing world materials.
    pub glass_promotion: bool,
    /// Ordinary VFS compatibility policy. When false, qpaths supplied by retail
    /// assets0.pk3 through assets3.pk3 cannot be globally shadowed by addon/loose
    /// providers. Explicit dependencies of an active .mtr remain source-affine.
    pub allow_asset_overrides: bool,
    /// `fs_allowAssetOverrides 1`: with ordinary overrides off, addons that ship
    /// PBR maps may still replace the retail texture. Applied only with
    /// `pbr_materials`; see `AssetSearchPath::pbr_asset_overrides_allowed`.
    pub asset_overrides_pbr_only: bool,
    /// Build the static acoustic triangle scene that feeds Steam Audio's
    /// offline probe/reflection/pathing bake. When false there is no acoustic
    /// geometry work during map preparation.
    pub steam_audio: bool,
    /// With `steam_audio`: skip it on a level that has an authored `.eal`
    /// (`s_positionalAudio 1` with `s_ealFallback 2`).
    pub steam_audio_unless_eal: bool,
    /// Request a separate Steam Audio bake with authored EAL probe guidance.
    pub steam_audio_eal_probes: bool,
    pub echo_acoustics: bool,
    /// Vercidium 3D: also export the clip map's solid brushes as closed
    /// shells for depth-based wall transmission.
    pub vercidium_solids: bool,
    /// Apply the built-in main-menu presentation edits (see `scene::menu_look`):
    /// prepare-time material substitution and synthesized water. Only the
    /// frontend background sets this; gameplay loads of the same map stay stock.
    pub menu_look: bool,
    /// With `menu_look`: also add the menu scene's props (static models). The
    /// menu itself sets this; `menudevmap` leaves it off so the props can be
    /// loaded as editable Map Mods placements instead.
    pub menu_props: bool,
    /// Shitter (`r_collisionWorld 1`): group every ordinary face under one of
    /// two stand-in materials, gray when any of its triangles is walkable and
    /// orange otherwise, as if the map had been authored with only those two.
    /// The normal FULL/AUTO grouping then yields about two draws per plan.
    pub shitter_world: bool,
}

impl Default for MapPrepareOptions {
    fn default() -> Self {
        Self {
            visual_only: false,
            patch_subdivisions_bits: 4.0_f32.to_bits(),
            patch_stitching: true,
            picmip: 0,
            grass: true,
            grass_population: Default::default(),
            ocean: true,
            river_promotion: 0,
            river_source: false,
            deep_snow: false,
            deep_snow_drifts: 0,
            client_physics: false,
            gen_normal_maps: 0,
            hmm: HmmSettings::default(),
            relief_heights: 0,
            float_lightmap: false,
            overbright_bits: 0,
            map_overbright_bits: 0,
            planar_reflections: true,
            planar_environment: true,
            omit_environment_stages: false,
            source_spatial_batches: false,
            pbr_materials: true,
            glass_promotion: false,
            allow_asset_overrides: false,
            asset_overrides_pbr_only: true,
            steam_audio: false,
            steam_audio_unless_eal: false,
            steam_audio_eal_probes: false,
            echo_acoustics: false,
            vercidium_solids: false,
            menu_look: false,
            menu_props: false,
            shitter_world: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DynamicLightFalloff {
    /// Existing runtime/FX light response: smooth quadratic fade to the cutoff radius.
    Smooth,
    /// q3map2 spawnflag 1 point-light behavior. The stored radius is the exact
    /// zero-contribution distance and is used only for clustered culling.
    Linear,
    /// q3map2 default point-light behavior. The stored radius is only the
    /// -fast/falloff-tolerance envelope; it never changes inverse-square falloff.
    InverseSquare,
}

impl DynamicLightFalloff {
    pub fn shader_value(self) -> f32 {
        match self {
            Self::Smooth => 0.0,
            Self::Linear => 1.0,
            Self::InverseSquare => 2.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DynamicLight {
    pub position: [f32; 3],
    pub color: [f32; 3],
    pub radius: f32,
    pub intensity: f32,
    /// Area-integrated luminance for inferred lamp-shadow selection. Does not
    /// add illumination. Zero for ordinary runtime lights.
    pub shadow_power: f32,
    pub falloff: DynamicLightFalloff,
    /// q3map2 lightJunior contributes to the lightgrid, but not directly to surfaces.
    /// Keeping it in the source list still lets the lightgrid/GI bakes consume it.
    pub surface_lighting: bool,
    /// Zero for ordinary point lights. Non-zero identifies an authored q3map
    /// surface emitter and points out of the emitting face.
    pub emitter_normal: [f32; 3],
    /// q3map surface lights can be authored on two-sided materials. Point
    /// lights ignore this flag.
    pub emitter_two_sided: bool,
    /// q3map2 point-light surface-angle attenuation. Runtime/FX and area lights
    /// leave this true; it is only consumed for q3map source-map falloff modes.
    pub angle_attenuation: bool,
    /// q3map2 `_anglescale`; zero means the ordinary Lambert curve.
    pub angle_scale: f32,
    /// q3map2 `_extradist`, folded into the distance before attenuation.
    pub extra_distance: f32,
    /// Non-zero only for geometry emitters inferred from visible shader
    /// semantics. Bits use materials::SHADER_LIGHT_* and are filtered at
    /// runtime so promotion categories can be A/B tested without reloading.
    pub shader_promotion_mask: u32,
}

#[derive(Debug, Clone, Copy)]
pub struct DirectionalSun {
    /// Direction the light travels in renderer coordinates.
    pub direction: [f32; 3],
    /// q3map-normalized RGB chromaticity.
    pub color: [f32; 3],
    /// Authored q3map sun intensity.
    pub intensity: f32,
}

impl DirectionalSun {
    /// Build the renderer-space sun from the same azimuth/elevation convention
    /// used by `sun`, `q3map_sun` and `q3map_sunExt` shader directives.
    /// Azimuth is 0=east, 90=north; elevation is degrees above the horizon.
    pub fn from_q3_angles(color: [f32; 3], intensity: f32, azimuth: f32, elevation: f32) -> Self {
        let azimuth = azimuth.to_radians();
        let elevation = elevation.to_radians();
        let cos_elevation = elevation.cos();
        let toward_sun = [
            azimuth.cos() * cos_elevation,
            azimuth.sin() * cos_elevation,
            elevation.sin(),
        ];
        let direction = render_position(toward_sun.map(|value| -value));
        let raw = Vec3::from_array(color).max(Vec3::ZERO);
        let normalized = if raw.length_squared() > 1e-12 {
            raw.normalize()
        } else {
            Vec3::ONE.normalize()
        };
        Self {
            direction,
            color: normalized.to_array(),
            intensity: intensity.max(0.0),
        }
    }

    /// Recover q3map azimuth/elevation from the renderer-space light-travel
    /// vector. This is used by the editor so a custom sun starts exactly at the
    /// current map-authored direction instead of jumping to a hard-coded angle.
    pub fn q3_angles(self) -> [f32; 2] {
        let travel_map = Vec3::from_array(jka_position(self.direction));
        let toward_sun = -travel_map.normalize_or_zero();
        if toward_sun.length_squared() <= 1e-12 {
            return [0.0, 45.0];
        }
        let azimuth = toward_sun
            .y
            .atan2(toward_sun.x)
            .to_degrees()
            .rem_euclid(360.0);
        let elevation = toward_sun.z.clamp(-1.0, 1.0).asin().to_degrees();
        [azimuth, elevation]
    }
}

/// Expanded, renderer-ready RBSP lightgrid. The direction texture stores a
/// render-space incoming-light direction in RGB and the directional-light
/// fraction in A. The lighting texture stores directional-light chromaticity
/// in RGB and validity in A. Keeping this scale-free lets embedded byte grids
/// and Rend2 HDR `lightgrid.raw` data share the same shader path.
#[derive(Debug, Clone)]
pub struct StaticLightGrid {
    pub origin: [f32; 3],
    pub size: [f32; 3],
    pub bounds: [u32; 3],
    pub direction_rgba: Vec<u8>,
    pub lighting_rgba: Vec<u8>,
    /// Bevy irradiance-volume atlas: (Rx, 2*Ry, 3*Rz), + then - face in Y,
    /// X/Y/Z face families in successive Z thirds. Values are linear irradiance.
    pub irradiance_volume_rgba: Vec<u8>,
    /// Converts normalized RGBA8 atlas values back to JKA light units / 255.
    pub irradiance_intensity: f32,
    pub external_hdr: bool,
    classic_entity_grid: ClassicEntityLightGrid,
}

#[derive(Debug, Clone, Copy, Default)]
struct ClassicLightGridCell {
    ambient: [f32; 3],
    directed: [f32; 3],
    direction: [f32; 3],
    /// Fraction (0..1) of `directed` that is the map's baked sun. Filled by
    /// `ClassicEntityLightGrid::estimate_sun_weights`; zero until then, so an
    /// unestimated grid behaves exactly like the stock lightgrid.
    sun_weight: f32,
    valid: bool,
}

pub use jka_render_core::light::ClassicEntityLight;

/// Compact CPU-only subset retained after the renderer uploads the static
/// lightgrid textures. This avoids keeping the much larger irradiance atlas in
/// system memory solely for classic entity lighting.
#[derive(Debug, Clone)]
pub struct ClassicEntityLightGrid {
    origin: [f32; 3],
    size: [f32; 3],
    bounds: [u32; 3],
    external_hdr: bool,
    /// tr.identityLight: 1 / (1 << overbrightBits). Scales the minimum ambient
    /// add and the ambient clamp exactly as R_SetupEntityLighting does.
    identity_light: f32,
    cells: Arc<Vec<ClassicLightGridCell>>,
    /// The volume's cells that take their neighbours' light.
    probe_fill: Arc<ProbeFill>,
    /// Unit direction toward the map's baked sun once `estimate_sun_weights`
    /// has run; `None` means no sun share is known for this grid.
    map_toward_sun: Option<[f32; 3]>,
    /// Mean light (0..255 units) that sun gives the probes standing in it, with `map_toward_sun`.
    sun_level: Option<[f32; 3]>,
    /// The relit sky's gain on the models' light, as the map's own light takes it (model_sky_light.rs).
    pub sky_gain: Option<ModelSkyGain>,
    /// The relit map's light in place of the grid's own, once traced.
    pub model_relight: Option<ModelRelight>,
    /// One change-triggered model-lighting cache. Original cells remain intact.
    relit: Option<RelitEntityLightGrid>,
    /// How much of each cell's light is daylight, once traced (weather_light_sky.rs).
    daylight: Option<Arc<Vec<u8>>>,
    /// Where q3map2 could light a probe, for that trace.
    pub open_space: Option<Arc<jka_assets::bsp::OpenSpace>>,
}

/// What a relit sky does to classic entity light (`ClassicEntityLight::apply_sky_gain`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ModelSkyGain {
    /// Gain of the light without the sun.
    pub ambient: [f32; 3],
    /// What is added to that gain on a side that faces the relit sun.
    pub sun: [f32; 3],
    /// Only light that came from the map's sky takes it (r_skyWorldLightIsolation).
    pub isolate: bool,
}

/// What a relit map gives the models beside its own light, as its lightmaps have it (model_light_probes.rs). Light is in
/// lightmap units, 1 where the grid's own has 255.
#[derive(Debug, Clone)]
pub struct ModelRelight {
    /// Laid out as the irradiance volume, half floats: rgb the map's lamps, a the part of the sky a side sees.
    pub probes: Arc<Vec<[u16; 4]>>,
    /// The whole sky's light on +X -X +Y -Y +Z -Z (render space).
    pub sky: [[f32; 3]; 6],
    /// What is kept of the map's own light: scale, saturation, power, highlight.
    pub tone: [f32; 4],
    pub ambient: [f32; 3],
    pub minlight: [f32; 3],
    /// Radiance and unit direction toward the relit sun where the map's own is unknown: it reaches what sees the sky.
    pub open_sun: Option<([f32; 3], [f32; 3])>,
    /// The lamps belong to this light; false where the models take them per pixel.
    pub lamps: bool,
}

impl PartialEq for ModelRelight {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.probes, &other.probes) && self.sky == other.sky && self.tone == other.tone
            && self.ambient == other.ambient && self.minlight == other.minlight && self.open_sun == other.open_sun
            && self.lamps == other.lamps
    }
}

/// `ModelRelight::probes` at one place.
pub type RelitSides = [[f32; 4]; 6];

/// Adds light known on six sides (lightmap units), as the ambient and directed light that shows the same on them.
fn add_side_light(light: &mut ClassicEntityLight, sides: [Vec3; 6]) {
    let luminance = |rgb: Vec3| jka_render_core::light::light_luminance(rgb.to_array());
    let mean = sides.iter().sum::<Vec3>() / 6.0;
    let across: [Vec3; 3] = std::array::from_fn(|axis| sides[axis * 2] - sides[axis * 2 + 1]);
    let toward = Vec3::from_array(across.map(luminance)).normalize_or_zero();
    let directed = (across[0] * toward.x + across[1] * toward.y + across[2] * toward.z).max(Vec3::ZERO) * 255.0;
    let ambient = (mean * 255.0 - directed * (toward.abs().element_sum() / 6.0)).max(Vec3::ZERO);
    let direction = Vec3::from_array(light.direction) * jka_render_core::light::light_luminance(light.directed)
        + toward * luminance(directed);
    if direction.length_squared() > 1e-12 { light.direction = direction.normalize().to_array(); }
    light.ambient = (Vec3::from_array(light.ambient) + ambient).to_array();
    light.directed = (Vec3::from_array(light.directed) + directed).to_array();
}

impl ModelRelight {
    /// Keeps of the map's own light what its relit lightmaps keep (`baked_indirect_tone`). The relit sun is apart.
    pub fn retain(&self, light: &mut ClassicEntityLight) {
        let [scale, saturation, power, highlight] = self.tone;
        let luminance = jka_render_core::light::light_luminance;
        let level = (luminance(light.ambient) + luminance(light.directed)) / 255.0;
        let curve = if power > 1.0001 {
            let low = level.clamp(0.0, 1.0).powf(power - 1.0);
            low + (1.0 - low) * smoothstep_range(0.35, 0.85, level) * highlight
        } else { 1.0 };
        for term in [&mut light.ambient, &mut light.directed, &mut light.baked_sun] {
            let grey = luminance(*term);
            *term = term.map(|c| ((grey + (c - grey) * saturation) * scale * curve).max(0.0));
        }
    }

    pub fn add_sky(&self, light: &mut ClassicEntityLight, sides: &RelitSides) {
        add_side_light(light, std::array::from_fn(|side| Vec3::from_array(self.sky[side]) * sides[side][3]));
        for c in 0..3 { light.ambient[c] += self.ambient[c] * 255.0; }
        if let Some((radiance, toward)) = self.open_sun {
            let open = (sides[2][3] * 2.0).clamp(0.0, 1.0);
            light.sun_directed = radiance.map(|c| c * 255.0 * open);
            light.sun_direction = toward;
        }
    }

    /// Last: the floor is under all of it.
    pub fn add_lamps(&self, light: &mut ClassicEntityLight, sides: &RelitSides) {
        if self.lamps {
            add_side_light(light, std::array::from_fn(|side| Vec3::new(sides[side][0], sides[side][1], sides[side][2])));
        }
        for c in 0..3 { light.ambient[c] = light.ambient[c].max(self.minlight[c] * 255.0); }
    }
}

#[derive(Debug, Clone)]
struct RelitEntityLightGrid {
    key: [u32; 9],
    toward_sun: [f32; 3],
    cells: Arc<Vec<ClassicEntityLight>>,
}

impl StaticLightGrid {
    /// Keep the existing RGB atlas unchanged. Its unused alpha stores the
    /// estimated original sun fraction for model-only sun removal; BSP ignores it.
    pub fn estimate_entity_sun(&mut self, direction: [f32; 3], color: [f32; 3]) {
        self.classic_entity_grid.estimate_sun_weights(direction, color);
        self.classic_entity_grid.write_sun_fractions(&mut self.irradiance_volume_rgba, self.irradiance_intensity);
    }

    /// The baked light at `origin` (JKA), unclamped: its total in light units, and the renderer-space direction it
    /// comes from times its directional share (0..1). None where every probe around is unusable.
    pub fn probe(&self, origin: [f32; 3]) -> Option<([f32; 3], [f32; 3])> {
        let grid = &self.classic_entity_grid;
        let bounds = grid.bounds.map(|v| v.max(1) as i32);
        let at: [f32; 3] = std::array::from_fn(|axis| (origin[axis] - grid.origin[axis]) / grid.size[axis]);
        let (mut rgb, mut toward, mut total) = ([0.0_f32; 3], [0.0_f32; 3], 0.0);
        for corner in 0..8 {
            let mut weight = 1.0;
            let cell: [i32; 3] = std::array::from_fn(|axis| {
                let (low, step) = (at[axis].floor(), corner >> axis & 1);
                let part = at[axis] - low;
                weight *= if step == 1 { part } else { 1.0 - part };
                (low as i32).saturating_add(step).clamp(0, bounds[axis] - 1)
            });
            let index = (cell[0] + bounds[0] * (cell[1] + bounds[1] * cell[2])) as usize;
            let Some(cell) = grid.cells.get(index).filter(|cell| cell.valid) else { continue; };
            let directed = weight * jka_render_core::light::light_luminance(cell.directed);
            for c in 0..3 {
                rgb[c] += weight * (cell.ambient[c] + cell.directed[c]);
                toward[c] += directed * cell.direction[c];
            }
            total += weight;
        }
        (total > 1e-4).then(|| {
            let light = jka_render_core::light::light_luminance(rgb).max(1e-4);
            (rgb.map(|v| v / total), toward.map(|v| v / light))
        })
    }

    pub fn into_classic_entity_grid(self) -> ClassicEntityLightGrid {
        self.classic_entity_grid
    }
}

impl ClassicEntityLightGrid {
    /// JKA-space lattice: first cell origin, cell size and cell counts.
    pub fn layout(&self) -> ([f32; 3], [f32; 3], [u32; 3]) {
        (self.origin, self.size, self.bounds)
    }

    /// The estimated sun's share of every face of an irradiance volume (`StaticLightGrid::irradiance_volume_rgba`), in
    /// its alpha.
    pub fn write_sun_fractions(&self, volume: &mut [u8], intensity: f32) {
        let [bx, by, bz] = self.bounds.map(|v| v as usize);
        if bx == 0 || by == 0 || bz == 0 { return; }
        use rayon::prelude::*;
        let cells = &self.cells;
        // Atlas rows: +/- halves along y, the three axes along z.
        volume.par_chunks_exact_mut(4 * bx).take(6 * by * bz).enumerate().for_each(|(row, texels)| {
            let (tile_y, tile_z) = (row % (2 * by), row / (2 * by));
            let (y, negative) = (tile_y % by, tile_y / by);
            let (z, axis) = (tile_z % bz, tile_z / bz);
            for (x, texel) in texels.chunks_exact_mut(4).enumerate() {
                let cell = cells[x + bx * (y + by * z)];
                let facing = (cell.direction[axis] * if negative == 0 { 1.0 } else { -1.0 }).max(0.0);
                let sun = jka_render_core::light::light_luminance(cell.directed) * cell.sun_weight * facing;
                let rgb = std::array::from_fn(|c| f32::from(texel[c]) * intensity);
                let total = jka_render_core::light::light_luminance(rgb);
                let fraction = if cell.valid && total > 1e-4 { (sun / total).clamp(0.0, 1.0) } else { 0.0 };
                texel[3] = (fraction * 255.0).round() as u8;
            }
        });
        // A filled probe holds its neighbours' light, so their share of sun too.
        let alpha = |cell: usize, face: usize| {
            let (x, y, z) = (cell % bx, cell / bx % by, cell / (bx * by));
            4 * (x + bx * (y + face % 2 * by + 2 * by * (z + face / 2 * bz))) + 3
        };
        for (cell, near) in self.probe_fill.cells(self.bounds) {
            for face in 0..6 {
                let (sum, total) = near.clone().fold((0.0, 0.0), |(sum, total), (near, weight)|
                    (sum + weight * f32::from(volume[alpha(near, face)]), total + weight));
                volume[alpha(cell, face)] = (sum / total).round() as u8;
            }
        }
    }

    /// Each cell's probe position (JKA); None where the probe is unusable.
    pub fn probe_positions(&self) -> Vec<Option<[f32; 3]>> {
        let [bx, by, _] = self.bounds.map(|v| v.max(1) as usize);
        self.cells.iter().enumerate().map(|(i, cell)| {
            let at = [i % bx, i / bx % by, i / (bx * by)];
            cell.valid.then(|| std::array::from_fn(|axis| self.origin[axis] + self.size[axis] * at[axis] as f32))
        }).collect()
    }

    /// What the relit map's probes around `origin` (JKA) traced; zero where every one is unusable.
    pub fn relit_sides(&self, relit: &ModelRelight, origin: [f32; 3]) -> RelitSides {
        let bounds = self.bounds.map(|v| v.max(1) as i32);
        let [bx, by, bz] = bounds.map(|v| v as usize);
        let mut sides = [[0.0; 4]; 6];
        if relit.probes.len() != bx * by * bz * 6 { return sides; }
        let at: [f32; 3] = std::array::from_fn(|axis| (origin[axis] - self.origin[axis]) / self.size[axis]);
        let mut total = 0.0;
        for corner in 0..8 {
            let mut weight = 1.0;
            let cell: [usize; 3] = std::array::from_fn(|axis| {
                let (low, step) = (at[axis].floor(), corner >> axis & 1);
                let part = at[axis] - low;
                weight *= if step == 1 { part } else { 1.0 - part };
                (low as i32).saturating_add(step).clamp(0, bounds[axis] - 1) as usize
            });
            let [x, y, z] = cell;
            if weight <= 0.0 || !self.cells.get(x + bx * (y + by * z)).is_some_and(|cell| cell.valid) { continue; }
            total += weight;
            for (side, sum) in sides.iter_mut().enumerate() {
                let texel = relit.probes[x + bx * (y + side % 2 * by + 2 * by * (z + side / 2 * bz))];
                for (sum, half) in sum.iter_mut().zip(texel) { *sum += weight * crate::materials::f16_bits_to_f32(half); }
            }
        }
        if total > 1e-4 { sides.map(|side| side.map(|v| v / total)) } else { [[0.0; 4]; 6] }
    }

    /// One share (0..255) per cell.
    pub fn set_daylight(&mut self, shares: Vec<u8>) {
        self.daylight = (shares.len() == self.cells.len()).then(|| Arc::new(shares));
    }

    /// How much of the light at `origin` (JKA) is daylight, from the probes that light it; 1 untraced.
    pub fn daylight(&self, origin: [f32; 3]) -> f32 {
        let Some(shares) = self.daylight.as_ref() else { return 1.0; };
        let bounds = self.bounds.map(|v| v.max(1) as i32);
        let at: [f32; 3] = std::array::from_fn(|axis| (origin[axis] - self.origin[axis]) / self.size[axis]);
        let (mut sum, mut total) = (0.0, 0.0);
        for corner in 0..8 {
            let mut weight = 1.0;
            let cell: [i32; 3] = std::array::from_fn(|axis| {
                let (low, step) = (at[axis].floor(), corner >> axis & 1);
                let part = at[axis] - low;
                weight *= if step == 1 { part } else { 1.0 - part };
                (low as i32).saturating_add(step).clamp(0, bounds[axis] - 1)
            });
            let index = (cell[0] + bounds[0] * (cell[1] + bounds[1] * cell[2])) as usize;
            if self.cells.get(index).is_some_and(|cell| cell.valid) {
                sum += weight * f32::from(shares[index]) / 255.0;
                total += weight;
            }
        }
        if total > 1e-4 { sum / total } else { 1.0 }
    }
}

/// Identifies what `sample_classic_entity_light` reads, for caches of its results. It holds the
/// probes, so an in-place edit has to make new ones and the stamp stops matching.
#[derive(Clone)]
pub struct EntityLightGridStamp {
    cells: Arc<Vec<ClassicLightGridCell>>,
    origin: [f32; 3],
    size: [f32; 3],
    bounds: [u32; 3],
    external_hdr: bool,
    identity_light: f32,
    relit: Option<[u32; 9]>,
    sky_gain: Option<ModelSkyGain>,
    model_relight: Option<ModelRelight>,
    daylight: Option<Arc<Vec<u8>>>,
}

impl PartialEq for EntityLightGridStamp {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.cells, &other.cells)
            && self.origin == other.origin
            && self.size == other.size
            && self.bounds == other.bounds
            && self.external_hdr == other.external_hdr
            && self.identity_light == other.identity_light
            && self.relit == other.relit
            && self.sky_gain == other.sky_gain
            && self.model_relight == other.model_relight
            && match (&self.daylight, &other.daylight) {
                (Some(a), Some(b)) => Arc::ptr_eq(a, b),
                (None, None) => true,
                _ => false,
            }
    }
}

impl ClassicEntityLightGrid {
    pub fn stamp(&self) -> EntityLightGridStamp {
        EntityLightGridStamp {
            cells: Arc::clone(&self.cells),
            origin: self.origin,
            size: self.size,
            bounds: self.bounds,
            external_hdr: self.external_hdr,
            identity_light: self.identity_light,
            relit: self.relit.as_ref().map(|cache| cache.key),
            sky_gain: self.sky_gain,
            model_relight: self.model_relight.clone(),
            daylight: self.daylight.clone(),
        }
    }

    /// `stamp` for caches of the ambient light alone, which a moving sun leaves as it is.
    pub fn ambient_stamp(&self) -> EntityLightGridStamp {
        EntityLightGridStamp { relit: None, sky_gain: None, ..self.stamp() }
    }

    pub fn sun_relight_cached(&self) -> bool { self.relit.is_some() }

    /// Recompute only when the celestial inputs change. Torch/room terms and
    /// original probes survive mode changes, including returning to Off.
    pub fn sync_sun_relight(&mut self, relight: Option<([f32; 3], [f32; 3], [f32; 3])>) {
        let Some((map_toward, toward, gain)) = relight else {
            self.relit = None;
            return;
        };
        let key = std::array::from_fn(|i| [map_toward, toward, gain][i / 3][i % 3].to_bits());
        if self.relit.as_ref().is_some_and(|cache| cache.key == key) { return; }
        let mut cells = self.relit.take().map_or_else(Vec::new, |cache| Arc::try_unwrap(cache.cells).unwrap_or_else(|_| Vec::new()));
        cells.clear();
        use rayon::prelude::*;
        cells.par_extend(self.cells.par_iter().with_min_len(1024).map(|cell| {
            let mut light = ClassicEntityLight {
                ambient: cell.ambient, directed: cell.directed, direction: cell.direction,
                baked_sun: cell.directed.map(|c| c * cell.sun_weight),
                ..Default::default()
            };
            light.relight_sun(map_toward, toward, gain);
            light
        }));
        self.relit = Some(RelitEntityLightGrid { key, toward_sun: toward, cells: Arc::new(cells) });
    }

    /// Direction toward the baked map sun, if `estimate_sun_weights` found one.
    pub fn map_toward_sun(&self) -> Option<[f32; 3]> {
        self.map_toward_sun
    }

    /// See `sun_level`.
    pub fn sun_level(&self) -> Option<[f32; 3]> {
        self.sun_level
    }

    /// The sun of a map that names none, as its probes show it: q3map2 gives every probe in the open the same
    /// directed light, so one direction holds a large part of it all. None where no direction does.
    pub fn dominant_sun(&self) -> Option<DirectionalSun> {
        const CLUSTER: f32 = 0.998; // 3.6 degrees: the stored directions are that coarse.
        const LEAST_SHARE: f64 = 0.2;
        let mut directions = std::collections::HashMap::<[u32; 3], f64>::new();
        let mut all = 0.0;
        for cell in self.cells.iter().filter(|cell| cell.valid) {
            let light = f64::from(jka_render_core::light::light_luminance(cell.directed));
            if light < 1.0 { continue; }
            all += light;
            // Straight up is a lit ceiling or a sky without a sun.
            if (0.05..0.985).contains(&cell.direction[1]) {
                *directions.entry(cell.direction.map(f32::to_bits)).or_default() += light;
            }
        }
        let (&top, _) = directions.iter().max_by(|a, b| a.1.total_cmp(b.1).then_with(|| a.0.cmp(b.0)))?;
        let top = top.map(f32::from_bits);
        let (mut toward, mut color, mut held) = ([0.0_f32; 3], [0.0_f32; 3], 0.0);
        for cell in self.cells.iter().filter(|cell| cell.valid) {
            if (0..3).map(|axis| cell.direction[axis] * top[axis]).sum::<f32>() < CLUSTER { continue; }
            let light = jka_render_core::light::light_luminance(cell.directed);
            if light < 1.0 { continue; }
            held += f64::from(light);
            for i in 0..3 {
                toward[i] += cell.direction[i] * light;
                color[i] += cell.directed[i];
            }
        }
        if held < all * LEAST_SHARE { return None; }
        let direction = (-Vec3::from_array(toward)).normalize_or_zero();
        let color = Vec3::from_array(color).normalize_or_zero();
        (direction != Vec3::ZERO && color != Vec3::ZERO)
            .then(|| DirectionalSun { direction: direction.to_array(), color: color.to_array(), intensity: 0.0 })
    }

    /// Fills each probe's `sun_weight`: how much of its directed light is the
    /// map's baked sun. The lightgrid stores one blended direction and color per
    /// probe, so the sun share is inferred rather than read:
    ///  - a sunlit probe's blended direction lies close to the sun, while torch
    ///    or skylight-dominated probes point elsewhere, and
    ///  - its directed color matches the sun color, which separates it from
    ///    differently tinted sky fill.
    /// This is the single seam for the estimate. A map-load bake that traces the
    /// sun from each probe can replace the body and write exact weights; the
    /// sampler and the shaders only ever consume `sun_weight`.
    ///
    /// `sun_direction` is the direction the light travels (renderer coordinates,
    /// as in `DirectionalSun::direction`); `sun_color` is its chromaticity.
    pub fn estimate_sun_weights(&mut self, sun_direction: [f32; 3], sun_color: [f32; 3]) {
        self.relit = None;
        self.sun_level = None;
        let length = sun_direction.iter().map(|v| v * v).sum::<f32>().sqrt();
        if length <= 1e-6 {
            self.map_toward_sun = None;
            return;
        }
        let toward_sun = sun_direction.map(|v| -v / length);
        let sun_chroma_len = sun_color
            .iter()
            .map(|v| v * v)
            .sum::<f32>()
            .sqrt()
            .max(1e-6);
        let sun_chroma = sun_color.map(|v| v.max(0.0) / sun_chroma_len);
        use rayon::prelude::*;
        // The prepared map still holds these cells, so write a new set at once.
        self.cells = Arc::new(self.cells.par_iter().with_min_len(1024).map(|&cell| {
            let mut cell = cell;
            cell.sun_weight = 0.0;
            if !cell.valid {
                return cell;
            }
            let directed_len = cell.directed.iter().map(|v| v * v).sum::<f32>().sqrt();
            if directed_len < 1.0 {
                return cell;
            }
            let alignment: f32 = (0..3)
                .map(|axis| cell.direction[axis] * toward_sun[axis])
                .sum();
            let chroma: f32 = (0..3)
                .map(|axis| cell.directed[axis] / directed_len * sun_chroma[axis])
                .sum();
            cell.sun_weight =
                smoothstep_range(0.6, 0.95, alignment) * smoothstep_range(0.85, 0.98, chroma);
            cell
        }).collect());
        self.map_toward_sun = Some(toward_sun);
        let (mut level, mut count) = ([0.0_f64; 3], 0.0);
        for cell in self.cells.iter().filter(|cell| cell.sun_weight > 0.9) {
            for (sum, value) in level.iter_mut().zip(cell.directed) { *sum += f64::from(value); }
            count += 1.0;
        }
        self.sun_level = (count > 0.0).then(|| level.map(|sum| (sum / count) as f32));
    }

    /// R_SetupEntityLighting's RF_MINLIGHT add for "items rotating on their
    /// holo thing". Rend2 skips it with an HDR lightgrid, as the 32-unit add.
    pub fn add_min_light(&self, light: &mut ClassicEntityLight) {
        if self.external_hdr {
            return;
        }
        let limit = (255.0 * self.identity_light).floor();
        for (ambient, add) in light.ambient.iter_mut().zip([16.0, 96.0, 150.0]) {
            *ambient = (*ambient + add * self.identity_light).min(limit);
        }
    }

    /// Match OpenJK's R_SetupEntityLightingGrid: sample the eight neighboring
    /// BSP probes with trilinear weights, ignore invalid/in-wall probes, and
    /// renormalize the surviving ambient/directed contribution near walls.
    /// `lighting_origin` is in JKA coordinates, exactly like refEntity origin.
    pub fn sample_classic_entity_light(
        &self,
        lighting_origin: [f32; 3],
    ) -> Option<ClassicEntityLight> {
        if self.cells.is_empty()
            || self.bounds.into_iter().any(|bound| bound == 0)
            || self.size.into_iter().any(|size| size.abs() <= f32::EPSILON)
        {
            return None;
        }

        let bounds = self.bounds.map(|bound| bound as i32);
        let mut base = [0_i32; 3];
        let mut frac = [0.0_f32; 3];
        for axis in 0..3 {
            let grid = (lighting_origin[axis] - self.origin[axis]) / self.size[axis];
            let floored = grid.floor();
            base[axis] = (floored as i32).clamp(0, bounds[axis] - 1);
            frac[axis] = grid - floored;
        }

        let bx = self.bounds[0] as usize;
        let by = self.bounds[1] as usize;
        let steps = [1_usize, bx, bx.saturating_mul(by)];
        let base_index = base[0] as usize + bx * (base[1] as usize + by * base[2] as usize);

        let mut ambient = [0.0_f32; 3];
        let mut directed = [0.0_f32; 3];
        let mut direction = [0.0_f32; 3];
        let mut baked_sun = [0.0_f32; 3];
        let mut sun_directed = [0.0_f32; 3];
        let mut total_factor = 0.0_f32;

        for corner in 0..8_usize {
            let mut factor = 1.0_f32;
            let mut index = base_index;
            for axis in 0..3 {
                if corner & (1 << axis) != 0 {
                    factor *= frac[axis];
                    index = index.saturating_add(steps[axis]);
                } else {
                    factor *= 1.0 - frac[axis];
                }
            }

            let Some(cell) = self.cells.get(index).copied() else {
                continue;
            };
            if !cell.valid {
                continue;
            }

            total_factor += factor;
            let relit = self.relit.as_ref().map(|cache| cache.cells[index]);
            for channel in 0..3 {
                ambient[channel] += factor * cell.ambient[channel];
                directed[channel] += factor * relit.map_or(cell.directed[channel], |light| light.directed[channel]);
                baked_sun[channel] += factor * cell.directed[channel] * cell.sun_weight;
                direction[channel] += factor * relit.map_or(cell.direction[channel], |light| light.direction[channel]);
                sun_directed[channel] += factor * relit.map_or(0.0, |light| light.sun_directed[channel]);
            }
        }

        // OpenJK compensates when one or more of the eight probes are invalid
        // (commonly because the point lies in solid) so entities do not dim as
        // they approach walls. Direction is normalized separately below.
        if total_factor > 0.0 && total_factor < 0.99 {
            let inv = total_factor.recip();
            ambient = ambient.map(|value| value * inv);
            directed = directed.map(|value| value * inv);
            baked_sun = baked_sun.map(|value| value * inv);
            sun_directed = sun_directed.map(|value| value * inv);
        }

        // OpenJK defaults: r_ambientScale=0.6 and r_directedScale=1.0.
        ambient = ambient.map(|value| value * 0.6);

        // The classic LDR path adds a 32-unit minimum ambient term. Rend2's HDR
        // lightgrid path skips this while HDR lighting is active.
        if !self.external_hdr {
            // tr.identityLight * 32, clamped to tr.identityLightByte.
            let identity = self.identity_light;
            ambient = ambient.map(|value| value + identity * 32.0);
            ambient = ambient.map(|value| value.clamp(0.0, (255.0 * identity).floor()));
        } else {
            ambient = ambient.map(|value| value.max(0.0));
        }

        let length_sq = direction
            .into_iter()
            .map(|value| value * value)
            .sum::<f32>();
        let direction_coherence = if total_factor > 0.0 && length_sq > 1.0e-12 {
            (length_sq.sqrt() / total_factor).clamp(0.0, 1.0)
        } else {
            0.0
        };
        if length_sq > 1.0e-12 {
            let inv_length = length_sq.sqrt().recip();
            direction = direction.map(|value| value * inv_length);
        } else {
            direction = [0.0; 3];
        }

        Some(ClassicEntityLight {
            byte_modulate: false,
            ambient,
            directed,
            direction,
            baked_sun,
            sun_directed,
            sun_direction: self.relit.as_ref().map_or([0.0; 3], |cache| cache.toward_sun),
            direction_coherence,
        })
    }
}

#[derive(Debug, Clone)]
pub struct ReflectionProbe {
    pub label: String,
    pub position: [f32; 3],
    pub radius: f32,
    pub width: u32,
    pub height: u32,
    pub mip_level_count: u32,
    /// RGBA8, ordered by cube face then mip level to match wgpu LayerMajor.
    pub rgba: Vec<u8>,
}

#[derive(Debug, Clone, Copy)]
pub struct WeatherOcclusionSide {
    pub normal: [f32; 3],
    pub distance: f32,
}

#[derive(Debug, Clone)]
pub struct WeatherOcclusionBrush {
    pub mins_xy: [f32; 2],
    pub maxs_xy: [f32; 2],
    pub sides: Vec<WeatherOcclusionSide>,
    /// A downward-facing side is drawn, so the brush is seen as cover from
    /// below. False for an all-caulk underside: RaceArena's upper-arena floor
    /// still stops rain, but the lake 8000 units under it sees open sky.
    pub drawn_underside: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct WeatherOcclusionTriangle {
    pub positions: [[f32; 3]; 3],
    /// False for surfaces that cannot hold a scattered puddle: open water and
    /// lava, or materials that soak rain up (grass, sand, snow, foliage, cloth).
    /// Only the scattered-puddle score honours this; basins and rain cover do not.
    pub holds_puddles: bool,
}

/// Part of a hot surface that melts weather snow within `reach` units.
#[derive(Debug, Clone, Copy)]
pub struct WeatherHeatTriangle {
    pub positions: [[f32; 3]; 3],
    pub reach: f32,
}

#[derive(Debug, Clone)]
pub struct WeatherOcclusionSource {
    pub min_xz: [f32; 2],
    pub max_xz: [f32; 2],
    pub brushes: Vec<WeatherOcclusionBrush>,
    /// Geometry that blocks vertically falling precipitation.
    pub triangles: Vec<WeatherOcclusionTriangle>,
    /// Rendered world surfaces used only for physical puddle topography. This is
    /// intentionally broader than collision/weather blockers so planar shader faces
    /// such as taspir/landing_pad still contribute their true height/plane.
    pub topography_triangles: Vec<WeatherOcclusionTriangle>,
    /// Drawn water faces in JKA space. Rain contacts only, never roof cover.
    pub rain_water: std::sync::Arc<[[[f32; 3]; 3]]>,
    /// Water brushes exclude weather ground without casting rain shadows.
    pub water_volumes: Vec<WeatherOcclusionBrush>,
    /// Hot surfaces, see `bsp_heat_triangles`.
    pub heat: Vec<WeatherHeatTriangle>,
    /// Bright spots of glow textures (JKA space), see `bsp_glow_points`.
    pub glow: Vec<[f32; 3]>,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub struct GrassInstance {
    // Keep only values consumed by the GodotGrass renderer. Stable LOD ordering is
    // derived from position and sorted once during map preparation, so there is no
    // per-blade seed field. The renderer packs the first six words into its
    // unchanged 24-byte GPU draw record; the worker retains the lightmap reference.
    // The low 8 mantissa bits of this positive finite height carry a compact local
    // BSP fog slot. Clearing them changes height by < 0.004%, while avoiding any
    // stride/bandwidth increase for maps with local brush fog.
    pub position: [f32; 3],
    pub height: f32,
    pub baked_light_rgba: [u8; 4],
    pub ground_tint_rgba: [u8; 4],
    /// Resolved GPU lightmap page (u32::MAX = vertex-lit/unmapped).
    pub relight_page: u32,
    pub relight_uv: [f32; 2],
}

#[derive(Debug, Clone)]
pub struct GrassPatch {
    pub tuft: crate::materials::GrassTuftMaterial,
    pub instances: Vec<GrassInstance>,
    pub pvs_signature: Vec<u64>,
    pub center: [f32; 3],
    pub radius: f32,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct SourceMapLighting {
    /// q3map2 worldspawn `_ambient` / `ambient`, already converted from the
    /// compiler's 0..255 lightmap domain into normalized RGB.
    pub ambient: [f32; 3],
    /// q3map2 worldspawn `_minlight`, in the same normalized RGB domain.
    pub minlight: [f32; 3],
}

/// q3map2 output transform and authored sun sampling retained for inverse lighting.
#[derive(Debug, Clone, Copy)]
pub struct BakedSunEncoding {
    pub exposure: f32,
    pub gamma: f32,
    pub compensate: f32,
    pub brightness: f32,
    pub deviance: f32,
    pub samples: u32,
}

impl BakedSunEncoding {
    /// q3map2 defaults when the BSP carries no `_q3map2_cmdline` profile.
    pub const LINEAR: Self = Self {
        exposure: 0.0, gamma: 1.0, compensate: 1.0, brightness: 1.0, deviance: 0.0, samples: 1,
    };

    /// Inverse of Q3Map2's exposed or default linear output transform. Input is
    /// the file bytes (before the GPU's sRGB decode), output is compiler photon units.
    pub fn compiled_photons(&self, rgb: [u8; 3]) -> Vec3 {
        let encoded = Vec3::new(rgb[0] as f32, rgb[1] as f32, rgb[2] as f32) * (self.compensate / 255.0);
        let peak = encoded.max_element();
        if peak <= 0.0 { return Vec3::ZERO; }
        // With zero exposure, unsaturated bytes retain compiler units directly.
        // Saturated bytes provide a lower bound; their clipped energy is unrecoverable.
        let gamma_rgb = if self.exposure > 0.0 {
            let raw_peak = -self.exposure * (1.0 - peak.min(254.5 / 255.0)).ln();
            encoded / peak * (raw_peak / 255.0)
        } else { encoded };
        Vec3::new(gamma_rgb.x.powf(self.gamma), gamma_rgb.y.powf(self.gamma), gamma_rgb.z.powf(self.gamma)) * 255.0
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct LegacyDlightSurface {
    /// 0 = reject, 1 = bounds + planar face test, 2 = bounds-only test.
    pub cull_kind: u32,
    /// Render-space plane `dot(n, p) = w` for planar BSP surfaces.
    pub plane: [f32; 4],
    pub bounds_min: [f32; 3],
    pub bounds_max: [f32; 3],
}

#[derive(Clone)]
pub struct PreparedSteamAudioScene {
    pub eal_probes: bool,
    pub acoustic_mesh: Arc<jka_assets::bsp::AcousticMesh>,
    pub bake: Option<Arc<crate::steam_audio::SteamAudioBakeData>>,
    pub bake_request: Option<crate::steam_audio::SteamAudioBakeRequest>,
}

/// Shadow-only provenance for compiled RBSP flares. Deliberately outside
/// materials::SHADER_LIGHT_ALL so it cannot promote map illumination.
pub const WORLD_FLARE_SHADOW_SOURCE: u32 = 1 << 5;

/// Immutable authored world flare, keyed by RBSP surface index. Kept out of
/// triangle/material draw batches and reused by the independent flare renderer.
#[derive(Debug, Clone)]
pub struct WorldFlare {
    pub shader_clamp_time: Option<f32>,
    pub origin: [f32; 3],
    pub normal: [f32; 3],
    pub color: [f32; 3],
    pub shader_index: usize,
    pub fog: [f32; 4],
    pub fog_is_global: bool,
    pub radius: f32,
    pub alpha_portal_stages: Vec<bool>,
    pub stages: Vec<materials::MaterialStage>,
    pub clusters: Vec<usize>,
}

/// Material/stage-only replacement. A remap never owns or copies the BSP
/// vertex/index, collision, probe, lightmap, texture or PVS source allocations.
/// The pristine Arc also enables a faithful full-load fallback ONLY when
/// genuinely new geometry is required by the replacement shader.
pub struct PreparedRemapPlan {
    pub base: Arc<PreparedMap>,
    pub batches: Vec<DrawBatch>,
    pub pvs_batches: Vec<DrawBatch>,
    pub inline_batches: Vec<DrawBatch>,
    pub inline_models: Vec<InlineModelGeometry>,
    pub portal_draw_plan: PreparedPortalDrawPlan,
    pub replacement_textures: Vec<TextureData>,
    pub replacement_texture_hashes: Vec<u64>,
    pub replacement_videos: Vec<materials::VideoSource>,
    /// Per-source BSP shader remap results, aligned with base.material_debug.
    /// The immutable base map intentionally retains only original shader info.
    pub remap_diagnostics: Vec<Option<(String, bool)>>,
    pub warnings: Vec<String>,
}

impl PreparedRemapPlan {
    /// Copy only diagnostics for a cold material rebind; no BSP or stage state
    /// is touched. Used by both resident fast-paths and the full-upload fallback.
    pub fn apply_remap_diagnostics(&self, target: &mut MaterialDebugInfo) {
        for (entry, remap) in target.entries.iter_mut().zip(&self.remap_diagnostics) {
            entry.remapped_to = remap.as_ref().map(|(name, _)| name.clone());
            entry.remap_target_resolved = remap.as_ref().is_some_and(|(_, resolved)| *resolved);
        }
    }
    /// Rare fallback for material changes that generate physical geometry.
    pub fn into_full_map(self) -> PreparedMap {
        let mut map = (*self.base).clone();
        self.apply_remap_diagnostics(&mut map.material_debug);
        map.river_plans = Arc::default();
        map.river_promotion_mode = 0;
        map.river_debug = Arc::default();
        map.batches = self.batches;
        map.pvs_batches = self.pvs_batches;
        map.release_river_water();
        map.inline_batches = self.inline_batches;
        map.inline_models = self.inline_models;
        map.portal_draw_plan = self.portal_draw_plan;
        Arc::make_mut(&mut map.textures).extend(self.replacement_textures);
        map.texture_hashes.extend(self.replacement_texture_hashes);
        map.videos.extend(self.replacement_videos);
        map.warnings.extend(self.warnings);
        map.load_timings = MapLoadTimings::default();
        map
    }
}

/// Contents-only collision medium used by thermal vision. Prepared once from
/// BSP world brushes; render frames examine these volumes only while thermal
/// vision is active. The full brush planes avoid false positives for slopes.
#[derive(Clone, Debug)]
pub struct ThermalLiquidVolume {
    pub kind: u8, // 1: CONTENTS_WATER, 2: CONTENTS_LAVA
    pub planes: Vec<([f32; 3], f32)>, // in native JKA coordinates
}

impl ThermalLiquidVolume {
    pub fn contains(&self, point: [f32; 3]) -> bool {
        self.planes.iter().all(|(normal, distance)| {
            normal[0] * point[0] + normal[1] * point[1] + normal[2] * point[2] <= *distance + 0.125
        })
    }
}

#[cfg(test)]
mod thermal_liquid_tests {
    use super::ThermalLiquidVolume;

    #[test]
    fn lava_brush_camera_medium_uses_actual_planes() {
        let volume = ThermalLiquidVolume {
            kind: 2,
            planes: vec![
                ([1.0, 0.0, 0.0], 64.0),
                ([-1.0, 0.0, 0.0], 64.0),
                ([0.0, 1.0, 0.0], 32.0),
                ([0.0, -1.0, 0.0], 32.0),
                ([0.0, 0.0, 1.0], 16.0),
                ([0.0, 0.0, -1.0], 16.0),
            ],
        };
        assert!(volume.contains([0.0, 0.0, 0.0]));
        assert!(!volume.contains([100.0, 0.0, 0.0]));
        assert!(!volume.contains([0.0, 0.0, -100.0]));
    }
}

pub use lighting::quad_basis;

/// Emitting surface of a q3map2 surfacelight fixture.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LampShape {
    /// q3map2-style axial pieces, `[x, y, z, area fraction]` in render space
    /// (nudged off the emitter like the fixture position). Empty for a
    /// single-piece fixture. The RC lamp list samples these.
    pub pieces: Vec<[f32; 4]>,
    /// Minimum-area rectangle on the fixture plane: centre (on the surface,
    /// render space), x axis scaled by its half width, and half height
    /// along normal x axis. Direct light integrates this polygon.
    pub quad: Option<LampQuad>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LampQuad {
    pub center: [f32; 3],
    pub axis_x: [f32; 3],
    pub half_y: f32,
}

#[derive(Clone)]
pub struct PreparedMap {
    /// The raised snow's triangles, render space: position, then its height over the ground.
    pub deep_snow: Arc<deep_snow::DeepSnow>,
    pub river_plans: Arc<Vec<jka_river::river_promotion::Plan>>,
    /// Which of the map's waters are sea and which are fresh.
    pub water_bodies: Arc<crate::ocean::water_kind::WaterBodies>,
    pub river_promotion_mode: u8,
    /// What river promotion decided, for `r_riverPromotionDebug`.
    pub river_debug: Arc<Vec<river_promotion::debug::BodyDebug>>,
    pub patch_draws: Vec<PreparedPatchDraw>,
    pub inline_patch_draws: Vec<PreparedPatchDraw>,
    /// Background static coastal geometry; never waited on by map loading or rendering.
    pub coastal_bathymetry: Option<Arc<crate::ocean::bathymetry::Job>>,
    pub fish_water: Option<Arc<crate::ocean::bathymetry::FishWater>>,
    /// Parsed renderer shader table retained on the CPU so runtime
    /// R_RemapShader-style redirects can resolve a replacement material
    /// without reparsing every .shader/.mtr file or taxing the render loop.
    pub shader_library: Arc<BTreeMap<String, Shader>>,
    /// Namespace revision and game variant used to parse this exact table.
    /// Source previews do not publish a reusable identity.
    pub shader_vfs: Option<(jka_assets::pk3::VfsIndexToken, Option<u8>)>,
    /// Definition provenance paired with `shader_library`; needed by the
    /// existing material resolver for package-scoped PBR overrides.
    pub shader_origins: Arc<BTreeMap<String, materials::ShaderDefinitionOrigin>>,
    /// Server CS_BSP_MODELS assets, in the order used for collision/render handles.
    pub sub_bsp_names: Vec<String>,
    pub sub_bsp_boundary: Option<SubBspBoundary>,
    pub authored_oceans: Vec<crate::ocean::authoring::AuthoredOcean>,
    /// jaPRO sailing markers (ocean/shore/current) in entity-lump order, loaded
    /// into the jaPRO prediction backend when this map is installed.
    pub sailing_spawns: Vec<jka_movement::SailingSpawn>,
    /// Real water brush bounds in renderer coordinates, independent of visible faces.
    pub water_brush_bounds: Vec<crate::ocean::WaterVolume>,
    pub thermal_liquids: Vec<ThermalLiquidVolume>,
    pub movement: Option<jka_movement::PmoveContext>,
    pub collision: Option<jka_movement::CollisionWorld>,
    /// Drawn-and-markable world surfaces (OpenJK R_MarkFragments), shared by
    /// saber marks and blob shadows. Source-.map previews build it from their
    /// render triangles because they have no BSP surface table.
    pub mark_surfaces: Option<Arc<jka_assets::bsp::MarkSurfaces>>,
    /// `misc_model_static` props the client places from the BSP entity string
    /// (the game module frees them, so they never arrive in a snapshot).
    pub static_models: Arc<jka_assets::bsp::StaticModels>,
    /// Compact static world surface used only by client-side Rapier visuals.
    /// It stays in JKA coordinates; the Rapier layer owns unit conversion.
    pub physics_collision: crate::cgame_shared::PhysicsMapMesh,
    pub weather_occlusion: Option<crate::weather::WeatherOcclusionJob>,
    pub vertices: Vec<GpuVertex>,
    /// Flare candidates, separate from triangulated world geometry.
    pub world_flares: Vec<WorldFlare>,
    /// Original BSP surface for every static-world source triangle.
    pub legacy_dlight_triangle_surfaces: Vec<u32>,
    /// True only for original BSP MST_TRIANGLE_SOUP surfaces using a models/
    /// shader. A models/ material name alone does not establish mesh provenance;
    /// the actual surface type must also match. Source-.map worlds leave this empty.
    pub bsp_compiled_model_surfaces: Vec<bool>,
    /// OpenJK-style coarse dlight rejection metadata, indexed by BSP surface.
    pub legacy_dlight_surfaces: Vec<LegacyDlightSurface>,
    /// Baked HMM displacement: base vertices for the renderer's distance fade.
    pub hmm: Option<Arc<PreparedHmm>>,
    /// Coarse material/lightmap batches used by OFF and MINIMAL PVS modes.
    pub batches: Vec<DrawBatch>,
    /// Exact PVS-signature sub-batches. They reference subranges of the same
    /// vertex buffer as `batches`, so FULL/AUTO do not duplicate world vertices.
    pub pvs_batches: Vec<DrawBatch>,
    /// AUTO 4's immutable per-cluster draw recipes over `pvs_batches`,
    /// generated on the map-load worker. The renderer only materializes their
    /// physical index ranges (lazily) and uploads GPU resources.
    pub portal_draw_plan: PreparedPortalDrawPlan,
    /// Trigger, clip and slick overlay geometry (JKA coordinates), built once at
    /// load and only uploaded when a debug overlay is enabled.
    pub debug_volumes: Arc<jka_assets::bsp::DebugVolumes>,
    /// Inline BSP model (`*N`) render vertices at their compiled positions.
    /// Kept apart from `vertices` so static AO/GI/snow never see geometry that
    /// CGame moves at runtime.
    pub inline_vertices: Vec<GpuVertex>,
    /// Material batches for inline models; `vertices` index `inline_vertices`.
    /// They carry no PVS signature: like OpenJK bmodels, their visibility is
    /// decided by the entity being in the snapshot, not by the world clusters.
    pub inline_batches: Vec<DrawBatch>,
    pub inline_models: Vec<InlineModelGeometry>,
    /// Immutable decoded images shared by restart/remap copies and upload workers.
    /// Only material edits that add images detach this collection.
    pub textures: Arc<Vec<TextureData>>,
    /// `videoMap` cinematics streamed into entries of `textures`.
    pub videos: Vec<materials::VideoSource>,
    pub footprint_mark_textures: [Option<usize>; 2],
    pub footprint_mark_blend_modes: [u8; 2],
    pub lightmaps: Arc<Vec<TextureData>>,
    /// Directional q3map2/Rend2 companion for each effective lightmap page.
    /// Missing pages are represented by a neutral direction texture so runtime
    /// shaders can fall back to the BSP lightgrid without changing bindings.
    pub deluxemaps: Arc<Vec<TextureData>>,
    /// Metadata only; cached AO generation itself is deferred to a dedicated
    /// runtime worker and therefore never blocks map preparation when disabled.
    pub static_bsp_ao_cache: Option<StaticBspAoCacheInfo>,
    /// Static solid/terrain acoustic scene, generated only when s_steamAudio is
    /// enabled. This is deliberately brush-derived instead of renderer-derived
    /// so nodraw/caulk walls remain acoustically solid.
    pub steam_audio_acoustic_mesh: Option<Arc<jka_assets::bsp::AcousticMesh>>,
    pub echo_geometry: Option<jka_audio::EchoGeometryInput>,
    /// Validated serialized Steam Audio scene + probe batch, when this map has
    /// already been baked and cached.
    pub steam_audio_bake: Option<Arc<crate::steam_audio::SteamAudioBakeData>>,
    /// First-load cache misses are baked after MapPrepared is delivered. This
    /// keeps an offline-quality bake from delaying entry into a live server.
    pub steam_audio_bake_request: Option<crate::steam_audio::SteamAudioBakeRequest>,
    pub visibility: Option<Visibility>,
    pub lights: Vec<DynamicLight>,
    /// Full emitter pool for the change-triggered lightmap bake; independent of runtime caps.
    pub static_bake_lights: Vec<DynamicLight>,
    /// Emitter shapes of fixtures in `static_bake_lights`, keyed by the
    /// fixture lamp's position bits.
    pub static_lamp_pieces: Vec<([u32; 3], LampShape)>,
    /// r_glowLightEstimate 2 gains: (position bits, promotion mask, gain).
    pub static_glow_grid_gains: Vec<([u32; 3], u32, f32)>,
    /// Global q3map2 source-.map lighting controls. Compiled BSPs keep zeroes.
    pub source_map_lighting: SourceMapLighting,
    pub sun: Option<DirectionalSun>,
    /// q3map2 sky `q3map_surfacelight` as uniform sky radiance (engine light
    /// units); `None` without one or for uncompiled source maps.
    pub authored_sky_light: Option<[f32; 3]>,
    /// Non-sky q3map2 `q3map_surfacelight` radiance per BSP shader index
    /// (engine light units); empty without emitters or for source maps.
    pub authored_surface_emission: Vec<Option<[f32; 3]>>,
    pub baked_sun_encoding: Option<BakedSunEncoding>,
    /// Static directional lighting derived from the JKA RBSP lightgrid.
    pub static_light_grid: Option<StaticLightGrid>,
    pub reflection_probes: Vec<ReflectionProbe>,
    /// Per-blade grass generated once from BSP surfaces authored with
    /// `surfaceSprites vertical`. Runtime rendering only culls and instances it.
    /// The type `MapPrepareOptions::grass_population` asked for. Shared by the restart
    /// cache and the renderer.
    pub grass_patches: Arc<Vec<GrassPatch>>,
    /// Plants the other types when the style changes. None without grass.
    pub grass_planting: Option<Arc<GrassPlanting>>,
    /// Loose ground for the wind debris (`r_windVisuals`). None without any.
    pub ground_debris: Option<Arc<ground_debris::GroundDebris>>,
    /// Compact local BSP fog parameters indexed by the per-blade fog slot.
    /// Slot 0 is always none; slots 1..=255 are map-local brush fogs only.
    pub grass_local_fogs: Vec<[f32; 4]>,
    /// Retail JKA `surfaceSprites effect` emitters. The authored stage texture
    /// is expanded into transient QuickSprite quads every frame instead of being
    /// mapped across the BSP surface.
    pub surface_sprite_effects: Vec<SurfaceSpriteEffectEmitter>,
    /// Static instances for the vegetation kinds of `surface_sprite_effects`,
    /// baked on the map job pool (renderer uploads them; r_surfaceSpritesGpu).
    pub surface_sprite_bake: surface_sprite_bake::SurfaceSpriteBake,
    /// OpenJK-style global fog encoded by a BSP fog record whose brush number is -1.
    /// The color is also the scene clear color even when the optional fog effect is disabled.
    pub global_fog: Option<[f32; 4]>,
    pub local_fogs: Vec<crate::weather::fog::LocalFogVolume>,
    pub warnings: Vec<String>,
    pub spawns: Vec<SpawnPoint>,
    /// Map-authored `fx_runner`s retained for the local server shim. Remote
    /// servers provide the equivalent state as CS_EFFECTS + ET_FX snapshots.
    pub fx_runners: Vec<MapFxRunner>,
    /// CS_EFFECTS registrations emitted by JKA's server-side fx_rain/fx_snow/
    /// fx_spacedust/fx_wind spawn functions. Entries beginning with `*` are
    /// parsed by CGame as renderer world-effect commands.
    pub world_effect_registrations: Vec<MapWorldEffectRegistration>,
    /// Entities that own inline BSP models, for the local server shim.
    pub brush_entities: Vec<MapBrushEntity>,
    /// Entity blueprint (entities, target links, floor plan) for the
    /// `entities` overlay. Shared so the restart cache clone stays cheap.
    pub entity_graph: Option<Arc<crate::entity_graph::EntityGraph>>,
    /// The exact `music` string from worldspawn, sent as CS_MUSIC by the local server.
    /// None means the authored map did not specify music; do not invent a track.
    pub worldspawn_music: Option<String>,
    /// Authored worldspawn far-plane / visibility distance in JKA map units.
    /// `None` means the map did not provide a usable distancecull-style key.
    pub distance_cull: Option<f32>,
    /// `misc_skyportal` camera plus its optional `misc_skyportal_orient`.
    pub sky_portal: Option<SkyPortal>,
    pub triangles: usize,
    pub lightmap_pages: usize,
    pub source: PathBuf,
    pub map_file_stats: Option<MapFileStats>,
    pub bsp_stats: Option<BspMapStats>,
    pub load_timings: MapLoadTimings,
    pub material_debug: MaterialDebugInfo,
    /// Content hash of the BSP this was prepared from (0 for source `.map` worlds).
    pub map_hash: u64,
    /// Snapshot of the asset namespace used by a speculative vote preparation.
    /// Never set for normal map loads; a changed PK3/loose-file index rejects
    /// whole-map adoption even when the BSP bytes themselves are identical.
    pub vote_prepared_vfs: Option<jka_assets::pk3::VfsIndexToken>,
    /// Inputs of the reusable stages, for the next preparation of this map.
    pub stage_keys: PrepStageKeys,
    /// Per-texture decode hashes aligned with `textures` (0 = not a plain decode).
    pub texture_hashes: Vec<u64>,
}

#[derive(Debug, Clone)]
pub struct PreparedPatchDraw {
    pub surface: usize,
    /// Load-time triangle-list range after material/PVS packing.
    pub vertices: Range<u32>,
    pub lod: Arc<jka_assets::bsp::patch::PatchLod>,
}

const LEGACY_FOOTPRINT_SHADERS: [&str; 2] = ["footstep_l", "footstep_r"];

fn legacy_footprint_blend_mode(blend: &str) -> u8 {
    match blend.trim().to_ascii_lowercase().as_str() {
        "filter" | "gl_dst_color gl_zero" => 1,
        "gl_zero gl_one_minus_src_color" => 2,
        "add" | "gl_one gl_one" => 3,
        _ => 0,
    }
}

fn load_legacy_footprint_marks(
    library: &BTreeMap<String, Shader>,
    assets: &mut AssetSearchPath,
    textures: &mut Textures,
) -> ([Option<usize>; 2], [u8; 2]) {
    let mut indices = [None; 2];
    let mut modes = [0; 2];
    for (slot, name) in LEGACY_FOOTPRINT_SHADERS.iter().enumerate() {
        let Some(shader) = library.get(*name) else {
            indices[slot] = textures.load(assets, name, true);
            continue;
        };
        let Some(stage) = shader
            .primary()
            .filter(|stage| !stage.image.starts_with('$'))
        else {
            continue;
        };
        indices[slot] = textures.load(assets, &stage.image, stage.clamp);
        modes[slot] = legacy_footprint_blend_mode(&stage.blend);
    }
    (indices, modes)
}

#[derive(Debug, Clone, Default)]
pub struct MaterialDebugInfo {
    pub shader_files: usize,
    pub mtr_files: usize,
    pub shader_definitions: usize,
    pub mtr_definitions: usize,
    pub entries: Vec<MaterialDebugEntry>,
}

#[derive(Debug, Clone)]
pub struct MaterialDebugEntry {
    pub name: String,
    /// Logical `.shader` / `.mtr` qpath containing this material definition.
    pub definition_file: Option<String>,
    /// Physical PK3/ZIP/loose provider that supplied `definition_file`.
    pub definition_source: Option<PathBuf>,
    pub source: String,
    pub mtr_override: bool,
    /// Canonical shader-script block retained from the parsed .shader/.mtr.
    pub definition_text: Option<String>,
    pub enhanced: bool,
    /// Exact stage metadata retained for offline/read-only performance audits.
    pub authored_stage_count: usize,
    pub resolved_stage_count: usize,
    pub stage_audit_class: &'static str,
    /// Render recipe depends on vertex-lit/LM availability; this classification
    /// is a conservative candidate analysis, NOT proof of an applied collapse.
    pub stage_sequence: Vec<String>,
    /// Effective shader redirect recorded during map preparation, exclusively
    /// for cold-path Trace Inspector diagnostics. BSP entries retain their
    /// *original* shader name because their shader-table index never changes.
    pub remapped_to: Option<String>,
    /// False when a requested R_RemapShader target was missing and the original
    /// material was retained. True only when replacement stages were resolved.
    pub remap_target_resolved: bool,
    /// Resolved stage/base/PBR image providers used by this material.
    pub image_sources: Vec<String>,
    /// Indexed source / decoded asset / fallback diagnosis captured on map load.
    pub resolution_lines: Vec<String>,
    pub lines: Vec<String>,
}

#[cfg(test)]
#[path = "scene/tests/tests.rs"]
pub mod tests;
