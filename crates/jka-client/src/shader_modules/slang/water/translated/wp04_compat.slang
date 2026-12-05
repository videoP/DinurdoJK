// WP04 Slang texture and packing adapters; WGSL channel and array-coordinate conventions.
#ifndef WP04_COMPAT_SLANG
#define WP04_COMPAT_SLANG
uint wp_pack_half(float2 v) { return f32tof16(v.x) | (f32tof16(v.y) << 16); }
float2 wp_unpack_half(uint v) { return float2(f16tof32(v & 65535u), f16tof32(v >> 16)); }
uint wp_pack_snorm(float2 v) { int2 i = int2(round(clamp(v, -1.0, 1.0) * 32767.0)); return (uint(i.x) & 65535u) | (uint(i.y) << 16); }
float2 wp_unpack_snorm(uint v) { return clamp(float2(int(v << 16) >> 16, int(v) >> 16) / 32767.0, -1.0, 1.0); }
uint wp_length<T>(StructuredBuffer<T> b) { uint n,s; b.GetDimensions(n,s); return n; }
uint wp_length<T>(RWStructuredBuffer<T> b) { uint n,s; b.GetDimensions(n,s); return n; }

uint2 wp_dims(Texture2D<float4> t, uint mip = 0u) { uint w, h, m; t.GetDimensions(mip, w, h, m); return uint2(w, h); }
uint wp_levels(Texture2D<float4> t) { uint w, h, m; t.GetDimensions(0u, w, h, m); return m; }
float4 wp_load(Texture2D<float4> t, int2 p, int mip) { return t.Load(int3(p, mip)); }
float4 wp_sample(Texture2D<float4> t, SamplerState s, float2 p) { return t.Sample(s, p); }
float4 wp_sample_level(Texture2D<float4> t, SamplerState s, float2 p, float mip) { return t.SampleLevel(s, p, mip); }
float4 wp_sample_bias(Texture2D<float4> t, SamplerState s, float2 p, float bias) { return t.SampleBias(s, p, bias); }
float4 wp_sample_grad(Texture2D<float4> t, SamplerState s, float2 p, float2 dx, float2 dy) { return t.SampleGrad(s, p, dx, dy); }
float4 wp_gather(int channel, Texture2D<float4> t, SamplerState s, float2 p) { if(channel==0) return t.GatherRed(s, p); if(channel==1) return t.GatherGreen(s, p); if(channel==2) return t.GatherBlue(s, p); return t.GatherAlpha(s, p); }
uint2 wp_dims(Texture2D<float> t, uint mip = 0u) { uint w, h, m; t.GetDimensions(mip, w, h, m); return uint2(w, h); }
uint wp_levels(Texture2D<float> t) { uint w, h, m; t.GetDimensions(0u, w, h, m); return m; }
float wp_load(Texture2D<float> t, int2 p, int mip) { return t.Load(int3(p, mip)); }
float wp_sample(Texture2D<float> t, SamplerState s, float2 p) { return t.Sample(s, p); }
float wp_sample_level(Texture2D<float> t, SamplerState s, float2 p, float mip) { return t.SampleLevel(s, p, mip); }
float wp_sample_bias(Texture2D<float> t, SamplerState s, float2 p, float bias) { return t.SampleBias(s, p, bias); }
float wp_sample_grad(Texture2D<float> t, SamplerState s, float2 p, float2 dx, float2 dy) { return t.SampleGrad(s, p, dx, dy); }
float wp_compare(Texture2D<float> t, SamplerComparisonState s, float2 p, float refval) { return t.SampleCmp(s, p, refval); }
float wp_compare_level(Texture2D<float> t, SamplerComparisonState s, float2 p, float refval) { return t.SampleCmpLevelZero(s, p, refval); }
float4 wp_gather(Texture2D<float> t, SamplerState s, float2 p) { return t.GatherRed(s, p); }
uint2 wp_dims(Texture2D<uint4> t, uint mip = 0u) { uint w, h, m; t.GetDimensions(mip, w, h, m); return uint2(w, h); }
uint wp_levels(Texture2D<uint4> t) { uint w, h, m; t.GetDimensions(0u, w, h, m); return m; }
uint4 wp_load(Texture2D<uint4> t, int2 p, int mip) { return t.Load(int3(p, mip)); }
uint2 wp_dims(Texture2D<int4> t, uint mip = 0u) { uint w, h, m; t.GetDimensions(mip, w, h, m); return uint2(w, h); }
uint wp_levels(Texture2D<int4> t) { uint w, h, m; t.GetDimensions(0u, w, h, m); return m; }
int4 wp_load(Texture2D<int4> t, int2 p, int mip) { return t.Load(int3(p, mip)); }
uint2 wp_dims(Texture2DArray<float4> t, uint mip = 0u) { uint w, h, l, m; t.GetDimensions(mip, w, h, l, m); return uint2(w, h); }
uint wp_levels(Texture2DArray<float4> t) { uint w, h, l, m; t.GetDimensions(0u, w, h, l, m); return m; }
uint wp_layers(Texture2DArray<float4> t) { uint w, h, l, m; t.GetDimensions(0u, w, h, l, m); return l; }
float4 wp_load(Texture2DArray<float4> t, int2 p, int layer, int mip) { return t.Load(int4(int3(p, layer), mip)); }
float4 wp_sample(Texture2DArray<float4> t, SamplerState s, float2 p, int layer) { return t.Sample(s, float3(p, float(layer))); }
float4 wp_sample_level(Texture2DArray<float4> t, SamplerState s, float2 p, int layer, float mip) { return t.SampleLevel(s, float3(p, float(layer)), mip); }
float4 wp_sample_bias(Texture2DArray<float4> t, SamplerState s, float2 p, int layer, float bias) { return t.SampleBias(s, float3(p, float(layer)), bias); }
float4 wp_sample_grad(Texture2DArray<float4> t, SamplerState s, float2 p, int layer, float2 dx, float2 dy) { return t.SampleGrad(s, float3(p, float(layer)), dx, dy); }
float4 wp_gather(int channel, Texture2DArray<float4> t, SamplerState s, float2 p, int layer) { if(channel==0) return t.GatherRed(s, float3(p, float(layer))); if(channel==1) return t.GatherGreen(s, float3(p, float(layer))); if(channel==2) return t.GatherBlue(s, float3(p, float(layer))); return t.GatherAlpha(s, float3(p, float(layer))); }
uint2 wp_dims(Texture2DArray<float> t, uint mip = 0u) { uint w, h, l, m; t.GetDimensions(mip, w, h, l, m); return uint2(w, h); }
uint wp_levels(Texture2DArray<float> t) { uint w, h, l, m; t.GetDimensions(0u, w, h, l, m); return m; }
uint wp_layers(Texture2DArray<float> t) { uint w, h, l, m; t.GetDimensions(0u, w, h, l, m); return l; }
float wp_load(Texture2DArray<float> t, int2 p, int layer, int mip) { return t.Load(int4(int3(p, layer), mip)); }
float wp_sample(Texture2DArray<float> t, SamplerState s, float2 p, int layer) { return t.Sample(s, float3(p, float(layer))); }
float wp_sample_level(Texture2DArray<float> t, SamplerState s, float2 p, int layer, float mip) { return t.SampleLevel(s, float3(p, float(layer)), mip); }
float wp_sample_bias(Texture2DArray<float> t, SamplerState s, float2 p, int layer, float bias) { return t.SampleBias(s, float3(p, float(layer)), bias); }
float wp_sample_grad(Texture2DArray<float> t, SamplerState s, float2 p, int layer, float2 dx, float2 dy) { return t.SampleGrad(s, float3(p, float(layer)), dx, dy); }
float wp_compare(Texture2DArray<float> t, SamplerComparisonState s, float2 p, int layer, float refval) { return t.SampleCmp(s, float3(p, float(layer)), refval); }
float wp_compare_level(Texture2DArray<float> t, SamplerComparisonState s, float2 p, int layer, float refval) { return t.SampleCmpLevelZero(s, float3(p, float(layer)), refval); }
float4 wp_gather(Texture2DArray<float> t, SamplerState s, float2 p, int layer) { return t.GatherRed(s, float3(p, float(layer))); }
uint2 wp_dims(Texture2DArray<uint4> t, uint mip = 0u) { uint w, h, l, m; t.GetDimensions(mip, w, h, l, m); return uint2(w, h); }
uint wp_levels(Texture2DArray<uint4> t) { uint w, h, l, m; t.GetDimensions(0u, w, h, l, m); return m; }
uint wp_layers(Texture2DArray<uint4> t) { uint w, h, l, m; t.GetDimensions(0u, w, h, l, m); return l; }
uint4 wp_load(Texture2DArray<uint4> t, int2 p, int layer, int mip) { return t.Load(int4(int3(p, layer), mip)); }
uint2 wp_dims(Texture2DArray<int4> t, uint mip = 0u) { uint w, h, l, m; t.GetDimensions(mip, w, h, l, m); return uint2(w, h); }
uint wp_levels(Texture2DArray<int4> t) { uint w, h, l, m; t.GetDimensions(0u, w, h, l, m); return m; }
uint wp_layers(Texture2DArray<int4> t) { uint w, h, l, m; t.GetDimensions(0u, w, h, l, m); return l; }
int4 wp_load(Texture2DArray<int4> t, int2 p, int layer, int mip) { return t.Load(int4(int3(p, layer), mip)); }
uint3 wp_dims(Texture3D<float4> t, uint mip = 0u) { uint w, h, d, m; t.GetDimensions(mip, w, h, d, m); return uint3(w, h, d); }
uint wp_levels(Texture3D<float4> t) { uint w, h, d, m; t.GetDimensions(0u, w, h, d, m); return m; }
float4 wp_load(Texture3D<float4> t, int3 p, int mip) { return t.Load(int4(p, mip)); }
float4 wp_sample(Texture3D<float4> t, SamplerState s, float3 p) { return t.Sample(s, p); }
float4 wp_sample_level(Texture3D<float4> t, SamplerState s, float3 p, float mip) { return t.SampleLevel(s, p, mip); }
float4 wp_sample_bias(Texture3D<float4> t, SamplerState s, float3 p, float bias) { return t.SampleBias(s, p, bias); }
float4 wp_sample_grad(Texture3D<float4> t, SamplerState s, float3 p, float3 dx, float3 dy) { return t.SampleGrad(s, p, dx, dy); }
uint3 wp_dims(Texture3D<float> t, uint mip = 0u) { uint w, h, d, m; t.GetDimensions(mip, w, h, d, m); return uint3(w, h, d); }
uint wp_levels(Texture3D<float> t) { uint w, h, d, m; t.GetDimensions(0u, w, h, d, m); return m; }
float wp_load(Texture3D<float> t, int3 p, int mip) { return t.Load(int4(p, mip)); }
float wp_sample(Texture3D<float> t, SamplerState s, float3 p) { return t.Sample(s, p); }
float wp_sample_level(Texture3D<float> t, SamplerState s, float3 p, float mip) { return t.SampleLevel(s, p, mip); }
float wp_sample_bias(Texture3D<float> t, SamplerState s, float3 p, float bias) { return t.SampleBias(s, p, bias); }
float wp_sample_grad(Texture3D<float> t, SamplerState s, float3 p, float3 dx, float3 dy) { return t.SampleGrad(s, p, dx, dy); }
uint3 wp_dims(Texture3D<uint4> t, uint mip = 0u) { uint w, h, d, m; t.GetDimensions(mip, w, h, d, m); return uint3(w, h, d); }
uint wp_levels(Texture3D<uint4> t) { uint w, h, d, m; t.GetDimensions(0u, w, h, d, m); return m; }
uint4 wp_load(Texture3D<uint4> t, int3 p, int mip) { return t.Load(int4(p, mip)); }
uint3 wp_dims(Texture3D<int4> t, uint mip = 0u) { uint w, h, d, m; t.GetDimensions(mip, w, h, d, m); return uint3(w, h, d); }
uint wp_levels(Texture3D<int4> t) { uint w, h, d, m; t.GetDimensions(0u, w, h, d, m); return m; }
int4 wp_load(Texture3D<int4> t, int3 p, int mip) { return t.Load(int4(p, mip)); }
uint2 wp_dims(TextureCube<float4> t, uint mip = 0u) { uint w, h, m; t.GetDimensions(mip, w, h, m); return uint2(w, h); }
uint wp_levels(TextureCube<float4> t) { uint w, h, m; t.GetDimensions(0u, w, h, m); return m; }
float4 wp_sample(TextureCube<float4> t, SamplerState s, float3 p) { return t.Sample(s, p); }
float4 wp_sample_level(TextureCube<float4> t, SamplerState s, float3 p, float mip) { return t.SampleLevel(s, p, mip); }
float4 wp_sample_bias(TextureCube<float4> t, SamplerState s, float3 p, float bias) { return t.SampleBias(s, p, bias); }
float4 wp_sample_grad(TextureCube<float4> t, SamplerState s, float3 p, float3 dx, float3 dy) { return t.SampleGrad(s, p, dx, dy); }
uint2 wp_dims(TextureCube<float> t, uint mip = 0u) { uint w, h, m; t.GetDimensions(mip, w, h, m); return uint2(w, h); }
uint wp_levels(TextureCube<float> t) { uint w, h, m; t.GetDimensions(0u, w, h, m); return m; }
float wp_sample(TextureCube<float> t, SamplerState s, float3 p) { return t.Sample(s, p); }
float wp_sample_level(TextureCube<float> t, SamplerState s, float3 p, float mip) { return t.SampleLevel(s, p, mip); }
float wp_sample_bias(TextureCube<float> t, SamplerState s, float3 p, float bias) { return t.SampleBias(s, p, bias); }
float wp_sample_grad(TextureCube<float> t, SamplerState s, float3 p, float3 dx, float3 dy) { return t.SampleGrad(s, p, dx, dy); }
float wp_compare(TextureCube<float> t, SamplerComparisonState s, float3 p, float refval) { return t.SampleCmp(s, p, refval); }
float wp_compare_level(TextureCube<float> t, SamplerComparisonState s, float3 p, float refval) { return t.SampleCmpLevelZero(s, p, refval); }
uint2 wp_dims(TextureCubeArray<float4> t, uint mip = 0u) { uint w, h, l, m; t.GetDimensions(mip, w, h, l, m); return uint2(w, h); }
uint wp_levels(TextureCubeArray<float4> t) { uint w, h, l, m; t.GetDimensions(0u, w, h, l, m); return m; }
uint wp_layers(TextureCubeArray<float4> t) { uint w, h, l, m; t.GetDimensions(0u, w, h, l, m); return l; }
float4 wp_sample(TextureCubeArray<float4> t, SamplerState s, float3 p, int layer) { return t.Sample(s, float4(p, float(layer))); }
float4 wp_sample_level(TextureCubeArray<float4> t, SamplerState s, float3 p, int layer, float mip) { return t.SampleLevel(s, float4(p, float(layer)), mip); }
float4 wp_sample_bias(TextureCubeArray<float4> t, SamplerState s, float3 p, int layer, float bias) { return t.SampleBias(s, float4(p, float(layer)), bias); }
float4 wp_sample_grad(TextureCubeArray<float4> t, SamplerState s, float3 p, int layer, float3 dx, float3 dy) { return t.SampleGrad(s, float4(p, float(layer)), dx, dy); }
uint2 wp_dims(TextureCubeArray<float> t, uint mip = 0u) { uint w, h, l, m; t.GetDimensions(mip, w, h, l, m); return uint2(w, h); }
uint wp_levels(TextureCubeArray<float> t) { uint w, h, l, m; t.GetDimensions(0u, w, h, l, m); return m; }
uint wp_layers(TextureCubeArray<float> t) { uint w, h, l, m; t.GetDimensions(0u, w, h, l, m); return l; }
float wp_sample(TextureCubeArray<float> t, SamplerState s, float3 p, int layer) { return t.Sample(s, float4(p, float(layer))); }
float wp_sample_level(TextureCubeArray<float> t, SamplerState s, float3 p, int layer, float mip) { return t.SampleLevel(s, float4(p, float(layer)), mip); }
float wp_sample_bias(TextureCubeArray<float> t, SamplerState s, float3 p, int layer, float bias) { return t.SampleBias(s, float4(p, float(layer)), bias); }
float wp_sample_grad(TextureCubeArray<float> t, SamplerState s, float3 p, int layer, float3 dx, float3 dy) { return t.SampleGrad(s, float4(p, float(layer)), dx, dy); }
float wp_compare(TextureCubeArray<float> t, SamplerComparisonState s, float3 p, int layer, float refval) { return t.SampleCmp(s, float4(p, float(layer)), refval); }
float wp_compare_level(TextureCubeArray<float> t, SamplerComparisonState s, float3 p, int layer, float refval) { return t.SampleCmpLevelZero(s, float4(p, float(layer)), refval); }
uint2 wp_dims(RWTexture2D<float> t) { uint w, h; t.GetDimensions(w, h); return uint2(w, h); }
void wp_store(RWTexture2D<float> t, int2 p, float4 v) { t[p] = v.x; }
uint2 wp_dims(RWTexture2D<float2> t) { uint w, h; t.GetDimensions(w, h); return uint2(w, h); }
void wp_store(RWTexture2D<float2> t, int2 p, float4 v) { t[p] = v.xy; }
uint2 wp_dims(RWTexture2D<float4> t) { uint w, h; t.GetDimensions(w, h); return uint2(w, h); }
void wp_store(RWTexture2D<float4> t, int2 p, float4 v) { t[p] = v.xyzw; }
uint2 wp_dims(RWTexture2D<uint4> t) { uint w, h; t.GetDimensions(w, h); return uint2(w, h); }
void wp_store(RWTexture2D<uint4> t, int2 p, uint4 v) { t[p] = v.xyzw; }
uint2 wp_dims(RWTexture2D<int4> t) { uint w, h; t.GetDimensions(w, h); return uint2(w, h); }
void wp_store(RWTexture2D<int4> t, int2 p, int4 v) { t[p] = v.xyzw; }
uint2 wp_dims(RWTexture2DArray<float> t) { uint w, h, l; t.GetDimensions(w, h, l); return uint2(w, h); }
uint wp_layers(RWTexture2DArray<float> t) { uint w, h, l; t.GetDimensions(w, h, l); return l; }
void wp_store(RWTexture2DArray<float> t, int2 p, int layer, float4 v) { t[int3(p, layer)] = v.x; }
uint2 wp_dims(RWTexture2DArray<float2> t) { uint w, h, l; t.GetDimensions(w, h, l); return uint2(w, h); }
uint wp_layers(RWTexture2DArray<float2> t) { uint w, h, l; t.GetDimensions(w, h, l); return l; }
void wp_store(RWTexture2DArray<float2> t, int2 p, int layer, float4 v) { t[int3(p, layer)] = v.xy; }
uint2 wp_dims(RWTexture2DArray<float4> t) { uint w, h, l; t.GetDimensions(w, h, l); return uint2(w, h); }
uint wp_layers(RWTexture2DArray<float4> t) { uint w, h, l; t.GetDimensions(w, h, l); return l; }
void wp_store(RWTexture2DArray<float4> t, int2 p, int layer, float4 v) { t[int3(p, layer)] = v.xyzw; }
uint2 wp_dims(RWTexture2DArray<uint4> t) { uint w, h, l; t.GetDimensions(w, h, l); return uint2(w, h); }
uint wp_layers(RWTexture2DArray<uint4> t) { uint w, h, l; t.GetDimensions(w, h, l); return l; }
void wp_store(RWTexture2DArray<uint4> t, int2 p, int layer, uint4 v) { t[int3(p, layer)] = v.xyzw; }
uint2 wp_dims(RWTexture2DArray<int4> t) { uint w, h, l; t.GetDimensions(w, h, l); return uint2(w, h); }
uint wp_layers(RWTexture2DArray<int4> t) { uint w, h, l; t.GetDimensions(w, h, l); return l; }
void wp_store(RWTexture2DArray<int4> t, int2 p, int layer, int4 v) { t[int3(p, layer)] = v.xyzw; }
uint3 wp_dims(RWTexture3D<float> t) { uint w, h, d; t.GetDimensions(w, h, d); return uint3(w, h, d); }
void wp_store(RWTexture3D<float> t, int3 p, float4 v) { t[p] = v.x; }
uint3 wp_dims(RWTexture3D<float2> t) { uint w, h, d; t.GetDimensions(w, h, d); return uint3(w, h, d); }
void wp_store(RWTexture3D<float2> t, int3 p, float4 v) { t[p] = v.xy; }
uint3 wp_dims(RWTexture3D<float4> t) { uint w, h, d; t.GetDimensions(w, h, d); return uint3(w, h, d); }
void wp_store(RWTexture3D<float4> t, int3 p, float4 v) { t[p] = v.xyzw; }
uint3 wp_dims(RWTexture3D<uint4> t) { uint w, h, d; t.GetDimensions(w, h, d); return uint3(w, h, d); }
void wp_store(RWTexture3D<uint4> t, int3 p, uint4 v) { t[p] = v.xyzw; }
uint3 wp_dims(RWTexture3D<int4> t) { uint w, h, d; t.GetDimensions(w, h, d); return uint3(w, h, d); }
void wp_store(RWTexture3D<int4> t, int3 p, int4 v) { t[p] = v.xyzw; }
float wp_load(Texture2DMS<float> t, int2 p, int sampleIndex) { return t.Load(p, sampleIndex); }
uint2 wp_dims(Texture2DMS<float> t) { uint w,h,n; t.GetDimensions(w,h,n); return uint2(w,h); }
uint wp_samples(Texture2DMS<float> t) { uint w,h,n; t.GetDimensions(w,h,n); return n; }
float4 wp_load(Texture2DMS<float4> t, int2 p, int sampleIndex) { return t.Load(p, sampleIndex); }
uint2 wp_dims(Texture2DMS<float4> t) { uint w,h,n; t.GetDimensions(w,h,n); return uint2(w,h); }
uint wp_samples(Texture2DMS<float4> t) { uint w,h,n; t.GetDimensions(w,h,n); return n; }
#endif
