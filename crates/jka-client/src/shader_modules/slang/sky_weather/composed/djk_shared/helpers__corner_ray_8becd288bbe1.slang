
float3 corner_ray(float2 clip) {
    let djk_point = mul(float4(clip, 0.5, 1.0), sky.inverse_projection);
    return (mul(float4(djk_point.xyz / djk_point.w, 0.0), sky.view_to_world)).xyz;
}

[shader("vertex")]
DomeVertex dome_vertex(uint index : SV_VertexID) {

    let clip = float2(select(index == 1u, 3.0, -1.0), select(index == 2u, 3.0, -1.0));
    DomeVertex djk_out = {};
    djk_out.position = float4(clip, 0.0, 1.0);
    djk_out.view_ray = corner_ray(clip);
    return djk_out;
}
