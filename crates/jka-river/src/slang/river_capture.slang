// Orthographic R32f scene-depth capture for WaterAdvanced's top/under inputs.
// XY is stored canonically (rows increase with local Y); underside culling is
// reversed by the pipeline so it sees the other side of single-sided meshes.

struct Camera {
    float4 projection;
    float4 clip;
};

[[vk::binding(0, 0)]] ConstantBuffer<Camera> camera : register(b0, space0);

struct Vertex {
    float4 position : SV_Position;
    [[vk::location(0)]] float depth : TEXCOORD0;
};

[shader("vertex")]
Vertex capture_vertex([[vk::location(0)]] float3 position : TEXCOORD0) {
    let depth = (position.z - camera.projection.y) * camera.projection.z;
    let xy = position.xy / camera.projection.x * float2(2.0, -2.0);
    Vertex djk_out = (Vertex)0;
    djk_out.position = float4(xy, (depth - camera.clip.x) / (camera.clip.y - camera.clip.x), 1.0);
    djk_out.depth = depth;
    return djk_out;
}

[shader("fragment")]
float capture_depth(Vertex in) : SV_Target0 {
    return in.depth;
}
