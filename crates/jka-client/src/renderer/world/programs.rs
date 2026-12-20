//! Stage program policies. Classification happens during compilation, never per pixel.
use crate::material_flags::*;
use crate::renderer::{
    MaterialFragmentKey, MaterialUniform, PipelineKey, WorldShaderFamily, WorldShaderVariantKey,
};
use super::variants::MATERIAL_FLAGS_PBR;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(in crate::renderer) enum WorldProgramMode {
    #[default]
    Specialized,
    Shared,
    Generated,
    /// Adaptive hybrid: compact common stages, generated structural effects,
    /// and specialized fallback for everything else.
    Hybrid,
}

impl WorldProgramMode {
    pub fn from_console(mode: u8) -> Self {
        match mode {
            3 => Self::Shared,
            4 => Self::Generated,
            // 5 is Hybrid plus WorldShaderVariantKey::material_reduction; 6 is the
            // previous Hybrid without it.
            5 | 6 => Self::Hybrid,
            _ => Self::Specialized,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(in crate::renderer) enum StageProgram {
    #[default]
    Specialized,
    /// Mode-1 specialization compiled from bsp_lean.wgsl for a dry stage of an
    /// ocean-promoted Enhanced world. No longer produced (see `dry_variant`).
    SpecializedLean,
    Minimal,
    SharedBasic,
    SharedEnhanced,
    GeneratedBasic,
    GeneratedEnhanced,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(in crate::renderer) struct VertexRecipe {
    pub tc_mods: [u8; 4],
    pub stretch_funcs: [u8; 4],
    pub wave_funcs: [u8; 2],
    pub surface_material: u8,
}

impl VertexRecipe {
    pub fn from_uniform(material: &MaterialUniform) -> Self {
        let mut recipe = Self {
            surface_material: ((material.header[3] & MATERIAL_SURFACE_KIND_MASK) >> MATERIAL_SURFACE_KIND_SHIFT) as u8,
            ..Self::default()
        };
        for i in 0..(material.header[1] as usize).min(4) {
            recipe.tc_mods[i] = (material.mods[i * 2][0] + 0.5) as u8;
            if recipe.tc_mods[i] == 6 {
                recipe.stretch_funcs[i] = (material.mods[i * 2 + 1][1] + 0.5) as u8;
            }
        }
        if material.header[2] & MATERIAL_FLAG_RGB_WAVE != 0 {
            recipe.wave_funcs[0] = material.wave_funcs[0] as u8;
        }
        if material.header[2] & MATERIAL_FLAG_ALPHA_WAVE != 0 {
            recipe.wave_funcs[1] = material.wave_funcs[1] as u8;
        }
        recipe
    }
}

/// The scoped experimental feature envelope. Other configurations retain mode 1.
/// Hybrid compiles Lean-source recipes against the Enhanced layout for the
/// Enhanced-only features the Lean templates also carry: the composed live GI
/// receiver and the irradiance volume (group 2 entries 13/14).
fn recipe_family(v: WorldShaderVariantKey) -> WorldShaderFamily {
    if v.program_mode == WorldProgramMode::Hybrid {
        WorldShaderVariantKey { live_gi: false, irradiance_volume: false, ..v }.family()
    } else {
        v.family()
    }
}

pub(in crate::renderer) fn supported_variant(v: WorldShaderVariantKey) -> bool {
    if v.tidewater_lighting { return false; }
    unsupported_variant_reason(v).is_none()
}

/// The first global feature that keeps `v` outside the recipe envelope.
fn unsupported_variant_reason(v: WorldShaderVariantKey) -> Option<&'static str> {
    // Hybrid lit receivers use GeneratedEnhanced, which wraps the Lean fs_main
    // (clustered point/area lights, local shadows, cascaded sun shadow); see
    // `dynamic_lighting_live`. Shared/Generated modes keep the old restriction.
    let lit_recipes = v.program_mode == WorldProgramMode::Hybrid;
    if recipe_family(v) != WorldShaderFamily::Lean {
        return Some(if v.point_lights && !v.lean_point_lights {
            "envelope: point lighting forces Enhanced family"
        } else if v.area_lights && !v.lean_point_lights {
            "envelope: runtime area lighting forces Enhanced family"
        } else {
            "envelope: Enhanced family"
        });
    }
    [
        (!lit_recipes && v.point_lights, "envelope: point lights"),
        (v.source_map_world, "envelope: Source-style map world"),
        (v.map_light_simulation, "envelope: map light simulation"),
        (v.vertex_dlights, "envelope: vertex dynamic lights"),
        (!lit_recipes && v.local_shadows, "envelope: local shadows"),
        (!lit_recipes && v.cascaded_shadows, "envelope: cascaded shadows"),
        (v.ray_traced_shadows, "envelope: ray-traced shadows"),
        (v.weather_surface, "envelope: weather surface"),
        (v.classic_render_flags, "envelope: classic render flags"),
        (v.planar_debug, "envelope: planar debug"),
        (v.dynamic_light_debug, "envelope: dynamic-light debug"),
        (v.sky_debug, "envelope: sky debug"),
    ].into_iter().find_map(|(hit, reason)| hit.then_some(reason))
}

/// Hybrid Ocean promotes the whole variant to the Enhanced family (bsp.wgsl and
/// its pipeline layout), yet only the reserved ocean pipeline shades ocean
/// geometry: bsp.wgsl recognises it per vertex (`is_ocean_vertex`) and world
/// batches never contain clipmap vertices. Every other material stage can use
/// the Lean family's equations with the ocean compiled out. The Lean bindings are
/// a subset of the Enhanced layout (identical groups 0/1/3/4, group 2 entries
/// 0-9/16/17), so those programs are built against the Enhanced layout and draw
/// with the frame's existing bind groups. RT variants keep their own modules.
/// Temporary Lean-vs-Enhanced A/B (2026-12-13): `DJK_AB_ENHANCED_DRY=1` at
/// launch keeps dry stages on the Enhanced module. Use with
/// r_fragmentShaderMode 1 and ocean on, where the only difference is the
/// family. Remove once measured.
/// Temporary family A/B (`DJK_AB_ENHANCED_DRY=1`): restores the previous rule
/// that a live ocean promotes the whole world to Enhanced, dry stages included.
pub(in crate::renderer) fn ab_force_enhanced_dry() -> bool {
    static FORCE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *FORCE.get_or_init(|| {
        let force = std::env::var_os("DJK_AB_ENHANCED_DRY").is_some_and(|value| value == "1");
        if force { eprintln!("[FAMILY A/B] DJK_AB_ENHANCED_DRY=1: a live ocean keeps the world on the Enhanced module"); }
        force
    })
}

/// Formerly stripped `ocean` from stages of a world the live ocean had
/// promoted to Enhanced. The ocean clipmap now has its own PSO variant
/// (`ocean_surface_variant`), so the world family never needs escaping.
pub(in crate::renderer) fn dry_variant(_v: WorldShaderVariantKey) -> Option<WorldShaderVariantKey> {
    None
}

/// Whether a stage can reach the baked-sun/indirect relight code: an explicit
/// `$lightmap` stage, the implicit lightmap multiply, or a vertex-lit stage
/// using vertex colour. Everything else compiles ENABLE_BAKED_SUN_RELIGHT out.
fn baked_relight_live(m: MaterialFragmentKey) -> bool {
    m.flags & (MATERIAL_FLAG_IMPLICIT_LIGHTMAP | MATERIAL_FLAG_EXPLICIT_LIGHTMAP) != 0 || (m.flags & MATERIAL_FLAG_VERTEX_LIT != 0 && m.flags & MATERIAL_FLAG_RGB_VERTEX != 0)
        || (m.flags_w & (MATERIAL_FLAG_SKY_OVERLAY | MATERIAL_FLAG_VERTEX_OVERLAY)) != 0
}

/// The Lean surface adds clustered point/area light, local shadows, the
/// irradiance volume and the cascaded sun shadow only for dynamic receivers and explicit lightmap
/// stages marked DLIGHT_IN_LIGHTMAP. fs_world_minimal has none of these, so
/// such stages need the fs_main-based GeneratedEnhanced recipe.
fn dynamic_lighting_live(v: WorldShaderVariantKey, m: MaterialFragmentKey) -> bool {
    (v.point_lights || v.area_lights || v.local_shadows || v.cascaded_shadows || v.irradiance_volume)
        && (m.flags & MATERIAL_FLAG_DYNAMIC_RECEIVER != 0
            || m.flags_w & MATERIAL_FLAG_DLIGHT_IN_LIGHTMAP != 0)
}

fn live_receiver(m: MaterialFragmentKey) -> bool {
    // Vertex-lit BSP and inline models can receive the live probe lane too.
    m.flags & MATERIAL_FLAG_DYNAMIC_RECEIVER != 0
}

/// Host mirror of the weather-ground branch of `ninja_snow_receiver_active`
/// (private BSP Slang templates): opaque dynamic receivers, not lightmap stages.
fn snow_ground_receiver(v: WorldShaderVariantKey, m: MaterialFragmentKey) -> bool {
    v.snow_ground && v.surface_deformation
        && u32::from(m.vertex_recipe.surface_material) != crate::renderer::MATERIAL_SNOW
        && m.tc_gen != 1
        && m.flags & MATERIAL_FLAG_DYNAMIC_RECEIVER != 0
        && m.flags & MATERIAL_FLAG_EXPLICIT_LIGHTMAP == 0
        && (m.flags & MATERIAL_FLAG_OPAQUE_STAGE != 0 || m.flags_w & MATERIAL_FLAG_REVERSE_LIGHTMAP_DIFFUSE != 0)
}

fn cached_receiver(m: MaterialFragmentKey) -> bool {
    m.flags & MATERIAL_FLAG_DYNAMIC_RECEIVER != 0
        && (m.flags & (MATERIAL_FLAG_IMPLICIT_LIGHTMAP | MATERIAL_FLAG_EXPLICIT_LIGHTMAP | MATERIAL_FLAG_HAS_LIGHTMAP) != 0 || m.tc_gen == 1)
        && m.flags_w & MATERIAL_FLAG_INLINE_BAKED_RECEIVER_EXCLUSION == 0
}

fn disable_pom_features(v: &mut WorldShaderVariantKey) {
    v.pom = false;
    v.pom_mip_aware = false;
    v.pom_adaptive_steps = false;
}

fn disable_pbr_features(v: &mut WorldShaderVariantKey) {
    v.pbr = false;
    v.deluxe = false;
    v.deluxe_specular = false;
    v.pbr_shared_material_eval = false;
    v.pbr_shared_tangent_frame = false;
    v.pbr_companion_sampler = false;
    v.pbr_vertex_lightgrid = false;
    disable_pom_features(v);
}

/// Exact material-side eliminations in the main base pass. Reflection/fog/dlight
/// redraws retain their original pipelines, including clipping and deformation.
pub(in crate::renderer) fn effective_stage_variant(
    mut v: WorldShaderVariantKey,
    m: MaterialFragmentKey,
) -> WorldShaderVariantKey {
    v = v.base_pass_key();
    let ground = snow_ground_receiver(v, m);
    let ninja_capable_snow = (v.surface_deformation && m.vertex_recipe.surface_material == 14) || ground;
    if !ninja_capable_snow && !(v.cached_world_gi && cached_receiver(m))
        && !(v.live_gi && live_receiver(m)) && m.flags & MATERIAL_FLAGS_PBR == 0 {
        disable_pbr_features(&mut v);
    }
    if m.flags_w & MATERIAL_FLAG_DETAIL == 0 {
        v.detail_textures_enabled = false;
    }
    if m.flags & MATERIAL_FLAG_PLANAR_REFLECTION == 0 && m.tc_gen != 3 {
        v.planar_reflections = false;
    }
    if m.vertex_recipe.surface_material != 14 && !ground {
        v.surface_deformation = false;
    }
    v.snow_ground = ground;
    if !baked_relight_live(m) {
        v.baked_sun_relight = false;
    }
    v.cached_world_gi &= cached_receiver(m);
    v.live_gi &= live_receiver(m);
    v
}

// Only the ordinary specialized base pass uses this policy. Keep generated,
// shared and minimal entry selection unchanged. Store the *live* bits (rather
// than a mask of removed global flags) so an irrelevant settings toggle yields
// the same material and native pipeline identity.
const SPECIALIZED_PBR: u8 = 1 << 0;
const SPECIALIZED_POM: u8 = 1 << 1;
const SPECIALIZED_DETAIL: u8 = 1 << 2;
const SPECIALIZED_PLANAR: u8 = 1 << 3;
const SPECIALIZED_DEFORMATION: u8 = 1 << 4;
const SPECIALIZED_RELIGHT: u8 = 1 << 5;
const SPECIALIZED_CACHED_GI: u8 = 1 << 6;

fn specialized_feature_bits(v: WorldShaderVariantKey) -> u8 {
    (u8::from(v.pbr) * SPECIALIZED_PBR)
        | (u8::from(v.pom) * SPECIALIZED_POM)
        | (u8::from(v.detail_textures_enabled) * SPECIALIZED_DETAIL)
        | (u8::from(v.planar_reflections) * SPECIALIZED_PLANAR)
        | (u8::from(v.surface_deformation) * SPECIALIZED_DEFORMATION)
        | (u8::from(v.baked_sun_relight) * SPECIALIZED_RELIGHT)
        | (u8::from(v.cached_world_gi) * SPECIALIZED_CACHED_GI)
}

fn apply_specialized_features(mut v: WorldShaderVariantKey, features: u8) -> WorldShaderVariantKey {
    // These are only eliminations; a narrowed key must never turn on a
    // feature not requested by the enclosing world variant.
    if v.pbr && features & SPECIALIZED_PBR == 0 {
        disable_pbr_features(&mut v);
    }
    if v.pom && features & SPECIALIZED_POM == 0 {
        disable_pom_features(&mut v);
    }
    v.detail_textures_enabled &= features & SPECIALIZED_DETAIL != 0;
    v.planar_reflections &= features & SPECIALIZED_PLANAR != 0;
    v.surface_deformation &= features & SPECIALIZED_DEFORMATION != 0;
    v.snow_ground &= v.surface_deformation;
    v.baked_sun_relight &= features & SPECIALIZED_RELIGHT != 0;
    v.cached_world_gi &= features & SPECIALIZED_CACHED_GI != 0;
    v
}

/// Classify from the raw uploaded material, before for_variant discards any
/// flags, tcGen or the surface recipe. The full Enhanced module's GI and
/// irradiance paths can use PBR even without a BRDF companion map. This is
/// intentionally stricter than the existing Lean generated-stage policy.
fn ordinary_specialized_features(
    v: WorldShaderVariantKey,
    p: PipelineKey,
    m: MaterialFragmentKey,
) -> Option<u8> {
    if !super::pipelines::material_specialization_eligible(&p)
        || p.auto_sprite || p.auto_sprite2 || p.deform_move || p.legacy_srgb_three_stage
        || m.tc_gen > 3
        || m.flags_w & (MATERIAL_FLAG_GLASS | MATERIAL_FLAG_BAKED_ADDITIVE | MATERIAL_FLAG_VANILLA_WATER_WAKE) != 0
        // Ocean is not excluded: only the ocean surface PSO draws clipmap
        // vertices, and world fs_main has no ocean branch.
        || v.ray_traced_shadows
    {
        return None;
    }
    let mut features = specialized_feature_bits(v);
    let snow = (v.surface_deformation && u32::from(m.vertex_recipe.surface_material) == crate::renderer::MATERIAL_SNOW)
        || snow_ground_receiver(v, m);
    let gi_receiver = m.flags & MATERIAL_FLAG_DYNAMIC_RECEIVER != 0
        && (v.live_gi || v.irradiance_volume || (v.cached_world_gi && cached_receiver(m)));
    if !cached_receiver(m) { features &= !SPECIALIZED_CACHED_GI; }
    if !snow && !gi_receiver && m.flags & MATERIAL_FLAGS_PBR == 0 {
        features &= !(SPECIALIZED_PBR | SPECIALIZED_POM);
    }
    // parallax_uv is an identity without HEIGHT_MAP, even on a normal-mapped
    // material. Keep tangent-frame and material evaluation options if PBR lives.
    if m.flags & MATERIAL_FLAG_HEIGHT_MAP == 0 {
        features &= !SPECIALIZED_POM;
    }
    if m.flags_w & MATERIAL_FLAG_DETAIL == 0 {
        features &= !SPECIALIZED_DETAIL;
    }
    // Only main-view specialized PSOs reach here. Planar capture and portal
    // redraw PSOs retain their original clipping constants and layout.
    if !v.planar_debug && m.tc_gen != 3 && m.flags & MATERIAL_FLAG_PLANAR_REFLECTION == 0 {
        features &= !SPECIALIZED_PLANAR;
    }
    if !snow {
        features &= !SPECIALIZED_DEFORMATION;
    }
    // Extra static styles also read the fully-realtime relight debug bit even
    // if they are not classified as ordinary lightmap/vertex-light receivers.
    if !baked_relight_live(m) && m.flags & MATERIAL_FLAG_EXTRA_STATIC_LIGHTSTYLE == 0 {
        features &= !SPECIALIZED_RELIGHT;
    }
    Some(features)
}

fn specialized_fallback_key(
    v: WorldShaderVariantKey,
    p: PipelineKey,
    m: MaterialFragmentKey,
    alpha: bool,
    reduce: bool,
) -> MaterialFragmentKey {
    let full_features = specialized_feature_bits(v);
    let features = if reduce {
        ordinary_specialized_features(v, p, m).unwrap_or(full_features)
    } else {
        full_features
    };
    let effective = apply_specialized_features(v, features);
    // Even unreduced fallbacks carry their live bits. Otherwise Some(bits)
    // versus None could split identical PSOs when a special entry cannot
    // participate in reduction, or prevent reuse after a settings toggle.
    let mut key = m.for_variant(effective, alpha);
    key.specialized_features = Some(features);
    if effective.pbr && v.program_mode == WorldProgramMode::Hybrid
        && v.family() == WorldShaderFamily::Enhanced && !v.ray_traced_shadows
    {
        // Preserve the existing Enhanced hybrid emissive-map sharing policy.
        // Classification above must see the real flag before it is unmasked.
        key.flags &= !MATERIAL_FLAG_EMISSIVE_MAP;
        key.flags_mask &= !MATERIAL_FLAG_EMISSIVE_MAP;
    }
    key
}

fn basic(v: WorldShaderVariantKey) -> bool {
    !v.pbr
        && !v.pom
        && !v.deluxe
        && !v.detail_textures_enabled
        && !v.planar_reflections
        && !v.surface_deformation
        && !v.baked_sun_relight
        && !v.cached_world_gi
        && !v.live_gi
}

/// Classify the actual work of a BSP stage, NOT its texture name or numeric
/// parameters. Done once per stage/pipeline job, never in a frame or fragment.
///
/// Normal opaque/masked/blended stages share the compact shader whenever all
/// active global features permit it. Structural tcGen/tcMod/wave work or a
/// genuinely live enhanced material feature justifies generating a pair. For
/// other stages, mode-1 specialization avoids generating many near-identical
/// programs without losing material-constant folding.
fn hybrid_program(
    v: WorldShaderVariantKey,
    m: MaterialFragmentKey,
) -> StageProgram {
    // Keep source-generated programs for work that they actually simplify:
    // dynamic tcMod interpretation, nonstandard UV generation, vertex waves,
    // and expensive live material effects. Numeric parameters remain uniforms.
    let structural = m.tc_gen == 2 || m.tc_gen == 3
        || m.vertex_recipe.tc_mods.iter().any(|&op| op != 0)
        || m.flags & (MATERIAL_FLAG_RGB_WAVE | MATERIAL_FLAG_ALPHA_WAVE) != 0;
    let enhanced = !basic(effective_stage_variant(v, m)) || dynamic_lighting_live(v, m);
    if structural || enhanced {
        if enhanced {
            StageProgram::GeneratedEnhanced
        } else {
            StageProgram::GeneratedBasic
        }
    } else {
        // Mode 2's compact-entry eligibility describes shader semantics, not
        // the selected menu mode. Evaluate it without selecting mode 2.
        let minimal_variant = WorldShaderVariantKey {
            material_specialization: true,
            minimal_entries: true,
            cached_world_gi: v.cached_world_gi && cached_receiver(m),
            live_gi: v.live_gi && live_receiver(m),
            ..v
        };
        if minimal_variant.minimal_entry_compatible() {
            StageProgram::Minimal
        } else {
            StageProgram::Specialized
        }
    }
}

fn shared_pbr_stage(v: WorldShaderVariantKey, p: PipelineKey, m: MaterialFragmentKey) -> bool {
    v.pbr && v.point_lights
        && !(v.ray_traced_shadows || v.source_map_world || v.classic_render_flags
            || v.dynamic_light_debug || v.planar_debug || v.surface_deformation)
        && p.class == crate::renderer::DrawClass::Opaque
        && super::pipelines::material_specialization_eligible(&p)
        && !(p.auto_sprite || p.auto_sprite2 || p.deform_move || p.legacy_srgb_three_stage)
        && m.tc_gen <= 3
        && m.flags_w & (MATERIAL_FLAG_GLASS | MATERIAL_FLAG_BAKED_ADDITIVE | MATERIAL_FLAG_VANILLA_WATER_WAKE) == 0
        && !(v.baked_sun_relight && baked_relight_live(m))
}

#[path = "fragment_sharing.rs"]
mod fragment_sharing;

pub(in crate::renderer) fn program_key(
    v: WorldShaderVariantKey,
    p: PipelineKey,
    m: MaterialFragmentKey,
) -> MaterialFragmentKey {
    let key = program_key_with_reduction(v, p, m, v.material_reduction);
    fragment_sharing::apply_configured(v, p, m, key)
}

fn program_key_with_reduction(
    v: WorldShaderVariantKey,
    p: PipelineKey,
    m: MaterialFragmentKey,
    reduce: bool,
) -> MaterialFragmentKey {
    if let Some(dry) = dry_variant(v) {
        let mut key = program_key_with_reduction(dry, p, m, reduce);
        if key.program == StageProgram::Specialized {
            key.program = StageProgram::SpecializedLean;
        }
        return key;
    }
    if v.program_mode == WorldProgramMode::Shared && shared_pbr_stage(v, p, m) {
        let mut key = m.for_variant(v, false);
        // The Enhanced BSP shader reads unmasked options from the material
        // uniform. Keep one program across the PBR companion texture choices.
        key.flags &= !MATERIAL_FLAGS_PBR;
        key.flags_mask &= !MATERIAL_FLAGS_PBR;
        key.program = StageProgram::SharedEnhanced;
        return key;
    }
    let alpha = p.class != crate::renderer::DrawClass::Opaque;
    // Glass shading exists only in fs_main; the minimal, shared and generated
    // entries would draw it as an opaque stage.
    let glass = m.flags_w & MATERIAL_FLAG_GLASS != 0;
    // These static additive stages use the authored vertex RGB to recover a
    // baked sky gain in the vertex shader. Generated/shared entries can
    // remove vertex colours when rgbGen is Const/Wave, so keep fs_main.
    let baked_additive = m.flags_w & MATERIAL_FLAG_BAKED_ADDITIVE != 0;
    let water = m.flags_w & MATERIAL_FLAG_VANILLA_WATER_WAKE != 0;
    let ordinary = !water && !(p.auto_sprite || p.auto_sprite2 || p.deform_move) && !p.legacy_srgb_three_stage && m.tc_gen <= 3 && !glass;
    // A uniform-driven shared relight measured 4-13% slower than mode-1
    // specialization (RTX 3060, costadelsol/ffa3): keep it specialized in mode 3.
    let shared_relight = v.program_mode == WorldProgramMode::Shared
        && ((v.baked_sun_relight && baked_relight_live(m)) || v.cached_world_gi);
    if !supported_variant(v) || !ordinary || shared_relight || baked_additive
        || v.program_mode == WorldProgramMode::Specialized
    {
        if !glass && !baked_additive && super::pipelines::material_minimal_entry(v, &p) {
            let mut key = m.for_variant(v, alpha);
            key.program = StageProgram::Minimal;
            return key;
        }
        return specialized_fallback_key(v, p, m, alpha, reduce);
    }
    let effective = effective_stage_variant(v, m);
    let hybrid = (v.program_mode == WorldProgramMode::Hybrid)
        .then(|| hybrid_program(v, m));
    match v.program_mode {
        WorldProgramMode::Shared => MaterialFragmentKey {
            // Zero masks leave every material option uniform-driven. Families
            // differ only by the operations their global variant compiles in.
            tc_gen: u32::MAX,
            program: if basic(effective) {
                StageProgram::SharedBasic
            } else {
                StageProgram::SharedEnhanced
            },
            ..MaterialFragmentKey::default()
        },
        WorldProgramMode::Generated | WorldProgramMode::Hybrid => {
            let choice = hybrid.unwrap_or_else(|| if basic(effective) {
                StageProgram::GeneratedBasic
            } else {
                StageProgram::GeneratedEnhanced
            });
            if choice == StageProgram::Specialized {
                return specialized_fallback_key(v, p, m, alpha, reduce);
            }
            // Minimal keeps the original mode-1 masks. Generated entries retain
            // their existing material-specific reduction and source policy.
            let mut key = m.for_variant(
                if matches!(choice, StageProgram::GeneratedBasic | StageProgram::GeneratedEnhanced) {
                    effective
                } else {
                    WorldShaderVariantKey { cached_world_gi: false, live_gi: false, ..v }
                },
                alpha,
            );
            if matches!(choice, StageProgram::GeneratedBasic | StageProgram::GeneratedEnhanced) {
                key.tc_gen = m.tc_gen;
                key.vertex_recipe = m.vertex_recipe;
                if !effective.surface_deformation {
                    key.vertex_recipe.surface_material = 0;
                }
            }
            key.program = choice;
            key
        }
        WorldProgramMode::Specialized => unreachable!(),
    }
}

/// Diagnostic counterpart to the actual mode selection predicates. This runs
/// only for `/trace` and the opt-in FPS graph, never in the pixel/draw hot path.
/// All applicable blockers are returned, rather than the first generic reason.
/// `mode` is an explicit hypothetical 2/3/4/5; the caller may inspect eligibility
/// for all four without recompiling or changing the active renderer state.
pub(in crate::renderer) fn stage_rejection_reasons(
    v: WorldShaderVariantKey,
    p: PipelineKey,
    m: MaterialFragmentKey,
    mode: u8,
) -> Vec<&'static str> {
    let mut reasons = Vec::new();
    if !matches!(mode, 2..=5) {
        return reasons;
    }
    // Same delegation as program_key: dry stages are judged without the ocean.
    let v = dry_variant(v).unwrap_or(v);
    // These batches never enter the per-material PSO table at all, even in
    // mode 1. Check these before the global variant for useful map summaries.
    if p.class == crate::renderer::DrawClass::Sky {
        reasons.push("sky uses its own shader path");
    }
    if p.additive_fusion_count >= 2 {
        reasons.push("fused additive stage uses its own shader path");
    }
    if p == crate::renderer::ocean_pipeline_key() {
        reasons.push("reserved ocean pipeline uses its own shader path");
    }
    if mode == 3 && shared_pbr_stage(v, p, m) {
        return reasons;
    }
    if mode == 2 {
        if !v.material_specialization || !v.minimal_entries {
            reasons.push("mode 2 / material specialization not enabled on this variant");
        }
        if v.family() != WorldShaderFamily::Lean {
            reasons.push("world shader family is Enhanced (not Lean)");
        }
        macro_rules! exclude { ($field:ident, $reason:literal) => {
            if v.$field { reasons.push($reason); }
        }; }
        exclude!(pbr, "PBR enabled");
        exclude!(pom, "POM enabled");
        exclude!(point_lights, "point lighting enabled");
        exclude!(map_light_simulation, "map light simulation enabled");
        exclude!(source_map_world, "Source-style map world enabled");
        exclude!(vertex_dlights, "vertex dynamic lighting enabled");
        exclude!(area_lights, "area lighting enabled");
        exclude!(irradiance_volume, "irradiance volume enabled");
        exclude!(live_gi, "live GI enabled");
        exclude!(cached_world_gi, "cached World GI enabled");
        exclude!(local_shadows, "local shadows enabled");
        exclude!(cascaded_shadows, "cascaded shadows enabled");
        exclude!(ray_traced_shadows, "ray-traced shadows enabled");
        exclude!(planar_reflections, "planar reflections enabled");
        exclude!(ocean, "global ocean shader feature enabled");
        exclude!(weather_surface, "weather surface shading enabled");
        exclude!(baked_sun_relight, "baked-sun relighting enabled");
        exclude!(classic_render_flags, "classic render flags enabled");
        exclude!(planar_debug, "planar reflection debug enabled");
        exclude!(deluxe, "deluxe mapping enabled");
        exclude!(detail_textures_enabled, "detail textures enabled");
        exclude!(surface_deformation, "surface deformation enabled");
        exclude!(dynamic_light_debug, "dynamic-light debug enabled");
    } else {
        if recipe_family(v) != WorldShaderFamily::Lean {
            reasons.push("world shader family is Enhanced (not Lean)");
            // `supported_variant` only tests family(), so report *which*
            // feature promoted the family. This is especially important for
            // Hybrid Ocean: the promoted world family covers dry BSP too.
            if v.ocean && ab_force_enhanced_dry() { reasons.push("family A/B: live ocean forces Enhanced family"); }
            if v.point_lights && !v.lean_point_lights { reasons.push("point lighting forces Enhanced family"); }
            if v.area_lights && !v.lean_point_lights { reasons.push("area lighting forces Enhanced family"); }
            if v.irradiance_volume && v.program_mode != WorldProgramMode::Hybrid {
                reasons.push("irradiance volume forces Enhanced family");
            }
        }
        macro_rules! exclude { ($field:ident, $reason:literal) => {
            if v.$field { reasons.push($reason); }
        }; }
        // Must stay in sync with supported_variant(), not a broader list of
        // theoretically expensive features. PBR itself is allowed in 3/4.
        if mode < 5 {
            exclude!(point_lights, "clustered point lighting requires full material entry");
            exclude!(local_shadows, "local shadows enabled");
            exclude!(cascaded_shadows, "cascaded shadows enabled");
        }
        exclude!(source_map_world, "Source-style map world enabled");
        exclude!(map_light_simulation, "map light simulation enabled");
        exclude!(vertex_dlights, "vertex dynamic lighting enabled");
        exclude!(ray_traced_shadows, "ray-traced shadows enabled");
        exclude!(weather_surface, "weather surface shading enabled");
        exclude!(classic_render_flags, "classic render flags enabled");
        exclude!(planar_debug, "planar reflection debug enabled");
        exclude!(dynamic_light_debug, "dynamic-light debug enabled");
        exclude!(sky_debug, "sky debug shader enabled");
    }
    if p.auto_sprite || p.auto_sprite2 {
        reasons.push("billboard vertex deformation uses its own entry point");
    }
    if p.legacy_srgb_three_stage {
        reasons.push("authored three-stage legacy sRGB composite");
    }
    if m.flags_w & MATERIAL_FLAG_GLASS != 0 {
        reasons.push("glass stage requires fs_main");
    }
    if m.flags_w & MATERIAL_FLAG_BAKED_ADDITIVE != 0 {
        reasons.push("baked additive sky requires specialized fs_main");
    }
    if mode >= 3 && m.tc_gen > 3 {
        reasons.push("special tcGen unsupported by shared/generated recipes");
    }
    if mode == 3 && v.baked_sun_relight && baked_relight_live(m) {
        reasons.push("baked relight on a lightmapped stage stays specialized in mode 3");
    }
    reasons
}

/// Static map-batch eligibility, *not* visibility-weighted actual draw counts.
/// One first/primary rejection per batch makes categories sum to blocked.
/// 0 total, 1 eligible, 2 global features, 3 sky, 4 fused, 5 ocean stage,
/// 6 autosprite2, 7 RGB3, 8 special tcGen, 9 glass, 10 other.
pub(in crate::renderer) fn map_eligibility_counts(
    world: &crate::renderer::WorldGpu,
) -> Option<[u32; 11]> {
    let variant = world.active_pipeline_variant;
    let mode = active_mode(variant);
    if !(2..=5).contains(&mode) { return None; }
    let mut counts = [0_u32; 11];
    for batch in &world.coarse_batches {
        counts[0] += 1;
        let p = batch.source.pipeline;
        let m = batch.fragment_key;
        let reasons = stage_rejection_reasons(variant, p, m, mode);
        if reasons.is_empty() {
            counts[1] += 1;
            continue;
        }
        let judged = dry_variant(variant).unwrap_or(variant);
        let category = if p.class == crate::renderer::DrawClass::Sky { 3 }
            else if p.additive_fusion_count >= 2 { 4 }
            else if p == crate::renderer::ocean_pipeline_key() { 5 }
            else if (mode == 2 && !judged.minimal_entry_compatible())
                || (mode >= 3 && !supported_variant(judged)) { 2 }
            else if p.auto_sprite || p.auto_sprite2 { 6 }
            else if p.legacy_srgb_three_stage { 7 }
            else if mode >= 3 && m.tc_gen > 3 { 8 }
            else if m.flags_w & MATERIAL_FLAG_GLASS != 0 { 9 }
            else { 10 };
        counts[category] += 1;
    }
    Some(counts)
}

/// Whether a narrowed key's program uses vs/fs_world_minimal (decided by `program_key`).
pub(in crate::renderer) fn uses_minimal_entry(m: MaterialFragmentKey) -> bool {
    matches!(m.program, StageProgram::Minimal | StageProgram::SharedBasic)
}

pub(in crate::renderer) fn active_mode(v: WorldShaderVariantKey) -> u8 {
    if !v.material_specialization {
        0
    } else if v.minimal_entries {
        2
    } else {
        match v.program_mode {
            WorldProgramMode::Shared => 3,
            WorldProgramMode::Generated => 4,
            WorldProgramMode::Hybrid => 5,
            _ => 1,
        }
    }
}

pub(in crate::renderer) fn fallback_reason(
    v: WorldShaderVariantKey,
    p: PipelineKey,
    m: MaterialFragmentKey,
) -> &'static str {
    let v = dry_variant(v).unwrap_or(v);
    if let Some(reason) = unsupported_variant_reason(v) {
        reason
    } else if p.auto_sprite || p.auto_sprite2 {
        "billboard vertex deformation"
    } else if p.legacy_srgb_three_stage {
        "authored three-stage RGB composite"
    } else if m.tc_gen > 3 {
        "special texture-coordinate generator"
    } else if m.flags_w & MATERIAL_FLAG_GLASS != 0 {
        "glass primary stage"
    } else if v.program_mode == WorldProgramMode::Shared && v.baked_sun_relight && baked_relight_live(m) {
        "baked relight on a lightmapped stage (mode 3)"
    } else {
        "existing special effect entry"
    }
}

pub(in crate::renderer) fn program_variant(
    v: WorldShaderVariantKey,
    m: MaterialFragmentKey,
) -> WorldShaderVariantKey {
    // Every program but the Enhanced-module specialization is Lean source.
    let v = if m.program == StageProgram::Specialized { v } else { dry_variant(v).unwrap_or(v) };
    match m.program {
        StageProgram::SharedBasic => {
            let empty = MaterialFragmentKey {
                tc_gen: 0,
                ..MaterialFragmentKey::default()
            };
            effective_stage_variant(v, empty)
        }
        StageProgram::GeneratedBasic | StageProgram::GeneratedEnhanced => {
            effective_stage_variant(v, m)
        }
        StageProgram::Specialized | StageProgram::SpecializedLean => {
            m.specialized_features.map_or(v, |bits| apply_specialized_features(v, bits)).base_pass_key()
        }
        StageProgram::Minimal => WorldShaderVariantKey { cached_world_gi: false, live_gi: false, ..v }.base_pass_key(),
        _ => v.base_pass_key(),
    }
}

/// Balanced-brace extraction keeps generated entries on the checked-in shading
/// equations. Missing anchors fail loudly instead of silently changing output.
fn function_body<'a>(source: &'a str, name: &str) -> &'a str {
    let start = source
        .find(&format!("fn {name}("))
        .expect("world shader function anchor");
    let open = start
        + source[start..]
            .find('{')
            .expect("world shader function body");
    braced_body(&source[open + 1..]).expect("unterminated world shader function")
}

/// The source starts immediately after an opening brace.
pub(super) fn braced_body(source: &str) -> Option<&str> {
    let mut depth = 1;
    for (offset, byte) in source.bytes().enumerate() {
        match byte {
            b'{' => depth += 1,
            b'}' => depth -= 1,
            _ => {}
        }
        if depth == 0 {
            return Some(&source[..offset]);
        }
    }
    None
}

fn replace_function_body(source: &mut String, name: &str, replacement: &str) {
    let body = function_body(source, name);
    let start = body.as_ptr() as usize - source.as_ptr() as usize;
    let end = start + body.len();
    source.replace_range(start..end, replacement);
}

/// Reuse each authored tcMod equation but emit the actual sequence without a
/// uniform loop or opcode interpreter. Parameters stay in the material buffer.
fn specialized_tc_mods(source: &str, recipe: VertexRecipe) -> String {
    use std::fmt::Write;
    let original = function_body(source, "apply_tc_mods");
    let begin = original
        .find("        let a = material.mods")
        .expect("tcMod operation anchor");
    let end = original
        .rfind("    }\n    return uv;")
        .expect("tcMod loop end");
    let operation = &original[begin..end];
    let mut body = String::from("\n    var uv = base_uv;\n    let time = shader_stage_time();\n");
    for (i, kind) in recipe.tc_mods.into_iter().enumerate() {
        if kind == 0 {
            continue;
        }
        let anchor = format!("if (kind == {kind}u) {{");
        let start = operation.find(&anchor).expect("authored tcMod opcode");
        let open = start + anchor.len();
        let mut depth = 1;
        let mut close = open;
        for (offset, byte) in operation.as_bytes()[open..].iter().enumerate() {
            match byte {
                b'{' => depth += 1,
                b'}' => depth -= 1,
                _ => {}
            }
            if depth == 0 {
                close = open + offset;
                break;
            }
        }
        let fixed = operation[open..close]
            .replace("u32(b.y + 0.5)", &format!("{}u", recipe.stretch_funcs[i]));
        let _ = writeln!(
            body,
            "    {{\nlet a = material.mods[{}u];\nlet b = material.mods[{}u];\n{fixed}\n    }}",
            i * 2,
            i * 2 + 1
        );
    }
    body.push_str("    return uv;\n");
    body
}

/// Source generation is bounded by encountered normalized recipes. The module
/// retains reusable helper definitions; only the generated entries are compiled.
// Compose only the live Hybrid receiver. The normal lean module, native
// descriptor layout and every GI-off generated source are byte-for-byte unchanged.
fn compose_live_gi_receiver(mut source: String) -> String {
    const STUB: &str = "fn rc_receiver_covered(input: VertexOut) -> bool { return false; }";
    const ADD: &str = "        if ENABLE_CACHED_WORLD_GI && cached_world_debug_mode() != 0u && camera.render_flags.x == 0u {";
    assert_eq!(source.matches(STUB).count(), 1, "live GI coverage anchor");
    assert_eq!(source.matches(ADD).count(), 1, "live GI shading anchor");
    source = source.replacen(STUB, include_str!("live_gi_receiver.wgsl"), 1);
    source.replacen(ADD, concat!(
        "        if (ENABLE_VOXEL_GI) {\n",
        "            base = vec4<f32>(base.rgb + live_gi_indirect(input, albedo, surface_uv, weather, shared_frame, shared_pbr), base.a);\n",
        "        }\n",
        "        if ENABLE_CACHED_WORLD_GI && cached_world_debug_mode() != 0u && camera.render_flags.x == 0u {"), 1)
}

pub(in crate::renderer) fn generated_source(
    v: WorldShaderVariantKey,
    m: MaterialFragmentKey,
) -> String {
    use std::fmt::Write;
    let mut source = crate::renderer::compose_world_shader(include_str!(concat!(env!("OUT_DIR"), "/djk_shaders/bsp_lean.wgsl")))
        .replace("\r\n", "\n");
    if v.live_gi {
        source = compose_live_gi_receiver(source);
    }
    let mods = specialized_tc_mods(&source, m.vertex_recipe);
    replace_function_body(&mut source, "apply_tc_mods", &mods);
    let uv = match m.tc_gen {
        0 => "input.uv".to_owned(),
        1 => "input.lightmap_uv".to_owned(),
        2 => "vec2<f32>(dot(input.position, material.vector_s.xyz), dot(input.position, material.vector_t.xyz))".to_owned(),
        3 => "vec2<f32>(0.5 - reflected.z * 0.5, 0.5 - reflected.y * 0.5)".to_owned(),
        _ => panic!("unsupported generated tcGen"),
    };
    let environment = if m.tc_gen == 3 {
        "let n = normalize(input.normal);\nlet view = normalize(camera.camera_pos_time.xyz - input.position);\nlet reflected = reflect(-view, n);"
    } else {
        ""
    };
    replace_function_body(
        &mut source,
        "generated_uv",
        &format!("\n{environment}\nreturn apply_tc_mods({uv}, input.position);\n"),
    );
    source = source
        .replace(
            "material.wave_funcs.x",
            &format!("{}u", m.vertex_recipe.wave_funcs[0]),
        )
        .replace(
            "material.wave_funcs.y",
            &format!("{}u", m.vertex_recipe.wave_funcs[1]),
        );

    let GeneratedInterface { enhanced, has_wave, needs_color, needs_lm, needs_position, baked, fields } =
        GeneratedInterface::new(v, m);
    // Baked relight reads the per-surface sun fit resolved in the vertex stage
    // from the surface-id stream (`world_vertex`), exactly like vs_main_legacy.
    if has_wave {
        // Additive source modulation uses the same rgbGen waveform already
        // carried from the vertex shader. Do not re-run wave_value in the FS:
        // generated stage programs intentionally evaluate it only in the VS.
        let additive_wave_eval = format!(
            // rgb_wave_glow == rgb_wave_color whenever this legacy path runs
            // (JK2 encoded color disables it), so the VS value is exact.
            "wave = rgb_wave_glow({}u, material.wave_rgb, shader_stage_time());",
            m.vertex_recipe.wave_funcs[0],
        );
        assert!(source.contains(&additive_wave_eval), "additive waveform must remain vertex-only");
        source = source.replace(&additive_wave_eval, "wave = generated_wave_color.x;");
        // Keep the exact wave evaluator, including remap/clamp time, in the VS.
        // A flat varying carries its per-stage result to the existing FS helper.
        source = source.replacen("fn apply_wave_gens(", "fn vertex_wave_gens(", 1);
        source.push_str("\nvar<private> generated_wave_color: vec4<f32>;\nfn apply_wave_gens(color: vec4<f32>) -> vec4<f32> {\nvar out = color;\nif ((material_flags() & MATERIAL_FLAG_RGB_WAVE) != 0u) { out = vec4<f32>(generated_wave_color.rgb, out.a); }\nif ((material_flags() & MATERIAL_FLAG_ALPHA_WAVE) != 0u) { out.a = generated_wave_color.a; }\nreturn out;\n}\n");
    }
    let mut generated = String::from(
        "\nstruct GeneratedVertexOut {\n@builtin(position) @invariant clip_position: vec4<f32>,\n",
    );
    for (location, (name, ty)) in fields.iter().enumerate() {
        let flat = if GeneratedInterface::flat(name, ty) {
            "@interpolate(flat) "
        } else {
            ""
        };
        let _ = writeln!(generated, "@location({location}) {flat}{name}: {ty},");
    }
    let surface_id_input = if baked { "@location(6) legacy_dlight_surface_id: u32, " } else { "" };
    let _ = writeln!(generated, "}};\n@vertex fn vs_generated(input: VertexIn, {surface_id_input}@builtin(instance_index) instance_index: u32, @builtin(vertex_index) vertex_index: u32) -> GeneratedVertexOut {{\nvar output: GeneratedVertexOut;");
    if enhanced {
        let surface_id = if baked { "legacy_dlight_surface_id" } else { "0xffffffffu" };
        let _ = writeln!(generated, "let surface = world_vertex(input, instance_index, {surface_id});\noutput.clip_position = surface.clip_position;");
        for (name, _) in &fields {
            if *name != "wave_color" {
                let _ = writeln!(generated, "output.{name} = surface.{name};");
            }
        }
    } else {
        generated.push_str("output.clip_position = camera.view_proj * vec4<f32>(input.position, 1.0);\noutput.uv = generated_uv(input);\n");
        if needs_lm {
            generated.push_str("output.lightmap_uv = input.lightmap_uv;\n");
        }
        if needs_color {
            generated.push_str("output.color = input.color;\nif ((material_flags_w() & MATERIAL_FLAG_WORLD_SPECULAR_ALPHA) != 0u) { output.color.a = world_specular_alpha(input.position, input.normal, camera.camera_pos_time.xyz); }\n");
        }
        if needs_position {
            generated.push_str("output.world_position = input.position;\n");
        }
        if v.legacy_fog {
            generated.push_str("output.fog_row = local_fog_row(input.position);\n");
        }
        if v.static_bsp_ao {
            generated.push_str("output.sky_dir_ao = vec4<f32>(vec3<f32>(0.0), input.static_ao);\n");
        }
    }
    if v.live_gi {
        generated.push_str("if (ENABLE_VOXEL_GI && voxel_gi.origin_enabled.w > 4.5) { output.sky_dir_ao = vec4<f32>(material_gi_vertex_coord(vertex_index, instance_index), output.sky_dir_ao.w); }\n");
    }
    if fields.iter().any(|(name, _)| *name == "static_ao_uv") {
        generated.push_str("let ao_uv = static_ao_vertex_uv(vertex_index, instance_index);\nif (ao_uv.x >= 0.0) { output.static_ao_uv = ao_uv; output.sky_dir_ao.w = 3.0; }\n");
    }
    if has_wave {
        generated.push_str("output.wave_color = vertex_wave_gens(vec4<f32>(1.0));\n");
    }
    generated.push_str("return output;\n}\n@fragment fn fs_generated(input: GeneratedVertexOut) -> @location(0) vec4<f32> {\n");
    if has_wave {
        generated.push_str("generated_wave_color = input.wave_color;\n");
    }
    if enhanced {
        generated
            .push_str("var surface: VertexOut;\nsurface.clip_position = input.clip_position;\n");
        for (name, _) in &fields {
            if *name != "wave_color" {
                let _ = writeln!(generated, "surface.{name} = input.{name};");
            }
        }
        let entry = if v.legacy_fog {
            "fs_main_legacy_fog"
        } else {
            "fs_main"
        };
        generated.push_str(
            &function_body(&source, entry)
                .replace("input.", "surface.")
                .replace("shade_surface(input)", "shade_surface(surface)"),
        );
    } else {
        let mut body = function_body(&source, "fs_world_minimal").to_owned();
        if !v.legacy_fog {
            body = body.replace("input.fog_row", "0.0");
        }
        body = body
            .replace(
                "input.world_ao.xyz",
                if needs_position {
                    "input.world_position"
                } else {
                    "vec3<f32>(0.0)"
                },
            )
            .replace(
                "input.world_ao.w",
                if v.static_bsp_ao {
                    "input.sky_dir_ao.w"
                } else {
                    "1.0"
                },
            );
        if !fields.iter().any(|(name, _)| *name == "static_ao_uv") {
            body = body.replace("input.static_ao_uv", "vec2<f32>(-1.0)");
        }
        if !needs_color {
            body = body.replace("input.color", "vec4<f32>(1.0)");
        }
        if !needs_lm {
            body = body.replace("input.lightmap_uv", "vec2<f32>(-1.0)");
        }
        generated.push_str(&body);
    }
    generated.push_str("\n}\n");
    source.push_str(&generated);
    source
}

/// Both compilers must agree on the ordered locations and interpolation.
pub(super) struct GeneratedInterface {
    pub enhanced: bool,
    pub has_wave: bool,
    pub needs_color: bool,
    pub needs_lm: bool,
    pub needs_position: bool,
    pub baked: bool,
    pub fields: Vec<(&'static str, &'static str)>,
}

impl GeneratedInterface {
    pub(super) fn new(v: WorldShaderVariantKey, m: MaterialFragmentKey) -> Self {
        let shape = GeneratedShape::new(v, m);
        let enhanced = m.program == StageProgram::GeneratedEnhanced;
        let needs_position = enhanced || v.legacy_fog || v.jump_shade || v.forward_cloud_shadows || v.water_caustics || v.tidewater_lighting;
        let baked = enhanced && v.baked_sun_relight;
        let mut fields = vec![("uv", "vec2<f32>")];
        for (enabled, field) in [
            (shape.lightmap_uv, ("lightmap_uv", "vec2<f32>")),
            (shape.vertex_color, ("color", "vec4<f32>")),
            (needs_position, ("world_position", "vec3<f32>")),
            (v.static_bsp_ao || v.live_gi, ("sky_dir_ao", "vec4<f32>")),
            (v.static_bsp_ao && v.static_bsp_ao_atlas, ("static_ao_uv", "vec2<f32>")),
            (enhanced, ("world_normal", "vec3<f32>")),
            (v.surface_deformation, ("shell_kind", "u32")),
            (enhanced && (v.surface_deformation || v.legacy_fog), ("shell_fog", "vec2<f32>")),
            (!enhanced && v.legacy_fog, ("fog_row", "f32")),
            (baked, ("baked_sun_fit", "vec4<f32>")),
            (v.pbr && v.deluxe && v.pbr_vertex_lightgrid, ("pbr_lightgrid_direction", "vec4<f32>")),
            (v.pbr && v.deluxe && v.pbr_vertex_lightgrid, ("pbr_lightgrid_lighting", "vec4<f32>")),
            (shape.wave, ("wave_color", "vec4<f32>")),
        ] {
            if enabled {
                fields.push(field);
            }
        }
        Self {
            enhanced, has_wave: shape.wave, needs_color: shape.vertex_color,
            needs_lm: shape.lightmap_uv, needs_position, baked, fields,
        }
    }

    pub(super) fn flat(name: &str, ty: &str) -> bool {
        ty == "u32" || matches!(name, "wave_color" | "baked_sun_fit")
    }
}

/// Source-shape key: exactly the properties `generated_source` reads. This
/// allows cheap reuse before formatting the complete ~world WGSL module for
/// another material that differs only in uniforms/PSO override constants.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct GeneratedShape {
    variant: WorldShaderVariantKey,
    program: StageProgram,
    tc_gen: u32,
    vertex_recipe: VertexRecipe,
    wave: bool,
    vertex_color: bool,
    lightmap_uv: bool,
}

impl GeneratedShape {
    fn new(variant: WorldShaderVariantKey, material: MaterialFragmentKey) -> Self {
        let flags = material.flags;
        let enhanced = material.program == StageProgram::GeneratedEnhanced;
        Self {
            variant,
            program: material.program,
            tc_gen: material.tc_gen,
            vertex_recipe: material.vertex_recipe,
            wave: flags & (MATERIAL_FLAG_RGB_WAVE | MATERIAL_FLAG_ALPHA_WAVE) != 0,
            vertex_color: (flags & (MATERIAL_FLAG_RGB_VERTEX | MATERIAL_FLAG_RGB_ONE_MINUS_VERTEX) != 0 && flags & MATERIAL_FLAG_RGB_WAVE == 0)
                || (flags & (MATERIAL_FLAG_ALPHA_VERTEX | MATERIAL_FLAG_ALPHA_ONE_MINUS_VERTEX) != 0 && flags & MATERIAL_FLAG_ALPHA_WAVE == 0),
            lightmap_uv: enhanced || flags & MATERIAL_FLAG_IMPLICIT_LIGHTMAP != 0,
        }
    }
}

#[derive(Default)]
pub(in crate::renderer) struct ProgramModules {
    final_identity: std::sync::Arc<super::shader_input::FinalIdentityCache>,
    /// Stage 1: structural cache, avoids rebuilding WGSL source altogether.
    shapes: std::sync::Mutex<std::collections::HashMap<GeneratedShape, wgpu::ShaderModule>>,
    /// Stage 2: *exact* generated WGSL. Different structural keys can still
    /// produce byte-identical source. Only the PSO has distinct constants.
    modules: std::sync::Mutex<std::collections::HashMap<String, wgpu::ShaderModule>>,
}

impl ProgramModules {
    pub fn with_final_identity(final_identity: std::sync::Arc<super::shader_input::FinalIdentityCache>) -> Self {
        Self { final_identity, ..Self::default() }
    }
    /// `original` is the variant family's module and `lean` is bsp_lean.wgsl.
    pub fn shader(
        &self,
        device: &wgpu::Device,
        original: &wgpu::ShaderModule,
        lean: &wgpu::ShaderModule,
        v: WorldShaderVariantKey,
        m: MaterialFragmentKey,
    ) -> wgpu::ShaderModule {
        match m.program {
            StageProgram::Specialized => return original.clone(),
            StageProgram::SharedEnhanced if v.family() == WorldShaderFamily::Enhanced => return original.clone(),
            StageProgram::GeneratedBasic | StageProgram::GeneratedEnhanced => {}
            _ => return lean.clone(),
        }
        // This only runs on the world-pipeline compilation path, never when
        // submitting draws. Serialize a module miss so concurrent PSO workers
        // cannot redundantly parse/compile one shader module.
        let shape = GeneratedShape::new(v, m);
        let mut shapes = self.shapes.lock().unwrap();
        if let Some(existing) = shapes.get(&shape) {
            return existing.clone();
        }
        let source = generated_source(v, m);
        let mut modules = self.modules.lock().unwrap();
        let module = if let Some(existing) = modules.get(source.as_str()) {
            existing.clone()
        } else {
            let compiled = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("JKA canonical generated world stage recipe"),
                source: wgpu::ShaderSource::Wgsl(source.clone().into()),
            });
            modules.insert(source, compiled.clone());
            compiled
        };
        shapes.insert(shape, module.clone());
        module
    }

    pub fn module_count(&self) -> (usize, usize) {
        (self.shapes.lock().unwrap().len(), self.modules.lock().unwrap().len())
    }

    pub fn pipeline(
        &self,
        device: &wgpu::Device,
        layout: &wgpu::PipelineLayout,
        original: &wgpu::ShaderModule,
        lean: &wgpu::ShaderModule,
        format: wgpu::TextureFormat,
        samples: u32,
        variant: WorldShaderVariantKey,
        key: PipelineKey,
        material: MaterialFragmentKey,
    ) -> wgpu::RenderPipeline {
        let effective = program_variant(variant, material);
        let shader = self.shader(device, original, lean, effective, material);
        let minimal = uses_minimal_entry(material);
        let traced = crate::pipeline_jobs::pipeline_trace_enabled();
        let thread_id = std::thread::current().id();
        if traced {
            println!("[WORLD SPECIALIZED REQUEST BEGIN] thread={thread_id:?} key={key:?} material={material:?} variant={effective:?} layout_enhanced={} format={format:?} samples={samples} minimal={minimal}",
                variant.family() == WorldShaderFamily::Enhanced);
        }
        let pipeline = crate::renderer::create_world_pipeline_specialized(
            device,
            layout,
            &shader,
            format,
            key,
            samples,
            effective.legacy_fog,
            false,
            Some(effective),
            false,
            None,
            Some(material),
            minimal,
            false,
            false,
            None,
            Some(&self.final_identity), None,
        );
        if traced {
            println!("[WORLD SPECIALIZED REQUEST END] thread={thread_id:?}");
        }
        pipeline
    }
}

#[cfg(test)]
#[path = "program_tests.rs"]
mod tests;

#[cfg(test)]
mod generated_shape_tests {
    use super::*;

    #[test]
    fn structural_identity_matches_every_source_affecting_material_bit() {
        // If this property breaks, the two-tier cache could accidentally
        // associate different WGSL with the same module. Exhaust the material
        // flags that generated_source reads for interface/source decisions.
        let variant = WorldShaderVariantKey::default();
        let flags = [0_u32, 1, 2, 524288, 1048576, 2097152, 134217728, 268435456];
        let mut seen = std::collections::HashMap::<GeneratedShape, String>::new();
        for bits in 0..(1_u32 << flags.len()) {
            let combined = flags.iter().enumerate().filter(|(i, _)| bits & (1_u32 << *i) != 0)
                .fold(0_u32, |a, (_, &bit)| a | bit);
            let material = MaterialFragmentKey {
                flags: combined,
                tc_gen: 0,
                program: StageProgram::GeneratedBasic,
                ..Default::default()
            };
            let shape = GeneratedShape::new(variant, material);
            let src = generated_source(variant, material);
            if let Some(previous) = seen.get(&shape) {
                assert_eq!(&src, previous, "source cache alias for flags={combined:#x}");
            } else {
                seen.insert(shape, src);
            }
        }
    }
}
