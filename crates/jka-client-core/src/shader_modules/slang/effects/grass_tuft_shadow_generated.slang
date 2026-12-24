// Ported from WGSL; edit this file.
// Loaded by renderer/screen_slang.rs.
// DJK_ROW_MAJOR
#include "full_compat.slang"
float2 djk_unpack2x16float(uint v) { return unpackHalf2x16ToFloat(v); }

struct ShadowCaster {
    float4x4 view_proj;
    float4 camera_pos_time;
};
#include "djk_shared/simulation__GrassGlobals_bab9237b97aa.slang"
#include "djk_shared/interface__VertexInput_3af7cc88c298.slang"

struct ShadowOut {
    float4 position : SV_Position;
    [[vk::location(0)]] float2 uv : TEXCOORD0;
};

[[vk::binding(0, 0)]] ConstantBuffer<ShadowCaster> shadow : register(b0, space0);

[[vk::binding(0, 1)]] StructuredBuffer<uint> prepared_instances : register(t0, space1);

uint djk_length_prepared_instances() { uint n, stride; prepared_instances.GetDimensions(n,stride); return n; }

[[vk::binding(2, 2)]] SamplerState noise_sampler : register(s2, space2);

[[vk::binding(3, 2)]] ConstantBuffer<GrassGlobals> grass : register(b3, space2);

[[vk::binding(4, 2)]] Texture2D<float4> sprite : register(t4, space2);

[[vk::binding(11, 2)]] ConstantBuffer<float4> tuft_params : register(b11, space2);

float2 tuft_sprite_uv(float2 uv, uint2 size);

float3 tuft_offset(float3 card, float height, float width_ratio, float random, float yaw_random, float camera_distance_m, float2 impulse_bend, float2 wind);


float2 tuft_sprite_uv(float2 uv, uint2 size) {
let half_texel = 0.5 / float(max(size.y, 1u));
    return float2(uv.x, clamp(uv.y, half_texel, 1.0 - half_texel));
}


float3 tuft_offset(float3 card, float height, float width_ratio, float random, float yaw_random, float camera_distance_m, float2 impulse_bend, float2 wind) {
let scale = lerp(0.8, 1.2, random);
    let distance_source = camera_distance_m / ((36.0 / 7.0) * grass.params.x);
    let taper = clamp((768.0 - distance_source) / (768.0 * 0.3), 0.0, 1.0);
    let bladeheight = height * scale * taper;
    let yaw = yaw_random * 6.283185307;
    let sn = sin(yaw);
    let cs = cos(yaw);
    let lateral = float3(cs*card.x - sn*card.z, 0.0, sn*card.x + cs*card.z) * height * width_ratio * scale * 0.5;
    let wind_offset = wind * bladeheight * card.y * card.y;
    var result = lateral + float3(wind_offset.x, bladeheight * card.y - 0.197 * height, wind_offset.y);
    let bendangle = min(length(impulse_bend), 1.483529864);
    if ((bendangle > 0.0001 && card.y > 0.0)) {
        let benddir = impulse_bend / bendangle;
        let arcangle = bendangle * card.y;
        let arcradius = bladeheight / bendangle;
        let horizontaloffset = benddir * (arcradius * (1.0 - cos(arcangle)));
        let bentheight = arcradius * sin(arcangle);
        result += float3(horizontaloffset.x, bentheight - bladeheight * card.y, horizontaloffset.y);
    }
    return result;
}


[shader("vertex")]
ShadowOut vs_main(VertexInput input) {
let base = input.instance_index * 11u;
    let camera_crush = djk_unpack2x16float(prepared_instances[base+4u]);
    let bend1 = djk_unpack2x16float(prepared_instances[base+8u]);
    ShadowOut djk_out = (ShadowOut)0;
    djk_out.uv = input.uv;
    
    if ((camera_crush.x >= 6.0 || bend1.y > 0.75)) {
        djk_out.position = float4(2.0, 2.0, 2.0, 1.0);
        return djk_out;
    }
    let root = asfloat(uint3(prepared_instances[base], prepared_instances[base+1u], prepared_instances[base+2u]));
    let height = asfloat(prepared_instances[base+3u] & 0xffffff00u) * grass.params.w;
    let turn = djk_unpack2x16float(prepared_instances[base+6u]);
    let bend0 = djk_unpack2x16float(prepared_instances[base+7u]);
    let fade = 1.0-smoothstep(4.0, 6.0, camera_crush.x);
    let offset = tuft_offset(input.position, height, tuft_params.y, bend1.y, bend1.x, camera_crush.x, turn, bend0) * fade;
    djk_out.position = mul(float4(root+offset, 1.0), shadow.view_proj);
    return djk_out;
}


[shader("fragment")]
void fs_main(ShadowOut input) {
let a = textureSample(sprite, noise_sampler, tuft_sprite_uv(input.uv, textureDimensions(sprite))).a;
    if ((djk_select((a <= tuft_params.x), (a >= -tuft_params.x), (tuft_params.x < 0.0)))) { discard; }
}
