use crate::material_flags::*;
use super::*;

enum TestBinding {
    Buffer(wgpu::Buffer),
    Texture(wgpu::TextureView),
    Sampler(wgpu::Sampler),
}

#[test]
fn vertex_recipe_tracks_operations_not_values() {
    let mut a = MaterialUniform::default();
    a.header = [0, 2, MATERIAL_FLAG_RGB_WAVE, 14 << MATERIAL_SURFACE_KIND_SHIFT];
    a.mods[0] = [1.0, 1.0, 2.0, 0.0];
    a.mods[2] = [6.0, 1.0, 0.3, 0.0];
    a.mods[3] = [2.0, 3.0, 0.0, 0.0];
    a.wave_funcs[0] = 2;
    let mut b = a;
    b.mods[0][1] = 90.0;
    b.mods[2][2] = 0.9;
    b.wave_rgb[3] = 8.0;
    assert_eq!(
        VertexRecipe::from_uniform(&a),
        VertexRecipe::from_uniform(&b)
    );
    b.mods[0][0] = 3.0;
    assert_ne!(
        VertexRecipe::from_uniform(&a),
        VertexRecipe::from_uniform(&b)
    );
    b = a;
    b.mods[3][1] = 4.0;
    assert_ne!(
        VertexRecipe::from_uniform(&a),
        VertexRecipe::from_uniform(&b)
    );
}

#[test]
fn medium_plain_stages_drop_only_proven_unused_features() {
    let medium = WorldShaderVariantKey {
        pbr: true,
        pom: true,
        deluxe: true,
        detail_textures_enabled: true,
        planar_reflections: true,
        surface_deformation: true,
        legacy_fog: true,
        static_bsp_ao: true,
        ..Default::default()
    };
    let wall = MaterialFragmentKey::from_material([0, 0, MATERIAL_FLAG_IMPLICIT_LIGHTMAP, 0], 0.0);
    let v = effective_stage_variant(medium, wall);
    assert!(basic(v));
    assert!(v.legacy_fog && v.static_bsp_ao);
    let mut lit = wall;
    lit.flags |= MATERIAL_FLAG_NORMAL_MAP;
    lit.flags_w |= MATERIAL_FLAG_DETAIL;
    let v = effective_stage_variant(medium, lit);
    assert!(v.pbr && v.pom && v.deluxe && v.detail_textures_enabled);
    let mut glass = wall;
    glass.tc_gen = 3;
    assert!(effective_stage_variant(medium, glass).planar_reflections);
    let mut snow = wall;
    snow.vertex_recipe.surface_material = 14;
    assert!(effective_stage_variant(medium, snow).surface_deformation);
    // An alpha stage over snowy ground keeps the cover lookup, without PBR.
    let mut overlay = wall;
    overlay.flags_w |= crate::material_flags::MATERIAL_FLAG_WEATHER_GROUND_OVERLAY;
    assert!(!effective_stage_variant(medium, overlay).surface_deformation);
    let v = effective_stage_variant(WorldShaderVariantKey { snow_ground: true, ..medium }, overlay);
    assert!(v.surface_deformation && v.snow_ground && !v.pbr);
}

#[test]
fn shared_families_ignore_material_options_and_generated_keys_retain_operations() {
    let pipeline = super::super::pipelines::ocean_pipeline_key();
    let v = WorldShaderVariantKey {
        material_specialization: true,
        program_mode: WorldProgramMode::Shared,
        ..Default::default()
    };
    let a = MaterialFragmentKey::from_material([0, 0, MATERIAL_FLAG_IMPLICIT_LIGHTMAP, 0], 0.0);
    let b = MaterialFragmentKey::from_material([3, 0, MATERIAL_FLAG_RGB_VERTEX | MATERIAL_FLAG_RGB_WAVE, 0], 0.0);
    assert_eq!(program_key(v, pipeline, a), program_key(v, pipeline, b));
    let v = WorldShaderVariantKey {
        program_mode: WorldProgramMode::Generated,
        ..v
    };
    assert_ne!(program_key(v, pipeline, a), program_key(v, pipeline, b));
    let unsupported = WorldShaderVariantKey {
        ray_traced_shadows: true,
        ..v
    };
    assert_eq!(
        program_key(unsupported, pipeline, a).program,
        StageProgram::Specialized
    );
}

#[test]
fn glass_primary_stages_keep_the_specialized_fs_main_program() {
    // Only fs_main shades promoted glass; minimal/shared/generated entries
    // would draw it as an opaque stage.
    let pipeline = super::super::pipelines::ocean_pipeline_key();
    let glass = MaterialFragmentKey::from_material([0, 0, MATERIAL_FLAG_IMPLICIT_LIGHTMAP, MATERIAL_FLAG_GLASS], 0.0);
    for mode in [WorldProgramMode::Shared, WorldProgramMode::Generated] {
        let v = WorldShaderVariantKey {
            material_specialization: true,
            program_mode: mode,
            ..Default::default()
        };
        let key = program_key(v, pipeline, glass);
        assert_eq!(key.program, StageProgram::Specialized);
        assert!(!uses_minimal_entry(key));
        // The glass bit only selects the program; it never splits PSOs.
        assert_eq!(key.flags_w & MATERIAL_FLAG_GLASS, 0);
    }
}

#[test]
fn foliage_material_flag_survives_world_program_specialization() {
    let mut pipeline = super::super::pipelines::ocean_pipeline_key();
    pipeline.class = crate::renderer::DrawClass::Mask;
    let flag = crate::material_flags::MATERIAL_FLAG_FOLIAGE_WIND;
    let foliage = MaterialFragmentKey::from_material([0, 0, MATERIAL_FLAG_RGB_VERTEX, flag], 0.5);
    let ordinary = MaterialFragmentKey::from_material([0, 0, MATERIAL_FLAG_RGB_VERTEX, 0], 0.5);
    for mode in [WorldProgramMode::Specialized, WorldProgramMode::Generated] {
        let variant = WorldShaderVariantKey {
            material_specialization: true, program_mode: mode, ..Default::default()
        };
        let promoted = program_key(variant, pipeline, foliage);
        let still = program_key(variant, pipeline, ordinary);
        assert_eq!(promoted.flags_w & flag, flag);
        assert_eq!(promoted.flags_w_mask & flag, flag);
        assert_eq!(still.flags_w & flag, 0);
        assert_eq!(still.flags_w_mask & flag, flag);
    }
}


#[test]
fn inline_baked_receiver_exclusion_cannot_promote_wind_in_any_program_mode() {
    let pipeline = super::super::pipelines::ocean_pipeline_key();
    for wind in [false, true] {
        let word = MATERIAL_FLAG_INLINE_BAKED_RECEIVER_EXCLUSION
            | if wind { MATERIAL_FLAG_FOLIAGE_WIND } else { 0 };
        let uniform = MaterialUniform { header: [0, 0, MATERIAL_FLAG_IMPLICIT_LIGHTMAP, word], ..Default::default() };
        let raw = MaterialFragmentKey::from_uniform(&uniform);
        for mode in [WorldProgramMode::Specialized, WorldProgramMode::Shared,
            WorldProgramMode::Generated, WorldProgramMode::Hybrid] {
            for baked_sun_relight in [false, true] {
                let variant = WorldShaderVariantKey { material_specialization: true,
                    program_mode: mode, baked_sun_relight, ..Default::default() };
                let key = program_key(variant, pipeline, raw);
                // This is the shader's material_flags_w() merge: bits omitted
                // from specialization must remain readable from the uniform.
                let bound = (word & !key.flags_w_mask) | (key.flags_w & key.flags_w_mask);
                assert_eq!(bound & MATERIAL_FLAG_FOLIAGE_WIND != 0, wind);
                assert_ne!(bound & MATERIAL_FLAG_INLINE_BAKED_RECEIVER_EXCLUSION, 0);
                let ordinary = MaterialFragmentKey::from_material(
                    [0, 0, MATERIAL_FLAG_IMPLICIT_LIGHTMAP, word & !MATERIAL_FLAG_INLINE_BAKED_RECEIVER_EXCLUSION], 0.0);
                assert_eq!(key, program_key(variant, pipeline, ordinary),
                    "receiver policy must not create another shader variant");
            }
        }
    }
}

#[test]
fn program_cache_distinguishes_mode_interface_and_tcmod_sequence() {
    use super::super::pipelines::WorldPassPipelineIdentity;
    let mut pipeline = super::super::pipelines::ocean_pipeline_key();
    pipeline.class = crate::renderer::DrawClass::Opaque;
    let m = MaterialFragmentKey::from_material([0, 0, MATERIAL_FLAG_IMPLICIT_LIGHTMAP, 0], 0.0);
    let v = WorldShaderVariantKey {
        material_specialization: true,
        ..Default::default()
    };
    let make = |variant, raw| {
        let key = program_key(variant, pipeline, raw);
        WorldPassPipelineIdentity::specialized(
            variant,
            false,
            pipeline,
            key,
            super::super::pipelines::material_minimal_entry(variant, &pipeline),
            wgpu::TextureFormat::Bgra8UnormSrgb,
            1,
        )
    };
    let original = make(v, m);
    assert_ne!(
        original,
        make(
            WorldShaderVariantKey {
                minimal_entries: true,
                ..v
            },
            m
        )
    );
    let shared = WorldShaderVariantKey {
        program_mode: WorldProgramMode::Shared,
        ..v
    };
    let generated = WorldShaderVariantKey {
        program_mode: WorldProgramMode::Generated,
        ..v
    };
    assert_ne!(make(shared, m), make(generated, m));
    let mut modified = m;
    modified.vertex_recipe.tc_mods[0] = 1;
    assert_ne!(make(generated, m), make(generated, modified));
    assert_eq!(make(shared, m), make(shared, modified));
}

#[test]
fn trace_stage_eligibility_matches_program_selection() {
    // The trace's reasons must never say ELIGIBLE while the program selector
    // actually chooses a specialized fallback (or vice versa) for common cases.
    let mut pipeline = super::super::pipelines::ocean_pipeline_key();
    pipeline.class = crate::renderer::DrawClass::Opaque;
    let plain = MaterialFragmentKey::from_material([0, 0, MATERIAL_FLAG_IMPLICIT_LIGHTMAP, 0], 0.0);
    for mode in 2..=5 {
        let variant = WorldShaderVariantKey {
            material_specialization: true,
            minimal_entries: mode == 2,
            program_mode: WorldProgramMode::from_console(mode),
            ..Default::default()
        };
        assert!(stage_rejection_reasons(variant, pipeline, plain, mode).is_empty());
        assert_ne!(program_key(variant, pipeline, plain).program, StageProgram::Specialized);
        let lit = WorldShaderVariantKey { point_lights: true, ..variant };
        assert!(stage_rejection_reasons(lit, pipeline, plain, mode)
            .iter().any(|why| why.contains("point lighting")));
        assert_eq!(program_key(lit, pipeline, plain).program, StageProgram::Specialized);
        let mut autosprite = pipeline;
        autosprite.auto_sprite2 = true;
        assert!(stage_rejection_reasons(variant, autosprite, plain, mode)
            .iter().any(|why| why.contains("autosprite2")));
        assert_eq!(program_key(variant, autosprite, plain).program, StageProgram::Specialized);
        let glass = MaterialFragmentKey::from_material([0, 0, MATERIAL_FLAG_IMPLICIT_LIGHTMAP, MATERIAL_FLAG_GLASS], 0.0);
        assert!(stage_rejection_reasons(variant, pipeline, glass, mode)
            .iter().any(|why| why.contains("glass")));
        assert_eq!(program_key(variant, pipeline, glass).program, StageProgram::Specialized);
    }
    let generated = WorldShaderVariantKey {
        material_specialization: true,
        program_mode: WorldProgramMode::Generated,
        ..Default::default()
    };
    let special_tcgen = MaterialFragmentKey::from_material([7, 0, MATERIAL_FLAG_IMPLICIT_LIGHTMAP, 0], 0.0);
    assert!(stage_rejection_reasons(generated, pipeline, special_tcgen, 4)
        .iter().any(|why| why.contains("tcGen")));
    assert_eq!(program_key(generated, pipeline, special_tcgen).program, StageProgram::Specialized);
}

#[test]
fn ocean_key_stages_keep_the_world_programs() {
    let mut pipeline = super::super::pipelines::ocean_pipeline_key();
    pipeline.class = crate::renderer::DrawClass::Opaque;
    let wall = MaterialFragmentKey::from_material([0, 0, MATERIAL_FLAG_IMPLICIT_LIGHTMAP, 0], 0.0);
    let mode1 = WorldShaderVariantKey { material_specialization: true, ..Default::default() };
    assert_eq!(program_key(mode1, pipeline, wall).program, StageProgram::Specialized);
    let generated = WorldShaderVariantKey { program_mode: WorldProgramMode::Generated, ..mode1 };
    assert_eq!(program_key(generated, pipeline, wall).program, StageProgram::GeneratedBasic);
}


#[test]
fn hybrid_mode_five_selects_work_not_material_names() {
    let mut pipeline = super::super::pipelines::ocean_pipeline_key();
    pipeline.class = crate::renderer::DrawClass::Opaque;
    let variant = WorldShaderVariantKey {
        material_specialization: true,
        program_mode: WorldProgramMode::Hybrid,
        ..Default::default()
    };
    assert_eq!(WorldProgramMode::from_console(5), WorldProgramMode::Hybrid);
    assert_eq!(active_mode(variant), 5);

    // Ordinary texture, baked lightmap and vertex-color stages all use a
    // compact *specialized* entry: alpha and material constants remain fixed.
    for flags in [0, MATERIAL_FLAG_IMPLICIT_LIGHTMAP, MATERIAL_FLAG_RGB_VERTEX, MATERIAL_FLAG_VERTEX_LIT | MATERIAL_FLAG_RGB_VERTEX, MATERIAL_FLAG_EXPLICIT_LIGHTMAP] {
        let key = MaterialFragmentKey::from_material([0, 0, flags, 0], 0.0);
        assert_eq!(program_key(variant, pipeline, key).program, StageProgram::Minimal);
    }
    let cutout = MaterialFragmentKey::from_material([0, 0, MATERIAL_FLAG_RGB_VERTEX, 0], 0.4);
    let mut masked = pipeline;
    masked.class = crate::renderer::DrawClass::Mask;
    let key = program_key(variant, masked, cutout);
    assert_eq!(key.program, StageProgram::Minimal);
    assert_eq!(key.alpha_func, 2, "masked alpha cutoff remains specialized");

    // Structural UV work must use generated code even in Minimal Unified;
    // numerical speed/amplitude values never enter the key.
    for tc_gen in [2, 3] {
        let key = MaterialFragmentKey::from_material([tc_gen, 0, 0, 0], 0.0);
        assert_eq!(program_key(variant, pipeline, key).program, StageProgram::GeneratedBasic);
    }
    let mut scroll = MaterialFragmentKey::from_material([0, 0, 0, 0], 0.0);
    scroll.vertex_recipe.tc_mods = [1, 0, 0, 0];
    assert_eq!(program_key(variant, pipeline, scroll).program, StageProgram::GeneratedBasic);
    let wave = MaterialFragmentKey::from_material([0, 0, MATERIAL_FLAG_RGB_WAVE, 0], 0.0);
    assert_eq!(program_key(variant, pipeline, wave).program, StageProgram::GeneratedBasic);

    // Enhanced equations remain live where they actually affect the material.
    let pbr = WorldShaderVariantKey { pbr: true, ..variant };
    let pbr_stage = MaterialFragmentKey::from_material([0, 0, MATERIAL_FLAG_NORMAL_MAP, 0], 0.0);
    assert_eq!(program_key(pbr, pipeline, pbr_stage).program, StageProgram::GeneratedEnhanced);
    let plain = MaterialFragmentKey::from_material([0, 0, 0, 0], 0.0);
    // Map-wide features that never reach the stage leave it on the compact entry.
    assert_eq!(program_key(pbr, pipeline, plain), program_key(variant, pipeline, plain));

    // Never reinterpret unsupported authored effects as a plain shader.
    let glass = MaterialFragmentKey::from_material([0, 0, 0, MATERIAL_FLAG_GLASS], 0.0);
    assert_eq!(program_key(variant, pipeline, glass).program, StageProgram::Specialized);
    let special_tc = MaterialFragmentKey::from_material([5, 0, 0, 0], 0.0);
    assert_eq!(program_key(variant, pipeline, special_tc).program, StageProgram::Specialized);
    let blocked = WorldShaderVariantKey { point_lights: true, ..variant };
    assert_eq!(program_key(blocked, pipeline, plain).program, StageProgram::Specialized);
}

#[test]
fn rain_only_changes_stages_that_can_get_wet() {
    let mut pipeline = super::super::pipelines::ocean_pipeline_key();
    pipeline.class = crate::renderer::DrawClass::Opaque;
    let dry = WorldShaderVariantKey {
        material_specialization: true, material_reduction: true,
        program_mode: WorldProgramMode::Hybrid, ..Default::default()
    };
    let rain = WorldShaderVariantKey { weather_surface: true, ..dry };
    let stage = |tc_gen, flags| MaterialFragmentKey::from_material([tc_gen, 0, flags, 0], 0.0);
    // Lightmap, glow and environment stages: the same program as without rain.
    for m in [stage(0, 0), stage(0, MATERIAL_FLAG_EXPLICIT_LIGHTMAP), stage(3, 0),
        stage(0, MATERIAL_FLAG_RGB_WAVE), stage(5, 0)] {
        let key = program_key(rain, pipeline, m);
        assert_eq!(key, program_key(dry, pipeline, m));
        assert!(!program_variant(rain, key).weather_surface);
    }
    // A receiver keeps its wetness, in a program generated for its material.
    let wall = stage(0, MATERIAL_FLAG_IMPLICIT_LIGHTMAP | MATERIAL_FLAG_DYNAMIC_RECEIVER);
    let key = program_key(rain, pipeline, wall);
    assert_eq!(key.program, StageProgram::GeneratedEnhanced);
    assert!(program_variant(rain, key).weather_surface);
    // The debug view recolors every stage, and other modes keep the old rule.
    let debug = WorldShaderVariantKey { weather_debug: true, ..rain };
    let key = program_key(debug, pipeline, stage(0, 0));
    assert_eq!(key.program, StageProgram::Specialized);
    assert!(program_variant(debug, key).weather_surface);
    assert!(!supported_variant(WorldShaderVariantKey { program_mode: WorldProgramMode::Generated, ..rain }));
}

#[test]
fn compact_stages_keep_exceptions_on_the_full_program() {
    let mut pipeline = super::super::pipelines::ocean_pipeline_key();
    pipeline.class = crate::renderer::DrawClass::Opaque;
    let snow_map = WorldShaderVariantKey {
        material_specialization: true, surface_deformation: true,
        program_mode: WorldProgramMode::Hybrid, ..Default::default()
    };
    let wall = MaterialFragmentKey::from_material([0, 0, MATERIAL_FLAG_IMPLICIT_LIGHTMAP, 0], 0.0);
    assert_eq!(program_key(snow_map, pipeline, wall).program, StageProgram::Specialized);
    let lit = WorldShaderVariantKey { surface_deformation: false, cascaded_shadows: true, ..snow_map };
    let mut style = wall;
    style.flags |= MATERIAL_FLAG_EXTRA_STATIC_LIGHTSTYLE;
    assert_eq!(program_key(lit, pipeline, wall).program, StageProgram::Minimal);
    assert_eq!(program_key(lit, pipeline, style).program, StageProgram::Specialized);
}

#[test]
fn hybrid_lean_lighting_uses_generated_enhanced_receivers() {
    let mut pipeline = super::super::pipelines::ocean_pipeline_key();
    pipeline.class = crate::renderer::DrawClass::Opaque;
    let lit = WorldShaderVariantKey {
        point_lights: true, lean_point_lights: true, cascaded_shadows: true, local_shadows: true,
        material_specialization: true, program_mode: WorldProgramMode::Hybrid, ..Default::default()
    };
    assert!(supported_variant(lit));
    // Other compact modes keep the old restriction.
    assert!(!supported_variant(WorldShaderVariantKey { program_mode: WorldProgramMode::Generated, ..lit }));
    let receiver = MaterialFragmentKey::from_material([0, 0, MATERIAL_FLAG_IMPLICIT_LIGHTMAP | MATERIAL_FLAG_DYNAMIC_RECEIVER, 0], 0.0);
    assert_eq!(program_key(lit, pipeline, receiver).program, StageProgram::GeneratedEnhanced);
    // Only receivers and marked lightmap stages are lit; others stay compact.
    let plain = MaterialFragmentKey::from_material([0, 0, MATERIAL_FLAG_IMPLICIT_LIGHTMAP, 0], 0.0);
    assert_eq!(program_key(lit, pipeline, plain).program, StageProgram::Minimal);
    let marked = MaterialFragmentKey::from_material([0, 0, MATERIAL_FLAG_EXPLICIT_LIGHTMAP, MATERIAL_FLAG_DLIGHT_IN_LIGHTMAP], 0.0);
    assert_eq!(program_key(lit, pipeline, marked).program, StageProgram::GeneratedEnhanced);
    // The irradiance volume is carried by the Lean templates in Hybrid only.
    let irradiance = WorldShaderVariantKey { irradiance_volume: true, ..lit };
    assert!(supported_variant(irradiance));
    assert_eq!(program_key(irradiance, pipeline, receiver).program, StageProgram::GeneratedEnhanced);
    assert!(!supported_variant(WorldShaderVariantKey { program_mode: WorldProgramMode::Specialized, ..irradiance }));
}

// Use the explicit policy switch, not the process environment, so these tests
// exercise both A/B arms in the same test process.
fn reduction_test_pipeline() -> PipelineKey {
    PipelineKey {
        class: crate::renderer::DrawClass::Opaque,
        ..super::super::pipelines::ocean_pipeline_key()
    }
}

fn reduction_test_variant() -> WorldShaderVariantKey {
    WorldShaderVariantKey {
        material_specialization: true,
        program_mode: WorldProgramMode::Hybrid,
        // Force the ordinary compatibility fallback (the full program).
        point_lights: true,
        pbr: true,
        pom: true,
        pbr_shared_material_eval: true,
        pbr_shared_tangent_frame: true,
        pom_mip_aware: true,
        pom_adaptive_steps: true,
        pbr_companion_sampler: true,
        pbr_vertex_lightgrid: true,
        deluxe: true,
        deluxe_specular: true,
        detail_textures_enabled: true,
        planar_reflections: true,
        surface_deformation: true,
        baked_sun_relight: true,
        legacy_fog: true,
        static_bsp_ao: true,
        ..Default::default()
    }
}

#[test]
fn specialized_reduction_reuses_native_identity_across_irrelevant_settings() {
    use super::super::pipelines::WorldPassPipelineIdentity;
    let p = reduction_test_pipeline();
    // An ordinary unlightmapped texture stage with none of the optional effects.
    let m = MaterialFragmentKey::from_material([0, 0, MATERIAL_FLAG_DYNAMIC_RECEIVER, 0], 0.0);
    let on = reduction_test_variant();
    let off = WorldShaderVariantKey {
        material_specialization: true,
        program_mode: on.program_mode,
        point_lights: true,
        legacy_fog: true,
        static_bsp_ao: true,
        ..Default::default()
    };
    let identity = |v, m| WorldPassPipelineIdentity::specialized(
        v, true, p, m, false, wgpu::TextureFormat::Rgba8Unorm, 4,
    );
    let a = program_key_with_reduction(on, p, m, true);
    let b = program_key_with_reduction(off, p, m, true);
    assert_eq!(a.program, StageProgram::Specialized);
    assert_eq!(a, b, "irrelevant settings must not survive in the material key");
    assert_eq!(program_variant(on, a), off);
    assert_eq!(identity(on, a), identity(off, b));
    let original = program_key_with_reduction(on, p, m, false);
    assert_eq!(original.specialized_features, Some(specialized_feature_bits(on)));
    assert_eq!(program_variant(on, original), on.base_pass_key());
    assert_ne!(identity(on, original), identity(off, b));
}

#[test]
fn tidewater_hooks_reach_only_stages_with_their_light() {
    let p = reduction_test_pipeline();
    let off = WorldShaderVariantKey { cascaded_shadows: false, ..reduction_test_variant() };
    let on = WorldShaderVariantKey { tidewater_lighting: true, ..off };
    let stage = |flags| MaterialFragmentKey::from_material([0, 0, flags, 0], 0.0);
    let glow = stage(MATERIAL_FLAG_OPAQUE_STAGE);
    assert_eq!(program_key(on, p, glow), program_key(off, p, glow));
    assert!(!program_variant(on, program_key(on, p, glow)).tidewater_lighting);
    for flags in [MATERIAL_FLAG_IMPLICIT_LIGHTMAP, MATERIAL_FLAG_EXPLICIT_LIGHTMAP, MATERIAL_FLAG_VERTEX_LIT | MATERIAL_FLAG_RGB_VERTEX] {
        let key = program_key(on, p, stage(flags));
        assert_eq!(key.program, StageProgram::Specialized);
        assert!(program_variant(on, key).tidewater_lighting);
    }
}

#[test]
fn specialized_reduction_preserves_material_effects_and_gi_receivers() {
    let p = reduction_test_pipeline();
    let v = reduction_test_variant();
    let effective = |v, flags, word, tc_gen| {
        let material = MaterialFragmentKey::from_material([tc_gen, 0, flags, word], 0.0);
        let key = program_key_with_reduction(v, p, material, true);
        assert_eq!(key.program, StageProgram::Specialized);
        program_variant(v, key)
    };
    for flag in [MATERIAL_FLAG_NORMAL_MAP, MATERIAL_FLAG_ROUGHNESS_MAP,
        MATERIAL_FLAG_METALLIC_MAP, MATERIAL_FLAG_SPECULAR_MAP,
        MATERIAL_FLAG_REFLECTION_PROBE, MATERIAL_FLAG_EMISSIVE_MAP]
    {
        let e = effective(v, flag, 0, 0);
        assert!(e.pbr && e.deluxe && e.pbr_shared_tangent_frame);
        assert!(!e.pom && !e.pom_adaptive_steps && !e.pom_mip_aware);
    }
    assert!(effective(v, MATERIAL_FLAG_HEIGHT_MAP, 0, 0).pom);
    assert!(effective(v, 0, MATERIAL_FLAG_DETAIL, 0).detail_textures_enabled);
    assert!(effective(v, MATERIAL_FLAG_PLANAR_REFLECTION, 0, 0).planar_reflections);
    assert!(effective(v, 0, 0, 3).planar_reflections);
    assert!(effective(WorldShaderVariantKey { planar_debug: true, ..v }, 0, 0, 0).planar_reflections);
    let snow = effective(v, 0, 14 << MATERIAL_SURFACE_KIND_SHIFT, 0);
    assert!(snow.surface_deformation && snow.pbr);
    for flag in [MATERIAL_FLAG_IMPLICIT_LIGHTMAP, MATERIAL_FLAG_EXPLICIT_LIGHTMAP,
        MATERIAL_FLAG_VERTEX_LIT | MATERIAL_FLAG_RGB_VERTEX, MATERIAL_FLAG_EXTRA_STATIC_LIGHTSTYLE]
    {
        assert!(effective(v, flag, 0, 0).baked_sun_relight);
    }
    for word in [MATERIAL_FLAG_SKY_OVERLAY, MATERIAL_FLAG_VERTEX_OVERLAY] {
        assert!(effective(v, 0, word, 0).baked_sun_relight);
    }
    for gi in [WorldShaderVariantKey { irradiance_volume: true, ..v }] {
        assert!(effective(gi, MATERIAL_FLAG_DYNAMIC_RECEIVER, 0, 0).pbr);
        assert!(!effective(gi, 0, 0, 0).pbr);
    }
}

#[test]
fn specialized_reduction_keeps_special_entries_and_ocean_layout() {
    use super::super::pipelines::WorldPassPipelineIdentity;
    let p = reduction_test_pipeline();
    let v = reduction_test_variant();
    let m = MaterialFragmentKey::from_material([0, 0, 0, 0], 0.0);
    for special in [PipelineKey { auto_sprite: true, ..p }, PipelineKey { auto_sprite2: true, ..p },
        PipelineKey { deform_move: true, ..p },
        PipelineKey { additive_fusion_count: 2, ..p }, PipelineKey { class: crate::renderer::DrawClass::Sky, ..p },
        super::super::pipelines::ocean_pipeline_key()]
    {
        assert_eq!(program_key_with_reduction(v, special, m, true), program_key_with_reduction(v, special, m, false));
    }
    // The composite entry strips like an ordinary stage, except the relight
    // gain that only its folded stages may need.
    let composite = PipelineKey { legacy_srgb_three_stage: true, ..p };
    let key = program_key_with_reduction(v, composite, m, true);
    assert_ne!(key, program_key_with_reduction(v, composite, m, false));
    assert_eq!(program_variant(v, key).baked_sun_relight, v.baked_sun_relight);
    for special in [MaterialFragmentKey::from_material([4, 0, 0, 0], 0.0),
        MaterialFragmentKey::from_material([0, 0, 0, MATERIAL_FLAG_GLASS], 0.0),
        MaterialFragmentKey::from_material([0, 0, 0, MATERIAL_FLAG_BAKED_ADDITIVE], 0.0),
        MaterialFragmentKey::from_material([0, 0, 0, MATERIAL_FLAG_VANILLA_WATER_WAKE], 0.0)]
    {
        assert_eq!(program_key_with_reduction(v, p, special, true), program_key_with_reduction(v, p, special, false));
    }
    for blocked in [WorldShaderVariantKey { ray_traced_shadows: true, ..v }] {
        assert_eq!(program_key_with_reduction(blocked, p, m, true), program_key_with_reduction(blocked, p, m, false));
    }
    let dry = WorldShaderVariantKey { point_lights: false, program_mode: WorldProgramMode::Specialized, ..v };
    let key = program_key_with_reduction(dry, p, m, true);
    assert_eq!(key.program, StageProgram::Specialized);
}

#[test]
fn specialized_reduction_keeps_generated_shared_and_minimal_policy() {
    let p = reduction_test_pipeline();
    let material = MaterialFragmentKey::from_material([0, 0, 0, 0], 0.0);
    for mode in [WorldProgramMode::Shared, WorldProgramMode::Generated, WorldProgramMode::Hybrid] {
        let v = WorldShaderVariantKey { program_mode: mode, material_specialization: true, ..Default::default() };
        assert_eq!(program_key_with_reduction(v, p, material, true), program_key_with_reduction(v, p, material, false));
    }
    // The later Hybrid branch (supported variant, plain material, global PBR)
    // also selects the specialized fallback rather than a generated recipe.
    let hybrid = WorldShaderVariantKey { program_mode: WorldProgramMode::Hybrid, material_specialization: true,
        pbr: true, ..Default::default() };
    let key = program_key_with_reduction(hybrid, p, material, true);
    assert_eq!(key.program, StageProgram::Specialized);
    assert!(!program_variant(hybrid, key).pbr);
    // Alpha comparison remains fixed in a reduced masked PSO.
    let masked = PipelineKey { class: crate::renderer::DrawClass::Mask, ..p };
    let cutout = MaterialFragmentKey::from_material([0, 0, MATERIAL_FLAG_MASK_TEXTURE_ALPHA, 0], 0.5);
    let key = program_key_with_reduction(reduction_test_variant(), masked, cutout, true);
    assert_eq!(key.alpha_func, 2);
    assert_ne!(key.flags & MATERIAL_FLAG_MASK_TEXTURE_ALPHA, 0);
}


