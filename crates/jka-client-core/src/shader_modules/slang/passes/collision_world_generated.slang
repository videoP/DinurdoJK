// collision_world. Ported from WGSL; edit this file.
// DJK_ROW_MAJOR
#include "full_compat.slang"

struct Camera {
    float4x4 view_proj;
    float4 camera_pos_time;
    float4 clip_plane;
    uint4 render_flags;
    float4 camera_forward;
    float4x4 unjittered_view_proj;
    float4x4 previous_unjittered_view_proj;
    float4 jump_shade;
    float4 foliage_wind;
};

struct TexturedVertexOut {
    float4 position : SV_Position;
    [[vk::location(0)]] float shade : TEXCOORD0;
    [[vk::location(1)]] float2 uv : TEXCOORD1;
};

[[vk::binding(0, 0)]] ConstantBuffer<Camera> camera : register(b0, space0);

[[vk::binding(0, 1)]] Texture2D<float4> orange_grid : register(t0, space1);

[[vk::binding(1, 1)]] Texture2D<float4> gray_grid : register(t1, space1);

[[vk::binding(2, 1)]] SamplerState world_sampler : register(s2, space1);

#ifndef DJK_GRID_GRAY
#define DJK_GRID_GRAY false
#endif
static const bool GRID_GRAY = DJK_GRID_GRAY;


[shader("vertex")]
TexturedVertexOut vs_main([[vk::location(0)]] float3 position : TEXCOORD0, [[vk::location(1)]] float3 normal : TEXCOORD1) {
TexturedVertexOut output = (TexturedVertexOut)0;
    output.position = mul(float4(position, 1.0), camera.view_proj);
    output.shade = 0.16 + 0.20 * abs(normal.y) + 0.06 * abs(normal.z);
    let axis = abs(normal);
    if ((axis.y >= axis.x && axis.y >= axis.z)) {
        output.uv = position.xz * (1.0 / 128.0);
    } else if ((axis.x >= axis.z)) {
        output.uv = position.zy * (1.0 / 128.0);
    } else {
        output.uv = position.xy * (1.0 / 128.0);
    }
    return output;
}


// Shitter-prepared map: `uv` is the grid UV baked at map load (scene::geometry::bake_grid_uvs).
[shader("vertex")]
TexturedVertexOut vs_baked([[vk::location(0)]] float3 position : TEXCOORD0, [[vk::location(1)]] float3 normal : TEXCOORD1, [[vk::location(2)]] float2 uv : TEXCOORD2) {
TexturedVertexOut output = (TexturedVertexOut)0;
    output.position = mul(float4(position, 1.0), camera.view_proj);
    output.shade = 0.16 + 0.20 * abs(normal.y) + 0.06 * abs(normal.z);
    output.uv = uv;
    return output;
}


[shader("vertex")]
TexturedVertexOut vs_precomputed([[vk::location(0)]] float3 position : TEXCOORD0, [[vk::location(1)]] float shade : TEXCOORD1, [[vk::location(2)]] float2 uv : TEXCOORD2) {
TexturedVertexOut output = (TexturedVertexOut)0;
    output.position = mul(float4(position, 1.0), camera.view_proj);
    output.shade = shade;
    output.uv = uv;
    return output;
}


[shader("fragment")]
float4 fs_main([[vk::location(0)]] float shade : TEXCOORD0, [[vk::location(1)]] float2 uv : TEXCOORD1) : SV_Target0 {
float3 albedo = (float3)0;
    if ((GRID_GRAY)) {
        albedo = textureSample(gray_grid, world_sampler, uv).rgb;
    } else {
        albedo = textureSample(orange_grid, world_sampler, uv).rgb;
    }
    return float4(albedo * (shade * 2.0), 1.0);
}
