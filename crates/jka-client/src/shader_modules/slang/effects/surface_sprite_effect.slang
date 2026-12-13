// WP06: port of surface_sprite_effect.wgsl, including referenced named WGSL sections.
// Live on Vulkan. Keep in step with surface_sprite_effect.wgsl, the other-backend path.
struct Camera {
    column_major float4x4 view_proj;
    float4 camera_pos_time;
    float4 clip_plane;
    uint4 render_flags;
    float4 camera_forward;
};

[[vk::binding(0, 0)]] ConstantBuffer<Camera> camera : register(b0, space0);
[[vk::binding(0, 1)]] Texture2D<float4> sprite_texture : register(t0, space1);
[[vk::binding(1, 1)]] SamplerState sprite_sampler : register(s1, space1);

struct VertexInput {
    [[vk::location(0)]] float3 position : TEXCOORD0;
    [[vk::location(1)]] float2 uv : TEXCOORD1;
    [[vk::location(2)]] float4 color : TEXCOORD2;
    [[vk::location(3)]] float alpha_cutoff : TEXCOORD3;
};
#include "djk_shared/interface__VertexOutput_88a3db3c9b57.slang"

[shader("vertex")]
VertexOutput vs_main(VertexInput input) {
    VertexOutput output;
    output.position = mul(camera.view_proj, float4(input.position, 1.0));
    output.uv = input.uv;
    output.color = input.color;
    output.alpha_cutoff = input.alpha_cutoff;
    return output;
}
#include "djk_shared/interface__fs_main_2b3f6ef6d931.slang"

[shader("fragment")]
float4 fs_wireframe() : SV_Target0 {
    return float4(0.0, 1.0, 0.0, 1.0);
}
