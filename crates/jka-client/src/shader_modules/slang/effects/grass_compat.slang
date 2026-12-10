#ifndef DJK_GRASS_COMPAT
#define DJK_GRASS_COMPAT
#include "composed_helpers.slang"
uint2 wp_dims(Texture2D<float4> t, uint mip = 0u) { return djk_dimensions(t,mip); }
uint2 wp_dims(Texture2D<uint4> t, uint mip = 0u) { uint w,h,m; t.GetDimensions(mip,w,h,m); return uint2(w,h); }
uint2 wp_dims(Texture2DArray<float> t, uint mip = 0u) { return djk_dimensions(t,mip); }
uint wp_layers(Texture2DArray<float> t) { return djk_layers(t); }
float4 wp_load(Texture2D<float4> t, int2 p, int mip) { return t.Load(int3(p,mip)); }
uint4 wp_load(Texture2D<uint4> t, int2 p, int mip) { return t.Load(int3(p,mip)); }
float wp_load(Texture2DArray<float> t, int2 p, int layer, int mip) { return t.Load(int4(p,layer,mip)); }
float4 wp_sample(Texture2D<float4> t, SamplerState s, float2 p) { return t.Sample(s,p); }
float4 wp_sample_level(Texture2D<float4> t, SamplerState s, float2 p, float mip) { return t.SampleLevel(s,p,mip); }
float wp_compare(Texture2DArray<float> t, SamplerComparisonState s, float2 p, int layer, float refval) { return t.SampleCmp(s,float3(p,float(layer)),refval); }
float wp_compare_level(Texture2DArray<float> t, SamplerComparisonState s, float2 p, int layer, float refval) { return t.SampleCmpLevelZero(s,float3(p,float(layer)),refval); }
uint wp_pack_half(float2 v) { return pack2x16float(v); }
float2 wp_unpack_half(uint v) { return unpack2x16float(v); }
uint wp_length<T>(StructuredBuffer<T> b) { uint n,stride; b.GetDimensions(n,stride); return n; }
#endif
