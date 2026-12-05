// WP04 source candidate, offline assembled before translation.
// Direct declaration candidate; host composition must be matched
#include "../translated/wp04_compat.slang"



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
    var wp_out: Vertex = (Vertex)0;
    wp_out.position = float4(xy, (depth - camera.clip.x) / (camera.clip.y - camera.clip.x), 1.0);
    wp_out.depth = depth;
    return wp_out;
}
[shader("fragment")]
[[vk::location(0)]] float capture_depth(Vertex wp_in) : SV_Target0 {
    return wp_in.depth;
}


