// Live on Vulkan (renderer/ui_slang.rs). Keep in step with neon_menu/neon_outside.wgsl, the other-backend path.
// Source translation of fully composed neon_outside WGSL.
#include "post_translation_ops.slang"
struct Outside {
    float4 control;
    float4 tone;
    float4 cache_uv;
    float4 tv_inverse[3];
    float4 tv;
};
[[vk::binding(0, 0)]] Texture2D<float4> scene : register(t0, space0);
[[vk::binding(1, 0)]] Texture2D<float4> signs : register(t1, space0);
[[vk::binding(2, 0)]] Texture2D<float4> halo : register(t2, space0);
[[vk::binding(3, 0)]] SamplerState linear_sampler : register(s3, space0);
[[vk::binding(4, 0)]] ConstantBuffer<Outside> outside : register(b4, space0);
[[vk::binding(5, 0)]] Texture2D<float4> cached_scene : register(t5, space0);

[[vk::binding(6, 0)]] Texture2D<float4> crt : register(t6, space0);

struct Out {
    float4 position : SV_Position;
    [[vk::location(0)]] float2 uv : TEXCOORD0;
};
[shader("vertex")]
Out vs_main(uint index : SV_VulkanVertexID) {
    let positions : float2[3] = {float2(-1.0, -3.0), float2(-1.0, 1.0), float2(3.0, 1.0)};
    let p = positions[index];
    var djk_out : Out = {};
    djk_out.position = float4(p, 0.0, 1.0);
    djk_out.uv = p * float2(0.5, -0.5) + 0.5;
    return djk_out;
}
float3 srgb_to_linear(float3 c) {
    return select(c <= float3(0.04045), c / 12.92, pow((c + 0.055) / 1.055, float3(2.4)));
}

static const float3 LUMA = float3(0.2126, 0.7152, 0.0722);

float3 night_grade(float3 input) {
    var c = input * outside.tone.x;

    let green = max(c.g - max(c.r, c.b), 0.0);
    c = c + float3(0.0, -0.30, 0.75) * green;
    
    let yellow = max(min(c.r, c.g) - c.b, 0.0);
    c = c + float3(0.04, -0.12, 0.0) * yellow;
    let luma = dot(c, LUMA);
    
    let shadow = 1.0 - smoothstep(0.0, 0.30, luma);
    let high = smoothstep(0.20, 0.85, luma);
    c = c + float3(-0.006, 0.012, 0.022) * shadow;
    c = lerp(c, c * float3(1.10, 0.90, 1.00), high * 0.55);
    
    c = lerp(float3(dot(c, LUMA)), c, 0.82);
    return max(c, float3(0.0));
}

[shader("fragment")]
float4 fs_main(Out djk_in) : SV_Target0 {
    var base = scene.SampleLevel(linear_sampler, djk_in.uv, 0.0).rgb;
    if (outside.control.x > 0.5) {
        base = srgb_to_linear(base);
    }
    if (outside.tone.z > 0.0) {
        var still = float3(0.0);
        if (outside.tone.w > 0.5) {
            let cache_uv = (djk_in.uv - float2(0.5)) * outside.cache_uv.xy + float2(0.5);
            
            still = cached_scene.SampleLevel(linear_sampler, cache_uv, 0.0).rgb;
        }
        base = lerp(base, still, outside.tone.z);
    }
    var graded = lerp(base, night_grade(base), outside.control.w);

    let to_tv = float3x3(outside.tv_inverse[0].xyz, outside.tv_inverse[1].xyz, outside.tv_inverse[2].xyz);
    let q = mul(float3(djk_in.uv, 1.0), to_tv);
    let local = q.xy / select(abs(q.z) < 1e-4, 1e-4, q.z);
    let edge = min(min(local.x, 1.0 - local.x), min(local.y, 1.0 - local.y));
    let on_screen = clamp(edge / max(fwidth(edge), 1e-5) + 0.5, 0.0, 1.0) * outside.tv.y * step(0.0, q.z);
    if (on_screen > 0.0) {
        let picture = crt.SampleLevel(linear_sampler, clamp(local, float2(0.0), float2(1.0)), 0.0).rgb;
        graded = lerp(graded, picture * outside.tv.x, on_screen);
    }
    let neon = signs.SampleLevel(linear_sampler, djk_in.uv, 0.0).rgb;
    let glow = halo.SampleLevel(linear_sampler, djk_in.uv, 0.0).rgb / max(outside.tone.y, 1.0);

    let color = graded + neon + glow * outside.control.z + graded * glow * 0.6;
    return float4(color, 1.0);
}
