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
struct LightingSettings {
    uint4 values; // enabled, light count, viewport width, viewport height
    uint4 local_shadows; // enabled, shadowed count, cubemap size, reserved
    uint4 feature_flags; // emissive area lights, voxel/probe GI, point/entity lights, reflection quality
    float4 map_ambient; // xyz q3map2 ambient RGB; w RT sample count
    float4 map_minlight; // source-.map q3map2 minlight RGB; unused by compute/fog consumers
    float4 baked_sun_direction_strength; // xyz toward old sun, w removal strength
    float4 baked_sun_radiance; // RGB old sun intensity / 255
    column_major float4x4 original_sun_shadow_view_proj;
    float4 original_sun_shadow_params; // x requested, y shadow texel size, z cache ready
    float4 baked_indirect_adjust; // x residual exposure, y residual saturation, z shadow PCF softness, w removal budget
    float4 baked_indirect_curve; // x gamma-like power in linear light, y highlight retention, zw reserved
    uint4 baked_sun_debug_mode; // x: 0 off, 1 removal amount, 2 old-sun visibility
    float4 runtime_sun_direction; // xyz toward sun; w 0..1 vanilla sky night blend
    float4 runtime_sun_radiance; // xyz radiance, w live BSP sunlight enabled

};
[[vk::binding(0, 0)]] ConstantBuffer<Camera> camera;
[[vk::binding(5, 1)]] Texture2D<float4> sky_rt;
[[vk::binding(6, 1)]] Texture2D<float4> sky_bk;
[[vk::binding(7, 1)]] Texture2D<float4> sky_lf;
[[vk::binding(8, 1)]] Texture2D<float4> sky_ft;
[[vk::binding(9, 1)]] Texture2D<float4> sky_up;
[[vk::binding(10, 1)]] Texture2D<float4> sky_dn;
[[vk::binding(11, 1)]] SamplerState sky_sampler;
[[vk::binding(2, 2)]] ConstantBuffer<LightingSettings> lighting_settings;
float3 jk2_fast_encode(float3 linear) {
    let x = clamp(linear, float3(0.0), float3(1.0));
    let root = sqrt(x);
    let fourth = sqrt(root);
    let eighth = sqrt(fourth);
    let high = 0.662002687 * root + 0.684122060 * fourth
        - 0.323583601 * eighth - 0.022541147 * x;
    return select(x <= float3(0.0031308), 12.92 * x, high);
}
float3 jk2_fast_decode(float3 encoded) {
    let x = clamp(encoded, float3(0.0), float3(1.0));
    let high = 0.000945259493 + x * (0.032443209706 + x * (
        0.516486173775 + x * (0.700847650651 + x * (
        -0.409055501740 + x * (0.207285015737 - x * 0.048960661348)))));
    return select(x <= float3(0.04045), x / 12.92, high);
}
float4 vanilla_sky_night_tone(float4 color) {
    let night = clamp(lighting_settings.runtime_sun_direction.w, 0.0, 1.0);
    if (night <= 0.0) { return color; }
    let luminance = dot(color.rgb, float3(0.2126, 0.7152, 0.0722));
    let muted = lerp(color.rgb, float3(luminance), night * 0.35);
    let night_gain = lerp(float3(1.0), float3(0.0125, 0.01875, 0.03), float3(night));
    return float4(muted * night_gain, color.a);
}

bool ocean_connected_sky_below_horizon(float direction_z) {
    return (camera.render_flags.y & 65536u) != 0u && direction_z < 0.0;
}

struct SkyBoxOut {
    float4 clip_position : SV_Position;
    [[vk::location(0)]] float2 uv : TEXCOORD0;
    [[vk::location(1)]] float direction_z : TEXCOORD1; // JKA Z-up, interpolated on each sky face

};

// JKA-space view direction of face point (p, q) in [-1, 1]^2: the inverse of
// sample_outer_sky, so (p, q) are that face's sky_uv inputs.
float3 sky_box_direction(uint face, float p, float q) {
    switch (face) {
        case 0u: { return float3(1.0, -p, q); }   // rt: +X, sky_uv(-d.y, d.z)
        case 1u: { return float3(p, 1.0, q); }    // bk: +Y, sky_uv(d.x, d.z)
        case 2u: { return float3(-1.0, p, q); }   // lf: -X, sky_uv(d.y, d.z)
        case 3u: { return float3(-p, -1.0, q); }  // ft: -Y, sky_uv(-d.x, d.z)
        case 4u: { return float3(-q, -p, 1.0); }  // up: +Z, sky_uv(-d.y, -d.x)
        default: { return float3(q, -p, -1.0); }  // dn: -Z, sky_uv(-d.y, d.x)
    }
}

// Renderer space is JKA [x, z, -y]. Any box size works: depth is forced to the
// far value exactly as sky_vertex does for the BSP sky polygons.
float4 sky_box_clip(float3 d) {
    let position = camera.camera_pos_time.xyz + float3(d.x, d.z, -d.y) * 1024.0;
    var clip = mul(camera.view_proj, float4(position, 1.0));
    clip.z = 0.0;
    return clip;
}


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

[shader("vertex")]
SkyBoxOut vs_sky_box_rt(uint i : SV_VertexID) { return sky_box_vertex(0u, i); }
[shader("vertex")]
SkyBoxOut vs_sky_box_bk(uint i : SV_VertexID) { return sky_box_vertex(1u, i); }
[shader("vertex")]
SkyBoxOut vs_sky_box_lf(uint i : SV_VertexID) { return sky_box_vertex(2u, i); }
[shader("vertex")]
SkyBoxOut vs_sky_box_ft(uint i : SV_VertexID) { return sky_box_vertex(3u, i); }
[shader("vertex")]
SkyBoxOut vs_sky_box_up(uint i : SV_VertexID) { return sky_box_vertex(4u, i); }
[shader("vertex")]
SkyBoxOut vs_sky_box_dn(uint i : SV_VertexID) { return sky_box_vertex(5u, i); }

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

