// DJK_ROW_MAJOR
// Depth-only draw of the static opaque world before the main pass. The position
// must stay the world vertex shader's exact expression (`world_vertex`): both
// passes have to cover the same samples, or an edge would show a hole.
struct Camera { float4x4 view_proj; };
[[vk::binding(0, 0)]] ConstantBuffer<Camera> camera : register(b0, space0);

struct VertexOut { [[vk::invariant]] precise float4 clip_position : SV_Position; };

[shader("vertex")]
VertexOut vs_main([[vk::location(0)]] float3 position : POSITION) {
    VertexOut output;
    output.clip_position = mul(float4(position, 1.0), camera.view_proj);
    return output;
}
