// Live on Vulkan (renderer/ui_slang.rs). Keep in step with the WGSL in renderer/frame/preview.rs, the other-backend path.
#include "fullscreen.slang"
[shader("vertex")] FullscreenOut vs_main(uint index : SV_VulkanVertexID) {return fullscreenAlternate(index);}
[[vk::binding(0, 0)]] Texture2D<float4> source : register(t0, space0);
[[vk::binding(1, 0)]] SamplerState samp : register(s1, space0);
[shader("fragment")] float4 fs_main(FullscreenOut input):SV_Target0 {return source.Sample(samp,input.uv);}
