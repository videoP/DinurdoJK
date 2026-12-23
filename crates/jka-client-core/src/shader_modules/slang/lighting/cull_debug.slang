// Port of cull_debug.wgsl.
#include "abi.slang"
struct Camera { float4 view_proj[4]; float4 camera_pos_time; };
[[vk::binding(0,0)]] ConstantBuffer<Camera> camera : register(b0,space0);
[[vk::binding(0,1)]] StructuredBuffer<uint> rejection_reason : register(t0,space1);
struct VertexIn { [[vk::location(0)]] float3 position : POSITION; };
struct VertexOut { float4 clip_position : SV_Position; [[vk::location(0)]] nointerpolation uint reason : TEXCOORD0; };
[shader("vertex")] VertexOut vs_main(VertexIn input, uint cull_index : SV_VulkanInstanceID) {
    VertexOut result; result.clip_position=project(camera.view_proj,float4(input.position,1)); result.reason=rejection_reason[cull_index]; return result;
}
float4 rejection_overlay(VertexOut input,bool hiz_only) {
    if (input.reason<1u || input.reason>4u || (hiz_only && input.reason!=2u)) discard;
    let cell=(uint2(input.clip_position.xy)/2u)%4u;
    let lane=input.reason-1u;
    if (cell.x!=lane || cell.y!=lane) discard;
    if (input.reason==1u) return float4(1,0.12,0.04,1);
    if (input.reason==2u) return float4(1,0.08,0.82,1);
    if (input.reason==3u) return float4(0.05,0.86,1,1);
    if (input.reason==4u) return float4(1,0.86,0.08,1);
    return float4(0);
}
[shader("fragment")] float4 fs_main(VertexOut input): SV_Target0 { return rejection_overlay(input,false); }
[shader("fragment")] float4 fs_hiz_main(VertexOut input): SV_Target0 { return rejection_overlay(input,true); }
