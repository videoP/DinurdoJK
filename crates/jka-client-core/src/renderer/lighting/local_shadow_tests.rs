use super::*;
use crate::renderer::*;
use glam::Vec3Swizzles;
use jka_movement::TraceWorld;

#[test]
#[ignore = "diagnostic: existing retail map, no window, no bake or disk cache"]
fn reported_ffa3_ground_materials_and_shadow_weights() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/release/base");
    let mut map = scene::prepare(&root, None, "mp/ffa3").unwrap();
    let mut opaque = Vec::new();
    for batch in &map.batches {
        if batch.pipeline.class != DrawClass::Opaque
            || batch.pipeline.depth_equal
            || batch.alpha_cutoff != 0.0
        {
            continue;
        }
        for v in
            map.vertices[batch.vertices.start as usize..batch.vertices.end as usize].chunks_exact(3)
        {
            opaque.push(StaticAoRenderTriangle {
                positions: [v[0].position, v[1].position, v[2].position],
            });
        }
    }
    let bvh = StaticAoBvh::build(Arc::new(opaque)).unwrap();
    for (eye, yaw, pitch) in [
        ([1707.0, 1067.0, 77.0], 178.0f32, 12.0f32),
        ([1632.0, 894.0, 35.0], 182.0, 49.0),
        ([1144.0, 1690.0, 337.0], 344.0, 40.0),
    ] {
        let (sy, cy) = yaw.to_radians().sin_cos();
        let (sp, cp) = pitch.to_radians().sin_cos();
        let actor = Vec3::from_array(scene::render_position(eye))
            + Vec3::from_array(scene::render_position([cp * cy, cp * sy, -sp])) * 85.0
            - Vec3::Y * 53.0;
        let ground = map
            .collision
            .as_mut()
            .unwrap()
            .trace(jka_movement::TraceQuery {
                start: scene::jka_position((actor + Vec3::Y * 32.0).to_array()),
                end: scene::jka_position((actor - Vec3::Y * 512.0).to_array()),
                mins: [0.0; 3],
                maxs: [0.0; 3],
                pass_entity: 0,
                mask: 1,
            });
        assert!(ground.fraction < 1.0, "ground near {eye:?}");
        let p = Vec3::from_array(scene::render_position(ground.end));
        let n = Vec3::from_array(scene::render_position(ground.normal));
        println!(
            "VIEW {eye:?}: approximate actor {:?}, ground {:?}, normal {:?}",
            scene::jka_position(actor.to_array()),
            ground.end,
            ground.normal
        );
        let mut names = std::collections::BTreeSet::new();
        for batch in &map.batches {
            let touches = map.vertices[batch.vertices.start as usize..batch.vertices.end as usize]
                .chunks_exact(3)
                .any(|v| {
                    let a = Vec3::from_array(v[0].position);
                    let b = Vec3::from_array(v[1].position);
                    let c = Vec3::from_array(v[2].position);
                    let u = (b - a).xz();
                    let w = (c - a).xz();
                    let d = (p - a).xz();
                    let det = u.perp_dot(w);
                    if det.abs() < 0.001 {
                        return false;
                    }
                    let x = d.perp_dot(w) / det;
                    let y = u.perp_dot(d) / det;
                    x >= -0.001
                        && y >= -0.001
                        && x + y <= 1.001
                        && (a.y + x * (b.y - a.y) + y * (c.y - a.y) - p.y).abs() < 4.0
                });
            if !touches {
                continue;
            }
            let name = map
                .material_debug
                .entries
                .get(batch.material_debug_index as usize)
                .map_or("?", |e| e.name.as_str());
            let uniform = material_uniform(batch, false);
            names.insert(format!("{name}: class={:?}, blend={:?}, tcgen={}, flags={:#x}, explicitLM={}, implicitLM={}, texture={}",batch.pipeline.class,batch.pipeline.blend,uniform.header[0],uniform.header[2],batch.texture_is_lightmap,batch.modulate_lightmap,batch.texture.and_then(|i|map.textures.get(i)).map_or("$lightmap/white",|t|t.label.as_str())));
        }
        assert!(!names.is_empty(), "rendered ground identified");
        for name in names {
            println!("  RECEIVER {name}");
        }
        let mut lamps: Vec<_> = map
            .static_bake_lights
            .iter()
            .copied()
            .filter(|l| {
                super::super::lightmap_local::source_enabled(l, super::super::lightmap_local::ALL)
                    && inferred_lamp_in_player_pvs(map.visibility.as_ref(), *l, actor)
            })
            .map(|l| (local_shadow_importance(l, actor, false), l))
            .filter(|(s, _)| *s > 0.0)
            .collect();
        lamps.sort_by(|a, b| b.0.total_cmp(&a.0));
        lamps.truncate(4);
        let mut total = 0.0;
        let mut visible = 0.0;
        for (_, l) in lamps {
            let d = Vec3::from_array(l.position) - p;
            let d2 = d.length_squared();
            let to = d.normalize_or_zero();
            let e = Vec3::from_array(l.emitter_normal);
            let cosine = e.normalize_or_zero().dot(-to);
            let emission = if e.length_squared() < 1e-6 {
                1.0
            } else if l.emitter_two_sided {
                cosine.abs()
            } else {
                cosine.max(0.0)
            };
            let window = (1.0 - d2 / l.radius.powi(2)).max(0.0);
            let weight =
                l.shadow_power * n.dot(to).max(0.0) * emission * window * window / (d2 + 256.0);
            let clear = bvh
                .trace(p + n * 1.0, to, (d.length() - 8.0).max(0.0))
                .is_none();
            total += weight;
            if clear {
                visible += weight;
            }
            println!(
                "  LAMP {:?}: weight={weight:.6}, opaque_only_LOS={clear}",
                scene::jka_position(l.position)
            );
        }
        println!("  total={total:.6}, visible={visible:.6}, old_all-lamps-blocked darkening={:.3} (opaque LOS diagnostic excludes cutouts)",0.65*visible/(total+(total*0.25).max(0.02)));
    }
}

#[test]
#[ignore = "requires existing retail assets; no window or lightmap bake"]
fn original_lamp_shadow_sources_cover_reported_ffa3_positions() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/release/base");
    let map = scene::prepare(&root, None, "mp/ffa3").unwrap();
    for (eye, yaw, pitch) in [
        ([1707.0, 1067.0, 77.0], 178.0f32, 12.0f32),
        ([1632.0, 894.0, 35.0], 182.0, 49.0),
        ([1144.0, 1690.0, 337.0], 344.0, 40.0),
    ] {
        let (sy, cy) = yaw.to_radians().sin_cos();
        let (sp, cp) = pitch.to_radians().sin_cos();
        // Reverse the ordinary 85-unit third-person camera offset to rank at
        // the actor, not at a camera that can be in another lamp's influence.
        let actor = Vec3::from_array(scene::render_position(eye))
            + Vec3::from_array(scene::render_position([cp * cy, cp * sy, -sp])) * 85.0
            - Vec3::Y * 53.0;
        let mut ranked: Vec<_> = map
            .static_bake_lights
            .iter()
            .copied()
            .filter(|light| {
                super::super::lightmap_local::source_enabled(
                    light,
                    super::super::lightmap_local::ALL,
                ) && inferred_lamp_in_player_pvs(map.visibility.as_ref(), *light, actor)
            })
            .map(|light| (local_shadow_importance(light, actor, false), light))
            .filter(|(score, _)| *score > 0.0)
            .collect();
        ranked.sort_by(|a, b| b.0.total_cmp(&a.0));
        ranked.truncate(4);
        assert!(!ranked.is_empty(), "no inferred shadow source at {eye:?}");
        println!(
            "view {eye:?}, actor {:?}",
            scene::jka_position(actor.to_array())
        );
        for (score, light) in &ranked {
            println!(
                "  lamp {:?}, distance {:.1}, score {:.3}, power {:.1}, mask {}",
                scene::jka_position(light.position),
                actor.distance(Vec3::from_array(light.position)),
                score,
                light.shadow_power,
                light.shader_promotion_mask
            );
        }
        assert!(
            ranked[0].1.shadow_power > 0.0,
            "rank uses actual fixture power"
        );
        assert!(
            actor.distance(Vec3::from_array(ranked[0].1.position)) < ranked[0].1.radius,
            "strongest lamp reaches actor"
        );
    }
}

#[test]
fn cubemap_projection_agrees_with_cube_lookup_off_axis_on_every_face() {
    let matrices = local_shadow_face_matrices(Vec3::ZERO, 512.0);
    let probes = [
        Vec3::new(64.0, -24.0, 16.0),
        Vec3::new(-64.0, -24.0, -16.0),
        Vec3::new(16.0, 64.0, -24.0),
        Vec3::new(-16.0, -64.0, 24.0),
        Vec3::new(16.0, -24.0, 64.0),
        Vec3::new(-16.0, 24.0, -64.0),
    ];
    for (face, p) in probes.into_iter().enumerate() {
        let a = p.abs();
        // Cube-map face coordinates, including V, in texture coordinates.
        let (s, t, major) = match face {
            0 => (-p.z, -p.y, a.x),
            1 => (p.z, -p.y, a.x),
            2 => (p.x, p.z, a.y),
            3 => (p.x, -p.z, a.y),
            4 => (p.x, -p.y, a.z),
            _ => (-p.x, -p.y, a.z),
        };
        let ndc = matrices[face].project_point3(p);
        let actual = glam::Vec2::new(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5);
        let expected = glam::Vec2::new(s / major, t / major) * 0.5 + glam::Vec2::splat(0.5);
        assert!(
            actual.distance(expected) < 1e-5,
            "face {face}: captured {actual:?}, lookup {expected:?}"
        );
    }
}

#[test]
fn shadow_ab_octant_bounds_are_conservative() {
    use super::moving_caster_octants;
    let lamp = [0.0, 0.0, 0.0];
    assert_eq!(
        moving_caster_octants([-20.0, -20.0, -20.0], [20.0, 20.0, 20.0], lamp, 64.0),
        255
    );
    assert_eq!(
        moving_caster_octants([20.0, 20.0, 20.0], [40.0, 40.0, 40.0], lamp, 64.0),
        128
    );
    assert_eq!(
        moving_caster_octants([-40.0, -40.0, -40.0], [-20.0, -20.0, -20.0], lamp, 64.0),
        1
    );
    // Model crossing +X/-X must not be culled from either side.
    let mask = moving_caster_octants([-2.0, 20.0, 20.0], [2.0, 40.0, 40.0], lamp, 64.0);
    assert_eq!(mask & 0b1100_0000, 0b1100_0000);
}

fn test_shadow_lamp(position: [f32; 3], normal: [f32; 3], source: u32) -> scene::DynamicLight {
    scene::DynamicLight {
        position, color: [1.0; 3], radius: 300.0, intensity: 1.0,
        shadow_power: 200.0, falloff: scene::DynamicLightFalloff::Smooth,
        surface_lighting: true, emitter_normal: normal, emitter_two_sided: false,
        angle_attenuation: true, angle_scale: 0.0, extra_distance: 0.0,
        shader_promotion_mask: source,
    }
}

#[test]
fn shadow_sources_combine_across_all_six_classes_without_losing_toggle_independence() {
    use super::super::lightmap_local as classes;
    let types = [classes::AUTHORED, crate::materials::SHADER_LIGHT_GLOW,
        crate::materials::SHADER_LIGHT_ADDITIVE,
        crate::materials::SHADER_LIGHT_EMISSIVE_COMPANION,
        classes::FX, classes::FLARES];
    let lights: Vec<_> = types.iter().enumerate().map(|(i, class)| {
        test_shadow_lamp([i as f32 * 2.0, 0.0, 0.0],
            if *class == classes::AUTHORED { [0.0, 1.0, 0.0] } else { [0.0; 3] },
            if *class == classes::AUTHORED {0} else {*class})
    }).collect();
    let groups=static_lamp_shadow_groups(&lights);
    assert!(groups.iter().all(|g|*g==groups[0]));
    for (i, kind) in types.iter().copied().enumerate() {
        let enabled: Vec<_> = lights.iter().enumerate()
            .filter(|(_,l)| classes::shadow_source_enabled(l,kind))
            .map(|(j,_)|(j,10.0)).collect();
        let baked_indices = vec![true; lights.len()];
        assert_eq!(combine_lamp_shadow_candidates(
            &lights,&groups,&baked_indices,kind,&enabled),vec![i],
            "source {kind} must still work independently");
    }
    let baked_indices=vec![true;lights.len()];
    assert_eq!(combine_lamp_shadow_candidates(&lights,&groups,&baked_indices,
        classes::ALL,&(0..6).map(|i|(i,10.0+i as f32)).collect::<Vec<_>>()),vec![0],
        "the authored fixture wins without combining intensities");
}

#[test]
fn lamp_combining_rejects_distinct_and_opposing_wall_fixtures() {
    use super::super::lightmap_local as classes;
    let lights = [
        test_shadow_lamp([0.0, 0.0, 0.0],[0.0, 1.0, 0.0],0),
        test_shadow_lamp([0.0, 0.0, 16.0],[0.0,-1.0, 0.0],classes::FX),
        test_shadow_lamp([0.0, 0.0, 32.0],[0.0, 1.0, 0.0],classes::FLARES),
        test_shadow_lamp([0.0, 0.0, 64.0],[0.0, 1.0, 0.0],classes::FLARES),
    ];
    let groups=static_lamp_shadow_groups(&lights);
    assert_ne!(groups[0],groups[1],"back-to-back normals never combine");
    assert_eq!(groups[0],groups[2],"fixtures within 32 can combine");
    assert_ne!(groups[0],groups[3],"adjacent 32-unit hops must not chain");
}

#[test]
fn authored_lamps_do_not_merge_with_points_behind_the_face() {
    use super::super::lightmap_local as classes;
    let lights=[
        test_shadow_lamp([0.0,0.0,0.0],[0.0,1.0,0.0],0),
        test_shadow_lamp([0.0,-24.0,0.0],[0.0;3],classes::FLARES),
        test_shadow_lamp([0.0,10.0,0.0],[0.0;3],classes::FX),
    ];
    let groups=static_lamp_shadow_groups(&lights);
    assert_ne!(groups[0],groups[1]);
    assert_eq!(groups[0],groups[2]);
}
