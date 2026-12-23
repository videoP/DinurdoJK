// WP05 source port; offline compiler/reflection and runtime parity pending.
// Reference: renderer/environment/blue_water_sky_cube.wgsl::cube_vertex
struct CubeVertex {
    float4 position : SV_Position;
    [[vk::location(0)]] float2 clip_xy : TEXCOORD0;
    [[vk::location(1)]] nointerpolation uint face : TEXCOORD1;

};

[shader("vertex")]
CubeVertex cube_vertex(uint vertex : SV_VertexID, uint face : SV_InstanceID) {
    let clip = float2(select(vertex == 1u, 3.0, -1.0),
                         select(vertex == 2u, 3.0, -1.0));
    CubeVertex result_out;
    result_out.position = float4(clip, 0.0, 1.0);
    result_out.clip_xy = clip;
    result_out.face = face;
    return result_out;
}
