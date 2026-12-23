[shader("vertex")] FullscreenOut vs_main(uint index:SV_VulkanVertexID) {
    const float2 p[3]={float2(-1,-3),float2(3,1),float2(-1,1)};
    FullscreenOut o;o.position=float4(p[index],0,1);o.uv=p[index]*float2(0.5,-0.5)+0.5;return o;
}
struct CrtUniform {float4 output_input_size;float4 filter_params;float4 mask_corner;};
