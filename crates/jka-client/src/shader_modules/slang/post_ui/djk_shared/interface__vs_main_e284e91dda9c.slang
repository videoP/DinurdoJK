
[shader("vertex")]
VertexOut vs_main(uint vertex_index : SV_VulkanVertexID) {
    var positions : float2[3] = {float2(-1.0, -3.0),
        float2(-1.0, 1.0),
        float2(3.0, 1.0)};
    let p = positions[vertex_index];
    var djk_out : VertexOut = {};
    djk_out.position = float4(p, 0.0, 1.0);
    djk_out.uv = float2(p.x * 0.5 + 0.5, 0.5 - p.y * 0.5);
    return djk_out;
}
