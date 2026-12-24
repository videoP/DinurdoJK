// dlss_copy. Ported from WGSL; edit this file.
// DJK_ROW_MAJOR
#include "full_compat.slang"

struct Varyings {
    float4 position : SV_Position;
};

[[vk::binding(0, 0)]] Texture2D<float4> source_texture : register(t0, space0);


[shader("vertex")]
Varyings vs_main(uint vertex_index : SV_VulkanVertexID) {
float2 points[3] = {
        float2(-1.0, -1.0),
        float2( 3.0, -1.0),
        float2(-1.0,  3.0)
    };
    Varyings djk_out = (Varyings)0;
    djk_out.position = float4(points[vertex_index], 0.0, 1.0);
    return djk_out;
}


[shader("fragment")]
float4 fs_main(Varyings in) : SV_Target0 {
return textureLoad(source_texture, int2(in.position.xy), 0);
}
