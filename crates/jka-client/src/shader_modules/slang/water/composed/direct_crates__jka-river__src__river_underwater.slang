// WP04 source candidate, offline assembled before translation.
// Direct declaration candidate; host composition must be matched
#include "../translated/wp04_compat.slang"


float river_vertex_height(float2 uv, float3 eye) {
    if (authored.underwater_depth.z > 0.5) {
        return body.origin.z + river_live_field(sim_grid, uv).x + river_window_lip_lift(uv);
    }
    let local = float3((uv - 0.5) * body.grid.xy, 0.0);
    let world = body.origin.xyz + local;
    return body.origin.z + river_live_grid_wpo(sim_grid, normals_rt, normal_sampler,
        ocean_detail, ocean_sampler, uv, world.xy, distance(world, eye),
        river_view.time.x, local, float3(0.0, 0.0, 1.0), river_motion(river_view.time.z),
        river_wpo_advection(), river_wave_height(), false).z;
}




float4 river_eye_water_at(float3 eye) {
    let uv = (eye.xy - body.origin.xy) / body.grid.xy + 0.5;
    if (any(uv <= float2(0.0)) || any(uv >= float2(1.0))) {
        return float4(0.0);
    }
    let f = river_live_field(sim_grid, uv);
    let bed = body.origin.z + f.x - f.y;
    bool wet;
    if (authored.underwater_depth.z > 0.5) {
        wet = f.y > 1e-8 && river_edge_coverage(sim_grid, uv) >= 0.5;
    } else {
        let masks = river_surface_masks(river_edge_depth(sim_grid, uv, f.y), 1.0, uv, float2(wp_dims(sim_grid)), 1.0, 0.0, 3.0e38);
        wet = masks.material_mask >= 0.3333;
    }
    if (!wet || eye.z < bed) {
        return float4(0.0);
    }
    let cell = floor(uv * body.grid.zw);
    let fraction = uv * body.grid.zw - cell;
    let lo = cell / body.grid.zw;
    let hi = (cell + 1.0) / body.grid.zw;
    let c = river_vertex_height(lo, eye);
    let a = river_vertex_height(hi, eye);
    var top: float = (float)0;
    if (fraction.x >= fraction.y) {
        let b = river_vertex_height(float2(hi.x, lo.y), eye);
        top = c * (1.0 - fraction.x) + b * (fraction.x - fraction.y) + a * fraction.y;
    } else {
        let d = river_vertex_height(float2(lo.x, hi.y), eye);
        top = c * (1.0 - fraction.y) + d * (fraction.y - fraction.x) + a * fraction.x;
    }
    return float4(top, bed, select(eye.z < top, 1.0, 0.0), 0.0);
}



[[vk::binding(1, 0)]] RWStructuredBuffer<Atomic<uint>> river_submerged_args : register(u1, space0);
[[vk::binding(2, 0)]] RWStructuredBuffer<float4> river_eye_result : register(u2, space0);
[[vk::binding(5, 6)]] ConstantBuffer<float4> river_eye_cached : register(b5, space6);
[shader("compute")]
[numthreads(1, 1, 1)]
void classify_river_eye() {
    let result = river_eye_water_at(river_view.eye.xyz);
    river_eye_result[0] = result;
    if (result.z > 0.5) {
        (river_submerged_args[0]).store(3u);
        (river_submerged_args[1]).store(1u);
    }
}

float4 river_hybrid_underside(RiverOut wp_input, float3 graph_normal, RiverFoam foam) {
    let n = -graph_normal;
    let v = normalize(river_view.eye.xyz - wp_input.world);
    let no_v = max(dot(n, v), 0.00002);
    
    let f0 = 0.08 * river_slw_parameters().shading.x;
    var fresnel = f0 + (1.0 - f0) * pow(1.0 - no_v, 5.0);
    if (1.333 * 1.333 * (1.0 - no_v * no_v) > 1.0) { fresnel = 1.0; }
    let size = float2(wp_dims(scene_color));
    let uv = wp_input.clip.xy / size;
    let offset = river_to_view(n).xy * (river_slw_parameters().refraction.x - 1.0) * 0.025;
    var refracted = clamp(uv + offset, 0.5 / size, 1.0 - 0.5 / size);
    let receiver = river_scene_depth(wp_load(scene_depth, int2(refracted * size), 0));
    if (receiver <= dot(wp_input.world - river_view.eye.xyz, river_view.forward.xyz)) { refracted = uv; }
    let transmission = wp_sample_level(scene_color, normal_sampler, refracted, 0.0).rgb;
    
    
    let roughness = lerp(river_slw_parameters().shading.z, river_foam_settings().shading.y, saturate(foam.opacity));
    
    var reflected = float4(0.0);
    if (river_view.material_lod.w > 0.5) {
        reflected = river_ssr(wp_input.world, reflect(-v, n), dot(wp_input.world - river_view.eye.xyz, river_view.forward.xyz), roughness, wp_input.clip.xy);
    }
    let environment = reflected.rgb + authored.underwater.rgb * (1.0 - reflected.a);
    let foam_amount = saturate(foam.opacity);
    let color = lerp(transmission, environment, fresnel);
    return float4(lerp(color, river_foam_settings().base_color.rgb * authored.underwater.rgb, foam_amount), 1.0);
}




struct RiverAudioListener {
    float4 eye;
    float4 foot;
};
[[vk::binding(4, 6)]] ConstantBuffer<RiverAudioListener> river_audio_listener : register(b4, space6);
[shader("vertex")]
float4 vs_river_audio(uint index : SV_VertexID) : SV_Position {
    let xy = float2(float((index << 1u) & 2u), float(index & 2u));
    return float4(xy * 2.0 - 1.0, 0.0, 1.0);
}
[shader("fragment")]
[[vk::location(0)]] float4 fs_river_audio() : SV_Target0 {
    let kind = authored.underwater_depth.z;
    if (kind > 0.5) {
        let foot = river_eye_water_at(river_audio_listener.foot.xyz);
        if (foot.z < 0.5) { return float4(0.0); }
        let depth = clamp(round((foot.x - river_audio_listener.foot.z) / RIVER_CM_PER_UNIT), 0.0, 126.0);
        return float4(0.0, 0.0, 0.0, ((kind > 1.5 ? 128.0 : 1.0) + depth) / 255.0);
    }
    let eye = river_eye_water_at(river_audio_listener.eye.xyz);
    
    
    let foot = river_eye_water_at(river_audio_listener.foot.xyz);
    
    
    let render_eye = river_eye_water_at(river_view.eye.xyz);
    return float4(eye.z, foot.z, render_eye.z, 0.0);
}

struct RiverSubmergedOut {
    float4 clip : SV_Position;
    [[vk::location(0)]] nointerpolation float4 eye_water : TEXCOORD0;
};
[shader("vertex")]
RiverSubmergedOut vs_submerged(uint index : SV_VertexID) {
    var wp_out: RiverSubmergedOut = (RiverSubmergedOut)0;
    let xy = float2(float((index << 1u) & 2u), float(index & 2u));
    wp_out.clip = float4(xy * 2.0 - 1.0, 0.0, 1.0);
    wp_out.eye_water = river_eye_cached;
    if (wp_out.eye_water.z < 0.5) { wp_out.clip = float4(2.0, 2.0, 0.0, 1.0); }
    return wp_out;
}

[[vk::binding(0, 4)]] Texture2D<float4> ninja_underwater_noise : register(t0, space4);
[[vk::binding(1, 4)]] Texture2D<float4> ninja_underwater_gradient : register(t1, space4);
[[vk::binding(2, 4)]] Texture3D<float4> ninja_underwater_volume : register(t2, space4);

float3 river_underwater_ray(float2 uv) {
    let ndc = uv * float2(2.0, -2.0) + float2(-1.0, 1.0);
    return river_view.forward.xyz + river_view.right.xyz * ndc.x / river_view.distortion.x
        + river_view.up.xyz * ndc.y / (river_view.distortion.x * river_view.distortion.y);
}




[shader("fragment")]
[[vk::location(0)]] float4 fs_submerged(RiverSubmergedOut wp_input) : SV_Target0 {
    if (wp_input.eye_water.z < 0.5) { discard; }
    let size = float2(wp_dims(scene_depth));
    let uv = wp_input.clip.xy / size;
    let pixel = int2(wp_input.clip.xy);
    let scene = wp_load(scene_color, pixel, 0);
    if (authored.underwater_depth.y > 1.5 && river_view.up.w > 0.5) {
        let distorted_uv = clamp(uv + ninja_underwater_distortion(uv, river_view.right.w),
            0.5 / size, 1.0 - 0.5 / size);
        let distorted_pixel = int2(distorted_uv * size);
        let distorted_scene = wp_sample_level(scene_color, normal_sampler, distorted_uv, 0.0).rgb;
        let distorted_depth = river_scene_depth(wp_load(scene_depth, distorted_pixel, 0));
        return float4(ninja_underwater_color(distorted_scene, distorted_depth, uv, pixel), scene.a);
    }
    let ray = river_underwater_ray(uv);
    var end = river_scene_depth(wp_load(scene_depth, pixel, 0));
    for (var axis = 0u; axis < 2u; axis += 1u) {
        if (abs(ray[axis]) > 1e-8) {
            let side = body.origin[axis] + sign(ray[axis]) * body.grid[axis] * 0.5;
            end = min(end, max((side - river_view.eye[axis]) / ray[axis], 0.0));
        }
    }
    
    
    let eye_depth = max(wp_input.eye_water.x - river_view.eye.z, 0.0);
    let path = end * length(ray);
    
    
    let medium = jka_underwater_spectral_medium(
        scene.rgb, authored.underwater.rgb, path,
        authored.underwater.w, eye_depth, authored.underwater_depth.x);
    
    if (authored.underwater_depth.y > 0.5) {
        let near_surface = 1.0 - smoothstep(0.0, 24.0, eye_depth);
        return float4(lerp(medium, medium * 0.88 + authored.underwater.rgb * 0.12, near_surface), scene.a);
    }
    return float4(medium, scene.a);
}



[shader("fragment")]
[[vk::location(0)]] float4 fs_river_wire(RiverOut wp_input) : SV_Target0 {
    return float4(0.0, 1.0, 0.7, 1.0);
}


[shader("fragment")]
[[vk::location(0)]] float4 fs_river_wire_masked(RiverOut wp_input) : SV_Target0 {
    let fluid = river_live_field(sim_grid, wp_input.uv);
    let masks = river_surface_masks(river_edge_depth(sim_grid, wp_input.uv, fluid.y), 1.0, wp_input.uv, float2(wp_dims(sim_grid, 0)), 1.0, 0.0, 3.0e38);
    if (masks.material_mask < 0.3333) {
        discard;
    }
    return float4(0.0, 1.0, 0.7, 1.0);
}


