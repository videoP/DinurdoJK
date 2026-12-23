// WGSL texture calls the shared header has no overload for (depth textures, gathers).
uint2 textureDimensions(DepthTexture2D t) { uint w, h; t.GetDimensions(w, h); return uint2(w, h); }
uint2 textureDimensions(DepthTexture2DArray t) { uint w, h, n; t.GetDimensions(w, h, n); return uint2(w, h); }
float textureLoad(DepthTexture2D t, int2 p, int mip) { return t.Load(int3(p, mip)); }
float textureLoad(DepthTexture2DArray t, int2 p, int layer, int mip) { return t.Load(int4(p, layer, mip)); }
float4 textureGather(DepthTexture2D t, SamplerState s, float2 uv) { return t.Gather(s, uv); }
float4 textureGather(int c, Texture2D<float4> t, SamplerState s, float2 uv) { return c == 0 ? t.GatherRed(s, uv) : (c == 1 ? t.GatherGreen(s, uv) : t.GatherBlue(s, uv)); }
float textureSampleCompareLevel(DepthTexture2DArray t, SamplerComparisonState s, float2 uv, int layer, float refz) { return t.SampleCmpLevelZero(s, float3(uv, float(layer)), refz); }

