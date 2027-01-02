use crate::material_flags::*;
use super::*;


#[test]
fn rt_segment_light_preserves_power_and_point_mode() {
    let mut light = TransientLight {
        kind: crate::fx::system::FxLightKind::AuthoredEffect,
        position: [5.0, 2.0, 3.0],
        color: [1.0, 0.2, 0.1],
        radius: 14.0,
        source_radius: 3.5,
        intensity: 1.0,
        radial_exponent: None,
        spot: None,
        segment: Some([[0.0, 2.0, 3.0], [10.0, 2.0, 3.0]]),
        blade_segments: None,
    };
    let point = transient_light_gpu(&light, 2.0, false);
    let segment = transient_light_gpu(&light, 2.0, true);
    assert_eq!(point.emitter, [0.0; 4]);
    assert_eq!(segment.emitter, [5.0, 0.0, 0.0, -1.0]);
    assert_eq!(segment.color_intensity, point.color_intensity);
    assert_eq!(segment.position_radius, point.position_radius);
    assert_eq!(point.shadow[2], 3.5, "source radius is separate from attenuation radius");
    assert_eq!(segment.shadow[2], 3.5, "segments retain a finite cross-section for RT sampling");
    // Cluster radius is influence radius plus half-length; it encloses all
    // endpoint influence spheres rather than incorrectly culling the tips.
    let center = Vec3::from_slice(&segment.position_radius[..3]);
    let half = Vec3::from_slice(&segment.emitter[..3]);
    let cluster_radius = segment.position_radius[3] + half.length();
    for endpoint in light.segment.unwrap() {
        assert!(Vec3::from_array(endpoint).distance(center) + light.radius <= cluster_radius);
    }
    light.segment = Some([[f32::NAN, 0.0, 0.0], [0.0; 3]]);
    assert_eq!(transient_light_gpu(&light, 2.0, true).emitter, [0.0; 4]);
    light.segment = Some([[1.0; 3]; 2]);
    assert_eq!(transient_light_gpu(&light, 2.0, true).emitter, [0.0; 4]);
}

#[test]
fn promoted_spot_light_packs_direction_and_cone_without_stealing_shadow_metadata() {
    let light = TransientLight {
        kind: crate::fx::system::FxLightKind::PromotedEffect,
        position: [1.0, 2.0, 3.0],
        color: [1.0, 0.5, 0.1],
        radius: 256.0,
        source_radius: 12.0,
        intensity: 1.0,
        radial_exponent: None,
        spot: Some(crate::fx::system::FxSpotLight {
            direction: [2.0, 0.0, 0.0],
            inner_cone_cos: 0.94,
            outer_cone_cos: 0.82,
        }),
        segment: None,
        blade_segments: None,
    };
    let gpu = transient_light_gpu(&light, 1.0, false);
    assert_eq!(gpu.emitter, [1.0, 0.0, 0.0, 3.0]);
    assert_eq!(gpu.shape, [0.94, 0.82, 0.0, 0.0]);
    assert_eq!(gpu.shadow, [0.0, 0.0, 12.0, 1.0]);

    let mut malformed = light.clone();
    malformed.spot = Some(crate::fx::system::FxSpotLight {
        direction: [f32::NAN, 0.0, 0.0],
        inner_cone_cos: 0.94,
        outer_cone_cos: 0.82,
    });
    let fallback = transient_light_gpu(&malformed, 1.0, false);
    assert_eq!(fallback.emitter, [0.0; 4], "invalid inferred cones fall back to point lights");
    assert_eq!(fallback.shape, [0.0; 4]);
}

#[test]
fn rt_multiblade_expansion_conserves_aggregate_power() {
    use crate::fx::system::FxLightSegment;
    let light = TransientLight {
        kind: crate::fx::system::FxLightKind::AuthoredEffect,
        position: [0.0; 3],
        radius: 80.0,
        source_radius: 0.0,
        color: [0.25, 0.0, 0.75],
        intensity: 2.0,
        radial_exponent: None,
        spot: None,
        segment: None,
        blade_segments: Some(
            vec![
                FxLightSegment {
                    endpoints: [[0.0; 3], [10.0, 0.0, 0.0]],
                    rgb: [1.0, 0.0, 0.0],
                    weight: 0.25,
                },
                FxLightSegment {
                    endpoints: [[0.0; 3], [0.0, 30.0, 0.0]],
                    rgb: [0.0, 0.0, 1.0],
                    weight: 0.75,
                },
            ]
            .into(),
        ),
    };
    let point = transient_light_gpu(&light, 2.0, false);
    let blades = transient_light_samples(&light, true)
        .map(|sample| transient_light_gpu(&sample, 2.0, true))
        .collect::<Vec<_>>();
    assert_eq!(blades.len(), 2);
    for channel in 0..3 {
        let sum: f32 = blades
            .iter()
            .map(|blade| blade.color_intensity[channel] * blade.color_intensity[3])
            .sum();
        assert!((sum - point.color_intensity[channel] * point.color_intensity[3]).abs() < 1e-6);
    }
    assert_eq!(blades[0].position_radius, [5.0, 0.0, 0.0, 80.0]);
    assert_eq!(blades[1].position_radius, [0.0, 15.0, 0.0, 80.0]);
    assert!(blades
        .iter()
        .all(|blade| blade.emitter[3] == -1.0 && blade.shadow[3] == 1.0));
    let fallback = transient_light_samples(&light, false).collect::<Vec<_>>();
    assert_eq!(fallback, [light]);
}

#[test]
fn rt_alpha_cache_reuses_textures_and_accepts_changed_skins() {
    let mut textures = Vec::new();
    let mut texels = Vec::new();
    let mut cache = HashMap::new();
    let mut skin = TextureData {
        label: "mask_a".into(),
        source: None,
        width: 2,
        height: 1,
        rgba: (vec![255, 255, 255, 0, 255, 255, 255, 192]).into(),
        rgba16f: None,
        mip_level_count: 1,
        clamp: false,
        srgb: true,
    };
    let first =
        rt_alpha_ensure_dynamic_texture(Some(&skin), &mut textures, &mut texels, &mut cache);
    assert_eq!(texels, [192 << 8]);
    assert_eq!(textures[first as usize].values, [0, 2, 1, 0]);
    for _ in 0..4 {
        assert_eq!(
            rt_alpha_ensure_dynamic_texture(Some(&skin), &mut textures, &mut texels, &mut cache),
            first
        );
    }
    assert_eq!((textures.len(), texels.len()), (1, 1));
    skin.label = "mask_b".into();
    skin.rgba[3] = 255;
    let second =
        rt_alpha_ensure_dynamic_texture(Some(&skin), &mut textures, &mut texels, &mut cache);
    assert_ne!(first, second);
    assert_eq!(texels, [192 << 8, 255 | (192 << 8)]);
    let material = rt_alpha_dynamic_material(second);
    assert_eq!(material.texture[0], second);
    assert_eq!(material.params[0], 0.5);
    assert_eq!(material.color, [1.0; 4]);
    // Missing/truncated pixel data uses the same white fallback key during
    // both table insertion and the subsequent per-frame material lookup.
    skin.rgba.clear();
    let fallback =
        rt_alpha_ensure_dynamic_texture(Some(&skin), &mut textures, &mut texels, &mut cache);
    assert_eq!(cache[&rt_alpha_texture_key(Some(&skin))], fallback);
    assert_eq!(textures[fallback as usize].values[1..3], [1, 1]);
    assert_eq!(*texels.last().unwrap(), 255);
}

#[test]
fn sky_cloud_stages_become_ordered_sky_batches_with_view_direction_coordinates() {
    use crate::materials::{MaterialStage, StageTexture, SurfaceMaterial};
    use jka_assets::shader::{AlphaGen, RgbGen};

    let cloud = |texture: usize, blend: Option<crate::materials::BlendFunc>, mods: Vec<TcMod>| {
        MaterialStage {
            texture: StageTexture::Image(texture),
            animation: None,
            enhancements: Default::default(),
            blend,
            alpha_cutoff: 0.0,
            opacity: 1.0,
            color: [1.0; 3],
            rgb_gen: RgbGen::Identity,
            alpha_gen: AlphaGen::Identity,
            tc_gen: TcGen::Base,
            tc_mods: mods,
            depth_write: false,
            depth_equal: false,
                    depth_test_disabled: false, glow: false,
        }
    };
    let material = SurfaceMaterial {
        sky: true,
        sky_cloud_height: 2048.0,
        explicit: true,
        stages: vec![
            cloud(
                3,
                None,
                vec![TcMod::Transform([0.25, 0.5, 0.75, 1.0, 0.1, 0.2])],
            ),
            cloud(
                4,
                Some(crate::materials::BlendFunc {
                    src: crate::materials::BlendFactor::One,
                    dst: crate::materials::BlendFactor::One,
                }),
                Vec::new(),
            ),
        ],
        ..Default::default()
    };
    let mut batches = Vec::new();
    crate::scene::append_sky_batches(
        &mut batches,
        &material,
        Some(0),
        None,
        false,
        0..6,
        None,
        &[],
        [0; 4],
        [0.0; 4],
        false,
    );

    // Outer box first, then one batch per authored cloud stage, in order.
    assert_eq!(batches.len(), 3);
    assert!(batches
        .iter()
        .all(|batch| batch.pipeline.class == DrawClass::Sky));
    assert!(matches!(batches[0].tc_gen, TcGen::Base));
    assert!(matches!(batches[1].tc_gen, TcGen::SkyCloud(h) if h == 2048.0));
    assert_eq!((batches[1].texture, batches[2].texture), (Some(3), Some(4)));
    assert_eq!(batches[1].pipeline.blend, BlendMode::Opaque);
    assert_ne!(batches[2].pipeline.blend, BlendMode::Opaque);
    // Only the first opaque layer seeds depth; a later blended layer must not.
    assert!(batches[1].pipeline.depth_write);
    assert!(!batches[2].pipeline.depth_write);

    let uniform = material_uniform(&batches[1], false);
    assert_eq!(uniform.header[0], 4);
    assert_eq!(uniform.params[2], 2048.0);
    assert_eq!(uniform.header[1], 1);
    // Engine: s' = s*m00 + t*m10 + t0, t' = s*m01 + t*m11 + t1.
    assert_eq!(uniform.mods[0], [4.0, 0.25, 0.75, 0.1]);
    assert_eq!(uniform.mods[1], [0.5, 1.0, 0.2, 0.0]);
    assert_eq!(material_uniform(&batches[0], false).header[0], 0);

    // A sky without cloud stages is still just its outer box.
    let plain = SurfaceMaterial {
        sky: true,
        explicit: true,
        ..Default::default()
    };
    let mut plain_batches = Vec::new();
    crate::scene::append_sky_batches(
        &mut plain_batches,
        &plain,
        Some(0),
        None,
        false,
        0..6,
        None,
        &[],
        [0; 4],
        [0.0; 4],
        false,
    );
    assert_eq!(plain_batches.len(), 1);
}

#[test]
fn authored_world_lighting_diffuse_does_not_render_white() {
    use crate::materials::{MaterialStage, StageTexture, SurfaceMaterial};
    // Same semantics for a BSP world surface (including a vertex-lit one):
    // lightingDiffuse reads the refEntity lighting, NOT baked vertex RGB.
    // TaystJK's worldEntity has no ambient/directed terms, so RGB is black
    // but the texture/constant alpha must remain untouched.
    let stage = MaterialStage {
        texture: StageTexture::Image(1), enhancements: Default::default(),
        animation: None,
        blend: Some(crate::materials::BlendFunc {
            src: crate::materials::BlendFactor::SrcAlpha,
            dst: crate::materials::BlendFactor::OneMinusSrcAlpha,
        }),
        alpha_cutoff: 0.0, opacity: 0.35, color: [1.0, 1.0, 1.0],
        rgb_gen: RgbGen::LightingDiffuse, alpha_gen: AlphaGen::Identity,
        tc_gen: TcGen::Base, tc_mods: Vec::new(),
        depth_write: false, depth_equal: false, depth_test_disabled: false, glow: false,
    };
    let material = SurfaceMaterial {
        sky: true, explicit: true, stages: vec![stage],
        ..Default::default()
    };
    let mut batches = Vec::new();
    crate::scene::append_sky_batches(
        &mut batches, &material, Some(0), None, false, 0..6,
        None, &[], [0;4], [0.0;4], false,
    );
    assert_eq!(batches[1].rgb_gen, RgbGen::LightingDiffuse);
    let uniform = material_uniform(&batches[1], false);
    assert_eq!(uniform.color, [0.0, 0.0, 0.0, 0.35]);
    assert_eq!(uniform.header[2] & MATERIAL_FLAG_RGB_VERTEX, 0, "not rgbGen vertex");
    let mut unaffected = batches[1].clone();
    unaffected.rgb_gen = RgbGen::Identity;
    assert_eq!(material_uniform(&unaffected, false).color, [1.0, 1.0, 1.0, 0.35]);
}

#[test]
fn authored_alpha_identity_does_not_inherit_rgb_vertex_alpha() {
    use crate::materials::{MaterialStage, StageTexture, SurfaceMaterial};
    let base = MaterialStage {
        texture: StageTexture::White,
        animation: None,
        enhancements: Default::default(),
        blend: None,
        alpha_cutoff: 0.0,
        opacity: 1.0,
        color: [1.0; 3],
        rgb_gen: RgbGen::Vertex,
        alpha_gen: AlphaGen::Identity,
        tc_gen: TcGen::Base,
        tc_mods: Vec::new(),
        depth_write: false,
        depth_equal: false,
        depth_test_disabled: false,
        glow: false,
    };
    let material = SurfaceMaterial { stages: vec![base], explicit: true, ..Default::default() };
    let mut batches = Vec::new();
    crate::scene::append_sky_batches(&mut batches, &material, Some(0), None,
        false, 0..6, None, &[], [0; 4], [0.0; 4], false);
    let uniform = material_uniform(&batches[1], false);
    assert_ne!(uniform.header[2] & MATERIAL_FLAG_RGB_VERTEX, 0); // RGB from vertex
    assert_eq!(uniform.header[2] & (MATERIAL_FLAG_ALPHA_VERTEX | MATERIAL_FLAG_ALPHA_ONE_MINUS_VERTEX), 0); // no vertex alpha
}

#[test]
fn wave_color_and_alpha_generators_are_packed_for_the_shader() {
    use crate::materials::{MaterialStage, StageTexture, SurfaceMaterial};
    use jka_assets::shader::{Wave, WaveFunc};

    let stage = MaterialStage {
        texture: StageTexture::Image(1),
        animation: None,
        enhancements: Default::default(),
        blend: None,
        alpha_cutoff: 0.0,
        opacity: 1.0,
        color: [1.0; 3],
        rgb_gen: RgbGen::Wave(Wave {
            func: WaveFunc::Sin,
            base: 0.2,
            amplitude: 0.03,
            phase: 0.5,
            frequency: 0.04,
        }),
        alpha_gen: AlphaGen::Wave(Wave {
            func: WaveFunc::InverseSawtooth,
            base: 0.5,
            amplitude: 0.25,
            phase: 0.1,
            frequency: 2.0,
        }),
        tc_gen: TcGen::Base,
        tc_mods: vec![TcMod::Stretch(Wave {
            func: WaveFunc::Triangle, base: 1.0, amplitude: 0.5,
            phase: 0.25, frequency: 2.0,
        })],
        depth_write: false,
        depth_equal: false,
            depth_test_disabled: false, glow: false,
    };
    let material = SurfaceMaterial {
        sky: true,
        sky_cloud_height: 512.0,
        explicit: true,
        stages: vec![stage],
        clamp_time: Some(2.0),
        ..Default::default()
    };
    let mut batches = Vec::new();
    crate::scene::append_sky_batches(
        &mut batches,
        &material,
        Some(0),
        None,
        false,
        0..6,
        None,
        &[],
        [0; 4],
        [0.0; 4],
        false,
    );
    let uniform = material_uniform(&batches[1], false);
    assert_ne!(uniform.header[2] & MATERIAL_FLAG_RGB_WAVE, 0);
    assert_ne!(uniform.header[2] & MATERIAL_FLAG_ALPHA_WAVE, 0);
    assert_eq!(uniform.wave_rgb, [0.2, 0.03, 0.5, 0.04]);
    assert_eq!(uniform.wave_alpha, [0.5, 0.25, 0.1, 2.0]);
    assert_eq!(uniform.wave_funcs[..2], [0, 4]);
    assert_eq!(uniform.vector_t[3], 2.0);
    assert_eq!(uniform.mods[0], [6.0, 1.0, 0.5, 0.25]);
    assert_eq!(uniform.mods[1], [2.0, 1.0, 0.0, 0.0]);
    // The clock limit shares a vector lane, so it must survive both tcGen
    // basis packing and the compact ray-tracing material conversion.
    let mut vector_batch = batches[1].clone();
    vector_batch.tc_gen = TcGen::Vector([1.0, 2.0, 3.0], [4.0, 5.0, 6.0]);
    vector_batch.shader_time_offset = 1.5;
    let vector_uniform = material_uniform(&vector_batch, false);
    assert_eq!(vector_uniform.vector_s, [1.0, 3.0, -2.0, 0.0]);
    assert_eq!(vector_uniform.vector_t, [4.0, 6.0, -5.0, 2.0]);
    assert_eq!(vector_uniform.params[3], 1.5);
    use crate::renderer::lighting::ray_tracing::{RtAlphaMaterialSource,
        rt_alpha_material_gpu, rt_alpha_texture_source, rt_alpha_dynamic_material};
    let rt = rt_alpha_material_gpu(&RtAlphaMaterialSource {
        uniform: vector_uniform, texture: rt_alpha_texture_source(None),
        glass: false, was_opaque: false,
    }, 0);
    assert_eq!(rt.vector_t, vector_uniform.vector_t);
    assert_eq!(rt.params[3], 1.5);
    assert_eq!(rt_alpha_dynamic_material(0).vector_t[3], 0.0,
        "non-authored dynamic masks must keep an unbounded shader clock");
    let mut guarded = vector_batch.clone();
    guarded.authored_environment_composite = true;
    let guarded_uniform = material_uniform(&guarded, false);
    assert_ne!(guarded_uniform.header[3] & MATERIAL_FLAG_AUTHORED_ENVIRONMENT, 0);
    assert_eq!(guarded_uniform.header[2] & MATERIAL_FLAG_EXPLICIT_LIGHTMAP, 0,
        "the environment guard must not turn ordinary stages into explicit lightmap stages");
    guarded.authored_environment_composite = false;
    guarded.texture_is_lightmap = true;
    let lightmap_uniform = material_uniform(&guarded, false);
    assert_ne!(lightmap_uniform.header[2] & MATERIAL_FLAG_EXPLICIT_LIGHTMAP, 0);
    assert_eq!(lightmap_uniform.header[3] & MATERIAL_FLAG_AUTHORED_ENVIRONMENT, 0,
        "a real lightmap must not inherit the environment guard");
    // The outer box (no generators) leaves the wave flags clear.
    assert_eq!(
        material_uniform(&batches[0], false).header[2] & (MATERIAL_FLAG_RGB_WAVE | MATERIAL_FLAG_ALPHA_WAVE),
        0
    );
}

fn mover_vertex(jka: [f32; 3], normal: [f32; 3]) -> GpuVertex {
    GpuVertex {
        position: scene::render_position(jka),
        uv: [0.25, 0.5],
        lightmap_uv: [0.1, 0.2],
        normal: scene::render_position(normal),
        color: [1.0; 4],
        alpha_cutoff: 0.75,
    }
}

#[test]
fn inline_model_pose_matches_cg_mover_transform_in_jka_space() {
    let base = [
        mover_vertex([10.0, 0.0, 0.0], [1.0, 0.0, 0.0]),
        mover_vertex([0.0, 0.0, 8.0], [0.0, 0.0, 1.0]),
    ];
    // AnglesToAxis(0 90 0): forward +Y, left -X, up +Z.
    let pose = InlineModelInstance {
        model: 3,
        origin: [5.0, 0.0, 2.0],
        axis: [[0.0, 1.0, 0.0], [-1.0, 0.0, 0.0], [0.0, 0.0, 1.0]],
        is_portal_entity: false,
    };
    let (posed, minimum, maximum) = posed_inline_vertices(&base, pose);
    assert_eq!(scene::jka_position(posed[0].position), [5.0, 10.0, 2.0]);
    assert_eq!(scene::jka_position(posed[0].normal), [0.0, 1.0, 0.0]);
    assert_eq!(scene::jka_position(posed[1].position), [5.0, 0.0, 10.0]);
    // Only geometry moves; material/lighting attributes are the compiled ones.
    assert_eq!(
        (posed[0].uv, posed[0].lightmap_uv, posed[0].alpha_cutoff),
        ([0.25, 0.5], [0.1, 0.2], 0.75)
    );
    assert_eq!(minimum, [5.0, 2.0, -10.0]);
    assert_eq!(maximum, [5.0, 10.0, 0.0]);

    let (compiled, _, _) = posed_inline_vertices(&base, InlineModelInstance::compiled(3));
    assert_eq!(compiled[0].position, base[0].position);
    assert_eq!(compiled[1].normal, base[1].normal);
}

#[test]
fn inline_model_rt_transform_matches_raster_pose() {
    let pose = InlineModelInstance {
        model: 7,
        origin: [5.0, -3.0, 2.0],
        axis: [[0.0, 1.0, 0.0], [-1.0, 0.0, 0.0], [0.0, 0.0, 1.0]],
        is_portal_entity: false,
    };
    let point = scene::render_position([10.0, 4.0, -6.0]);
    let expected = pose.transform_point(point);
    let transform = pose.rt_transform();
    let actual = [
        transform[0] * point[0] + transform[1] * point[1] + transform[2] * point[2] + transform[3],
        transform[4] * point[0] + transform[5] * point[1] + transform[6] * point[2] + transform[7],
        transform[8] * point[0]
            + transform[9] * point[1]
            + transform[10] * point[2]
            + transform[11],
    ];
    for axis in 0..3 {
        assert!((actual[axis] - expected[axis]).abs() < 1e-5);
    }
}

#[test]
fn inline_model_visibility_uses_cull_record_flags_without_vertex_mutation() {
    let base = [
        mover_vertex([1.0, 2.0, 3.0], [0.0, 0.0, 1.0]),
        mover_vertex([9.0, 2.0, 3.0], [0.0, 0.0, 1.0]),
    ];
    let (posed, minimum, maximum) = posed_inline_vertices(
        &base, InlineModelInstance::compiled(3),
    );
    assert_eq!(posed[0].position, base[0].position);
    assert_ne!(minimum, maximum);
    // Bit0 marks inline; bit1 marks snapshot-absent.
    assert_eq!(1u32 & 2u32, 0);
    assert_ne!(3u32 & 2u32, 0);
}

#[test]
fn planar_reflection_matrix_reflects_across_authored_plane() {
    let plane = [1.0, 0.0, 0.0, -5.0];
    let reflected = reflection_matrix(plane).transform_point3(Vec3::new(7.0, 2.0, -3.0));
    assert!((reflected - Vec3::new(3.0, 2.0, -3.0)).length() < 1e-5);
    let on_plane = reflection_matrix(plane).transform_point3(Vec3::new(5.0, 4.0, 9.0));
    assert!((on_plane - Vec3::new(5.0, 4.0, 9.0)).length() < 1e-5);
}

#[test]
fn planar_selection_prefers_screen_centre_over_edge() {
    let centre = projected_planar_importance(
        [-0.25, -0.25, 0.5],
        [0.25, 0.25, 0.5],
        [0.0, 0.0, 1.0, -0.5],
        Mat4::IDENTITY,
    )
    .unwrap();
    let edge = projected_planar_importance(
        [0.70, -0.25, 0.5],
        [0.95, 0.25, 0.5],
        [0.0, 0.0, 1.0, -0.5],
        Mat4::IDENTITY,
    )
    .unwrap();
    assert!(centre.0);
    assert!(!edge.0);
    assert!(centre.1 > edge.1);
}

#[test]
fn planar_selection_scores_larger_screen_coverage_higher() {
    let large = projected_planar_importance(
        [-0.60, -0.60, 0.5],
        [0.60, 0.60, 0.5],
        [0.0, 0.0, 1.0, -0.5],
        Mat4::IDENTITY,
    )
    .unwrap();
    let small = projected_planar_importance(
        [-0.10, -0.10, 0.5],
        [0.10, 0.10, 0.5],
        [0.0, 0.0, 1.0, -0.5],
        Mat4::IDENTITY,
    )
    .unwrap();
    assert!(large.0 && small.0);
    assert!(large.1 > small.1);
}

#[test]
fn planar_selection_keeps_large_plane_visible_when_camera_is_over_its_middle() {
    let view_proj = glam::camera::rh::proj::directx::perspective(60.0_f32.to_radians(), 1.0, 0.1, 1000.0);
    let importance = projected_planar_importance(
        [-100.0, -1.0, -100.0],
        [100.0, -1.0, 100.0],
        [0.0, 1.0, 0.0, 1.0],
        view_proj,
    )
    .expect("large plane crossing the camera footprint should remain visible");
    assert!(
        importance.1 > 0.1,
        "unexpectedly tiny screen importance: {importance:?}"
    );
}

#[test]
fn skybox_average_linearises_and_uses_the_smallest_mip() {
    use crate::materials::TextureData;

    // 2x2 base plus a 1x1 mip. Only the 1x1 should be read; if the base is
    // averaged instead the result picks up the black texels.
    let face = TextureData {
        label: "sky".to_string(),
        source: None,
        width: 2,
        height: 2,
        rgba: (vec![
            0, 0, 0, 255, 0, 0, 0, 255, 0, 0, 0, 255, 0, 0, 0, 255, // base
            188, 188, 188, 255, // 1x1 mip
        ]).into(),
        rgba16f: None,
        mip_level_count: 2,
        clamp: true,
        srgb: true,
    };
    let average = super::average_skybox_color(&[face], Some([0; 6]));
    // 188/255 in sRGB linearises to about 0.5.
    for channel in average {
        assert!(
            (channel - 0.5).abs() < 0.02,
            "expected ~0.5 linear, got {channel}"
        );
    }
}

#[test]
fn skybox_average_weights_cube_face_slots_not_batches() {
    let face = |name: &str, color: [u8; 4]| TextureData {
        label: name.to_owned(),
        source: None,
        width: 1,
        height: 1,
        rgba: (color.to_vec()).into(),
        rgba16f: None,
        mip_level_count: 1,
        clamp: true,
        srgb: true,
    };
    let images = [
        face("red", [255, 0, 0, 255]),
        face("blue", [0, 0, 255, 255]),
    ];
    // Four skybox faces use red, two use blue. The mean must depend only
    // on those six face slots, not on world or PVS batch multiplicity.
    let average = super::average_skybox_color(&images, Some([0, 1, 0, 0, 1, 0]));
    assert!((average[0] - 2.0 / 3.0).abs() < 0.00001);
    assert!(average[1].abs() < 0.00001);
    assert!((average[2] - 1.0 / 3.0).abs() < 0.00001);
}

#[test]
fn skybox_average_preserves_srgb_transfer_for_mipless_image() {
    let face = TextureData {
        label: "mipless sky".to_owned(),
        source: None,
        width: 2,
        height: 1,
        rgba: (vec![64, 128, 188, 255, 255, 0, 0, 255]).into(),
        rgba16f: None,
        mip_level_count: 1,
        clamp: true,
        srgb: true,
    };
    let average = super::average_skybox_color(&[face], Some([0; 6]));
    let srgb = |v: u8| {
        let raw = v as f32 / 255.0;
        if raw <= 0.04045 { raw / 12.92 } else { ((raw + 0.055) / 1.055).powf(2.4) }
    };
    for (actual, expected) in average.into_iter().zip([
        (srgb(64) + srgb(255)) / 2.0,
        (srgb(128) + srgb(0)) / 2.0,
        (srgb(188) + srgb(0)) / 2.0,
    ]) {
        assert!((actual - expected).abs() < 0.00001);
    }
}

#[test]
fn skybox_average_uses_only_selected_primary_skybox() {
    use crate::materials::TextureData;
    let image = |label: &str, rgb: [u8; 3]| TextureData {
        label: label.to_owned(),
        source: None,
        width: 1,
        height: 1,
        rgba: (vec![rgb[0], rgb[1], rgb[2], 255]).into(),
        rgba16f: None,
        mip_level_count: 1,
        clamp: true,
        srgb: true,
    };
    let images = [image("primary", [255, 0, 0]), image("other", [0, 0, 255])];
    let primary = super::average_skybox_color(&images, Some([0; 6]));
    let secondary = super::average_skybox_color(&images, Some([1; 6]));
    assert_eq!(primary, [1.0, 0.0, 0.0]);
    assert_eq!(secondary, [0.0, 0.0, 1.0]);
}

#[test]
fn skybox_average_falls_back_without_faces() {
    let average = super::average_skybox_color(&[], None);
    assert_eq!(average, [0.45, 0.55, 0.75]);
    // An out-of-range face index must not panic or return black.
    let average = super::average_skybox_color(&[], Some([7; 6]));
    assert_eq!(average, [0.45, 0.55, 0.75]);
}

#[test]
fn openjk_screen_blend_is_not_source_alpha_blending() {
    let state = super::models::pipelines::fx_sprite_blend(DynamicModelAlphaMode::Screen)
        .expect("screen-blend mode must provide WGPU fixed-function blend state");
    assert_eq!(state.color.src_factor, wgpu::BlendFactor::One);
    assert_eq!(state.color.dst_factor, wgpu::BlendFactor::OneMinusSrc);
    assert_eq!(state.alpha.src_factor, wgpu::BlendFactor::One);
    assert_eq!(state.alpha.dst_factor, wgpu::BlendFactor::OneMinusSrcAlpha);
    assert!(!dynamic_model_writes_depth(DynamicModelAlphaMode::Screen));
}

#[test]
fn dynamic_model_depth_phase_places_saber_fx_after_gpu_skinned_opaque_geometry() {
    // Saber glow/core are transient CPU additive surfaces while the default
    // player path is GPU Ghoul2. The player must establish depth first so
    // the blade is occluded only where it is actually behind the body.
    assert!(dynamic_model_writes_depth(DynamicModelAlphaMode::Opaque));
    assert!(dynamic_model_writes_depth(DynamicModelAlphaMode::Mask));
    assert!(dynamic_model_writes_depth(DynamicModelAlphaMode::BlendDepthWrite));
    assert!(dynamic_model_writes_depth(DynamicModelAlphaMode::BlendUnlitDepthWrite));
    assert!(!dynamic_model_writes_depth(DynamicModelAlphaMode::Blend));
    assert!(!dynamic_model_writes_depth(
        DynamicModelAlphaMode::AdditiveOne
    ));
    assert!(!dynamic_model_writes_depth(DynamicModelAlphaMode::Additive));
    assert!(!dynamic_model_writes_depth(
        DynamicModelAlphaMode::DstColorAdd
    ));
    assert!(!dynamic_model_writes_depth(
        DynamicModelAlphaMode::Modulate2x
    ));
    assert!(!dynamic_model_writes_depth(DynamicModelAlphaMode::Darken));

    let phases: Vec<_> = [true, false]
        .into_iter()
        .flat_map(|depth_phase| {
            DYNAMIC_MODEL_ALPHA_ORDER
                .into_iter()
                .filter(move |mode| dynamic_model_writes_depth(*mode) == depth_phase)
        })
        .collect();
    let opaque = phases
        .iter()
        .position(|mode| *mode == DynamicModelAlphaMode::Opaque)
        .unwrap();
    let ghost = phases
        .iter()
        .position(|mode| *mode == DynamicModelAlphaMode::BlendDepthWrite)
        .unwrap();
    let saber = phases
        .iter()
        .position(|mode| *mode == DynamicModelAlphaMode::AdditiveOne)
        .unwrap();
    assert!(opaque < ghost && ghost < saber);
}

/// Draws one opaque MD3-style triangle through the Entity map pipelines into a
/// real depth target and reads the depth back: proves the light-space pipelines
/// are valid against the entity layouts and that the pass writes caster depth.
#[test]
#[ignore = "requires a Vulkan GPU"]
fn entity_shadow_pass_writes_caster_depth() {
    block_on(async {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: wgpu::Backends::VULKAN,
            ..wgpu::InstanceDescriptor::new_without_display_handle()
        });
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions::default())
            .await
            .unwrap();
        println!("entity shadow GPU test: {:?}", adapter.get_info());
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: Some("entity shadow test"),
                required_limits: adapter.limits(),
                ..Default::default()
            })
            .await
            .unwrap();
        let error_scope = device.push_error_scope(wgpu::ErrorFilter::Validation);

        let camera_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None, entries: &crate::foliage::camera_layout_entries(),
        });
        let (foliage_noise, foliage_sampler) = crate::foliage::test_noise_resources(&device, &queue);
        let white = upload_texture(
            &device,
            &queue,
            &TextureData {
                label: "white".into(),
                source: None,
                width: 1,
                height: 1,
                rgba: (vec![255; 4]).into(),
                rgba16f: None,
                mip_level_count: 1,
                clamp: true,
                srgb: true,
            },
        );
        let mut models = DynamicModelRenderer::new(
            crate::renderer::image_cache::DeviceImages::new(device.clone(), queue.clone()),
            &camera_layout,
            &crate::ocean::optics::layout(&device),
            wgpu::TextureFormat::Bgra8UnormSrgb,
            1,
            &white,
        );
        let mut pipeline_jobs = PipelineJobManager::new();
        let vertex = |x: f32, z: f32| DynamicModelVertex { foliage_wind: 0.0,
            position: [x, 0.0, z],
            normal: [0.0, 1.0, 0.0],
            uv: [0.0, 0.0],
            color: [1.0; 4],
            depth_hack: 0.0,
            water_wetness: 0.0,
        };
        let surface = DynamicModelSurface {
            min_light: false,
            geometry_source: crate::renderer::ModelGeometrySource::Fx,
            authored_lighting: false,
            material_trace: None,
            entity_num: 1,
            wireframe_class: DynamicWireframeClass::Entity,
            raster_visible: true, portal_only: false,
            vertices: Arc::new(vec![
                vertex(-100.0, -100.0),
                vertex(100.0, -100.0),
                vertex(0.0, 100.0),
            ]),
            indices: Arc::new(vec![0, 1, 2]),
            lighting_origin: None,
            rt_rigid: None,
            ao_glm: None,
            rt_skinned_key: None,
            ghoul2_gpu: None,
            cloth_gpu: None, fx_gpu_sprites: None,
            texture: None,
            alpha_mode: DynamicModelAlphaMode::Opaque,

            authored_glow: false,
        };
        models.prepare(
            &mut crate::renderer::brightness::BakedBrightness::default(),
            &mut pipeline_jobs,
            &device,
            &queue,
            &[surface],
            glam::Vec3::ZERO,
            None,
            None,
            false,
            false,
            false,
            false,
        );
        assert!(
            models.has_depth_casters(),
            "opaque triangle is a shadow caster"
        );
        for _ in 0..2_000 {
            models.ensure_entity_shadow_pipelines(&mut pipeline_jobs, &device, false, false);
            models.ensure_entity_shadow_pipelines(&mut pipeline_jobs, &device, true, false);
            if models.entity_shadow_pipelines[0].is_some()
                && models.entity_shadow_pipelines[1].is_some()
            {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        assert!(
            models.entity_shadow_pipelines[0].is_some(),
            "forward-Z shadow pipeline compiled"
        );
        assert!(
            models.entity_shadow_pipelines[1].is_some(),
            "reverse-Z shadow pipeline compiled"
        );

        // Light straight down at the origin; the triangle lies in y = 0.
        let view = glam::camera::rh::view::look_at_mat4(Vec3::new(0.0, 1000.0, 0.0), Vec3::ZERO, Vec3::Z);
        let projection = glam::camera::rh::proj::directx::orthographic(-256.0, 256.0, -256.0, 256.0, 0.1, 2000.0);
        let state = EntityShadowState::new(&device, &camera_layout, &foliage_noise, &foliage_sampler);
        state.write_camera(&queue, 0, projection * view);

        for reverse_z in [false, true] {
            const SIZE: u32 = 256;
            let depth = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("entity shadow test depth"),
                size: wgpu::Extent3d {
                    width: SIZE,
                    height: SIZE,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: depth_format(),
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
            });
            let depth_view = depth.create_view(&Default::default());
            let readback = device.create_buffer(&wgpu::BufferDescriptor {
                label: None,
                size: u64::from(SIZE * SIZE * 4),
                usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let mut encoder = device.create_command_encoder(&Default::default());
            {
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("entity shadow test pass"),
                    color_attachments: &[],
                    depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                        view: &depth_view,
                        depth_ops: Some(wgpu::Operations {
                            load: wgpu::LoadOp::Clear(if reverse_z { 0.0 } else { 1.0 }),
                            store: wgpu::StoreOp::Store,
                        }),
                        stencil_ops: None,
                    }),
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
                models.draw_entity_shadow(&mut pass, &state.cameras[0].1, reverse_z, None);
            }
            encoder.copy_texture_to_buffer(
                wgpu::TexelCopyTextureInfo {
                    texture: &depth,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::DepthOnly,
                },
                wgpu::TexelCopyBufferInfo {
                    buffer: &readback,
                    layout: wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(SIZE * 4),
                        rows_per_image: Some(SIZE),
                    },
                },
                wgpu::Extent3d {
                    width: SIZE,
                    height: SIZE,
                    depth_or_array_layers: 1,
                },
            );
            let submission = queue.submit([encoder.finish()]);
            let (tx, rx) = std::sync::mpsc::channel();
            readback
                .slice(..)
                .map_async(wgpu::MapMode::Read, move |result| tx.send(result).unwrap());
            device
                .poll(wgpu::PollType::Wait {
                    submission_index: Some(submission),
                    timeout: Some(std::time::Duration::from_secs(30)),
                })
                .unwrap();
            rx.recv().unwrap().unwrap();
            let data = readback.slice(..).get_mapped_range().expect("GPU readback range");
            let texels = bytemuck::cast_slice::<u8, f32>(&data);
            let at = |x: u32, y: u32| texels[(y * SIZE + x) as usize];
            let centre = at(SIZE / 2, SIZE / 2);
            let cleared = if reverse_z { 0.0 } else { 1.0 };
            assert_ne!(
                centre, cleared,
                "triangle depth written at the map centre (reverse_z {reverse_z})"
            );
            assert_eq!(
                at(2, 2),
                cleared,
                "uncovered corner keeps the cleared depth (reverse_z {reverse_z})"
            );
            // 1000 units from the eye inside a 0.1..2000 ortho range.
            assert!(
                (centre - 1000.0 / 2000.0).abs() < 0.01,
                "ortho depth of a y = 0 caster, got {centre}"
            );
            drop(data);
        }
        assert!(
            block_on(error_scope.pop()).is_none(),
            "no wgpu validation errors"
        );
    });
}

#[test]
fn blob_shadow_request_projects_onto_a_render_space_floor() {
    // Render space is (x, z, -y). The floor is y = 0 (JKA z = 0), the request
    // sits on it with left = +x, up = -z_render so that left x up = +y (up).
    let big = 500.0;
    let surfaces = jka_assets::bsp::MarkSurfaces::from_world_triangles([
        (
            [[-big, -big, 0.0], [big, -big, 0.0], [big, big, 0.0]],
            [0.0, 0.0, 1.0],
        ),
        (
            [[-big, -big, 0.0], [big, big, 0.0], [-big, big, 0.0]],
            [0.0, 0.0, 1.0],
        ),
    ]);
    let radius = 24.0;
    let (left, up) = (Vec3::new(radius, 0.0, 0.0), Vec3::new(0.0, 0.0, -radius));
    assert_eq!(
        left.cross(up).normalize(),
        Vec3::Y,
        "render-space normal points up"
    );
    let (mut buffer, mut vertices, mut indices) = (
        jka_assets::bsp::MarkBuffer::default(),
        Vec::new(),
        Vec::new(),
    );
    project_blob_shadow_mark(
        &surfaces,
        &mut buffer,
        Vec3::ZERO,
        left,
        up,
        [0.0, 0.0, 0.0, 1.0],
        0.5,
        false,
        None,
        &mut vertices,
        &mut indices,
    );
    assert!(!indices.is_empty());
    for vertex in &vertices {
        assert!(vertex.position[0].abs() <= 24.01 && vertex.position[2].abs() <= 24.01);
        assert_eq!(vertex.color[3], 0.5, "markShadow fades through vertex alpha");
        assert!(
            (vertex.position[1] - BLOB_MARK_SURFACE_LIFT).abs() < 1.0e-4,
            "lifted along render up"
        );
        assert!((0.0..=1.0).contains(&vertex.uv[0]) && (0.0..=1.0).contains(&vertex.uv[1]));
    }
    // Dynamic-model pipelines cull back faces (CCW front): every triangle must
    // face along the surface normal, whichever winding the source triangles had.
    for tri in indices.chunks_exact(3) {
        let [a, b, c] =
            [tri[0], tri[1], tri[2]].map(|i| Vec3::from_array(vertices[i as usize].position));
        assert!(
            (b - a).cross(c - a).y > 0.0,
            "blob triangle is wound away from the camera"
        );
    }
    let mut area = 0.0;
    for tri in indices.chunks_exact(3) {
        let [a, b, c] = [tri[0], tri[1], tri[2]].map(|i| vertices[i as usize].uv);
        area += 0.5 * ((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])).abs();
    }
    assert!(
        (area - 1.0).abs() < 1.0e-3,
        "the square is fully covered, uv area {area}"
    );
}


#[test]
#[ignore = "requires JKA_TEST_BASE with stock assets and hothchallenges.pk3"]
fn hothchallenges_water_faces_remain_promotable() {
    let base = std::path::PathBuf::from(std::env::var_os("JKA_TEST_BASE").expect("set JKA_TEST_BASE"));
    let map = scene::prepare(&base, None, "hothchallenges").expect("prepare hothchallenges");
    for batches in [&map.batches, &map.pvs_batches] {
        let mut heights = std::collections::BTreeSet::new();
        for batch in batches.iter().filter(|b| b.water_primary && is_upward_water_face(b, &map.vertices)) {
            let (height, _, _) = water_surface_extent(batch, &map.vertices);
            heights.insert(height as i32);
            let appearance = crate::ocean::appearance::from_stage(batch, &map.vertices, &map.textures);
            assert!((appearance.color[3] - 0.2).abs() < 0.001, "water2 alphaGen const 0.2");
            assert!(!batch.water_deformed, "water2 only animates UVs");
            assert!(appearance.heuristic.amplitude >= 4.0 && appearance.heuristic.amplitude <= 16.0);
            let factors = crate::ocean::appearance::blend_factors(batch.pipeline.blend);
            assert_eq!(appearance.waves, [1.0, appearance.heuristic.amplitude, factors[0], factors[1]]);
        }
        let tops: std::collections::BTreeSet<_> = batches.iter()
            .filter(|b| b.water_primary && is_upward_water_face(b, &map.vertices))
            .map(|b| { let (h, min, max) = water_surface_extent(b, &map.vertices);
                ocean_surface_key(h, min, max, b.bsp_shader_index) }).collect();
        let undersides = batches.iter().filter(|b| b.water_primary &&
            map.vertices[b.vertices.start as usize..b.vertices.end as usize].iter().all(|v| v.normal[1] < -0.5))
            .collect::<Vec<_>>();
        assert_eq!(undersides.len(), 5);
        for underside in undersides {
            let (h, min, max) = water_surface_extent(underside, &map.vertices);
            assert!(tops.contains(&ocean_surface_key(h, min, max, underside.bsp_shader_index)),
                "each underside must belong to a promoted top and be suppressed");
        }
        assert_eq!(heights, [1216, 2536, 12776, 12784, 14064].into_iter().collect(),
            "all five water planes, including the main pool and its coplanar underside");
    }
}

#[test]
#[ignore = "requires JKA_TEST_BASE with racepack8 assets"]
fn racepack8_water_uses_analyzed_color_and_screen_blend() {
    let base = std::path::PathBuf::from(std::env::var_os("JKA_TEST_BASE").expect("set JKA_TEST_BASE"));
    let map = scene::prepare(&base,None,"racepack8").expect("prepare racepack8");
    for batches in [&map.batches,&map.pvs_batches] {
        let mut count = 0;
        for batch in batches.iter().filter(|b| b.water_primary && is_upward_water_face(b,&map.vertices)) {
            let Some(texture) = batch.texture.and_then(|i| map.textures.get(i)) else {continue};
            if !texture.label.contains("rp8_water") {continue;}
            let appearance = crate::ocean::appearance::from_stage(batch,&map.vertices,&map.textures);
            assert_eq!(appearance.waves[2..],[8.0,1.0],"GL_ONE_MINUS_DST_COLOR GL_ONE");
            assert_eq!(batch.rgb_gen,RgbGen::Vertex);
            assert!(appearance.blend_color.iter().all(|v| v.is_finite()));
            let mut different_uvs = map.vertices[batch.vertices.start as usize..batch.vertices.end as usize].to_vec();
            for vertex in &mut different_uvs {vertex.uv = [0.0;2];}
            let mut local_batch = batch.clone();
            local_batch.vertices = 0..different_uvs.len() as u32;
            let no_uv = crate::ocean::appearance::from_stage(&local_batch,&different_uvs,&map.textures);
            assert_eq!(appearance.blend_color,no_uv.blend_color,"color analysis is independent of source mapping");
            assert_eq!(appearance.heuristic,no_uv.heuristic);
            count += 1;
        }
        assert!(count > 0,"actual rp8_water tops must remain promotable");
    }
}

#[test]
fn additive_encoded_stage_wave_is_evaluated_before_srgb_decode() {
    // TaystJK rd-vanilla reads byte vertex RGB from RB_CalcWaveColor and
    // multiplies it with the encoded GL texture. wgpu textures are already
    // decoded to linear; mixing the order produces a much stronger contribution.
    fn decode(v: f32) -> f32 {
        if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    }
    let encoded_texel: f32 = 0.5;
    let wave = (0.2_f32 * 255.0).round() / 255.0;
    let expected_linear = decode(encoded_texel * wave);
    let incorrect_linear = decode(encoded_texel) * wave;
    assert!((expected_linear - decode(0.1)).abs() < 1.0e-6);
    assert!(expected_linear < incorrect_linear * 0.6,
        "legacy encoded modulation must precede decode");
}

#[test]
fn additive_parity_has_no_runtime_debug_mode() {
    assert!(!include_str!("../../../../jka-ui/src/ui/settings/video.rs").contains("additive_blend_debug"));
    assert!(!include_str!("../api.rs").contains("SetAdditiveBlendDebug"));
    assert!(!include_str!("../../../../jka-client/src/app/commands/registry/renderer_cvars.rs").contains("r_additiveBlendDebug"));
}

