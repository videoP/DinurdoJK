// WP06: runtime-composed source candidate: grass_shadow_ninja
// Independent entry compilation; source ABI only, see port.json.
#include "composed_helpers.slang"
struct ShadowCaster {
    column_major float4x4 view_proj;
    float4 camera_pos_time;
};

[[vk::binding(0, 0)]] ConstantBuffer<ShadowCaster> shadow : register(b0, space0);

[[vk::binding(0, 1)]] StructuredBuffer<uint> prepared_instances : register(t0, space1);

static const float PI = 3.14159265358979323846;
static const uint PREPARED_WORDS = 11u;
static const float FULL_SHADOW_METERS = 4.0;
static const float MAX_SHADOW_METERS = 6.0;
static const float WORLD_SCALE = 1.0 / 64.0;

struct VertexInput {
    [[vk::location(0)]] float3 position : TEXCOORD0;
    [[vk::location(1)]] float2 uv : TEXCOORD1;
    uint instance_index : SV_InstanceID;
};

[shader("vertex")]
float4 vs_main(VertexInput input) : SV_Position {
    let base = input.instance_index * PREPARED_WORDS;
    let camera_crush = unpack2x16float(prepared_instances[base + 4u]);
    let camera_distance_m = camera_crush.x;

    if ((camera_distance_m >= MAX_SHADOW_METERS)) {
        return float4(2.0, 2.0, 2.0, 1.0);
    }

    let root_world = asfloat(uint3(
        prepared_instances[base + 0u],
        prepared_instances[base + 1u],
        prepared_instances[base + 2u]));
    let authored_height_scale = asfloat(prepared_instances[base + 3u] & 0xffffff00u);
    let hw = unpack2x16float(prepared_instances[base + 5u]);
    let turn = unpack2x16float(prepared_instances[base + 6u]);
    let bend0 = unpack2x16float(prepared_instances[base + 7u]);
    let bend1 = unpack2x16float(prepared_instances[base + 8u]);

    let height_factor = 1.0 - input.uv.y;
    let h2 = height_factor * height_factor;
    let turbulence = lerp(bend0.y, bend1.x, h2);
    let uncrushed_bend = bend0.x * height_factor + turbulence;
    let bend_angle = lerp(0.63 * PI, uncrushed_bend, camera_crush.y);
    let sin_bend = sin(bend_angle);
    let cos_bend = cos(bend_angle);

    let range_fade = 1.0 - smoothstep(FULL_SHADOW_METERS, MAX_SHADOW_METERS, camera_distance_m);
    var vertex_m = input.position * authored_height_scale;
    vertex_m.x *= hw.y * range_fade;
    vertex_m.y *= hw.x * 1.20 * range_fade;

    let bent_vertex = float3(
        vertex_m.x,
        cos_bend * vertex_m.y - sin_bend * vertex_m.z,
        sin_bend * vertex_m.y + cos_bend * vertex_m.z);
    let vertex_m_turned = float3(
        turn.y * bent_vertex.x + turn.x * bent_vertex.z,
        bent_vertex.y,
        -turn.x * bent_vertex.x + turn.y * bent_vertex.z);
    let world_position = root_world + vertex_m_turned / WORLD_SCALE;
    return mul(shadow.view_proj, float4(world_position + ninja_grass_offset(height_factor, turbulence, turn) * (range_fade * camera_crush.y), 1.0));
}

[[vk::binding(8, 2)]] Texture2D<float4> ninja_grass_wpo_mask : register(t8, space2);
[[vk::binding(9, 2)]] SamplerState ninja_grass_clamp : register(s9, space2);

float3 ninja_grass_offset(float height, float weather_bend, float2 wind_heading) {

    let mask_v = lerp(255.5 / 256.0, 0.5 / 256.0, clamp(height, 0.0, 1.0));
    let mask = ninja_grass_wpo_mask.SampleLevel(ninja_grass_clamp, float2(0.5, mask_v), 0.0).r;

    let planar = clamp(wind_heading * (weather_bend * 4.0), float2(-2.0), float2(2.0));
    let vertical = clamp(pow(abs(weather_bend), 1.0) * 0.0, -10.0, 10.0);
    return float3(planar.x, vertical, planar.y) * (mask * 30.0 / 2.54);
}
