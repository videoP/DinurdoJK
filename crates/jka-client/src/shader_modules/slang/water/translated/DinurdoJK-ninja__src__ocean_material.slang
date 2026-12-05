// WP04 translated source fragment: DinurdoJK-ninja/src/ocean_material.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.




struct NinjaOceanMaterial {
    float3 base_color;
    float3 emissive;
    float3 normal;
    float roughness;
    float opacity;
    float specular;
    float refraction;
};struct NinjaOceanVolume {
    float3 scattering;
    float3 absorption;
    float phase;
    float3 color_scale;
};struct NinjaOceanClassDefaults {
    float add_2_const_b;
    float divide_10_const_a;
    float subtract_9_const_a;
};float2 ninja_ocean_tile_uv1(float2 world_xy_cm, float time) {
    return world_xy_cm * 0.0001 * 8.0 + float2(0.08, 0.04) * time;
}
float2 ninja_ocean_tile_uv2(float2 world_xy_cm, float time) {
    return world_xy_cm * 0.0001 * 0.5 + float2(0.02) * time;
}

float ninja_ocean_tile_density(float r1, float r2) {
    return pow(r1 + 0.65 * pow(r2, 5.0), 0.3) * 0.25;
}



float3 ninja_ocean_wpo_cm(Texture2D<float4> pd, Texture2D<float4> tile1, Texture2D<float4> tile2, SamplerState clamp_sampler, SamplerState wrap_sampler, float2 uv, float3 world_cm, float3 eye_cm, float3 vertex_normal, float time, float sim_share) {
    let pressure = wp_sample_level(pd, clamp_sampler, uv, 0.0).r * sim_share;
    let r1 = wp_sample_level(tile1, wrap_sampler, ninja_ocean_tile_uv1(world_cm.xy, time), 0.0).r;
    let r2 = wp_sample_level(tile2, wrap_sampler, ninja_ocean_tile_uv2(world_cm.xy, time), 0.0).r;
    let td = ninja_ocean_tile_density(r1, r2);
    let fade = 1.0 - saturate((distance(world_cm, eye_cm) - 4000.0) / 9000.0);
    
    let a = clamp(vertex_normal * (20.0 * pressure), float3(-250.0), float3(250.0));
    let b = clamp(vertex_normal * (50.0 * td - 100.0), float3(-100.0), float3(100.0));
    return (a * fade + b * fade) * vertex_normal;
}




NinjaOceanMaterial ninja_ocean_shade(Texture2D<float4> vd, Texture2D<float4> pd, Texture2D<float4> flow_map, Texture2D<float4> roughness_map, Texture2D<float4> tile1, Texture2D<float4> tile2, SamplerState clamp_sampler, SamplerState wrap_sampler, float2 uv, float3 world_cm, float pixel_depth_cm, float time, float two_sided_sign, float3x3 world_to_tangent, NinjaOceanClassDefaults defaults, float sim_share) {
    let vd_raw = wp_sample(vd, clamp_sampler, uv);
    let v = vd_raw * sim_share;
    let uv1 = ninja_ocean_tile_uv1(world_cm.xy, time);
    let uv2 = ninja_ocean_tile_uv2(world_cm.xy, time);
    let td = ninja_ocean_tile_density(wp_sample(tile1, wrap_sampler, uv1).r,
        wp_sample(tile2, wrap_sampler, uv2).r);
    let density = min(v.b + td, 1.0);
    
    let strength = 0.5 * (defaults.add_2_const_b - td);
    let tiling = 10.0 - round(saturate(td * 8.0)) * 2.0;
    let p = NinjaRiverFlowParams(strength, 0.1, tiling, float2(1.0),
        float2(0.006, -0.006), 10.0, -0.5, 1.0, 1.0, 40.0, 5.0, 0.25, 0.4);
    let r = NinjaRiverFlowResolved(1.0, true, 1.0, 1.0, 0.5, 1.0, 0.5, 0.0,
        float3(0.112516, 0.116035, 0.119792), false);
    let phases = ninja_river_flow_phases(ninja_river_flow_base_uv(world_cm.xy, time, p, r),
        time, v.rg, density, p, r);
    let raw = ninja_river_flow_raw(flow_map, wrap_sampler, phases);
    let flow = ninja_river_large_white_flow(raw, v.b, td, p, r);
    let raw_color = lerp(float3(0.050185, 0.052083, 0.048285), float3(1.477918, 1.751050, 2.0), flow.masked.b + pow(density, 5.0) * 0.1);
    
    let g = ninja_river_height_normal(pd, clamp_sampler, uv, 0.004, -10.0,
        float4(0.0, 1.0, 0.0, 0.0));
    let gain = defaults.divide_10_const_a / max(defaults.subtract_9_const_a - 0.25, 0.5);
    let sim = float3(g.xy * gain * sim_share, lerp(1.0, g.z * 0.5 + 1.0, sim_share));
    let n1 = ninja_river_height_normal(tile1, wrap_sampler, uv1, 0.001, 30.0, float4(1.0, 0.0, 0.0, 0.0));
    let n2 = ninja_river_height_normal(tile2, wrap_sampler, uv2, 0.001, 30.0, float4(1.0, 0.0, 0.0, 0.0));
    let tile_normal = (n1 + 0.65 * n2) * pow(v.b, 0.05);
    
    let graph_normal = mul(ninja_river_normal_terms(sim, tile_normal, flow, v.rg, p, 2.0), world_to_tangent).combined
        * two_sided_sign;
    let rough_tex = wp_sample(roughness_map, wrap_sampler, world_cm.xy * 0.0001 * 0.25).r;
    let rough_map = min(max(graph_normal.x, rough_tex), 0.15) * saturate(pixel_depth_cm * (0.01 / 100.0));
    let roughness = saturate(min(two_sided_sign, max(v.b * 0.0,
        min(flow.masked.b * 100.0, 0.1) + max((1.0 - td) * 0.0, 0.05 + rough_map))));
    let opacity = pow(min(density * 0.65, 1.0), 2.0);
    
    
    
    let wake_sim = ninja_river_sim_channels(vd_raw, wp_sample(pd, clamp_sampler, uv), 0.0);
    let wake = ninja_dense_wake_coverage_from_raw(wake_sim, raw) * sim_share;
    let combined = ninja_dense_wake_over(saturate(raw_color), opacity, wake, float3(1.0));
    return NinjaOceanMaterial(combined.rgb, raw_color * 0.01, graph_normal,
        lerp(roughness, max(roughness, 0.3), wake), combined.a, 0.5, 1.0);
}

NinjaOceanVolume ninja_ocean_volume() {
    return NinjaOceanVolume(float3(0.001), 0.01 * float3(1.0, 0.119792, 0.128113),
        0.0, float3(1.0));
}


