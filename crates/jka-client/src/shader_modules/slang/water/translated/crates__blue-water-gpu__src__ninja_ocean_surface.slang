// WP04 translated source fragment: crates/blue-water-gpu/src/ninja_ocean_surface.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.



struct NinjaOceanHost {
    float4 domain;
    float4 defaults;
};
[[vk::binding(0, 4)]] ConstantBuffer<NinjaOceanHost> ninja_host : register(b0, space4);
[[vk::binding(1, 4)]] Texture2D<float4> ninja_vd : register(t1, space4);
[[vk::binding(2, 4)]] Texture2D<float4> ninja_pd : register(t2, space4);
[[vk::binding(3, 4)]] Texture2D<float4> ninja_flow : register(t3, space4);
[[vk::binding(4, 4)]] Texture2D<float4> ninja_rough : register(t4, space4);
[[vk::binding(5, 4)]] Texture2D<float4> ninja_tile1 : register(t5, space4);
[[vk::binding(6, 4)]] Texture2D<float4> ninja_tile2 : register(t6, space4);
[[vk::binding(7, 4)]] SamplerState ninja_clamp : register(s7, space4);
[[vk::binding(8, 4)]] SamplerState ninja_repeat : register(s8, space4);
[[vk::binding(9, 4)]] Texture2D<float4> ninja_gf : register(t9, space4);
float2 ninja_uv(float2 xz) {
    let uv = (xz - ninja_host.domain.xy) / ninja_host.domain.z;
    return float2(uv.x, -uv.y) + 0.5;
}
float ninja_domain_share(float2 uv) {
    
    return 1.0 - smoothstep(0.45, 0.5, max(abs(uv.x - 0.5), abs(uv.y - 0.5)));
}
float3 ninja_cm(float3 p) {
    return float3(p.x, -p.z, p.y + ninja_host.domain.w) * 100.0;
}
float3 ninja_displacement(float2 grid, float spacing) {
    var d = float3(0.0);
    if (ninja_host.defaults.w > 0.5) {
        let raw = displacement(grid, spacing);
        let scale = jka_crest_scale_from_bounds(jka_crest_bounds, 1.0, 0.0, 3.0);
        d = float3(raw.x * scale, raw.y, raw.z * scale);
    }
    let p = float3(grid.x + d.x, d.y, grid.y + d.z);
    let uv = ninja_uv(p.xz);
    let wpo = ninja_ocean_wpo_cm(ninja_pd, ninja_tile1, ninja_tile2, ninja_clamp, ninja_repeat,
        uv, ninja_cm(p), ninja_cm(camera.position), float3(0.0, 0.0, 1.0), camera.time,
        ninja_domain_share(uv));
    return d + float3(wpo.x, wpo.z, -wpo.y) * 0.01;
}
[shader("fragment")]
[[vk::location(0)]] float4 fragment(VertexOut wp_input, bool front : SV_IsFrontFace) : SV_Target0 {
    let to_eye = camera.position - wp_input.world;
    let v = normalize(to_eye);
    let p = ninja_cm(wp_input.world);
    let eye = ninja_cm(camera.position);
    let uv = ninja_uv(wp_input.world.xz);
    let pixel_depth = max(-(camera.view * float4(curved(wp_input.world), 1.0)).z * 100.0, 0.001);
    let basis = float3x3(float3(1.0,0.0,0.0),float3(0.0,1.0,0.0),float3(0.0,0.0,1.0));
    let sign_face = select(front, 1.0, -1.0);
    let attrs = ninja_ocean_shade(ninja_vd, ninja_pd, ninja_flow, ninja_rough, ninja_tile1, ninja_tile2,
        ninja_clamp, ninja_repeat, uv, p, pixel_depth, camera.time, sign_face, basis,
        NinjaOceanClassDefaults(ninja_host.defaults.x, ninja_host.defaults.y, ninja_host.defaults.z), ninja_domain_share(uv));
    
    
    let normal_cross = cross(ddx(wp_input.world), ddy(wp_input.world));
    var up = normalize(normal_cross * select(normal_cross.y >= 0.0, 1.0, -1.0) + float3(0.0, 1e-7, 0.0));
    if (abs(up.y) < 1e-5) { up = float3(0.0, 1.0, 0.0); }
    let tangent = normalize(float3(1.0, 0.0, 0.0) - up * up.x);
    let bitangent = cross(up, tangent);
    let n = normalize(tangent * attrs.normal.x + bitangent * attrs.normal.y + up * attrs.normal.z);
    if (!jka_water_contains(wp_input.grid)) { discard; }
    let rough = max(attrs.roughness, 0.001); 
    let coverage = saturate(attrs.opacity);
    let f0 = float3(0.08 * attrs.specular);
    let gf = wp_sample_level(ninja_gf, ninja_clamp, float2(max(dot(n,v),0.0), rough), 0.0).rg;
    let brdf = river_slw_env_brdf(f0, gf);
    let l = sky_env.light_direction;
    let admission = jka_water_sky_admission(wp_input.grid);
    let sun = sky_env.light_color * sky_env.light_intensity * admission;
    let shadow = water_sun_shadow(wp_input.world, uint(surface.shadows.x)) * cloud_shadow(cloud_map, cloud_sampler, cloud_params, wp_input.world);
    let ambient = env_irradiance(sky_atlas, sky_sampler, sky_env, n) * admission;
    let diffuse = attrs.base_color * coverage;
    let direct = river_slw_direct(n, v, l, diffuse, f0, rough);
    let size = float2(wp_dims(scene_depth));
    let screen = clamp(wp_input.clip.xy / size, 0.55 / size, 1.0 - 0.55 / size);
    let raw = wp_gather(scene_depth, wake_sampler, screen);
    let linear = 100.0 * camera.near * camera.far / (raw * (camera.far - camera.near) + camera.near);
    let gathered = river_slw_bilateral(screen, size, linear, float4(1.0), pixel_depth, 0.0);
    let weights = gathered.weights * gathered.refraction_mask;
    let behind = float3(dot(wp_gather(0, scene_color, wake_sampler, screen), weights),
        dot(wp_gather(1, scene_color, wake_sampler, screen), weights), dot(wp_gather(2, scene_color, wake_sampler, screen), weights));
    let behind_depth = select(dot(weights, float4(1.0)) > 0.0, gathered.scene_depth, pixel_depth);
    let behind_z = eye.z + (p.z - eye.z) * behind_depth / pixel_depth;
    let c = ninja_ocean_volume();
    let coeff = RiverSlwCoefficients(c.scattering, c.absorption, c.phase, c.color_scale);
    let vol = river_slw_volume(coeff, pixel_depth, behind_depth, behind, 1.0, p.z, behind_z,
        v, n, river_slw_ior(attrs.specular), l, sun, ambient, brdf, shadow, float3(1.0), 1.0-coverage);
    let ray = reflect(-v,n);
    let sky = env_radiance(sky_atlas, sky_sampler, sky_env, ray, rough) * admission;
    var reflected = sky;

#ifdef JKA_NINJA_SSR

    let trace = screen_space_reflection(scene_color, wake_sampler, scene_depth,
        (camera.view * float4(curved(wp_input.world),1.0)).xyz,
        (camera.view * float4(ray,0.0)).xyz, surface.reflections.x > 0.5,
        surface.reflections.y, REFLECTION_STEPS, (camera.view * float4(n,0.0)).xyz, rough, TRACE_BELOW);
    reflected = lerp(sky, trace.color, trace.confidence);

#endif

    let color = diffuse * ambient / 3.141592653589793 + (direct.diffuse + direct.specular) * sun * shadow
        + vol.luminance + reflected * brdf + attrs.emissive;
    return float4(jka_surface_legacy_fog(apply_fog(color,wp_input.world),wp_input.world),1.0);
}
[shader("fragment")]
[[vk::location(0)]] float4 ninja_wire(VertexOut wp_input) : SV_Target0 {
    if (!jka_water_contains(wp_input.grid)) { discard; }
    return float4(0.0, 0.9, 1.0, 1.0);
}


