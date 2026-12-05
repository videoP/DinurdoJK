// WP04 translated source fragment: DinurdoJK-ninja/src/river_material_lw3.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.

















float3 ninja_flatten_normal(float3 n, float flatness) {
    return lerp(n, float3(0.0, 0.0, 1.0), flatness);
}




float3 ninja_blend_angle_corrected(float3 base, float3 additional) {
    let b = float3(base.xy, base.z + 1.0);
    let a = float3(-additional.xy, additional.z);
    return normalize(b * dot(b, a) - b.z * a);
}




NinjaRiverFlowResolved ninja_large_white_3_resolved() {
    return NinjaRiverFlowResolved(1.0, false, 1.0, 1.0, 0.5, 1.0, 0.5, 0.0, float3(0.0), false);
}






RiverNinjaSurface ninja_river_shade(float2 uv, float3 world, float3 eye, float pixel_depth, float time, float two_sided_sign) {
    let vd = wp_sample(ninja_vd, ninja_clamp, uv);
    let pd = wp_sample(ninja_pd, ninja_clamp, uv);
    
    let sim = ninja_river_sim_channels(vd, pd, 0.0);
    let p = ninja_river_large_white_3_flow();
    let r = ninja_large_white_3_resolved();
    
    let phases = ninja_river_flow_phases(ninja_river_flow_base_uv(world.xy, time, p, r), time,
        sim.velocity, sim.density, p, r);
    let raw = ninja_river_flow_raw(ninja_flow_map, ninja_wrap, phases);
    
    let flow = ninja_river_large_white_flow(raw, sim.density, 0.0, p, r);
    
    
    let sim_normal = ninja_river_height_normal(ninja_pd, ninja_clamp, uv, 0.005, -8.0,
        float4(0.0, 1.0, 0.0, 0.0));
    
    
    let terms = ninja_river_normal_terms(sim_normal, float3(0.0), flow, sim.velocity, p, 2.0);
    
    
    let normal = ninja_blend_angle_corrected(ninja_flatten_normal(terms.combined, terms.flatten_amount),
        terms.additional);
    let c = ninja_river_large_white_3_color();
    
    
    let nearest = wp_sample(ninja_distance, ninja_clamp, uv).r;
    let wet_foam = ninja_river_wetmap_foam(sim.wetmap, raw.b, 1.0, nearest, c.foam_color,
        c.foam_detail_pow, c.foam_detail_mult);
    
    let camera_distance = distance(world, eye);
    let color = ninja_river_large_white_color(sim, flow, c, authored.ninja_albedo.rgb, camera_distance,
        true, true, select(river_view.ninja_debug.x == 1u, 0.0, wet_foam), 1.0);
    let rp = ninja_river_large_white_3_roughness();
    let rough_r = wp_sample(ninja_roughness_map, ninja_wrap, ninja_river_roughness_uv(world.xy, rp)).r;
    
    let roughness = ninja_river_large_white_roughness(sim.density, flow.masked.b, normal.x, rough_r,
        pixel_depth, two_sided_sign, 0.0, rp);
    
    
    let proximity = 10.0 / max(nearest, 10.0);
    let meniscus = saturate(pixel_depth / 100.0); 
    let distance_coverage = select(river_view.ninja_debug.x == 2u, 1.0, 1.0 - proximity * proximity);
    let opacity = sqrt(saturate(flow.combined_density * 0.5))
        * distance_coverage * meniscus;
    
    
    
    
    
    let wake = ninja_dense_wake_coverage_from_raw(sim, raw) * distance_coverage * meniscus;
    let combined = ninja_dense_wake_over(saturate(color * authored.ninja_foam_color.rgb), opacity, wake, saturate(authored.ninja_foam_color.rgb));
    let foam_roughness = lerp(saturate(roughness), max(saturate(roughness), 0.3), wake);
    return RiverNinjaSurface(1.0, normal, combined.rgb,
        foam_roughness, combined.a, 0.5,
        ninja_lw3_refraction_ior(flow.combined_density, normal, camera_distance));
}

static const float NINJA_LW3_REFRACTION_NULL = 1.005;




float ninja_lw3_refraction_ior(float density, float3 normal, float camera_distance) {
    let fade = 1.0 - saturate((camera_distance - 5000.0) / 10000.0);
    let normal_product = normal.x * normal.y;
    let normal_power = select(normal_product > 2.980233e-8, pow(max(normal_product, 0.0), 0.25), 0.0);
    
    
    
    let source = (density - 0.13 * normal_power) * fade;
    return NINJA_LW3_REFRACTION_NULL + source * (-0.2 * fade);
}


float3 ninja_caustics_volume(float2 uv, float phase) {
    return wp_sample_level(ninja_caustics, ninja_wrap, float3(uv, phase), 0.0).rgb;
}

static const float NINJA_LW3_BEHIND_WATER_SCALE = 1.2;





RiverSlwCoefficients ninja_river_volume_coefficients(float3 color_scale) {
    let scale = select(any(color_scale > float3(0.0)), color_scale, float3(NINJA_LW3_BEHIND_WATER_SCALE));
    return RiverSlwCoefficients(
        float3(0.0025),
        0.01 * float3(0.369231, 0.404353, 1.0),
        0.0,
        scale,
    );
}



float3 ninja_river_color_scale(float2 uv, float3 world, float3 eye, float2 extent, float pixel_depth, float scene_depth, float time) {
    let base_scale = float3(NINJA_LW3_BEHIND_WATER_SCALE); 
    let to_eye = eye - world;
    let eye_distance = length(to_eye);
    let fade = 1.0 - saturate((eye_distance - 3000.0) / 2000.0);
    let gap = scene_depth - pixel_depth;
    if (fade <= 0.0 || gap <= 0.0 || eye_distance <= 0.0) {
        return base_scale;
    }

    
    let offset = -(to_eye.xy / eye_distance) * gap;
    let bed_xy = world.xy + offset;
    let sim_refraction = river_ninja.refraction_ior - NINJA_LW3_REFRACTION_NULL;
    let divergence_uv = uv + offset / extent + float2(0.35 * sim_refraction);
    let caustics_divergence = wp_sample_level(ninja_pd, ninja_clamp, divergence_uv, 0.0).g;

    
    
    let base_uv = bed_xy * 0.0034 + float2(0.35 * caustics_divergence);
    let velocity = clamp(wp_sample_level(ninja_vd, ninja_clamp, uv, 0.0).rg,
        float2(-3.0), float2(3.0));
    let phase0 = frac(time * 1.5);
    let phase1 = frac(time * 1.5 + 0.5);
    let uv0 = (base_uv - velocity * (phase0 - 0.5) + float2(1.0)) * 0.5;
    let uv1 = (base_uv - velocity * (phase1 - 0.5) + float2(1.0)) * 0.5;
    let volume_time = time * 1.2;
    let volume = lerp(ninja_caustics_volume(uv0, volume_time), ninja_caustics_volume(uv1, volume_time), abs((phase0 - 0.5) * 2.0));
    let shallows = saturate(gap * (1.0 - pow(0.5, 0.01)));
    return base_scale + max(float3(0.0), (volume * 8.0 + float3(20.0 * caustics_divergence)) * shallows) * fade;
}


