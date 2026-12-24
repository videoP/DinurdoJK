// ao_field_msaa. Ported from WGSL; edit this file.
// DJK_ROW_MAJOR
#include "full_compat.slang"
float textureLoad(Texture2DMS<float> tex, int2 p, int index) { return tex.Load(p, index); }

struct Params {
    float4x4 inverse_view;
    float4x4 world_to_local;
    float4x4 local_to_world;
    float4 minimum;
    float4 extent;
    float4 dims_strength;
    float4 screen;
};

[[vk::binding(0, 0)]] ConstantBuffer<Params> p : register(b0, space0);

#ifndef DJK_SAMPLES
#define DJK_SAMPLES 4u
#endif
static const uint SAMPLES = DJK_SAMPLES;

[[vk::binding(1, 0)]] Texture2DMS<float> depth_tex : register(t1, space0);

[[vk::binding(0, 1)]] Texture3D<float4> field : register(t0, space1);

[[vk::binding(1, 1)]] SamplerState linear_sampler : register(s1, space1);

float depth_at(int2 pixel);

float3 world_at(int2 pixel, float d);

float3 gradient(int2 pixel, int2 delta, float d, float3 c);


[shader("vertex")]
float4 vs_main(uint i : SV_VulkanVertexID) : SV_Position {
let xy=float2(float((i<<1u)&2u),float(i&2u));
    return float4(xy*float2(2.,-2.)+float2(-1.,1.),0.,1.);
}


float depth_at(int2 pixel) {
let q=clamp(pixel,int2(0),int2(p.screen.xy)-int2(1));
    var d=0.; for(var i=0u;i<SAMPLES;i++){d=max(d,textureLoad(depth_tex,q,int(i)));} return d;
}
#include "djk_shared/helpers__world_at_e5b777abca6c.slang"
