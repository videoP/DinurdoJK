
#ifndef DJK_WP03_GENERATED_ABI
#define DJK_WP03_GENERATED_ABI
// WP03 continuation: translated from authoritative composed WGSL; source candidate, not backend validated.
// WGSL storage buffer length and image dimensions; sampled resources return four components.
uint djkCount<T>(StructuredBuffer<T> b) { uint n,s; b.GetDimensions(n,s); return n; }
uint2 djkDims<T : ITexelElement>(Texture2D<T> t) { uint w,h; t.GetDimensions(w,h); return uint2(w,h); }
uint2 djkDims<T : ITexelElement>(Texture2DArray<T> t) { uint w,h,n; t.GetDimensions(w,h,n); return uint2(w,h); }
uint2 djkDims<T : ITexelElement>(RWTexture2D<T> t) { uint w,h; t.GetDimensions(w,h); return uint2(w,h); }
uint djkLayers(TextureCubeArray<float> t) { uint w,h,n; t.GetDimensions(w,h,n); return n; }
uint pack2x16float(float2 x) { return f32tof16(x.x) | (f32tof16(x.y)<<16); }
float2 unpack2x16float(uint x) { return float2(f16tof32(x&65535u),f16tof32(x>>16)); }
uint pack4x8snorm(float4 v) { int4 q=int4(round(clamp(v,-1.0,1.0)*127.0)); uint4 u=asuint(q)&255u; return u.x|(u.y<<8)|(u.z<<16)|(u.w<<24); }
float4 unpack4x8snorm(uint v) { int4 s=int4(v<<24,v<<16,v<<8,v); return clamp(float4(s>>24)/127.0,-1.0,1.0); }

uint djkLayers<T : ITexelElement>(Texture2DArray<T> t) { uint w,h,n; t.GetDimensions(w,h,n); return n; }
#endif

#ifndef DJK_ENABLE_RAY_TRACED_SHADOWS
#define DJK_ENABLE_RAY_TRACED_SHADOWS false
#endif
