//! Stage program policies. Classification happens during compilation, never per pixel.
use crate::material_flags::*;
use crate::renderer::{
    MaterialFragmentKey, MaterialUniform, PipelineKey, WorldShaderVariantKey,
};
use super::variants::MATERIAL_FLAGS_PBR;

/// The values of r_fragmentShaderMode. General: one program per map and settings that
/// reads every material option from its uniform. Specialized: programs built per material.
/// Ubershader: one program for every map and setting, which reads the settings too.
/// The fallback mode is Specialized, with the ubershader on each surface whose own
/// program is not ready. 1 to 4 and 6 named modes that no longer exist.
pub(in crate::renderer) const MODE_GENERAL: u8 = 0;
pub(in crate::renderer) const MODE_SPECIALIZED: u8 = 5;
pub(in crate::renderer) const MODE_UBERSHADER: u8 = 7;
pub(in crate::renderer) const MODE_SPECIALIZED_FALLBACK: u8 = 8;

/// Whether `mode` draws with programs built per material.
pub(in crate::renderer) fn specializes(mode: u8) -> bool {
    matches!(mode, MODE_SPECIALIZED | MODE_SPECIALIZED_FALLBACK)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(in crate::renderer) enum StageProgram {
    #[default]
    Specialized,
    Minimal,
    GeneratedBasic,
    GeneratedEnhanced,
    /// Never the choice for a material: marks what the ubershader draws.
    Ubershader,
}

impl StageProgram {
    /// The diagnostics' order: general, specialized, minimal, generated, ubershader.
    pub(in crate::renderer) fn bind_kind(program: Option<Self>) -> usize {
        match program {
            None => 0,
            Some(Self::Specialized) => 1,
            Some(Self::Minimal) => 2,
            Some(Self::GeneratedBasic | Self::GeneratedEnhanced) => 3,
            Some(Self::Ubershader) => 4,
        }
    }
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

/// Whether compact and generated programs cover the global features of `v`.
/// Other configurations use the specialized full program.
pub(in crate::renderer) fn supported_variant(v: WorldShaderVariantKey) -> bool {
    !v.tidewater_lighting && unsupported_variant_reasons(v).next().is_none()
}

/// The global features that keep `v` outside the recipe envelope. Lit receivers use
/// GeneratedEnhanced, which wraps the Lean fs_main (clustered point/area lights, local
/// shadows, cascaded sun shadow, irradiance volume, live GI); see `dynamic_lighting_live`.
fn unsupported_variant_reasons(v: WorldShaderVariantKey) -> impl Iterator<Item = &'static str> {
    [
        (v.point_lights && !v.lean_point_lights, "envelope: point lighting needs the full program"),
        (v.area_lights && !v.lean_point_lights, "envelope: area lighting needs the full program"),
        (v.source_map_world, "envelope: Source-style map world"),
        (v.map_light_simulation, "envelope: map light simulation"),
        (v.vertex_dlights, "envelope: vertex dynamic lights"),
        (v.ray_traced_shadows, "envelope: ray-traced shadows"),
        (v.weather_debug, "envelope: puddle debug"),
        (v.classic_render_flags, "envelope: classic render flags"),
        (v.planar_debug, "envelope: planar debug"),
        (v.dynamic_light_debug, "envelope: dynamic-light debug"),
        (v.sky_debug, "envelope: sky debug"),
    ].into_iter().filter_map(|(hit, reason)| hit.then_some(reason))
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
        || m.flags_w & (MATERIAL_FLAG_RAIN_GLASS | crate::material_flags::MATERIAL_FLAG_UNDER_LIGHTMAP) != 0)
}

/// Wet ground under a separate `$lightmap` stage divides its water shine by the light of that stage.
fn wet_under_lightmap(v: WorldShaderVariantKey, m: MaterialFragmentKey) -> bool {
    v.weather_surface && m.flags_w & crate::material_flags::MATERIAL_FLAG_UNDER_LIGHTMAP != 0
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

/// Deep snow on any other ground comes from the weather, which paints it too.
fn snow_itself(m: MaterialFragmentKey) -> bool { u32::from(m.vertex_recipe.surface_material) == crate::renderer::MATERIAL_SNOW }
/// Deep snow in the map's own texture, and no flat footprints on it.
fn plain_deep_snow(v: WorldShaderVariantKey, m: MaterialFragmentKey) -> bool {
    !v.deep_snow_material && deep_snow_receiver(v, m) && snow_itself(m)
}
/// The flags that only count with it: a surface without snow keeps its program when the snow's look changes.
fn without_idle_snow(v: &mut WorldShaderVariantKey) {
    v.deep_snow_material &= v.deep_snow;
    v.ground_crust &= v.surface_deformation && !v.sand_ground;
}
/// An opaque base under a separate `$lightmap` stage shades its deep snow itself, and that stage fades there.
fn deep_snow_under_lightmap(v: WorldShaderVariantKey, m: MaterialFragmentKey) -> bool {
    v.surface_deformation && deep_snow_receiver(v, m)
        && m.flags_w & crate::material_flags::MATERIAL_FLAG_WEATHER_GROUND_OVERLAY != 0
}
/// Host mirror of `deep_snow_flagged`. Every stage of it follows the tracks.
fn deep_snow_receiver(v: WorldShaderVariantKey, m: MaterialFragmentKey) -> bool {
    v.deep_snow && m.flags_w & crate::material_flags::MATERIAL_FLAG_DEEP_SNOW != 0
}

/// Host mirror of `seabed_receiver_active`: the stage with the ground's own texture.
fn seabed_receiver(v: WorldShaderVariantKey, m: MaterialFragmentKey) -> bool {
    v.seabed && m.flags_w & crate::material_flags::MATERIAL_FLAG_SEABED != 0
        && m.tc_gen != 1
        && m.flags & MATERIAL_FLAG_EXPLICIT_LIGHTMAP == 0
        && (m.flags & MATERIAL_FLAG_OPAQUE_STAGE != 0 || m.flags_w & MATERIAL_FLAG_REVERSE_LIGHTMAP_DIFFUSE != 0)
}

/// Host mirror of `seabed_overlay_cover`: a stage over the seabed that fades with it, or an
/// opaque base whose `$lightmap` stage does.
fn seabed_overlay(v: WorldShaderVariantKey, m: MaterialFragmentKey) -> bool {
    const BOTH: u32 = crate::material_flags::MATERIAL_FLAG_SEABED
        | crate::material_flags::MATERIAL_FLAG_WEATHER_GROUND_OVERLAY;
    v.seabed && m.flags_w & BOTH == BOTH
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
    // Picks entries only; the shaders are the same without it.
    v.rain_weather_light = false;
    v.deep_snow = deep_snow_receiver(v, m);
    v.deep_snow_material &= v.deep_snow;
    v.surface_deformation &= !plain_deep_snow(v, m);
    let ground = snow_ground_receiver(v, m);
    let overlay = snow_ground_overlay(v, m);
    let ninja_capable_snow = (v.surface_deformation && m.vertex_recipe.surface_material == 14) || ground;
    if !ninja_capable_snow && !(v.cached_world_gi && cached_receiver(m))
        && !(v.live_gi && live_receiver(m)) && m.flags & MATERIAL_FLAGS_PBR == 0 {
        disable_pbr_features(&mut v);
    }
    // parallax_uv is an identity without HEIGHT_MAP.
    if m.flags & MATERIAL_FLAG_HEIGHT_MAP == 0 {
        disable_pom_features(&mut v);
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
    without_idle_snow(&mut v);
    let (seabed, over_seabed) = (seabed_receiver(v, m), seabed_overlay(v, m));
    v.seabed = seabed || over_seabed;
    // An opaque base with the overlay flag lights its own snow or seabed from the lightmap.
    if !baked_relight_live(m) && !(ground && overlay) && !deep_snow_under_lightmap(v, m) && !(seabed && over_seabed) && !wet_under_lightmap(v, m) {
        v.baked_sun_relight = false;
    }
    v.cached_world_gi &= cached_receiver(m);
    v.live_gi &= live_receiver(m);
    v.weather_surface = weather_live(v, m);
    v.compact_rain &= v.weather_surface;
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
    v.compact_rain = false;
    v.seabed = false;
    v.deep_snow = false;
    v.deep_snow_material = false;
    without_idle_snow(&mut v);
    v
}

// Only the ordinary specialized base pass uses this policy. Keep generated
// and minimal entry selection unchanged. Store the *live* bits (rather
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
const SPECIALIZED_SEABED: u16 = 1 << 9;
const SPECIALIZED_DEEP_SNOW: u16 = 1 << 10;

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
        | (u16::from(v.seabed) * SPECIALIZED_SEABED)
        | (u16::from(v.deep_snow) * SPECIALIZED_DEEP_SNOW)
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
    v.compact_rain &= v.weather_surface;
    v.tidewater_lighting &= features & SPECIALIZED_TIDEWATER != 0;
    v.seabed &= features & SPECIALIZED_SEABED != 0;
    v.deep_snow &= features & SPECIALIZED_DEEP_SNOW != 0;
    without_idle_snow(&mut v);
    v
}

/// Classify from the raw uploaded material, before for_variant discards any
/// flags, tcGen or the surface recipe. The full Enhanced module's GI and
/// irradiance paths can use PBR even without a BRDF companion map. This is
/// intentionally stricter than the existing Lean generated-stage policy.
fn ordinary_specialized_features(
    mut v: WorldShaderVariantKey,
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
    v.deep_snow = deep_snow_receiver(v, m);
    v.deep_snow_material &= v.deep_snow;
    v.surface_deformation &= !plain_deep_snow(v, m);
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
    let (seabed, over_seabed) = (seabed_receiver(v, m), seabed_overlay(v, m));
    if !seabed && !over_seabed {
        features &= !SPECIALIZED_SEABED;
    }
    // Extra static styles also read the fully-realtime relight debug bit even
    // if they are not classified as ordinary lightmap/vertex-light receivers.
    // The composite entry shades its base with the same shade_surface, but a
    // stage folded into it can carry its own sky gain (not in this key).
    if !baked_relight_live(m) && !(snow_ground_receiver(v, m) && snow_ground_overlay(v, m))
        && !(seabed && over_seabed) && !wet_under_lightmap(v, m) && !deep_snow_under_lightmap(v, m)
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
) -> MaterialFragmentKey {
    let features = ordinary_specialized_features(v, p, m).unwrap_or_else(|| {
        // Billboards, glass and special tcGen shade through the same
        // wetness test. RT modules are left alone.
        let mut full = specialized_feature_bits(v);
        if !seabed_receiver(v, m) && !seabed_overlay(v, m) { full &= !SPECIALIZED_SEABED; }
        if !deep_snow_receiver(v, m) { full &= !SPECIALIZED_DEEP_SNOW; } else if plain_deep_snow(v, m) { full &= !SPECIALIZED_DEFORMATION; }
        if v.ray_traced_shadows || weather_live(v, m) { full } else { full & !SPECIALIZED_WEATHER }
    });
    let effective = apply_specialized_features(v, features);
    // Even special entries carry their live bits. Otherwise Some(bits)
    // versus None could split identical PSOs when a special entry cannot
    // participate in reduction, or prevent reuse after a settings toggle.
    let mut key = m.for_variant(effective, alpha);
    key.specialized_features = Some(features);
    if effective.pbr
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
        && !v.seabed
        && !v.deep_snow
}

/// Classify the actual work of a BSP stage, NOT its texture name or numeric
/// parameters. Done once per stage/pipeline job, never in a frame or fragment.
///
/// Normal opaque/masked/blended stages share the compact shader whenever all
/// active global features permit it. Structural tcGen/tcMod/wave work or a
/// genuinely live enhanced material feature justifies generating a pair. For
/// other stages, constant specialization avoids generating many near-identical
/// programs without losing material-constant folding.
fn stage_program(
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
        let minimal_variant = if m.flags & MATERIAL_FLAG_EXTRA_STATIC_LIGHTSTYLE == 0 {
            compact_variant(v)
        } else {
            WorldShaderVariantKey {
                cached_world_gi: v.cached_world_gi && cached_receiver(m),
                live_gi: v.live_gi && live_receiver(m),
                seabed: false,
                deep_snow: false,
                deep_snow_material: false,
                ..v
            }
        };
        if minimal_variant.minimal_entry_compatible() {
            StageProgram::Minimal
        } else {
            StageProgram::Specialized
        }
    }
}

#[path = "fragment_sharing.rs"]
pub mod fragment_sharing;

pub(in crate::renderer) fn program_key(
    v: WorldShaderVariantKey,
    p: PipelineKey,
    m: MaterialFragmentKey,
) -> MaterialFragmentKey {
    let key = selected_program_key(v, p, m);
    fragment_sharing::apply_configured(v, p, m, key)
}

fn selected_program_key(
    v: WorldShaderVariantKey,
    p: PipelineKey,
    m: MaterialFragmentKey,
) -> MaterialFragmentKey {
    let v = without_idle_tidewater(v, m);
    let alpha = p.class != crate::renderer::DrawClass::Opaque;
    // Glass shading exists only in fs_main; the minimal and generated
    // entries would draw it as an opaque stage.
    let glass = m.flags_w & MATERIAL_FLAG_GLASS != 0;
    // These static additive stages use the authored vertex RGB to recover a
    // baked sky gain in the vertex shader. Generated entries can
    // remove vertex colours when rgbGen is Const/Wave, so keep fs_main.
    let baked_additive = m.flags_w & MATERIAL_FLAG_BAKED_ADDITIVE != 0;
    let water = m.flags_w & MATERIAL_FLAG_VANILLA_WATER_WAKE != 0;
    let ordinary = !water && !(p.auto_sprite || p.auto_sprite2 || p.deform_move) && !p.legacy_srgb_three_stage && m.tc_gen <= 3 && !glass;
    if !supported_variant(v) || !ordinary || baked_additive {
        return specialized_fallback_key(v, p, m, alpha);
    }
    let program = stage_program(v, m);
    let mut key = match program {
        StageProgram::Specialized => return specialized_fallback_key(v, p, m, alpha),
        StageProgram::Ubershader => unreachable!("not a material's program"),
        StageProgram::Minimal => m.for_variant(compact_variant(v), alpha),
        StageProgram::GeneratedBasic | StageProgram::GeneratedEnhanced => {
            let effective = effective_stage_variant(v, m);
            let mut key = m.for_variant(effective, alpha);
            key.tc_gen = m.tc_gen;
            key.vertex_recipe = m.vertex_recipe;
            if !effective.surface_deformation {
                key.vertex_recipe.surface_material = 0;
            }
            key
        }
    };
    key.program = program;
    key
}

/// Diagnostic counterpart to the actual mode selection predicates. This runs
/// only for `/trace` and the opt-in FPS graph, never in the pixel/draw hot path.
/// All applicable blockers are returned, rather than the first generic reason.
/// An empty list means `program_key` may use a compact or generated program.
pub(in crate::renderer) fn stage_rejection_reasons(
    v: WorldShaderVariantKey,
    p: PipelineKey,
    m: MaterialFragmentKey,
) -> Vec<&'static str> {
    let mut reasons = Vec::new();
    // These batches never enter the per-material PSO table at all.
    // Check these before the global variant for useful map summaries.
    if p.class == crate::renderer::DrawClass::Sky {
        reasons.push("sky uses its own shader path");
    }
    if p.additive_fusion_count >= 2 {
        reasons.push("fused additive stage uses its own shader path");
    }
    if p == crate::renderer::ocean_pipeline_key() {
        reasons.push("reserved ocean pipeline uses its own shader path");
    }
    reasons.extend(unsupported_variant_reasons(v));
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
    if m.tc_gen > 3 {
        reasons.push("special tcGen unsupported by generated recipes");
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
    if !variant.material_specialization { return None; }
    let mut counts = [0_u32; 11];
    for batch in &world.coarse_batches {
        counts[0] += 1;
        let p = batch.source.pipeline;
        let m = batch.fragment_key;
        let reasons = stage_rejection_reasons(variant, p, m);
        if reasons.is_empty() {
            counts[1] += 1;
            continue;
        }
        let judged = without_idle_tidewater(variant, m);
        let category = if p.class == crate::renderer::DrawClass::Sky { 3 }
            else if p.additive_fusion_count >= 2 { 4 }
            else if p == crate::renderer::ocean_pipeline_key() { 5 }
            else if !supported_variant(judged) { 2 }
            else if p.auto_sprite || p.auto_sprite2 { 6 }
            else if p.legacy_srgb_three_stage { 7 }
            else if m.tc_gen > 3 { 8 }
            else if m.flags_w & MATERIAL_FLAG_GLASS != 0 { 9 }
            else { 10 };
        counts[category] += 1;
    }
    Some(counts)
}

/// Whether a narrowed key's program uses vs/fs_world_minimal (decided by `program_key`).
pub(in crate::renderer) fn uses_minimal_entry(m: MaterialFragmentKey) -> bool {
    m.program == StageProgram::Minimal
}

pub(in crate::renderer) fn active_mode(v: WorldShaderVariantKey) -> u8 {
    if v.material_specialization { MODE_SPECIALIZED }
    else if v.ubershader { MODE_UBERSHADER }
    else { MODE_GENERAL }
}

/// `active_mode`, naming the fallback mode when that is the one selected: both
/// specialized modes draw with the same set.
pub(in crate::renderer) fn shown_mode(v: WorldShaderVariantKey, selected: u8) -> u8 {
    let active = active_mode(v);
    if active == MODE_SPECIALIZED && selected == MODE_SPECIALIZED_FALLBACK { selected } else { active }
}

pub(in crate::renderer) fn fallback_reason(
    v: WorldShaderVariantKey,
    p: PipelineKey,
    m: MaterialFragmentKey,
) -> &'static str {
    if let Some(reason) = unsupported_variant_reasons(v).next() {
        reason
    } else if p.auto_sprite || p.auto_sprite2 {
        "billboard vertex deformation"
    } else if p.legacy_srgb_three_stage {
        "authored three-stage RGB composite"
    } else if m.tc_gen > 3 {
        "special texture-coordinate generator"
    } else if m.flags_w & MATERIAL_FLAG_GLASS != 0 {
        "glass primary stage"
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
        StageProgram::GeneratedBasic | StageProgram::GeneratedEnhanced => {
            effective_stage_variant(unhooked, m)
        }
        StageProgram::Specialized => {
            m.specialized_features.map_or(v, |bits| apply_specialized_features(v, bits)).base_pass_key()
        }
        StageProgram::Minimal => compact_variant(unhooked).base_pass_key(),
        StageProgram::Ubershader => unreachable!("not a material's program"),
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
        let needs_position = enhanced || v.legacy_fog || v.jump_shade || v.water_caustics || v.tidewater_lighting;
        let baked = enhanced && v.baked_sun_relight;
        let mut fields = vec![("uv", "vec2<f32>")];
        for (enabled, field) in [
            (shape.lightmap_uv, ("lightmap_uv", "vec2<f32>")),
            (shape.vertex_color, ("color", "vec4<f32>")),
            (needs_position, ("world_position", "vec3<f32>")),
            (v.static_bsp_ao || v.live_gi, ("sky_dir_ao", "vec4<f32>")),
            (v.static_bsp_ao && v.static_bsp_ao_atlas, ("static_ao_uv", "vec2<f32>")),
            (enhanced, ("world_normal", "vec3<f32>")),
            (v.surface_deformation || v.deep_snow, ("shell_kind", "u32")),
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
