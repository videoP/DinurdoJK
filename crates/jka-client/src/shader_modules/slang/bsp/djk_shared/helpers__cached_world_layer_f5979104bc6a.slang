


float3 cached_world_layer(float2 uv, uint layer) {
    let grid = cached_world_grid();
    if (grid.x == 0u) { return float3(0.0); }
    let slot = layer;
    let dims = int2(grid.yz);
    let stride = (dims + 127) / 128 * 128;
    let origin = int2(int(slot % grid.x), int(slot / grid.x)) * stride;
    let at = uv * float2(dims) - 0.5;
    let p = int2(floor(at)); let f = frac(at);
    let a = textureLoad(cached_world_atlas, origin + clamp(p, int2(0), dims - 1), 0, 0);
    let b = textureLoad(cached_world_atlas, origin + clamp(p + int2(1, 0), int2(0), dims - 1), 0, 0);
    let c = textureLoad(cached_world_atlas, origin + clamp(p + int2(0, 1), int2(0), dims - 1), 0, 0);
    let d = textureLoad(cached_world_atlas, origin + clamp(p + int2(1, 1), int2(0), dims - 1), 0, 0);
    let w=float4((1.0-f.x)*(1.0-f.y),f.x*(1.0-f.y),(1.0-f.x)*f.y,f.x*f.y)*float4(a.a,b.a,c.a,d.a);
    let total=dot(w,float4(1.0));
    return max((a.rgb*w.x+b.rgb*w.y+c.rgb*w.z+d.rgb*w.w)/max(total,1e-6),float3(0.0));
}
uint cached_world_debug_mode() { return (lighting_settings.baked_sun_debug_mode.w >> 16u) & 3u; }
float3 cached_world_debug_coverage(VertexOut input) {
    let grid = cached_world_grid();
    if (grid.x == 0u) return float3(1.0, 0.8, 0.0);
    let uv = input.lightmap_uv;
    if (!lightmapped_shadow_receiver(input) || any(uv < float2(0.0)) || any(uv > float2(1.0))) return float3(1.0, 0.0, 1.0);
    let lm = cached_world_uv(uv);
    if (any(lm < float2(0.0)) || any(lm > float2(1.0))) return float3(1.0, 0.0, 1.0);
    let dims = int2(grid.yz);
    let p = clamp(int2(lm * float2(dims)), int2(0), dims - 1);
    let covered = textureLoad(cached_world_atlas, p, 0, 0).a > 0.0;
    return covered ? float3(0.0, 1.0, 0.0) : float3(1.0, 0.0, 0.0);
}
float3 cached_world_indirect(VertexOut input, float3 albedo, float2 uv, WeatherSurfaceResponse weather, float3x3 shared_frame, PbrSurface shared_surface) {
    let original_lm = input.lightmap_uv;
    if ((!ENABLE_CACHED_WORLD_GI || cached_world_grid().x == 0u || camera.render_flags.x != 0u
        || any(original_lm < float2(0.0)) || any(original_lm > float2(1.0)) || !lightmapped_shadow_receiver(input))) {
        return float3(0.0);
    }
    let lm=cached_world_uv(original_lm);
    if (any(lm<float2(0.0)) || any(lm>float2(1.0))) return float3(0.0);
    var incoming = cached_world_layer(lm, 0u);
    if (cached_world_debug_mode() == 2u) return incoming;
    var diffuse_weight = 1.0;
    var ambient_occlusion = 1.0;
    if ((ENABLE_PBR)) {
        let surface = pbr_surface_for_path(input, albedo, uv, weather, shared_frame, shared_surface);
        if (((material_flags() & (MATERIAL_FLAG_ROUGHNESS_MAP | MATERIAL_FLAG_METALLIC_MAP)) != 0u)) {
            diffuse_weight = 1.0 - surface.metallic; ambient_occlusion = surface.ao;
        }
        if (((material_flags() & MATERIAL_FLAG_NORMAL_MAP) != 0u)) {
            let frame = rnm_frame(normalize(input.world_normal));
            var dp = float3(saturate(dot(surface.n, mul(RNM_BASIS[0], frame))),
                saturate(dot(surface.n, mul(RNM_BASIS[1], frame))), saturate(dot(surface.n, mul(RNM_BASIS[2], frame))));
            dp *= dp;
            let sum = dp.x + dp.y + dp.z;
            if ((sum > 1e-5)) {
                incoming = (dp.x * cached_world_layer(lm,1u) + dp.y * cached_world_layer(lm,2u) + dp.z * cached_world_layer(lm,3u)) / sum;
            }
        }
    }
    return incoming * albedo * diffuse_weight * ambient_occlusion * (lighting_settings.original_sun_shadow_params.w / 3.141592653589793);
}
