// companion_blit. Ported from WGSL; edit this file.
// DJK_ROW_MAJOR
#include "full_compat.slang"

struct VertexOut {
    float4 position : SV_Position;
};

[[vk::binding(0, 0)]] Texture2D<float4> scene_texture : register(t0, space0);

float3 scene_load(float4 position);

float3 aces_fitted(float3 x);


[shader("vertex")]
VertexOut vs_main(uint vertex_index : SV_VulkanVertexID) {
float2 positions[3] = {
        float2(-1.0, -1.0),
        float2( 3.0, -1.0),
        float2(-1.0,  3.0)};
    VertexOut djk_out = (VertexOut)0;
    djk_out.position = float4(positions[vertex_index], 0.0, 1.0);
    return djk_out;
}


float3 scene_load(float4 position) {
let dimensions = int2(textureDimensions(scene_texture));
    let pixel = clamp(int2(position.xy), int2(0), dimensions - int2(1));
    return textureLoad(scene_texture, pixel, 0).rgb;
}


float3 aces_fitted(float3 x) {
let a = 2.51;
    let b = 0.03;
    let c = 2.43;
    let d = 0.59;
    let e = 0.14;
    return clamp((x * (a * x + float3(b))) / (x * (c * x + float3(d)) + float3(e)), float3(0.0), float3(1.0));
}


[shader("fragment")]
float4 fs_ldr(VertexOut in) : SV_Target0 {
return float4(scene_load(in.position), 1.0);
}


[shader("fragment")]
float4 fs_hdr(VertexOut in) : SV_Target0 {
return float4(aces_fitted(scene_load(in.position)), 1.0);
}
