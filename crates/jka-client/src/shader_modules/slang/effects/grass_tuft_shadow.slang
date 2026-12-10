// Phase 3 grass source port; compile each entry independently.
#include "grass_compat.slang"
struct GrassUniform_tuft_params {
    float4 values;
};

struct ShadowCaster {
    column_major float4x4 view_proj;
    float4 camera_pos_time;
};
#include "grass_globals.slang"

struct VertexInput {
    [[vk::location(0)]] float3 position : TEXCOORD0;
    [[vk::location(1)]] float2 uv : TEXCOORD1;
    uint instance_index : SV_InstanceID;
};

#include "grass_tuft_transform.slang"
[[vk::binding(0, 0)]] ConstantBuffer<ShadowCaster> shadow : register(b0, space0);
[[vk::binding(0, 1)]] StructuredBuffer<uint> prepared_instances : register(t0, space1);
[[vk::binding(2, 2)]] SamplerState noise_sampler : register(s2, space2);
[[vk::binding(3, 2)]] ConstantBuffer<GrassGlobals> grass : register(b3, space2);
[[vk::binding(4, 2)]] Texture2D<float4> sprite : register(t4, space2);
[[vk::binding(11, 2)]] ConstantBuffer<GrassUniform_tuft_params> tuft_params : register(b11, space2);
struct ShadowOut {
    float4 position : SV_Position;
    [[vk::location(0)]] float2 uv : TEXCOORD0;
};
[shader("vertex")]
ShadowOut vs_main(VertexInput input) {
    let base = input.instance_index * 11u;
    let camera_crush = wp_unpack_half(prepared_instances[base+4u]);
    let bend1 = wp_unpack_half(prepared_instances[base+8u]);
    var djk_out: ShadowOut = (ShadowOut)0;
    djk_out.uv = input.uv;

    if (camera_crush.x >= 6.0 || bend1.y > 0.75) {
        djk_out.position = float4(2.0, 2.0, 2.0, 1.0);
        return djk_out;
    }
    let root = asfloat(uint3(prepared_instances[base], prepared_instances[base+1u], prepared_instances[base+2u]));
    let height = asfloat(prepared_instances[base+3u] & 0xffffff00u) * grass.params.w;
    let turn = wp_unpack_half(prepared_instances[base+6u]);
    let bend0 = wp_unpack_half(prepared_instances[base+7u]);
    let fade = 1.0-smoothstep(4.0, 6.0, camera_crush.x);
    let offset = tuft_offset(input.position, height, tuft_params.values.y, bend1.y, bend1.x, camera_crush.x, turn, bend0) * fade;
    djk_out.position = mul(shadow.view_proj, float4(root+offset, 1.0));
    return djk_out;
}
[shader("fragment")]
void fs_main(ShadowOut input) {
    let a = wp_sample(sprite, noise_sampler, input.uv).a;
    if (djk_select(a < tuft_params.values.x, a >= -tuft_params.values.x, tuft_params.values.x < 0.0)) { discard; }
}

