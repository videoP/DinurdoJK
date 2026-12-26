// Instanced from RainParticle after the current frame's simulation.
struct LakeRainParams { float4 origin_plane_units; float4 span_mode; };
[[vk::binding(0,0)]] ConstantBuffer<LakeRainParams> params;
[[vk::binding(1,0)]] StructuredBuffer<float4> profiles;
struct RainOut {
    float4 clip : SV_Position;
    [[vk::location(0)]] float2 local : TEXCOORD0;
    [[vk::location(1)]] nointerpolation float2 age_mode : TEXCOORD1;
};
[shader("vertex")]
RainOut rain_vertex(uint i : SV_VulkanVertexID, [[vk::location(0)]] float4 pos : TEXCOORD0,
    [[vk::location(1)]] float4 velocity_age : TEXCOORD1, [[vk::location(2)]] float4 misc : TEXCOORD2) {
    RainOut result = (RainOut)0;
    let map = params.origin_plane_units;
    if (pos.w < 1.5 || misc.w < 1.5 || abs(pos.y - map.z) > 6.0) {
        result.clip = float4(2.5, 2.5, 0.0, 1.0);
        return result;
    }
    float2 corners[6] = {float2(-1,-1),float2(1,-1),float2(-1,1),float2(-1,1),float2(1,-1),float2(1,1)};
    let p = corners[i];
    let uv = (pos.xz / map.w - map.xy + p * 1.0) / params.span_mode.x;
    result.clip = float4(uv * float2(2,-2) + float2(-1,1),0,1);
    result.local = p;
    result.age_mode = float2(saturate(velocity_age.w / 1.2), params.span_mode.y);
    return result;
}

[shader("fragment")]
float4 rain_fragment(RainOut input) : SV_Target0 {
    let r = length(input.local);
    if (r >= 1.0) discard;
    let t = input.age_mode.x;
    var slope = 0.0;
    if (input.age_mode.y < 1.5) {
        let x = r - 0.78 * t;
        slope = 0.24 * cos(21.0 * x) * exp(-40.0 * x * x);
    } else {
        let uv = float2(r * 32.0, t * 72.0);
        let base = min(uint2(uv), uint2(31,71));
        let i = base.y * 33u + base.x;
        let a = lerp(profiles[i].xy, profiles[i+1u].xy, frac(uv.x));
        let b = lerp(profiles[i+33u].xy, profiles[i+34u].xy, frac(uv.x));
        let wave = lerp(a,b,frac(uv.y));
        slope = clamp(input.age_mode.y < 2.5 ? wave.x * 1.6 : wave.y * 3.2, -0.35, 0.35);
    }
    let fade = (1.0 - smoothstep(0.20, 1.0, t)) * (1.0 - smoothstep(0.85, 1.0, r));
    return float4(input.local * (slope * fade / max(r,0.001)),0,0);
}
