#ifndef DJK_EFFECTS_COMPOSED_HELPERS
#define DJK_EFFECTS_COMPOSED_HELPERS
#include "packing.slang"
// WGSL select has the false operand first, and accepts per-component masks.
// Keep as an ordinary inlineable pure function, not a runtime feature selector.
T djk_select<T>(T f, T t, bool c) { return c ? t : f; }
float2 djk_select(float2 f, float2 t, bool2 c) { return float2(c.x ? t.x : f.x, c.y ? t.y : f.y); }
float3 djk_select(float3 f, float3 t, bool3 c) { return float3(c.x ? t.x : f.x, c.y ? t.y : f.y, c.z ? t.z : f.z); }
float4 djk_select(float4 f, float4 t, bool4 c) { return float4(c.x ? t.x : f.x, c.y ? t.y : f.y, c.z ? t.z : f.z, c.w ? t.w : f.w); }
int2 djk_select(int2 f, int2 t, bool2 c) { return int2(c.x ? t.x : f.x, c.y ? t.y : f.y); }
int3 djk_select(int3 f, int3 t, bool3 c) { return int3(c.x ? t.x : f.x, c.y ? t.y : f.y, c.z ? t.z : f.z); }
int4 djk_select(int4 f, int4 t, bool4 c) { return int4(c.x ? t.x : f.x, c.y ? t.y : f.y, c.z ? t.z : f.z, c.w ? t.w : f.w); }
uint2 djk_select(uint2 f, uint2 t, bool2 c) { return uint2(c.x ? t.x : f.x, c.y ? t.y : f.y); }
uint3 djk_select(uint3 f, uint3 t, bool3 c) { return uint3(c.x ? t.x : f.x, c.y ? t.y : f.y, c.z ? t.z : f.z); }
uint4 djk_select(uint4 f, uint4 t, bool4 c) { return uint4(c.x ? t.x : f.x, c.y ? t.y : f.y, c.z ? t.z : f.z, c.w ? t.w : f.w); }
uint2 djk_dimensions(Texture2D<float4> tex, uint mip = 0u) { uint w,h,m; tex.GetDimensions(mip,w,h,m); return uint2(w,h); }
uint2 djk_dimensions(Texture2D<float> tex, uint mip = 0u) { uint w,h,m; tex.GetDimensions(mip,w,h,m); return uint2(w,h); }
uint2 djk_dimensions(Texture2DArray<float> tex, uint mip = 0u) { uint w,h,l,m; tex.GetDimensions(mip,w,h,l,m); return uint2(w,h); }
uint djk_layers(Texture2DArray<float> tex) { uint w,h,l,m; tex.GetDimensions(0,w,h,l,m); return l; }
uint3 djk_dimensions(Texture3D<float4> tex, uint mip = 0u) { uint w,h,d,m; tex.GetDimensions(mip,w,h,d,m); return uint3(w,h,d); }
uint2 djk_dimensions(RWTexture2D<float4> tex) { uint w,h; tex.GetDimensions(w,h); return uint2(w,h); }
uint3 djk_dimensions(RWTexture3D<float4> tex) { uint w,h,d; tex.GetDimensions(w,h,d); return uint3(w,h,d); }
uint pack2x16snorm(float2 v) {
    int2 b = int2(round(clamp(v, -1.0, 1.0) * 32767.0));
    return (asuint(b.x) & 65535u) | ((asuint(b.y) & 65535u) << 16u);
}
float2 unpack2x16snorm(uint v) {
    int lo = asint(v << 16u) >> 16;
    int hi = asint(v) >> 16;
    return clamp(float2(lo,hi) / 32767.0, -1.0, 1.0);
}
#endif
