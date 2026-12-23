
[shader("vertex")]
float4 vertex(uint i : SV_VulkanVertexID) : SV_Position {
    float2 p[3] = {float2(-1.0,-1.0), float2(3.0,-1.0), float2(-1.0,3.0)};
    return float4(p[i],0.0,1.0);
}
