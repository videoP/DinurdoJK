// WP05 source port; offline compiler/reflection and runtime parity pending.
// Reference: bsp.wgsl + geometry/sky.wgsl + materials/legacy_color.wgsl; enhanced horizon gate
struct Camera {
    column_major float4x4 view_proj;
    float4 camera_pos_time;
    float4 clip_plane;
    uint4 render_flags;
    float4 camera_forward;
    column_major float4x4 unjittered_view_proj;
    column_major float4x4 previous_unjittered_view_proj;
    float4 jump_shade;
    float4 foliage_wind;

};
#include "djk_shared/lighting__LightingSettings_bd9a9ff923e0.slang"
[[vk::binding(0, 0)]] ConstantBuffer<Camera> camera;
[[vk::binding(5, 1)]] Texture2D<float4> sky_rt;
[[vk::binding(6, 1)]] Texture2D<float4> sky_bk;
[[vk::binding(7, 1)]] Texture2D<float4> sky_lf;
[[vk::binding(8, 1)]] Texture2D<float4> sky_ft;
[[vk::binding(9, 1)]] Texture2D<float4> sky_up;
[[vk::binding(10, 1)]] Texture2D<float4> sky_dn;
[[vk::binding(11, 1)]] SamplerState sky_sampler;
[[vk::binding(2, 2)]] ConstantBuffer<LightingSettings> lighting_settings;
#include "djk_shared/helpers__jk2_fast_encode_a40d604e003e.slang"

bool ocean_connected_sky_below_horizon(float direction_z) {
    return (camera.render_flags.y & 65536u) != 0u && direction_z < 0.0;
}

struct SkyBoxOut {
    float4 clip_position : SV_Position;
    [[vk::location(0)]] float2 uv : TEXCOORD0;
    [[vk::location(1)]] float direction_z : TEXCOORD1; // JKA Z-up, interpolated on each sky face

};
#include "djk_shared/helpers__sky_box_direction_726bb0c75a69.slang"


SkyBoxOut sky_box_vertex(uint face, uint vertex_index) {
    // Two triangles over the face, corners in (p, q) = [-1, 1]^2.
    const float2 corners[6] = {
        float2(-1.0, -1.0), float2(1.0, -1.0), float2(1.0, 1.0),
        float2(-1.0, -1.0), float2(1.0, 1.0), float2(-1.0, 1.0)};
    let pq = corners[vertex_index];
    SkyBoxOut result_out;
    let direction = sky_box_direction(face, pq.x, pq.y);
    result_out.clip_position = sky_box_clip(direction);
    result_out.uv = float2((pq.x + 1.0) * 0.5, (1.0 - pq.y) * 0.5);
    result_out.direction_z = direction.z;
    return result_out;
}
#include "djk_shared/helpers__vs_sky_box_rt_530c12ab11a5.slang"

// sky_uv's edge inset, kept per pixel so the result matches sample_outer_sky.
float2 sky_box_uv(float2 uv) {
    return clamp(uv, float2(0.001), float2(0.999));
}

float4 sky_box_color(SkyBoxOut input, float4 color) {
    if (ocean_connected_sky_below_horizon(input.direction_z)) {
        return float4(0.0, 0.0, 0.0, 1.0);
    }
    // Reuse the exact OpenJK/JK2 overbright compensation and vanilla sky tint
    // of the world-sky path, including the authored cloud box.
    return outer_sky_identity_light(color);
}
[shader("fragment")]
float4 fs_sky_box_rt(SkyBoxOut input) : SV_Target0 { return sky_box_color(input, sky_rt.Sample(sky_sampler, sky_box_uv(input.uv))); }
[shader("fragment")]
float4 fs_sky_box_bk(SkyBoxOut input) : SV_Target0 { return sky_box_color(input, sky_bk.Sample(sky_sampler, sky_box_uv(input.uv))); }
[shader("fragment")]
float4 fs_sky_box_lf(SkyBoxOut input) : SV_Target0 { return sky_box_color(input, sky_lf.Sample(sky_sampler, sky_box_uv(input.uv))); }
[shader("fragment")]
float4 fs_sky_box_ft(SkyBoxOut input) : SV_Target0 { return sky_box_color(input, sky_ft.Sample(sky_sampler, sky_box_uv(input.uv))); }
[shader("fragment")]
float4 fs_sky_box_up(SkyBoxOut input) : SV_Target0 { return sky_box_color(input, sky_up.Sample(sky_sampler, sky_box_uv(input.uv))); }
[shader("fragment")]
float4 fs_sky_box_dn(SkyBoxOut input) : SV_Target0 { return sky_box_color(input, sky_dn.Sample(sky_sampler, sky_box_uv(input.uv))); }

