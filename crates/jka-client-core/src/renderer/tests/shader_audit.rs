//! Pipeline-key audit: which settings give the world passes their own program,
//! and which must not.

use crate::material_flags::*;
use super::WorldShaderVariantKey;

/// The all-features-off key: what a Minimal preset on a dry, unfogged map asks for.
/// Every field is spelled out so adding a key field forces this test to be updated.
fn minimal_key() -> WorldShaderVariantKey {
    WorldShaderVariantKey {
        jk2_legacy_color: false,
        pbr: false,
        pom: false,
        pbr_shared_material_eval: false,
        pbr_shared_tangent_frame: false,
        pom_mip_aware: false,
        pom_adaptive_steps: false,
        pbr_companion_sampler: false,
        pbr_vertex_lightgrid: false,
        point_lights: false,
        lean_point_lights: false,
        map_light_simulation: false,
        source_map_world: false,
        legacy_dlights: false,
        vertex_dlights: false,
        area_lights: false,
        irradiance_volume: false,
        live_gi: false,
        cached_world_gi: false,
        local_shadows: false,
        cascaded_shadows: false,
        ray_traced_shadows: false,

        rt_receiver_glass: false,
        planar_reflections: false,
        legacy_fog: false,
        jump_shade: false,
        weather_surface: false,
        weather_debug: false,
        classic_render_flags: false,
        static_bsp_ao: false,
        static_bsp_ao_atlas: false,
        baked_sun_relight: false,
        runtime_celestial: false,
        forward_cloud_shadows: false,
        water_caustics: false,
        tidewater_lighting: false,
        planar_debug: false,
        deluxe: false,
        deluxe_specular: false,
        detail_textures_enabled: false,
        surface_deformation: false,
        snow_ground: false,
        sand_ground: false,
        dynamic_light_debug: false,
        material_map_debug: 0,
        material_specialization: false,
        minimal_entries: false,
        program_mode: super::world::programs::WorldProgramMode::Specialized,
        material_reduction: false,
        sky_debug: false,
    }
}

/// Regression: toggling the isolated OpenJK Legacy projected-dlight pass must
/// not create a distinct *base-world* shader program. In contrast, the Legacy
/// projected-light entry point still has the authored feature enabled.
#[test]
fn legacy_light_per_pass_specialization_key() {
    let mut legacy = minimal_key();
    legacy.legacy_dlights = true;
    let off = legacy.base_pass_key();
    assert_eq!(off, minimal_key());
    assert_eq!(off.compilation_constants(), minimal_key().compilation_constants());
    assert_ne!(legacy.compilation_constants(), off.compilation_constants());
    assert_eq!(
        legacy.compilation_constants().into_iter()
            .find(|(name, _)| *name == "ENABLE_LEGACY_DLIGHTS").map(|(_, value)| value),
        Some(1.0),
    );
    assert_eq!(
        off.compilation_constants().into_iter()
            .find(|(name, _)| *name == "ENABLE_LEGACY_DLIGHTS").map(|(_, value)| value),
        Some(0.0),
    );
    // Other visual features, and in particular ray-tracing and planar
    // reflection specialization, MUST still require distinct shaders.
    let mut with_gi = legacy;
    with_gi.irradiance_volume = true;
    assert_ne!(with_gi.base_pass_key(), off);
    let mut with_rt = legacy;
    with_rt.ray_traced_shadows = true;
    assert_ne!(with_rt.base_pass_key(), off);
    let mut with_reflections = legacy;
    with_reflections.planar_reflections = true;
    assert_ne!(with_reflections.base_pass_key(), off);
}

/// Effective per-pass PSO identities are stricter than the user-settings key:
/// only the *separate* Legacy additive pass may differ while the base shader
/// remains identical. The new cache must never alias changed shaders, formats,
/// sample counts, or blend/depth/cull state.
#[test]
fn world_pass_pipeline_dependencies_are_exact() {
    use super::{WorldPassPipelineIdentity, WorldPipelinePass};
    let minimal = minimal_key();
    let mut legacy = minimal;
    legacy.legacy_dlights = true;
    let native = super::ocean_pipeline_key();
    let format = wgpu::TextureFormat::Rgba16Float;
    let make = |variant, pass, key, f, msaa| {
        WorldPassPipelineIdentity::new(variant, pass, key, f, msaa)
    };
    let base = WorldPipelinePass::Base { authored_fog: false };
    assert_eq!(make(minimal, base, native, format, 1),
               make(legacy, base, native, format, 1));
    assert_ne!(make(minimal, WorldPipelinePass::LegacyDlight, native, format, 1),
               make(legacy, WorldPipelinePass::LegacyDlight, native, format, 1));
    assert_ne!(make(minimal, base, native, format, 1),
               make(minimal, WorldPipelinePass::Reflection { authored_fog: false }, native, format, 1));
    assert_ne!(make(minimal, base, native, format, 1),
               make(minimal, base, native, wgpu::TextureFormat::Bgra8UnormSrgb, 1));
    assert_ne!(make(minimal, base, native, format, 1),
               make(minimal, base, native, format, 4));
    let mut other_key = native;
    other_key.depth_equal = !other_key.depth_equal;
    assert_ne!(make(minimal, base, native, format, 1),
               make(minimal, base, other_key, format, 1));
    let mut gi = minimal;
    gi.irradiance_volume = true;
    assert_ne!(make(minimal, base, native, format, 1),
               make(gi, base, native, format, 1));
    let mut rt = minimal;
    rt.ray_traced_shadows = true;
    assert_ne!(make(minimal, base, native, format, 1),
               make(rt, base, native, format, 1));
    let mut deluxe = minimal;
    deluxe.deluxe = true;
    assert_ne!(make(minimal, base, native, format, 1),
               make(deluxe, base, native, format, 1));
    assert_ne!(make(minimal, base, native, format, 1),
               make(minimal, WorldPipelinePass::Base { authored_fog: true }, native, format, 1));
}

#[test]
fn material_fragment_key_narrows_only_compiled_out_bits() {
    use super::MaterialFragmentKey;
    let pbr_normal_map = 8;
    let planar = 4096;
    let full = MaterialFragmentKey::from_material([0, 0, 2 | pbr_normal_map | planar, 2 | 4], 0.25);
    assert_eq!(full.alpha_func, 2);
    let minimal = full.for_variant(minimal_key(), true);
    // Bits that only feed compiled-out code leave both the value and the mask, so
    // they are read from the uniform rather than fixed to a wrong constant.
    assert_eq!(minimal.flags_mask & (pbr_normal_map | planar), 0);
    assert_eq!(minimal.flags & (pbr_normal_map | planar), 0);
    assert_eq!(minimal.flags_w_mask & (2 | 4), 0);
    assert_eq!(minimal.flags & MATERIAL_FLAG_IMPLICIT_LIGHTMAP, MATERIAL_FLAG_IMPLICIT_LIGHTMAP);
    assert_eq!(minimal.alpha_func, 2);
    let mut pbr = minimal_key();
    pbr.pbr = true;
    assert_eq!(full.for_variant(pbr, true).flags & pbr_normal_map, pbr_normal_map);
    // Opaque pipelines are compiled without the alpha test.
    assert_eq!(full.for_variant(minimal_key(), false).alpha_func, 0);
    // TaystJK-style classification: on Minimal only the live stage bits split
    // PSOs; tcGen stays dynamic unless static AO or planar reads it.
    let wall = MaterialFragmentKey::from_material([0, 0, 2 | 4 | 16777216 | 33554432 | 131072, 0], 0.0)
        .for_variant(minimal_key(), false);
    assert_eq!(wall.flags, 2);
    assert_eq!(wall.tc_gen, u32::MAX);
    let mut ao = minimal_key();
    ao.static_bsp_ao = true;
    let wall_ao = MaterialFragmentKey::from_material([1, 0, 2 | 131072, 0], 0.0).for_variant(ao, false);
    assert_eq!((wall_ao.flags, wall_ao.tc_gen), (2 | 131072, 1));
    assert_eq!(MaterialFragmentKey::from_material([0; 4], -0.5).alpha_func, 3);
    assert_eq!(MaterialFragmentKey::from_material([0; 4], 0.0).alpha_func, 1);
}

