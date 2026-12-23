[shader("vertex")]
Out vs_main(uint index : SV_VulkanVertexID) {
    let positions : float2[3] = {float2(-1.0, -3.0), float2(-1.0, 1.0), float2(3.0, 1.0)};
    let p = positions[index];
    var djk_out : Out = {};
    djk_out.position = float4(p, 0.0, 1.0);
    djk_out.uv = p * float2(0.5, -0.5) + 0.5;
    return djk_out;
}
