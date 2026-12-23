// WGSL resource operation adapter. No extra samples, filtering or coordinate changes.
#ifndef DJK_POST_TRANSLATION_OPS
#define DJK_POST_TRANSLATION_OPS
uint2 djk_dimensions(Texture2D<float4> t, uint mip = 0) { uint w,h,n; t.GetDimensions(mip,w,h,n); return uint2(w,h); }
uint2 djk_dimensions(Texture2D<float> t, uint mip = 0) { uint w,h,n; t.GetDimensions(mip,w,h,n); return uint2(w,h); }
uint3 djk_dimensions(Texture3D<float4> t, uint mip = 0) { uint w,h,d,n; t.GetDimensions(mip,w,h,d,n); return uint3(w,h,d); }
uint djk_num_levels(Texture2D<float4> t) { uint w,h,n; t.GetDimensions(0,w,h,n); return n; }
float4 djk_load(Texture2D<float4> t, int2 p, int mip) { return t.Load(int3(p,mip)); }
float djk_load(Texture2D<float> t, int2 p, int mip) { return t.Load(int3(p,mip)); }
float4 djk_load(Texture3D<float4> t, int3 p, int mip) { return t.Load(int4(p,mip)); }
#endif
