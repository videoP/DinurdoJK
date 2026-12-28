//! Stage program policies. Classification happens during compilation, never per pixel.
use crate::material_flags::*;
use crate::renderer::{
    MaterialFragmentKey, MaterialUniform, PipelineKey, WorldShaderVariantKey,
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
    // The composed live GI receiver and the irradiance volume are Hybrid only.
    [
        (v.point_lights && !v.lean_point_lights, "envelope: point lighting needs the full program"),
        (v.area_lights && !v.lean_point_lights, "envelope: area lighting needs the full program"),
        (!lit_recipes && v.irradiance_volume, "envelope: irradiance volume"),
        (!lit_recipes && v.live_gi, "envelope: live GI"),
        (!lit_recipes && v.point_lights, "envelope: point lights"),
        (v.source_map_world, "envelope: Source-style map world"),
        (v.map_light_simulation, "envelope: map light simulation"),
        (v.vertex_dlights, "envelope: vertex dynamic lights"),
        (!lit_recipes && v.local_shadows, "envelope: local shadows"),
        (!lit_recipes && v.cascaded_shadows, "envelope: cascaded shadows"),
        (v.ray_traced_shadows, "envelope: ray-traced shadows"),
        (!lit_recipes && v.weather_surface, "envelope: weather surface"),
        (v.weather_debug, "envelope: puddle debug"),
        (v.classic_render_flags, "envelope: classic render flags"),
        (v.planar_debug, "envelope: planar debug"),
        (v.dynamic_light_debug, "envelope: dynamic-light debug"),
        (v.sky_debug, "envelope: sky debug"),
    ].into_iter().find_map(|(hit, reason)| hit.then_some(reason))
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

/// Transparent panes take rain independently of opaque dynamic lighting.
fn weather_live(v: WorldShaderVariantKey, m: MaterialFragmentKey) -> bool {
    v.weather_surface && (v.weather_debug || m.flags & MATERIAL_FLAG_DYNAMIC_RECEIVER != 0
        || m.flags_w & MATERIAL_FLAG_RAIN_GLASS != 0)
}

fn live_receiver(m: MaterialFragmentKey) -> bool {
    // Vertex-lit BSP and inline models can receive the live probe lane too.
    m.flags & MATERIAL_FLAG_DYNAMIC_RECEIVER != 0
}

/// Host mirror of the weather-ground branch of `ninja_snow_receiver_active`
/// (private BSP Slang templates): opaque dynamic receivers, not lightmap stages.
pub(in crate::renderer) fn snow_ground_receiver(v: WorldShaderVariantKey, m: MaterialFragmentKey) -> bool {
    v.snow_ground && v.surface_deformation
        && u32::from(m.vertex_recipe.surface_material) != crate::renderer::MATERIAL_SNOW
        && m.tc_gen != 1
        && m.flags & MATERIAL_FLAG_DYNAMIC_RECEIVER != 0
        && m.flags & MATERIAL_FLAG_EXPLICIT_LIGHTMAP == 0
        && m.flags_w & crate::material_flags::MATERIAL_FLAG_NO_WEATHER_GROUND == 0
        && (m.flags & MATERIAL_FLAG_OPAQUE_STAGE != 0 || m.flags_w & MATERIAL_FLAG_REVERSE_LIGHTMAP_DIFFUSE != 0)
}

/// Host mirror of `ninja_snow_overlay_cover`: an alpha stage that fades where the
/// weather ground below it is covered.
fn snow_ground_overlay(v: WorldShaderVariantKey, m: MaterialFragmentKey) -> bool {
    v.snow_ground && v.surface_deformation
        && m.flags_w & crate::material_flags::MATERIAL_FLAG_WEATHER_GROUND_OVERLAY != 0
}

fn cached_receiver(m: MaterialFragmentKey) -> bool {
    m.flags & MATERIAL_FLAG_DYNAMIC_RECEIVER != 0
        && (m.flags & (MATERIAL_FLAG_IMPLICIT_LIGHTMAP | MATERIAL_FLAG_EXPLICIT_LIGHTMAP | MATERIAL_FLAG_HAS_LIGHTMAP) != 0 || m.tc_gen == 1)
        && m.flags_w & MATERIAL_FLAG_INLINE_BAKED_RECEIVER_EXCLUSION == 0
}

/// Whether a stage can reach a `tw*` call of the BSP shader (tidewater_receiver.slang): it carries baked or
/// vertex light, or a live light that only dynamic receivers take. The other stages (glows, details,
/// environment maps, the plain texture under a `$lightmap` stage) draw as they do without Tidewater.
fn tidewater_receiver(v: WorldShaderVariantKey, m: MaterialFragmentKey) -> bool {
    m.flags & (MATERIAL_FLAG_IMPLICIT_LIGHTMAP | MATERIAL_FLAG_EXPLICIT_LIGHTMAP | MATERIAL_FLAG_VERTEX_LIT) != 0
        || m.tc_gen == 1
        || m.flags_w & (MATERIAL_FLAG_SKY_OVERLAY | MATERIAL_FLAG_VERTEX_OVERLAY
            | crate::material_flags::MATERIAL_FLAG_WEATHER_GROUND_OVERLAY) != 0
        || (m.flags & MATERIAL_FLAG_DYNAMIC_RECEIVER != 0
            && (v.map_light_simulation || v.source_map_world || v.irradiance_volume || v.cascaded_shadows
                || v.ray_traced_shadows))
}

fn without_idle_tidewater(mut v: WorldShaderVariantKey, m: MaterialFragmentKey) -> WorldShaderVariantKey {
    v.tidewater_lighting &= tidewater_receiver(v, m);
    v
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
    let overlay = snow_ground_overlay(v, m);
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
    if m.vertex_recipe.surface_material != 14 && !ground && !overlay {
        v.surface_deformation = false;
    }
    v.snow_ground = ground || overlay;
    v.sand_ground &= v.snow_ground;
    // An opaque base with the overlay flag lights its own snow from the lightmap.
    if !baked_relight_live(m) && !(ground && overlay) {
        v.baked_sun_relight = false;
    }
    v.cached_world_gi &= cached_receiver(m);
    v.live_gi &= live_receiver(m);
    v.weather_surface = weather_live(v, m);
    v
}

/// The map-wide features `fs_world_minimal` never reads, switched off. Fog, AO,
/// jump shade, cloud shadows and water caustics stay: the entry has them. Snow
/// deformation stays too, because weather light (r_snowWeatherLight) relights every lightmapped
/// surface on those maps and the compact entry has no such code.
fn compact_variant(mut v: WorldShaderVariantKey) -> WorldShaderVariantKey {
    disable_pbr_features(&mut v);
    v.detail_textures_enabled = false;
    v.planar_reflections = false;
    v.baked_sun_relight = false;
    v.cached_world_gi = false;
    v.live_gi = false;
    v.irradiance_volume = false;
    v.point_lights = false;
    v.lean_point_lights = false;
    v.area_lights = false;
    v.local_shadows = false;
    v.cascaded_shadows = false;
    v.weather_surface = false;
    v
}

// Only the ordinary specialized base pass uses this policy. Keep generated,
// shared and minimal entry selection unchanged. Store the *live* bits (rather
// than a mask of removed global flags) so an irrelevant settings toggle yields
// the same material and native pipeline identity.
const SPECIALIZED_PBR: u16 = 1 << 0;
const SPECIALIZED_POM: u16 = 1 << 1;
const SPECIALIZED_DETAIL: u16 = 1 << 2;
const SPECIALIZED_PLANAR: u16 = 1 << 3;
const SPECIALIZED_DEFORMATION: u16 = 1 << 4;
const SPECIALIZED_RELIGHT: u16 = 1 << 5;
const SPECIALIZED_CACHED_GI: u16 = 1 << 6;
const SPECIALIZED_WEATHER: u16 = 1 << 7;
const SPECIALIZED_TIDEWATER: u16 = 1 << 8;

fn specialized_feature_bits(v: WorldShaderVariantKey) -> u16 {
    (u16::from(v.pbr) * SPECIALIZED_PBR)
        | (u16::from(v.pom) * SPECIALIZED_POM)
        | (u16::from(v.detail_textures_enabled) * SPECIALIZED_DETAIL)
        | (u16::from(v.planar_reflections) * SPECIALIZED_PLANAR)
        | (u16::from(v.surface_deformation) * SPECIALIZED_DEFORMATION)
        | (u16::from(v.baked_sun_relight) * SPECIALIZED_RELIGHT)
        | (u16::from(v.cached_world_gi) * SPECIALIZED_CACHED_GI)
        | (u16::from(v.weather_surface) * SPECIALIZED_WEATHER)
        | (u16::from(v.tidewater_lighting) * SPECIALIZED_TIDEWATER)
}

fn apply_specialized_features(mut v: WorldShaderVariantKey, features: u16) -> WorldShaderVariantKey {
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
    v.sand_ground &= v.snow_ground;
    v.baked_sun_relight &= features & SPECIALIZED_RELIGHT != 0;
    v.cached_world_gi &= features & SPECIALIZED_CACHED_GI != 0;
    v.weather_surface &= features & SPECIALIZED_WEATHER != 0;
    v.tidewater_lighting &= features & SPECIALIZED_TIDEWATER != 0;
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
) -> Option<u16> {
    if !super::pipelines::material_specialization_eligible(&p)
        || p.auto_sprite || p.auto_sprite2 || p.deform_move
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
    if !weather_live(v, m) { features &= !SPECIALIZED_WEATHER; }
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
    if !snow && !snow_ground_overlay(v, m) {
        features &= !SPECIALIZED_DEFORMATION;
    }
    // Extra static styles also read the fully-realtime relight debug bit even
    // if they are not classified as ordinary lightmap/vertex-light receivers.
    // The composite entry shades its base with the same shade_surface, but a
    // stage folded into it can carry its own sky gain (not in this key).
    if !baked_relight_live(m) && !(snow_ground_receiver(v, m) && snow_ground_overlay(v, m))
        && m.flags & MATERIAL_FLAG_EXTRA_STATIC_LIGHTSTYLE == 0
        && !p.legacy_srgb_three_stage
    {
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
        ordinary_specialized_features(v, p, m).unwrap_or_else(|| {
            // Billboards, glass and special tcGen shade through the same
            // wetness test. RT modules are left alone.
            if v.ray_traced_shadows || weather_live(v, m) { full_features } else { full_features & !SPECIALIZED_WEATHER }
        })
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
        && (v.point_lights || v.area_lights || v.irradiance_volume || v.live_gi) && !v.ray_traced_shadows
    {
        // Lit PBR worlds share one program across the emissive-map choice.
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
        && !v.weather_surface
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
        // No map-wide feature acts on this stage, so judge the compact entry
        // without them. Extra static light styles return before AO in fs_main
        // and read a relight debug bit: keep the whole-map test for those.
        // Mode 2's compact-entry eligibility describes shader semantics, not
        // the selected menu mode. Evaluate it without selecting mode 2.
        let minimal_variant = WorldShaderVariantKey {
            material_specialization: true,
            minimal_entries: true,
            ..if m.flags & MATERIAL_FLAG_EXTRA_STATIC_LIGHTSTYLE == 0 { compact_variant(v) } else {
                WorldShaderVariantKey {
                    cached_world_gi: v.cached_world_gi && cached_receiver(m),
                    live_gi: v.live_gi && live_receiver(m),
                    ..v
                }
            }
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
pub mod fragment_sharing;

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
    let v = without_idle_tidewater(v, m);
    if v.program_mode == WorldProgramMode::Shared && shared_pbr_stage(v, p, m) {
        let mut key = m.for_variant(v, false);
        // The full BSP shader reads unmasked options from the material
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
                    compact_variant(v)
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
        exclude!(weather_surface, "weather surface shading enabled");
        exclude!(baked_sun_relight, "baked-sun relighting enabled");
        exclude!(classic_render_flags, "classic render flags enabled");
        exclude!(planar_debug, "planar reflection debug enabled");
        exclude!(deluxe, "deluxe mapping enabled");
        exclude!(detail_textures_enabled, "detail textures enabled");
        exclude!(surface_deformation, "surface deformation enabled");
        exclude!(dynamic_light_debug, "dynamic-light debug enabled");
    } else {
        if v.point_lights && !v.lean_point_lights { reasons.push("point lighting needs the full program"); }
        if v.area_lights && !v.lean_point_lights { reasons.push("area lighting needs the full program"); }
        macro_rules! exclude { ($field:ident, $reason:literal) => {
            if v.$field { reasons.push($reason); }
        }; }
        // Must stay in sync with supported_variant(), not a broader list of
        // theoretically expensive features. PBR itself is allowed in 3/4.
        if mode < 5 {
            exclude!(point_lights, "clustered point lighting requires full material entry");
            exclude!(irradiance_volume, "irradiance volume enabled");
            exclude!(live_gi, "live GI enabled");
            exclude!(local_shadows, "local shadows enabled");
            exclude!(cascaded_shadows, "cascaded shadows enabled");
            exclude!(weather_surface, "weather surface shading enabled");
        }
        exclude!(weather_debug, "puddle debug view enabled");
        exclude!(source_map_world, "Source-style map world enabled");
        exclude!(map_light_simulation, "map light simulation enabled");
        exclude!(vertex_dlights, "vertex dynamic lighting enabled");
        exclude!(ray_traced_shadows, "ray-traced shadows enabled");
        exclude!(classic_render_flags, "classic render flags enabled");
        exclude!(planar_debug, "planar reflection debug enabled");
        exclude!(dynamic_light_debug, "dynamic-light debug enabled");
        exclude!(sky_debug, "sky debug shader enabled");
    }
    if v.tidewater_lighting && tidewater_receiver(v, m) {
        reasons.push("lit under Tidewater water: needs the full program");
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
        let judged = without_idle_tidewater(variant, m);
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
    // `program_key` gives these programs only to stages the Tidewater hooks do not light.
    let unhooked = WorldShaderVariantKey { tidewater_lighting: false, ..v };
    match m.program {
        StageProgram::SharedBasic => {
            let empty = MaterialFragmentKey {
                tc_gen: 0,
                ..MaterialFragmentKey::default()
            };
            effective_stage_variant(unhooked, empty)
        }
        StageProgram::GeneratedBasic | StageProgram::GeneratedEnhanced => {
            effective_stage_variant(unhooked, m)
        }
        StageProgram::Specialized => {
            m.specialized_features.map_or(v, |bits| apply_specialized_features(v, bits)).base_pass_key()
        }
        StageProgram::Minimal => compact_variant(unhooked).base_pass_key(),
        _ => v.base_pass_key(),
    }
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

/// The varyings of a generated stage pair, in location order.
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

/// What a generated stage reads of its variant and material.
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

/// The specialized base-pass PSO of one material.
pub(in crate::renderer) fn material_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    format: wgpu::TextureFormat,
    samples: u32,
    variant: WorldShaderVariantKey,
    key: PipelineKey,
    material: MaterialFragmentKey,
    // Display-space target (legacy_blend); every world entry honours it.
    encoded_blend: bool,
) -> wgpu::RenderPipeline {
    let effective = program_variant(variant, material);
    let minimal = uses_minimal_entry(material);
    let traced = crate::pipeline_jobs::pipeline_trace_enabled();
    let thread_id = std::thread::current().id();
    if traced {
        println!("[WORLD SPECIALIZED REQUEST BEGIN] thread={thread_id:?} key={key:?} material={material:?} variant={effective:?} format={format:?} samples={samples} minimal={minimal}");
    }
    let pipeline = crate::renderer::create_world_pipeline_specialized(
        device, layout, format, key, samples, effective.legacy_fog, false, Some(effective),
        false, false, Some(material), minimal, false, encoded_blend, false, None,
    );
    if traced {
        println!("[WORLD SPECIALIZED REQUEST END] thread={thread_id:?}");
    }
    pipeline
}

#[cfg(test)]
#[path = "program_tests.rs"]
pub mod tests;
