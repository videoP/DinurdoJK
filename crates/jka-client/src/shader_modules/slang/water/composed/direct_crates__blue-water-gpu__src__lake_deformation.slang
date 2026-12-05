// WP04 source candidate, offline assembled before translation.
// Direct declaration candidate; host composition must be matched
#include "../translated/wp04_compat.slang"


[[vk::binding(10, 1)]] Texture2D<float4> jka_lake_noise : register(t10, space1);
[[vk::binding(11, 1)]] SamplerState jka_lake_repeat : register(s11, space1);




float3 jka_lake_surface(float2 xz) {
    if (lake.deformation.y < 0.5 || lake.deformation.x <= 0.0) { return float3(0.0); }
    let delta = float3(xz.x - camera.position.x, -camera.position.y, xz.y - camera.position.z);
    let range = length(delta);
    let t = clamp((range - 12.0) / 20.0, 0.0, 1.0);
    let kept = 1.0 - t * t * (3.0 - 2.0 * t);
    if (kept <= 0.0) { return float3(0.0); }
    let fade_slope = (-6.0 * t * (1.0 - t) / 20.0) * delta.xz / max(range, 1e-4);
    
    
    let time = camera.time * lake.deformation.w;
    let first = wp_sample_level(jka_lake_noise, jka_lake_repeat, xz / 32.0 + time * lake.wind.xy * 0.025, 0.0).rgb;
    let second = wp_sample_level(jka_lake_noise, jka_lake_repeat, float2(xz.y, -xz.x) / 40.0 + time * float2(-0.019, 0.031), 0.0).rgb;
    let field = first * 0.6 + float3(second.x, -second.z * 0.8, second.y * 0.8) * 0.4;
    let uv = (xz - lake.mask.xy) * lake.mask.zw;
    let shore = wp_sample_level(lake_mask, mask_sampler, uv, 0.0).r;
    let gain = lake.deformation.x * shore;
    return float3(field.x * kept, field.yz * kept + field.x * fade_slope) * gain;
}

[[vk::binding(12, 1)]] Texture2DArray<float4> jka_lake_planar : register(t12, space1);
[[vk::binding(13, 1)]] SamplerState jka_lake_planar_sampler : register(s13, space1);

float3 jka_lake_reflection(float3 world, float3 up, float3 fallback) {
    if (lake.tint.w <= 0.0) { return fallback; }
    if (lake.reflection.y > 0.5 && lake.reflection.y < 1.5) {
        return jka_lake_ssr(world, up, fallback);
    }
    if (lake.reflection.x < 0.0) { return fallback; }
    
    
    let wp_point = world.xz + up.xz * 0.2;
    let projected = mul(float4(wp_point.x, 0.0, wp_point.y, 1.0), camera.view_projection);
    if (projected.w <= 0.0) { return fallback; }
    let uv = projected.xy / projected.w * float2(0.5, -0.5) + float2(0.5);
    if (any(uv <= float2(0.0)) || any(uv >= float2(1.0))) { return fallback; }
    let reflected = wp_sample_level(jka_lake_planar, jka_lake_planar_sampler, uv, int(lake.reflection.x), 0.0);
    
    return reflected.rgb + fallback * (1.0 - clamp(reflected.a + 1.0, 0.0, 1.0));
}



float3 jka_lake_ssr(float3 world, float3 normal, float3 fallback) {
    let reflected = reflect(normalize(world - camera.position), normal);
    let origin = world + normal * 0.08;
    let forward = -(camera.view * float4(reflected, 0.0)).z >= 0.0;
    let count = clamp(uint(lake.reflection.z), 8u, 32u);
    let reach = max(lake.reflection.w, 1.0);
    var previous = 0.0;
    var previous_delta = -1.0;
    for (var i = 1u; i <= count; i += 1u) {
        let fraction = float(i) / float(count);
        
        
        let near_reach = min(reach, 8.0);
        let near_fraction = min(fraction * 1.5, 1.0);
        let far_fraction = max(fraction * 3.0 - 2.0, 0.0);
        let distance = 0.04 + near_reach * near_fraction * near_fraction
            + (reach - near_reach) * far_fraction;
        let wp_point = origin + reflected * distance;
        if (wp_point.y < -0.1) { break; }
        let clip = mul(float4(wp_point, 1.0), camera.view_projection);
        if (clip.w <= 0.0) { break; }
        let uv = clip.xy / clip.w * float2(0.5, -0.5) + float2(0.5);
        if (any(uv < float2(0.001)) || any(uv > float2(0.999))) { break; }
        let pixel = clamp(int2(uv * camera.viewport.xy), int2(0), int2(camera.viewport.xy) - 1);
        let depth = wp_load(scene_depth, pixel, 0);
        let ray_depth = -(camera.view * float4(wp_point, 1.0)).z;
        let delta = ray_depth - view_depth(depth);
        let crossing = select(forward, delta >= 0.0 && previous_delta < 0.0, delta <= 0.0 && previous_delta > 0.0);
        if (depth > 0.0 && crossing) {
            var lo = previous;
            var hi = distance;
            var hit_uv = uv;
            var hit_delta = abs(delta);
            for (var refine = 0u; refine < 5u; refine += 1u) {
                let mid = (lo + hi) * 0.5;
                let p = origin + reflected * mid;
                let c = mul(float4(p, 1.0), camera.view_projection);
                let u = c.xy / c.w * float2(0.5, -0.5) + float2(0.5);
                let xy = clamp(int2(u * camera.viewport.xy), int2(0), int2(camera.viewport.xy) - 1);
                let d = wp_load(scene_depth, xy, 0);
                let difference = -(camera.view * float4(p, 1.0)).z - view_depth(d);
                if (d > 0.0 && select(forward, difference >= 0.0, difference <= 0.0)) {
                    hi = mid; hit_uv = u; hit_delta = abs(difference);
                }
                else { lo = mid; }
            }
            
            if (hit_delta < 0.15 + distance * 0.03) {
                let xy = clamp(int2(hit_uv * camera.viewport.xy), int2(0), int2(camera.viewport.xy) - 1);
                let edge = min(min(hit_uv.x, 1.0-hit_uv.x), min(hit_uv.y, 1.0-hit_uv.y));
                let confidence = smoothstep(0.0, 0.06, edge) * (1.0 - smoothstep(reach * 0.8, reach, distance));
                return lerp(fallback, wp_load(scene_color, xy, 0).rgb, confidence);
            }
            break;
        }
        previous = distance;
        previous_delta = select(depth <= 0.0, -1.0, delta);
    }
    return fallback;
}

float4 jka_lake_project(float3 world) {
    var clip = mul(float4(world, 1.0), camera.view_projection);
    
    
    
    if (lake.offset.w > 0.5 && clip.w > 0.0) {
        clip.z = max(clip.z, clip.w * 0.000001);
    }
    return clip;
}

float3 jka_lake_world(VertexIn wp_input) {
    
    if (lake.deformation.y < 0.5) { return wp_input.position; }
    let level = uint(wp_input.lake.z);
    let frame = lake.frames[level];
    
    if (wp_input.lake.w > 0.5) {
        return float3(frame.x + wp_input.position.x, 0.0, frame.y + wp_input.position.z);
    }
    let finer = lake.frames[max(level, 1u) - 1u];
    let lattice = wp_input.position.xz * frame.w;
    let inner = max(abs(lattice.x), abs(lattice.y)) <= lake.clipmap.x * 0.25 && level > 0u;
    let index = lattice + select(inner, (finer.xy - frame.xy) * frame.w, float2(0.0));
    let snapped = frame.xy + index * frame.z;
    let reach = max(abs(snapped.x - lake.clipmap.y), abs(snapped.y - lake.clipmap.z))
        / (frame.z * lake.clipmap.x * 0.5);
    let receding = select(level == uint(lake.deformation.z), lake.clipmap.w, 0.0);
    let morph = max(smoothstep(0.6, 0.85, reach), receding);
    let odd = index - floor(index * 0.5) * 2.0;
    let grid = snapped - odd * morph * frame.z;
    return float3(grid.x, jka_lake_surface(grid).x, grid.y);
}

[shader("fragment")]
[[vk::location(0)]] float4 jka_lake_wireframe(VertexOut wp_input) : SV_Target0 {
    if (!jka_water_contains(wp_input.world.xz)) { discard; }
    return float4(0.1, 0.85, 1.0, 1.0);
}


