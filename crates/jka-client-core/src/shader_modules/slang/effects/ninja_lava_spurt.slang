// Ninja lava bubble splash
// DJK_ROW_MAJOR
#include "full_compat.slang"
#include "djk_shared/ninja_lava_relief.slang"

struct Camera {
    float4x4 view_proj;
    float4 camera_pos_time;
};

struct SplashLavaParams {
    float4 time_origin;
    float4 window;
};

struct LavaSpurtOut {
    float4 clip : SV_Position;
    [[vk::location(0)]] float3 normal : TEXCOORD0;
    [[vk::location(1)]] float heat : TEXCOORD1;
    [[vk::location(2)]] float debug_mode : TEXCOORD2;
    [[vk::location(3)]] float local_height : TEXCOORD3;
    [[vk::location(4)]] float3 world : TEXCOORD4;
};

[[vk::binding(0, 0)]] ConstantBuffer<Camera> camera : register(b0, space0);

[[vk::binding(0, 1)]] ConstantBuffer<SplashLavaParams> splash_lava : register(b0, space1);

[[vk::binding(1, 1)]] Texture2D<float4> splash_tile : register(t1, space1);

[[vk::binding(2, 1)]] SamplerState splash_tile_sampler : register(s2, space1);

[[vk::binding(5, 1)]] Texture2D<float4> splash_sim : register(t5, space1);

[[vk::binding(6, 1)]] SamplerState splash_sim_sampler : register(s6, space1);

float splash_surface_offset(float3 anchor);

float3 lava_spurt_rotate(float3 v, float2 sc);

float lava_spurt_hash(float3 p);

float3 lava_spurt_emissive(LavaSpurtOut in, bool front);


float splash_surface_offset(float3 anchor) {
let xy_cm = float2(anchor.x, -anchor.z) * 2.54;
    let tile_uv = xy_cm * 0.0004 + float2(0.001, -0.001) * splash_lava.time_origin.x;
    let sim_uv = (xy_cm - splash_lava.time_origin.zw) / max(splash_lava.window.x, 1.0) + float2(0.5);
    let tile_b = textureSampleLevel(splash_tile, splash_tile_sampler, tile_uv, 0.0).b;
    let sim_b = textureSampleLevel(splash_sim, splash_sim_sampler, sim_uv, 0.0).b;
    return lava_relief_cm(splash_lava.time_origin.y > 0.5, sim_b, tile_b, float3(0.0, 0.0, 1.0), 1.0).z / 2.54;
}


float3 lava_spurt_rotate(float3 v, float2 sc) {
return float3(sc.y * v.x + sc.x * v.z, v.y, -sc.x * v.x + sc.y * v.z);
}


[shader("vertex")]
LavaSpurtOut lava_spurt_vertex([[vk::location(0)]] float3 launch : TEXCOORD0, [[vk::location(1)]] float3 normal : TEXCOORD1, [[vk::location(2)]] float4 origin_size : TEXCOORD2, [[vk::location(3)]] float4 rotation_heat : TEXCOORD3, [[vk::location(4)]] float3 shape : TEXCOORD4) {
    // Start on the rupturing dome. Speeds and gravity are expressed in
    // bubble radii per lifetime. The host scales lifetime with sqrt(radius).
    let t = 1.0 - rotation_heat.z;
    let rim = 0.26 + 5.0 * t * (launch.y - t);
    let outward = shape.y * t;
    let radial = float3(launch.x, 0.0, launch.z);
    var local = float3(0.0);
    var n = normal;
    if (shape.z > 0.0) {
        // Stretch the bead along its velocity as it separates, rounding
        // off near the apex and elongating again on the way down.
        let velocity = radial * shape.y + float3(0.0, 5.0 * (launch.y - 2.0 * t), 0.0);
        let axis = normalize(velocity);
        let stretch = 0.24 * length(velocity);
        let along = axis * dot(axis, normal);
        let radius = shape.z * (1.0 - smoothstep(-0.08, 0.22, -rim));
        local = radial * (0.44 + outward) + float3(0.0, rim, 0.0) + radius * (normal + along * stretch);
        n = normal - along * (stretch / (1.0 + stretch));
    } else {
        // Root stays submerged while the flared lip expands and falls.
        let u = shape.x;
        let height = max(rim, -0.58);
        let flare = 0.06 + 0.6 * outward;
        local = radial * (0.38 + 0.4 * outward + flare * u * u);
        local.y = lerp(-0.60, height, u);
        n = radial * (height + 0.60) - float3(0.0, 2.0 * flare * u, 0.0);
    }
    let world = origin_size.xyz + float3(0.0, splash_surface_offset(origin_size.xyz), 0.0)
        + lava_spurt_rotate(local, rotation_heat.xy) * origin_size.w;
    LavaSpurtOut djk_out = (LavaSpurtOut)0;
    djk_out.clip = mul(float4(world, 1.0), camera.view_proj);
    djk_out.normal = lava_spurt_rotate(n, rotation_heat.xy);
    djk_out.heat = rotation_heat.z;
    djk_out.debug_mode = rotation_heat.w;
    djk_out.local_height = saturate(local.y * 0.8);
    djk_out.world = world;
    return djk_out;
}


float lava_spurt_hash(float3 p) {
return frac(sin(dot(p, float3(12.9898, 78.233, 37.719))) * 43758.5453);
}


float3 lava_spurt_emissive(LavaSpurtOut in, bool front) {
let n = in.normal * rsqrt(max(dot(in.normal, in.normal), 0.000001))
        * djk_select(-1.0, 1.0, front);
    let facing = clamp(dot(n, normalize(float3(0.4, 1.0, 0.3))), 0.0, 1.0);
    let heat = clamp(in.heat, 0.0, 1.0);
    let noise = lava_spurt_hash(in.world * 0.12);
    let streak = 0.5 + 0.5 * sin(in.world.x * 0.11 + in.world.z * 0.07 + camera.camera_pos_time.w * 8.0);
    let variation = lerp(noise, streak, 0.5);
    let tip_cool = smoothstep(0.45, 1.0, in.local_height) * (0.85 - 0.35 * heat);
    let edge = float3(1.55, 0.18, 0.02);
    let mid = float3(2.45, 0.58, 0.05);
    let core = float3(3.70, 1.18, 0.09);
    let body = lerp(edge, mid, clamp(0.35 + 0.35 * facing + 0.20 * variation, 0.0, 1.0));
    let hot = lerp(body, core, clamp(0.20 + 0.40 * facing + 0.25 * heat + 0.15 * variation, 0.0, 1.0));
    return hot * lerp(1.0, 0.72, tip_cool);
}


[shader("fragment")]
float4 lava_spurt_fragment(LavaSpurtOut in, bool front : SV_IsFrontFace) : SV_Target0 {
if (in.debug_mode > 0.5) { return float4(1.0, 0.0, 1.0, 1.0); }
    let emissive = lava_spurt_emissive(in, front);
    return float4(emissive, 1.0);
}


[shader("fragment")]
float4 lava_spurt_glow(LavaSpurtOut in, bool front : SV_IsFrontFace) : SV_Target0 {
return float4(lava_spurt_emissive(in, front), 1.0);
}
