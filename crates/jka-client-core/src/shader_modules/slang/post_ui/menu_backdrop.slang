// Live on Vulkan (renderer/ui_slang.rs). Keep in step with menu_backdrop.wgsl, the other-backend path.
#include "fullscreen.slang"
[shader("vertex")] FullscreenOut vs_main(uint index : SV_VulkanVertexID) {return fullscreen(index);}
[[vk::binding(0, 0)]] Texture2D<float4> source_texture : register(t0, space0);
[[vk::binding(1, 0)]] SamplerState source_sampler : register(s1, space0);
[shader("fragment")] float4 fs_main(FullscreenOut input) : SV_Target0 {
    float2 dims = float2(dimensions(source_texture));
    float2 texel = 2.0 / max(dims, float2(1.0));
    float2 uv = input.uv;

    // A compact 3x3 Gaussian kernel. This pass is lazy and only exists after a
    // menu page requests the blurred/desaturated live backdrop. Gameplay and
    // the VIDEO setup tab pay no fullscreen-pass cost.
    float3 color = source_texture.Sample(source_sampler, uv).rgb * 4.0;
    color += source_texture.Sample(source_sampler, uv + float2( texel.x, 0.0)).rgb * 2.0;
    color += source_texture.Sample(source_sampler, uv + float2(-texel.x, 0.0)).rgb * 2.0;
    color += source_texture.Sample(source_sampler, uv + float2(0.0,  texel.y)).rgb * 2.0;
    color += source_texture.Sample(source_sampler, uv + float2(0.0, -texel.y)).rgb * 2.0;
    color += source_texture.Sample(source_sampler, uv + float2( texel.x,  texel.y)).rgb;
    color += source_texture.Sample(source_sampler, uv + float2(-texel.x,  texel.y)).rgb;
    color += source_texture.Sample(source_sampler, uv + float2( texel.x, -texel.y)).rgb;
    color += source_texture.Sample(source_sampler, uv + float2(-texel.x, -texel.y)).rgb;
    color *= 1.0 / 16.0;

    float luma = dot(color, float3(0.2126, 0.7152, 0.0722));
    color = lerp(color, float3(luma), 0.30);
    return float4(color, 1.0);
}
