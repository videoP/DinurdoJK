// Live on Vulkan (renderer/ui_slang.rs). Keep in step with neon_menu/neon_chrome.wgsl, the other-backend path.
#include "fullscreen.slang"
[shader("vertex")] FullscreenOut vs_main(uint index : SV_VulkanVertexID) {return fullscreen(index);}
[[vk::binding(0, 0)]] Texture2D<float4> emission : register(t0, space0);
[[vk::binding(1, 0)]] Texture2D<float4> halo : register(t1, space0);
[[vk::binding(2, 0)]] SamplerState linear_sampler : register(s2, space0);
[shader("fragment")] float4 fs_main(FullscreenOut input) : SV_Target0 {
    float3 tube = emission.SampleLevel(linear_sampler, input.uv, 0.0).rgb;
    float3 bloom = halo.SampleLevel(linear_sampler, input.uv, 0.0).rgb;
    // Same HDR neon energy as Main, with a slightly restrained atmosphere.
    // Luminous contribution is not pre-multiplied by transparency: light is
    // an additive source. Alpha only attenuates the underlying scene near
    // the physical glass tube. This keeps the glass core bright on any map.
    float3 energy = max(tube * 0.78 + bloom * 0.20, float3(0.0));
    float3 light = float3(1.0) - exp(-energy * 1.2);
    float opacity = clamp(max(light.r, max(light.g, light.b)) * 0.61, 0.0, 0.92);
    return float4(light, opacity);
}
