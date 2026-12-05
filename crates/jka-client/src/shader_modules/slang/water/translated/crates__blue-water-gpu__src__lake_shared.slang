// WP04 translated source fragment: crates/blue-water-gpu/src/lake_shared.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.




[[vk::binding(14, 1)]] Texture2D<float4> lake_fallback_normal : register(t14, space1);
[[vk::binding(15, 1)]] Texture2DArray<float4> lake_wake_atlas : register(t15, space1);
[[vk::binding(17, 1)]] Texture2D<float4> lake_submerged_scene : register(t17, space1);
[[vk::binding(18, 1)]] Texture2D<float4> lake_submerged_depth : register(t18, space1);


struct JkaNinjaLakeWake {
    float4 window;
    float4 params;
};[[vk::binding(23, 1)]] Texture2D<float4> jka_ninja_lake_vd : register(t23, space1);
[[vk::binding(24, 1)]] Texture2D<float4> jka_ninja_lake_pd : register(t24, space1);
[[vk::binding(25, 1)]] Texture2D<float4> jka_ninja_lake_flow : register(t25, space1);
[[vk::binding(26, 1)]] ConstantBuffer<JkaNinjaLakeWake> jka_ninja_lake : register(b26, space1);
[[vk::binding(27, 1)]] Texture3D<float4> jka_ninja_caustics : register(t27, space1);




float3 jka_lake_ninja_caustics(float3 bed, float3 surface, float2 gx, float2 gy) {
    let bed_cm = float2(bed.x, -bed.z) * 100.0;
    let uv = (bed_cm - jka_ninja_lake.window.xy) * jka_ninja_lake.window.z + float2(0.5);
    let sim_on = jka_ninja_lake.window.w > 0.5 && all(uv > float2(0.0)) && all(uv < float2(1.0));
    return ninja_lake_caustics(jka_ninja_caustics, jka_lake_repeat, jka_ninja_lake_vd, jka_ninja_lake_pd,
        mask_sampler, uv, sim_on, bed_cm, distance(bed, surface) * 100.0,
        distance(camera.position, surface) * 100.0, camera.time, gx * 100.0, gy * 100.0);
}




[[vk::binding(28, 1)]] Texture2D<float4> jka_wake_foam : register(t28, space1);
float jka_lake_host_foam(float2 world) {
    if (jka_ninja_lake.window.w < 0.5) { return 0.0; }
    let cm = float2(world.x, -world.y) * 100.0;
    let uv = (cm - jka_ninja_lake.window.xy) * jka_ninja_lake.window.z + float2(0.5);
    if (any(uv <= float2(0.0)) || any(uv >= float2(1.0))) { return 0.0; }
    let amount = wp_sample_level(jka_wake_foam, mask_sampler, uv, 0.0).r;
    if (amount <= 0.01) { return 0.0; }
    return jka_host_foam_coverage(cm, amount, camera.time);
}



float jka_host_foam_coverage(float2 cm, float amount, float t) {
    let n1 = value_noise(cm * 0.022 + float2(t * 0.11, t * 0.07), 71u);
    let n2 = value_noise(cm * 0.061 - float2(t * 0.19, 0.0), 72u);
    let n3 = value_noise(cm * 0.16 + float2(0.0, t * 0.3), 73u);
    let n = saturate((n1 * 0.5 + n2 * 0.33 + n3 * 0.17 - 0.5) * 2.6 + 0.5);
    let threshold = 1.0 - saturate(amount * 1.15);
    
    let cover = smoothstep(threshold - 0.1, threshold + 0.1, n) * smoothstep(0.02, 0.15, amount);
    let bubbles = value_noise(cm * 0.45 + float2(t * 0.5, -t * 0.4), 74u);
    return cover * lerp(0.72, 0.96, bubbles) * lerp(0.8, 1.0, saturate(amount));
}



float4 jka_lake_ninja_wake(float2 world) {
    if (jka_ninja_lake.window.w < 0.5) { return float4(0.0); }
    
    let cm = float2(world.x, -world.y) * 100.0;
    let uv = (cm - jka_ninja_lake.window.xy) * jka_ninja_lake.window.z + float2(0.5);
    if (any(uv <= float2(0.0)) || any(uv >= float2(1.0))) { return float4(0.0); }
    let w = ninja_lake_wake(jka_ninja_lake_vd, jka_ninja_lake_pd, jka_ninja_lake_flow,
        mask_sampler, jka_lake_repeat, uv, cm, camera.time);
    
    let edge = min(min(uv.x, 1.0 - uv.x), min(uv.y, 1.0 - uv.y));
    let fade = smoothstep(0.0, 0.1, edge);
    return float4(w.x, -w.y, w.z, 0.0) * fade;
}

float2 lake_wake(float2 world) {
    if (lake.ripples.w < 0.0) { return float2(0.0); }
    let ripple_uv = (world-lake.ripples.xy)*lake.ripples.z;
    if (any(ripple_uv <= float2(0.0)) || any(ripple_uv >= float2(1.0))) { return float2(0.0); }
    let edge = min(min(ripple_uv.x,1.0-ripple_uv.x),min(ripple_uv.y,1.0-ripple_uv.y));
    return wp_sample_level(lake_wake_atlas, mask_sampler, ripple_uv, int(lake.ripples.w), 0.0).rg
        * smoothstep(0.0,0.08,edge);
}





float4 lake_underwater(VertexOut wp_input, float3 up, float3 view) {
    let normal = -up;
    let facing = max(dot(normal, view), 0.00002);
    var fresnel = 0.02 + 0.98 * pow(1.0 - facing, 5.0);
    
    if (1.333 * 1.333 * (1.0 - facing * facing) > 1.0) { fresnel = 1.0; }
    let size = int2(wp_dims(lake_submerged_scene));
    let uv = wp_input.clip.xy / float2(size);
    let pixel = clamp(int2(wp_input.clip.xy), int2(0), size - 1);
    let receiver_depth = wp_load(lake_submerged_depth, pixel, 0).r;
    let units = max(lake.underwater.z, 0.001);
    let thickness = max(receiver_depth / units - wp_input.depth.x, 0.0);
    let edge = smoothstep(0.0, 0.06, min(min(uv.x, uv.y), min(1.0-uv.x, 1.0-uv.y)));
    let tilt = normal - float3(0.0, -1.0, 0.0);
    let screen_normal = (mul(float4(tilt, 0.0), camera.view_projection)).xy * float2(1.0, -1.0);
    let offset = clamp(screen_normal, float2(-1.0), float2(1.0))
        * lake.transmission.y * edge * min(thickness / 1.6, 1.0);
    let shifted = clamp(int2((uv + offset) * float2(size)), int2(0), size - 1);
    let shifted_depth = wp_load(lake_submerged_depth, shifted, 0).r;
    let ndc = (float2(shifted) + 0.5) / float2(size)
        * float2(2.0, -2.0) + float2(-1.0, 1.0);
    let near_h = mul(float4(ndc, 1.0, 1.0), camera.inverse_view_projection);
    let ray = normalize(near_h.xyz / near_h.w - camera.position);
    let axis = max(-(camera.view * float4(ray, 0.0)).z, 0.001);
    let hit = camera.position + ray * (shifted_depth / units / axis);
    
    let valid = shifted_depth >= 999999.0 || hit.y > wp_input.world.y;
    let transmitted = wp_load(lake_submerged_scene, select(valid, shifted, pixel), 0).rgb;
    let direction = reflect(-view, normal);
    
    
    let reflection = env_radiance(sky_atlas, sky_sampler, sky_env, direction,
        clamp(lake.appearance.x, 0.08, 1.0)) * jka_water_sky_admission(wp_input.world.xz);
    
    let attenuation = jka_underwater_spectral_transmission(
        length(wp_input.world-camera.position), max(lake.underwater_fog.w, 0.025));
    let ambient = lake.underwater_fog.rgb * jka_underwater_spectral_transmission(
        max(wp_input.world.y-camera.position.y, 0.0), max(lake.underwater.y, 0.025));
    return float4(transmitted * (1.0-fresnel)
        + (reflection * attenuation + ambient * (1.0-attenuation)) * fresnel, 1.0);
}


