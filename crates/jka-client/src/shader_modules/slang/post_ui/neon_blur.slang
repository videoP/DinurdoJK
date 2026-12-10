// Live on Vulkan (renderer/ui_slang.rs). Keep in step with neon_menu/neon_blur.wgsl, the other-backend path.
#include "fullscreen.slang"
[shader("vertex")] FullscreenOut vs_main(uint index : SV_VulkanVertexID) {return fullscreen(index);}
[[vk::binding(0, 0)]] Texture2D<float4> source : register(t0, space0);
[[vk::binding(1, 0)]] Texture2D<float4> current : register(t1, space0);
[[vk::binding(2, 0)]] SamplerState linear_sampler : register(s2, space0);
float3 tap(float2 uv) {
    return source.SampleLevel(linear_sampler, uv, 0.0).rgb;
}

[shader("fragment")] float4 fs_down(FullscreenOut input) : SV_Target0 {
    float2 t = 1.0 / float2(dimensions(source));
    float2 uv = input.uv;
    float3 a = tap(uv + t * float2(-2.0, -2.0));
    float3 b = tap(uv + t * float2(0.0, -2.0));
    float3 c = tap(uv + t * float2(2.0, -2.0));
    float3 d = tap(uv + t * float2(-2.0, 0.0));
    float3 e = tap(uv);
    float3 f = tap(uv + t * float2(2.0, 0.0));
    float3 g = tap(uv + t * float2(-2.0, 2.0));
    float3 h = tap(uv + t * float2(0.0, 2.0));
    float3 i = tap(uv + t * float2(2.0, 2.0));
    float3 j = tap(uv + t * float2(-1.0, -1.0));
    float3 k = tap(uv + t * float2(1.0, -1.0));
    float3 l = tap(uv + t * float2(-1.0, 1.0));
    float3 m = tap(uv + t * float2(1.0, 1.0));
    float3 color = e * 0.125 + (a + c + g + i) * 0.03125 + (b + d + f + h) * 0.0625 + (j + k + l + m) * 0.125;
    return float4(max(color, float3(0.0)), 1.0);
}

[shader("fragment")] float4 fs_up(FullscreenOut input) : SV_Target0 {
    float2 t = 1.0 / float2(dimensions(source));
    float2 uv = input.uv;
    float3 lower = tap(uv) * 4.0;
    lower += (tap(uv + float2(t.x, 0.0)) + tap(uv - float2(t.x, 0.0))
        + tap(uv + float2(0.0, t.y)) + tap(uv - float2(0.0, t.y))) * 2.0;
    lower += tap(uv + t) + tap(uv - t) + tap(uv + float2(t.x, -t.y)) + tap(uv + float2(-t.x, t.y));
    float3 here = current.SampleLevel(linear_sampler, uv, 0.0).rgb;
    return float4(here + lower / 16.0, 1.0);
}
