// Source: bsp_complexity.wgsl. Separate module and layouts.
#include "specialization.slang"
struct Material {
    uint4 header;
    float4 vector_s;
    float4 vector_t;
    float4 mods[8];
    float4 color;
    float4 params;
    float4 pbr_params0;
    float4 pbr_params1;
    float4 reflection_probe;
    float4 planar_plane;
    float4 wave_rgb;
    float4 wave_alpha;
    uint4 wave_funcs;
    float4 ocean_color;
    float4 ocean_material;
    float4 ocean_waves;
    float4 ocean_blend_color;
    float4 deform_move_vector;
    float4 deform_move_wave;
    float4 deform_ops[6];
};

[[vk::binding(0,1)]] Texture2D<float4> base_texture : register(t0, space1);
[[vk::binding(1,1)]] SamplerState base_sampler : register(s1, space1);
[[vk::binding(4,1)]] ConstantBuffer<Material> material : register(b4, space1);
[[vk::binding(0,0)]] Texture2D<float4> cost_buffer : register(t0, space0);
struct HeatmapVertexInput {
    float4 position : SV_Position;
    [[vk::location(0)]] float2 uv : TEXCOORD0;
    [[vk::location(2)]] float4 color : TEXCOORD2;
};

float wgsl_select(float a, float b, bool c) { return c ? b : a; }
[shader("fragment")]
float4 fs_cost(HeatmapVertexInput input) : SV_Target0 {
    let sampled = base_texture.Sample(base_sampler, input.uv);
    var stage_alpha = material.color.a;
    if ((material.header.z & MATERIAL_FLAG_ALPHA_VERTEX) != 0u) {
        stage_alpha *= input.color.a;
    } else if ((material.header.z & MATERIAL_FLAG_ALPHA_ONE_MINUS_VERTEX) != 0u) {
        stage_alpha *= 1.0 - input.color.a;
    }
    let alpha = sampled.a * stage_alpha;
    let source_alpha = sampled.a * material.color.a;
    let mask_alpha = wgsl_select(alpha, source_alpha, (material.header.z & MATERIAL_FLAG_MASK_TEXTURE_ALPHA) != 0u);
    if ((material.params.x > 0.0 && mask_alpha < material.params.x)
        || (material.params.x < 0.0 && mask_alpha >= -material.params.x)) {
        discard;
    }
    if (alpha <= 0.001) { discard; }

    return float4(max(material.params.z, 0.0), 0.0, 0.0, 0.0);
}
[shader("vertex")]
float4 vs_composite(uint index : SV_VertexID) : SV_Position {
    let x = float((index << 1u) & 2u);
    let y = float(index & 2u);
    return float4(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0);
}
static const float3 UNREAL_SHADER_COMPLEXITY_COLORS[9] = {
    float3(0.0,   1.0,   0.127),
    float3(0.0,   1.0,   0.0),
    float3(0.046, 0.52,  0.0),
    float3(0.215, 0.215, 0.0),
    float3(0.52,  0.046, 0.0),
    float3(0.7,   0.0,   0.0),
    float3(1.0,   0.0,   0.0),
    float3(1.0,   0.0,   0.5),
    float3(1.0,   0.9,   0.9)};
[shader("fragment")]
float4 fs_composite(float4 pos : SV_Position) : SV_Target0 {
    let cost = cost_buffer.Load(int3(int2(pos.xy), 0)).r;
    if (cost <= 0.001) discard;
    let segment = clamp(cost / 3.0, 0.0, 8.0);
    let i = min(uint(segment), 7u);
    let fraction = segment - float(i);
    let rgb = lerp(UNREAL_SHADER_COMPLEXITY_COLORS[i], UNREAL_SHADER_COMPLEXITY_COLORS[i+1u], fraction);
    return float4(rgb, 1.0);
}
