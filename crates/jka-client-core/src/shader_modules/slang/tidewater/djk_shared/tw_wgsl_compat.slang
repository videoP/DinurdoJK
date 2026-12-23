#ifndef TW_WGSL_COMPAT
#define TW_WGSL_COMPAT
// WGSL select(falseValue,trueValue,condition). Explicit vector masks for SPIR-V 1.3.
float twSelect(float a,float b,bool c) { return select(c,b,a); }
int twSelect(int a,int b,bool c) { return select(c,b,a); }
uint twSelect(uint a,uint b,bool c) { return select(c,b,a); }
bool twSelect(bool a,bool b,bool c) { return select(c,b,a); }
float2 twSelect(float2 a,float2 b,bool c) { return select(bool2(c, c),b,a); }
float2 twSelect(float2 a,float2 b,bool2 c) { return select(c,b,a); }
float3 twSelect(float3 a,float3 b,bool c) { return select(bool3(c, c, c),b,a); }
float3 twSelect(float3 a,float3 b,bool3 c) { return select(c,b,a); }
float4 twSelect(float4 a,float4 b,bool c) { return select(bool4(c, c, c, c),b,a); }
float4 twSelect(float4 a,float4 b,bool4 c) { return select(c,b,a); }
int2 twSelect(int2 a,int2 b,bool c) { return select(bool2(c, c),b,a); }
int2 twSelect(int2 a,int2 b,bool2 c) { return select(c,b,a); }
int3 twSelect(int3 a,int3 b,bool c) { return select(bool3(c, c, c),b,a); }
int3 twSelect(int3 a,int3 b,bool3 c) { return select(c,b,a); }
int4 twSelect(int4 a,int4 b,bool c) { return select(bool4(c, c, c, c),b,a); }
int4 twSelect(int4 a,int4 b,bool4 c) { return select(c,b,a); }
uint2 twSelect(uint2 a,uint2 b,bool c) { return select(bool2(c, c),b,a); }
uint2 twSelect(uint2 a,uint2 b,bool2 c) { return select(c,b,a); }
uint3 twSelect(uint3 a,uint3 b,bool c) { return select(bool3(c, c, c),b,a); }
uint3 twSelect(uint3 a,uint3 b,bool3 c) { return select(c,b,a); }
uint4 twSelect(uint4 a,uint4 b,bool c) { return select(bool4(c, c, c, c),b,a); }
uint4 twSelect(uint4 a,uint4 b,bool4 c) { return select(c,b,a); }
bool2 twSelect(bool2 a,bool2 b,bool c) { return select(bool2(c, c),b,a); }
bool2 twSelect(bool2 a,bool2 b,bool2 c) { return select(c,b,a); }
bool3 twSelect(bool3 a,bool3 b,bool c) { return select(bool3(c, c, c),b,a); }
bool3 twSelect(bool3 a,bool3 b,bool3 c) { return select(c,b,a); }
bool4 twSelect(bool4 a,bool4 b,bool c) { return select(bool4(c, c, c, c),b,a); }
bool4 twSelect(bool4 a,bool4 b,bool4 c) { return select(c,b,a); }
// textureDimensions returns only width and height, not array layers.
uint2 twDimensions(Texture2D<float4> t) { uint w,h; t.GetDimensions(w,h); return uint2(w,h); }
uint2 twDimensions(Texture2D<float> t) { uint w,h; t.GetDimensions(w,h); return uint2(w,h); }
uint2 twDimensions(Texture2DArray<float4> t) { uint w,h,l; t.GetDimensions(w,h,l); return uint2(w,h); }
uint2 twDimensions(Texture2DArray<float> t) { uint w,h,l; t.GetDimensions(w,h,l); return uint2(w,h); }
#endif
