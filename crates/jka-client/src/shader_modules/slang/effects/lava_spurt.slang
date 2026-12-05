// WP06: port of renderer source listed in port.json, including referenced named WGSL sections.
// Candidate only; consult port.json for ABI and compiler status.
struct Camera {
    column_major float4x4 view_proj;
    float4 camera_pos_time;
};[[vk::binding(0, 0)]] ConstantBuffer<Camera> camera : register(b0, space0);

struct SplashLavaParams {
    float4 time_origin;
    float4 window;
};[[vk::binding(0, 1)]] ConstantBuffer<SplashLavaParams> splash_lava : register(b0, space1);
[[vk::binding(1, 1)]] Texture2D<float4> splash_tile : register(t1, space1);
[[vk::binding(2, 1)]] SamplerState splash_tile_sampler : register(s2, space1);
[[vk::binding(5, 1)]] Texture2D<float4> splash_sim : register(t5, space1);
[[vk::binding(6, 1)]] SamplerState splash_sim_sampler : register(s6, space1);

float splash_surface_offset(float3 anchor) {
    let xy_cm = float2(anchor.x, -anchor.z) * 2.54;
    let tile_uv = xy_cm * 0.0004 + float2(0.001, -0.001) * splash_lava.time_origin.x;
    let sim_uv = (xy_cm - splash_lava.time_origin.zw) / max(splash_lava.window.x, 1.0) + float2(0.5);
    let tile_b = splash_tile.SampleLevel(splash_tile_sampler, tile_uv, 0.0).b;
    let sim_b = splash_sim.SampleLevel(splash_sim_sampler, sim_uv, 0.0).b;
    return (clamp(sim_b * 40.0 - 10.0, -100.0, 100.0)
        + clamp(-80.0 * tile_b, -100.0, 100.0)) / 2.54;
}

struct LavaSpurtOut {
    float4 clip : SV_Position;
    [[vk::location(0)]] float3 normal : TEXCOORD0;
    [[vk::location(1)]] float heat : TEXCOORD1;
    [[vk::location(2)]] float debug_mode : TEXCOORD2;
    [[vk::location(3)]] float local_height : TEXCOORD3;
    [[vk::location(4)]] float3 world : TEXCOORD4;
};

float3 lava_spurt_rotate(float3 v, float2 sc) {
    return float3(sc.y * v.x + sc.x * v.z, v.y, -sc.x * v.x + sc.y * v.z);
}

[shader("vertex")]
LavaSpurtOut lava_spurt_vertex([[vk::location(0)]] float3 position : TEXCOORD0, [[vk::location(1)]] float3 normal : TEXCOORD1, [[vk::location(2)]] float4 origin_size : TEXCOORD2, [[vk::location(3)]] float4 rotation_heat : TEXCOORD3) {

    let local = position * float3(1.0, 0.65, 1.0);
    let world = origin_size.xyz + float3(0.0, splash_surface_offset(origin_size.xyz), 0.0)
        + lava_spurt_rotate(local, rotation_heat.xy) * origin_size.w;
    LavaSpurtOut djk_out;
    djk_out.clip = mul(camera.view_proj, float4(world, 1.0));
    djk_out.normal = lava_spurt_rotate(normal * float3(1.0, 1.0 / 0.65, 1.0), rotation_heat.xy);
    djk_out.heat = rotation_heat.z;
    djk_out.debug_mode = rotation_heat.w;
    djk_out.local_height = clamp(local.y * 0.5 + 0.5, 0.0, 1.0);
    djk_out.world = world;
    return djk_out;
}

float lava_spurt_hash(float3 p) {
    return frac(sin(dot(p, float3(12.9898, 78.233, 37.719))) * 43758.5453);
}

float3 lava_spurt_emissive(LavaSpurtOut djk_in, bool front) {

    let n = djk_in.normal * rsqrt(max(dot(djk_in.normal, djk_in.normal), 0.000001))
        * ((front) ? (1.0) : (-1.0));
    let facing = clamp(dot(n, normalize(float3(0.4, 1.0, 0.3))), 0.0, 1.0);
    let heat = clamp(djk_in.heat, 0.0, 1.0);
    let noise = lava_spurt_hash(djk_in.world * 0.12);
    let streak = 0.5 + 0.5 * sin(djk_in.world.x * 0.11 + djk_in.world.z * 0.07 + camera.camera_pos_time.w * 8.0);
    let variation = lerp(noise, streak, 0.5);
    let tip_cool = smoothstep(0.45, 1.0, djk_in.local_height) * (0.85 - 0.35 * heat);
    let edge = float3(1.55, 0.18, 0.02);
    let mid = float3(2.45, 0.58, 0.05);
    let core = float3(3.70, 1.18, 0.09);
    let body = lerp(edge, mid, clamp(0.35 + 0.35 * facing + 0.20 * variation, 0.0, 1.0));
    let hot = lerp(body, core, clamp(0.20 + 0.40 * facing + 0.25 * heat + 0.15 * variation, 0.0, 1.0));
    return hot * lerp(1.0, 0.72, tip_cool);
}

[shader("fragment")]
float4 lava_spurt_fragment(LavaSpurtOut djk_in, bool front : SV_IsFrontFace) : SV_Target0 {
    if (djk_in.debug_mode > 0.5) { return float4(1.0, 0.0, 1.0, 1.0); }
    let emissive = lava_spurt_emissive(djk_in, front);
    return float4(emissive, 1.0);
}

[shader("fragment")]
float4 lava_spurt_glow(LavaSpurtOut djk_in, bool front : SV_IsFrontFace) : SV_Target0 {
    return float4(lava_spurt_emissive(djk_in, front), 1.0);
}
