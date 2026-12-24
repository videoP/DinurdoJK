// planar_debug. Ported from WGSL; edit this file.
// DJK_ROW_MAJOR
#include "full_compat.slang"

struct VertexOut {
    float4 position : SV_Position;
    [[vk::location(0)]] float2 uv : TEXCOORD0;
};

[[vk::binding(0, 0)]] Texture2DArray<float4> reflection_texture : register(t0, space0);

[[vk::binding(1, 0)]] SamplerState reflection_sampler : register(s1, space0);


[shader("vertex")]
VertexOut vs_main(uint vertex_index : SV_VulkanVertexID) {
float2 positions[3] = {
        float2(-1.0, -1.0),
        float2(3.0, -1.0),
        float2(-1.0, 3.0)
    };
    float2 uvs[3] = {
        float2(0.0, 1.0),
        float2(2.0, 1.0),
        float2(0.0, -1.0)
    };
    VertexOut djk_out = (VertexOut)0;
    djk_out.position = float4(positions[vertex_index], 0.0, 1.0);
    djk_out.uv = uvs[vertex_index];
    return djk_out;
}


[shader("fragment")]
float4 fs_main(VertexOut input) : SV_Target0 {
let uv = clamp(input.uv, float2(0.0), float2(1.0));
    let reflected = textureSample(reflection_texture, reflection_sampler, uv, 0);
    let edge = min(min(uv.x, 1.0 - uv.x), min(uv.y, 1.0 - uv.y));
    if ((edge < 0.012)) {
        return float4(1.0, 0.1, 0.8, 1.0);
    }
    return float4(reflected.rgb, 1.0);
}
