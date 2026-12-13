// Ponlai upstream shader translation candidate.
// DJK_ROW_MAJOR
// WGSL select evaluates both values. SPIR-V 1.3 requires vector conditions
// for vector results, so explicitly broadcast a scalar condition.

float djk_select(float a, float b, bool c) { return select(c, b, a); }
float2 djk_select(float2 a, float2 b, bool c) { return select(bool2(c), b, a); }
float2 djk_select(float2 a, float2 b, bool2 c) { return select(c, b, a); }
float3 djk_select(float3 a, float3 b, bool c) { return select(bool3(c), b, a); }
float3 djk_select(float3 a, float3 b, bool3 c) { return select(c, b, a); }
float4 djk_select(float4 a, float4 b, bool c) { return select(bool4(c), b, a); }
float4 djk_select(float4 a, float4 b, bool4 c) { return select(c, b, a); }
int djk_select(int a, int b, bool c) { return select(c, b, a); }
int2 djk_select(int2 a, int2 b, bool c) { return select(bool2(c), b, a); }
int2 djk_select(int2 a, int2 b, bool2 c) { return select(c, b, a); }
int3 djk_select(int3 a, int3 b, bool c) { return select(bool3(c), b, a); }
int3 djk_select(int3 a, int3 b, bool3 c) { return select(c, b, a); }
int4 djk_select(int4 a, int4 b, bool c) { return select(bool4(c), b, a); }
int4 djk_select(int4 a, int4 b, bool4 c) { return select(c, b, a); }
uint djk_select(uint a, uint b, bool c) { return select(c, b, a); }
uint2 djk_select(uint2 a, uint2 b, bool c) { return select(bool2(c), b, a); }
uint2 djk_select(uint2 a, uint2 b, bool2 c) { return select(c, b, a); }
uint3 djk_select(uint3 a, uint3 b, bool c) { return select(bool3(c), b, a); }
uint3 djk_select(uint3 a, uint3 b, bool3 c) { return select(c, b, a); }
uint4 djk_select(uint4 a, uint4 b, bool c) { return select(bool4(c), b, a); }
uint4 djk_select(uint4 a, uint4 b, bool4 c) { return select(c, b, a); }
bool djk_select(bool a, bool b, bool c) { return select(c, b, a); }
bool2 djk_select(bool2 a, bool2 b, bool c) { return select(bool2(c), b, a); }
bool2 djk_select(bool2 a, bool2 b, bool2 c) { return select(c, b, a); }
bool3 djk_select(bool3 a, bool3 b, bool c) { return select(bool3(c), b, a); }
bool3 djk_select(bool3 a, bool3 b, bool3 c) { return select(c, b, a); }
bool4 djk_select(bool4 a, bool4 b, bool c) { return select(bool4(c), b, a); }
bool4 djk_select(bool4 a, bool4 b, bool4 c) { return select(c, b, a); }
float4 textureSample(Texture2D<float4> tex, SamplerState samp, float2 uv) { return tex.Sample(samp, uv); }
float4 textureSampleLevel(Texture2D<float4> tex, SamplerState samp, float2 uv, float lod) { return tex.SampleLevel(samp, uv, lod); }
float4 textureSampleGrad(Texture2D<float4> tex, SamplerState samp, float2 uv, float2 dx, float2 dy) { return tex.SampleGrad(samp, uv, dx, dy); }
uint2 textureDimensions(Texture2D<float4> tex, uint mip) { uint w,h,d,layers,levels; tex.GetDimensions(mip,w,h,levels); return uint2(w,h); }
uint2 textureDimensions(Texture2D<float4> tex) { return textureDimensions(tex, 0u); }
uint textureNumLevels(Texture2D<float4> tex) { uint w,h,d,layers,levels; tex.GetDimensions(0u,w,h,levels); return levels; }
float4 textureLoad(Texture2D<float4> tex, int2 p, int mip) { return tex.Load(int3(p,mip)); }
float4 textureSample(Texture2DArray<float4> tex, SamplerState samp, float2 uv, int layer) { return tex.Sample(samp, float3(uv, float(layer))); }
float4 textureSampleLevel(Texture2DArray<float4> tex, SamplerState samp, float2 uv, int layer, float lod) { return tex.SampleLevel(samp, float3(uv, float(layer)), lod); }
float4 textureSampleGrad(Texture2DArray<float4> tex, SamplerState samp, float2 uv, int layer, float2 dx, float2 dy) { return tex.SampleGrad(samp, float3(uv, float(layer)), dx, dy); }
uint2 textureDimensions(Texture2DArray<float4> tex, uint mip) { uint w,h,d,layers,levels; tex.GetDimensions(mip,w,h,layers,levels); return uint2(w,h); }
uint2 textureDimensions(Texture2DArray<float4> tex) { return textureDimensions(tex, 0u); }
uint textureNumLevels(Texture2DArray<float4> tex) { uint w,h,d,layers,levels; tex.GetDimensions(0u,w,h,layers,levels); return levels; }
uint textureNumLayers(Texture2DArray<float4> tex) { uint w,h,layers,levels; tex.GetDimensions(0u,w,h,layers,levels); return layers; }
float4 textureLoad(Texture2DArray<float4> tex, int2 p, int layer, int mip) { return tex.Load(int4(p,layer,mip)); }
float4 textureSample(Texture3D<float4> tex, SamplerState samp, float3 uv) { return tex.Sample(samp, uv); }
float4 textureSampleLevel(Texture3D<float4> tex, SamplerState samp, float3 uv, float lod) { return tex.SampleLevel(samp, uv, lod); }
float4 textureSampleGrad(Texture3D<float4> tex, SamplerState samp, float3 uv, float3 dx, float3 dy) { return tex.SampleGrad(samp, uv, dx, dy); }
uint3 textureDimensions(Texture3D<float4> tex, uint mip) { uint w,h,d,layers,levels; tex.GetDimensions(mip,w,h,d,levels); return uint3(w,h,d); }
uint3 textureDimensions(Texture3D<float4> tex) { return textureDimensions(tex, 0u); }
uint textureNumLevels(Texture3D<float4> tex) { uint w,h,d,layers,levels; tex.GetDimensions(0u,w,h,d,levels); return levels; }
float4 textureLoad(Texture3D<float4> tex, int3 p, int mip) { return tex.Load(int4(p,mip)); }
float4 textureSample(TextureCube<float4> tex, SamplerState samp, float3 uv) { return tex.Sample(samp, uv); }
float4 textureSampleLevel(TextureCube<float4> tex, SamplerState samp, float3 uv, float lod) { return tex.SampleLevel(samp, uv, lod); }
float4 textureSampleGrad(TextureCube<float4> tex, SamplerState samp, float3 uv, float3 dx, float3 dy) { return tex.SampleGrad(samp, uv, dx, dy); }
uint2 textureDimensions(TextureCube<float4> tex, uint mip) { uint w,h,d,layers,levels; tex.GetDimensions(mip,w,h,levels); return uint2(w,h); }
uint2 textureDimensions(TextureCube<float4> tex) { return textureDimensions(tex, 0u); }
uint textureNumLevels(TextureCube<float4> tex) { uint w,h,d,layers,levels; tex.GetDimensions(0u,w,h,levels); return levels; }
float textureSampleCompare(Texture2DArray<float> tex, SamplerComparisonState samp, float2 uv, int layer, float refz) { return tex.SampleCmp(samp, float3(uv, float(layer)), refz); }
float textureSampleCompareLevel(Texture2DArray<float> tex, SamplerComparisonState samp, float2 uv, int layer, float refz) { return tex.SampleCmpLevelZero(samp, float3(uv, float(layer)), refz); }
uint2 textureDimensions(Texture2DArray<float> tex, uint mip) { uint w,h,d,layers,levels; tex.GetDimensions(mip,w,h,layers,levels); return uint2(w,h); }
uint2 textureDimensions(Texture2DArray<float> tex) { return textureDimensions(tex, 0u); }
uint textureNumLevels(Texture2DArray<float> tex) { uint w,h,d,layers,levels; tex.GetDimensions(0u,w,h,layers,levels); return levels; }
uint textureNumLayers(Texture2DArray<float> tex) { uint w,h,layers,levels; tex.GetDimensions(0u,w,h,layers,levels); return layers; }
float textureLoad(Texture2DArray<float> tex, int2 p, int layer, int mip) { return tex.Load(int4(p,layer,mip)); }
float textureSampleCompare(TextureCubeArray<float> tex, SamplerComparisonState samp, float3 uv, int layer, float refz) { return tex.SampleCmp(samp, float4(uv, float(layer)), refz); }
float textureSampleCompareLevel(TextureCubeArray<float> tex, SamplerComparisonState samp, float3 uv, int layer, float refz) { return tex.SampleCmpLevelZero(samp, float4(uv, float(layer)), refz); }
uint2 textureDimensions(TextureCubeArray<float> tex, uint mip) { uint w,h,d,layers,levels; tex.GetDimensions(mip,w,h,layers,levels); return uint2(w,h); }
uint2 textureDimensions(TextureCubeArray<float> tex) { return textureDimensions(tex, 0u); }
uint textureNumLevels(TextureCubeArray<float> tex) { uint w,h,d,layers,levels; tex.GetDimensions(0u,w,h,layers,levels); return levels; }
uint textureNumLayers(TextureCubeArray<float> tex) { uint w,h,layers,levels; tex.GetDimensions(0u,w,h,layers,levels); return layers; }
float textureSampleCompare(Texture2D<float> tex, SamplerComparisonState samp, float2 uv, float refz) { return tex.SampleCmp(samp, uv, refz); }
float textureSampleCompareLevel(Texture2D<float> tex, SamplerComparisonState samp, float2 uv, float refz) { return tex.SampleCmpLevelZero(samp, uv, refz); }
uint2 textureDimensions(Texture2D<float> tex, uint mip) { uint w,h,d,layers,levels; tex.GetDimensions(mip,w,h,levels); return uint2(w,h); }
uint2 textureDimensions(Texture2D<float> tex) { return textureDimensions(tex, 0u); }
uint textureNumLevels(Texture2D<float> tex) { uint w,h,d,layers,levels; tex.GetDimensions(0u,w,h,levels); return levels; }
float textureLoad(Texture2D<float> tex, int2 p, int mip) { return tex.Load(int3(p,mip)); }

uint2 textureDimensions(RWTexture2D<float4> tex) { uint w, h; tex.GetDimensions(w, h); return uint2(w, h); }
void textureStore(RWTexture2D<float4> tex, int2 p, float4 v) { tex[p] = v; }
void textureStore(RWTexture2D<float> tex, int2 p, float4 v) { tex[p] = v.x; }
void textureStore(RWTexture2D<float2> tex, int2 p, float4 v) { tex[p] = v.xy; }
void textureStore(RWTexture2D<uint> tex, int2 p, uint4 v) { tex[p] = v.x; }
void textureStore(RWTexture2D<uint4> tex, int2 p, uint4 v) { tex[p] = v; }
void textureStore(RWTexture3D<float4> tex, int3 p, float4 v) { tex[p] = v; }
void textureStore(RWTexture3D<float> tex, int3 p, float4 v) { tex[p] = v.x; }
void textureStore(RWTexture3D<float2> tex, int3 p, float4 v) { tex[p] = v.xy; }
void textureStore(RWTexture3D<uint> tex, int3 p, uint4 v) { tex[p] = v.x; }
void textureStore(RWTexture3D<uint4> tex, int3 p, uint4 v) { tex[p] = v; }
void textureStore(RWTexture2DArray<float4> tex, int2 p, int layer, float4 v) { tex[int3(p, layer)] = v; }
void textureStore(RWTexture2DArray<float> tex, int2 p, int layer, float4 v) { tex[int3(p, layer)] = v.x; }
void textureStore(RWTexture2DArray<uint> tex, int2 p, int layer, uint4 v) { tex[int3(p, layer)] = v.x; }
void textureStore(RWTexture2DArray<uint4> tex, int2 p, int layer, uint4 v) { tex[int3(p, layer)] = v; }

struct objectStruct {
    uint nodeUniform0;
    float3 nodeUniform1;
    float3 nodeUniform2;
    float2 nodeUniform3;
    float2 nodeUniform4;
    float2 nodeUniform5;
    float2 nodeUniform6;
    float3 nodeUniform7;
    float nodeUniform8;
    float nodeUniform9;
    float nodeUniform10;
    float2 nodeUniform11;
    float2 nodeUniform12;
    float2 nodeUniform13;
    float2 nodeUniform15;
    float nodeUniform16;
    float nodeUniform17;
    float nodeUniform18;
    float2 nodeUniform20;
    float nodeUniform21;
    float nodeUniform22;
    float nodeUniform23;
    float nodeUniform24;
    float nodeUniform25;
    float3 nodeUniform26;
    float3 nodeUniform29;
    float nodeUniform30;
    float nodeUniform31;
    float3 nodeUniform33;
    float nodeUniform34;
    float nodeUniform35;
    float nodeUniform36;
    float nodeUniform37;
    float3 nodeUniform38;
    float nodeUniform39;
    float nodeUniform40;
    float nodeUniform41;
    float nodeUniform43;
    float3 nodeUniform44;
    float nodeUniform45;
    float3 nodeUniform46;
    float3 nodeUniform47;
    float nodeUniform48;
    float nodeUniform49;
    float3 nodeUniform50;
    float nodeUniform52;
    float3x3 nodeUniform54;
    float2 nodeUniform55;
    uint nodeUniform57;
};

static uint instanceIndex = (uint)0;

[[vk::binding(1, 0)]] SamplerState nodeUniform14_sampler : register(s1, space0);

[[vk::binding(2, 0)]] Texture2D<float4> nodeUniform14 : register(t2, space0);

[[vk::binding(3, 0)]] SamplerState nodeUniform19_sampler : register(s3, space0);

[[vk::binding(4, 0)]] Texture2D<float4> nodeUniform19 : register(t4, space0);

[[vk::binding(5, 0)]] SamplerState nodeUniform27_sampler : register(s5, space0);

[[vk::binding(6, 0)]] Texture2D<float4> nodeUniform27 : register(t6, space0);

[[vk::binding(7, 0)]] SamplerState nodeUniform28_sampler : register(s7, space0);

[[vk::binding(8, 0)]] Texture2D<float4> nodeUniform28 : register(t8, space0);

[[vk::binding(9, 0)]] SamplerState nodeUniform32_sampler : register(s9, space0);

[[vk::binding(10, 0)]] Texture2D<float4> nodeUniform32 : register(t10, space0);

[[vk::binding(11, 0)]] SamplerState nodeUniform42_sampler : register(s11, space0);

[[vk::binding(12, 0)]] Texture2D<float4> nodeUniform42 : register(t12, space0);

[[vk::binding(13, 0)]] [[vk::image_format("rgba16f")]] RWTexture2D<float4> nodeUniform51 : register(u13, space0);

[[vk::binding(15, 0)]] Texture2D<float4> nodeUniform53 : register(t15, space0);

[[vk::binding(16, 0)]] [[vk::image_format("rgba16f")]] RWTexture2D<float4> nodeUniform56 : register(u16, space0);

[[vk::binding(0, 0)]] ConstantBuffer<objectStruct> object : register(b0, space0);

static int2 nodeVar0 = (int2)0;

static float3 nodeVar1 = (float3)0;

static float4 nodeVar2 = (float4)0;

static float4 nodeVar3 = (float4)0;

static float nodeVar4 = (float)0;

static float2 nodeVar5 = (float2)0;

static float nodeVar6 = (float)0;

static float2 nodeVar7 = (float2)0;

static float2 nodeVar8 = (float2)0;

static float2 nodeVar9 = (float2)0;

static float2 nodeVar10 = (float2)0;

static float2 nodeVar11 = (float2)0;

static float2 nodeVar12 = (float2)0;

static float2 nodeVar13 = (float2)0;

static float2 nodeVar14 = (float2)0;

static float nodeVar15 = (float)0;

static float2 nodeVar16 = (float2)0;

static float2 nodeVar17 = (float2)0;

static float2 nodeVar18 = (float2)0;

static float3 nodeVar19 = (float3)0;

static float2 nodeVar20 = (float2)0;

static float2 nodeVar21 = (float2)0;

static float2 nodeVar22 = (float2)0;

static float2 nodeVar23 = (float2)0;

static float2 nodeVar24 = (float2)0;

static float nodeVar25 = (float)0;

static float2 nodeVar26 = (float2)0;

static float2 nodeVar27 = (float2)0;

static float2 nodeVar28 = (float2)0;

static float3 nodeVar29 = (float3)0;

static float4 nodeVar30 = (float4)0;

static float nodeVar31 = (float)0;

static float nodeVar32 = (float)0;

static float nodeVar33 = (float)0;

static float3 nodeVar34 = (float3)0;

static float3 nodeVar35 = (float3)0;

static float3 nodeVar36 = (float3)0;

static float nodeVar37 = (float)0;

static float nodeVar38 = (float)0;

static float nodeVar39 = (float)0;

static float nodeVar40 = (float)0;

static float nodeVar41 = (float)0;

static float nodeVar42 = (float)0;

static float4 nodeVar43 = (float4)0;

static float4 nodeVar44 = (float4)0;

static float nodeVar45 = (float)0;

static float4 nodeVar46 = (float4)0;

static float4 nodeVar47 = (float4)0;

static float4 nodeVar48 = (float4)0;

static float4 nodeVar49 = (float4)0;

static float nodeVar50 = (float)0;

static float4 nodeVar51 = (float4)0;

static float4 nodeVar52 = (float4)0;

static float4 nodeVar53 = (float4)0;

static float4 nodeVar54 = (float4)0;

static float nodeVar55 = (float)0;

static float4 nodeVar56 = (float4)0;

static float4 nodeVar57 = (float4)0;

static float4 nodeVar58 = (float4)0;

static float4 nodeVar59 = (float4)0;

static float nodeVar60 = (float)0;

static float4 nodeVar61 = (float4)0;

static float4 nodeVar62 = (float4)0;

static float4 nodeVar63 = (float4)0;

static float4 nodeVar64 = (float4)0;

static float4 nodeVar65 = (float4)0;

static float3 nodeVar66 = (float3)0;

static float3 nodeVar67 = (float3)0;

static float3 nodeVar68 = (float3)0;

static float nodeVar69 = (float)0;

static float nodeVar70 = (float)0;

static float nodeVar71 = (float)0;

static float nodeVar72 = (float)0;

static float nodeVar73 = (float)0;

static float nodeVar74 = (float)0;

static float4 nodeVar75 = (float4)0;

static float4 nodeVar76 = (float4)0;

static float nodeVar77 = (float)0;

static float2 nodeVar78 = (float2)0;

static float2 nodeVar79 = (float2)0;

static float2 nodeVar80 = (float2)0;

static float2 nodeVar81 = (float2)0;

static float nodeVar82 = (float)0;

static float2 nodeVar83 = (float2)0;

static float2 nodeVar84 = (float2)0;

static float2 nodeVar85 = (float2)0;

static float2 nodeVar86 = (float2)0;

static float nodeVar87 = (float)0;

static float2 nodeVar88 = (float2)0;

static float2 nodeVar89 = (float2)0;

static float2 nodeVar90 = (float2)0;

static float2 nodeVar91 = (float2)0;

static float nodeVar92 = (float)0;

static float2 nodeVar93 = (float2)0;

static float2 nodeVar94 = (float2)0;

static float2 nodeVar95 = (float2)0;

static float2 nodeVar96 = (float2)0;

static float4 nodeVar97 = (float4)0;

static float3 nodeVar98 = (float3)0;

static float3 nodeVar99 = (float3)0;

static float3 nodeVar100 = (float3)0;

static float nodeVar101 = (float)0;

static float nodeVar102 = (float)0;

static float nodeVar103 = (float)0;

static float nodeVar104 = (float)0;

static float nodeVar105 = (float)0;

static float nodeVar106 = (float)0;

static float4 nodeVar107 = (float4)0;

static float4 nodeVar108 = (float4)0;

static float nodeVar109 = (float)0;

static float4 nodeVar110 = (float4)0;

static float4 nodeVar111 = (float4)0;

static float4 nodeVar112 = (float4)0;

static float4 nodeVar113 = (float4)0;

static float nodeVar114 = (float)0;

static float4 nodeVar115 = (float4)0;

static float4 nodeVar116 = (float4)0;

static float4 nodeVar117 = (float4)0;

static float4 nodeVar118 = (float4)0;

static float nodeVar119 = (float)0;

static float4 nodeVar120 = (float4)0;

static float4 nodeVar121 = (float4)0;

static float4 nodeVar122 = (float4)0;

static float4 nodeVar123 = (float4)0;

static float nodeVar124 = (float)0;

static float4 nodeVar125 = (float4)0;

static float4 nodeVar126 = (float4)0;

static float4 nodeVar127 = (float4)0;

static float4 nodeVar128 = (float4)0;

static float4 nodeVar129 = (float4)0;

static float3 nodeVar130 = (float3)0;

static float3 nodeVar131 = (float3)0;

static float3 nodeVar132 = (float3)0;

static float nodeVar133 = (float)0;

static float nodeVar134 = (float)0;

static float nodeVar135 = (float)0;

static float nodeVar136 = (float)0;

static float nodeVar137 = (float)0;

static float nodeVar138 = (float)0;

static float4 nodeVar139 = (float4)0;

static float4 nodeVar140 = (float4)0;

static float nodeVar141 = (float)0;

static float2 nodeVar142 = (float2)0;

static float2 nodeVar143 = (float2)0;

static float2 nodeVar144 = (float2)0;

static float2 nodeVar145 = (float2)0;

static float nodeVar146 = (float)0;

static float2 nodeVar147 = (float2)0;

static float2 nodeVar148 = (float2)0;

static float2 nodeVar149 = (float2)0;

static float2 nodeVar150 = (float2)0;

static float nodeVar151 = (float)0;

static float2 nodeVar152 = (float2)0;

static float2 nodeVar153 = (float2)0;

static float2 nodeVar154 = (float2)0;

static float2 nodeVar155 = (float2)0;

static float nodeVar156 = (float)0;

static float2 nodeVar157 = (float2)0;

static float2 nodeVar158 = (float2)0;

static float2 nodeVar159 = (float2)0;

static float2 nodeVar160 = (float2)0;

static float4 nodeVar161 = (float4)0;

static float nodeVar162 = (float)0;

static float nodeVar163 = (float)0;

static float nodeVar164 = (float)0;

static float nodeVar165 = (float)0;

static float nodeVar166 = (float)0;

static float nodeVar167 = (float)0;

static float nodeVar168 = (float)0;

static float3 nodeVar169 = (float3)0;

static float3 nodeVar170 = (float3)0;

static float4 nodeVar171 = (float4)0;

static float nodeVar172 = (float)0;

static float nodeVar173 = (float)0;

static float3 nodeVar174 = (float3)0;

static float4 nodeVar175 = (float4)0;

static float4 nodeVar176 = (float4)0;

static float nodeVar177 = (float)0;

static float4 nodeVar178 = (float4)0;

static float4 nodeVar179 = (float4)0;

static float nodeVar180 = (float)0;

static float4 nodeVar181 = (float4)0;

static float4 nodeVar182 = (float4)0;

static float nodeVar183 = (float)0;

static float4 nodeVar184 = (float4)0;

static float4 nodeVar185 = (float4)0;

static float nodeVar186 = (float)0;

static float4 nodeVar187 = (float4)0;

static float4 nodeVar188 = (float4)0;

static float nodeVar189 = (float)0;

static float4 nodeVar190 = (float4)0;

static float4 nodeVar191 = (float4)0;

static float nodeVar192 = (float)0;

static float4 nodeVar193 = (float4)0;

static float4 nodeVar194 = (float4)0;

static float nodeVar195 = (float)0;

static float4 nodeVar196 = (float4)0;

static float4 nodeVar197 = (float4)0;

static float nodeVar198 = (float)0;

static float4 nodeVar199 = (float4)0;

static float4 nodeVar200 = (float4)0;

static float nodeVar201 = (float)0;

static float4 nodeVar202 = (float4)0;

float cloudLayerDistance(float h, float mu, float a);

float atmoMuSUnit(float muS);

float3 atmoBsplineTaps(float c);

float3 atmoMuTexel(float mu, float r, float n);

float4 atmoBsplineWeights(float f);

float2 atmoTransmittanceUV(float r, float mu);

float atmoSkyRayleighPhase(float nu, float k);

float atmoShadowChord(float h, float mu, float muL, float dL, float T);

float atmoLitShare(float h, float3 dir, float3 light);


float cloudLayerDistance(float h, float mu, float a) {
float nodeVar0 = (float)0;
	float nodeVar1 = (float)0;
	float nodeVar2 = (float)0;
	float nodeVar3 = (float)0;
	float nodeVar4 = (float)0;

	nodeVar0 = ( h + 6360000.0 );
	nodeVar1 = ( nodeVar0 * mu );
	nodeVar2 = ( ( a - h ) * ( ( h + a ) + 12720000.0 ) );
	nodeVar3 = sqrt( max( ( ( nodeVar1 * nodeVar1 ) + nodeVar2 ), 0.0 ) );

	if (( ( nodeVar1 > 0.0 ) )) {

		nodeVar4 = ( nodeVar2 / ( nodeVar3 + nodeVar1 ) );

	} else {

		nodeVar4 = ( nodeVar3 - nodeVar1 );

	}


	return nodeVar4;
}


float atmoMuSUnit(float muS) {
return clamp( ( ( 1.0 - exp( ( ( muS * -3.0 ) - 0.9270509831248421 ) ) ) / 0.980298312423489 ), 0.0, 1.0 );
}


float3 atmoBsplineTaps(float c) {
float nodeVar0 = (float)0;
	float nodeVar1 = (float)0;
	float nodeVar2 = (float)0;
	float nodeVar3 = (float)0;

	nodeVar0 = ( c - 0.5 );
	nodeVar1 = floor( nodeVar0 );
	nodeVar2 = ( nodeVar0 - nodeVar1 );
	let nodeConst0 = ( nodeVar2 * nodeVar2 );
	let nodeConst1 = ( nodeConst0 * nodeVar2 );
	let nodeConst2 = ( ( ( ( nodeConst1 * 3.0 ) - ( nodeConst0 * 6.0 ) ) + 4.0 ) / 6.0 );
	nodeVar3 = ( ( ( ( ( ( - nodeConst1 ) + ( nodeConst0 * 3.0 ) ) - ( nodeVar2 * 3.0 ) ) + 1.0 ) / 6.0 ) + nodeConst2 );

	return float3( ( ( nodeVar1 - 0.5 ) + ( nodeConst2 / nodeVar3 ) ), ( ( nodeVar1 + 1.5 ) + ( ( nodeConst1 / 6.0 ) / max( ( 1.0 - nodeVar3 ), 0.000001 ) ) ), nodeVar3 );
}


float3 atmoMuTexel(float mu, float r, float n) {
float nodeVar0 = (float)0;
	float nodeVar1 = (float)0;
	float nodeVar2 = (float)0;
	float nodeVar3 = (float)0;
	float nodeVar4 = (float)0;

	nodeVar0 = ( - sqrt( max( ( 1.0 - ( 40449600.0 / ( r * r ) ) ), 0.0 ) ) );
	nodeVar1 = ( n * 0.5 );
	let nodeConst0 = ( mu > nodeVar0 );

	if (( nodeConst0 )) {

		nodeVar2 = ( ( nodeVar1 + 0.5 ) + ( sqrt( ( max( ( mu - nodeVar0 ), 0.0 ) / ( 1.0 - nodeVar0 ) ) ) * ( nodeVar1 - 1.0 ) ) );

	} else {

		nodeVar2 = ( ( nodeVar1 - 0.5 ) - ( sqrt( ( max( ( nodeVar0 - mu ), 0.0 ) / ( nodeVar0 + 1.0 ) ) ) * ( nodeVar1 - 1.0 ) ) );

	}


	if (( nodeConst0 )) {

		nodeVar3 = ( nodeVar1 + 0.5 );

	} else {

		nodeVar3 = 0.5;

	}


	if (( nodeConst0 )) {

		nodeVar4 = ( n - 0.5 );

	} else {

		nodeVar4 = ( nodeVar1 - 0.5 );

	}


	return float3( nodeVar2, nodeVar3, nodeVar4 );
}


float4 atmoBsplineWeights(float f) {
let nodeConst0 = ( f * f );
	let nodeConst1 = ( nodeConst0 * f );

	return float4( ( ( ( ( ( - nodeConst1 ) + ( nodeConst0 * 3.0 ) ) - ( f * 3.0 ) ) + 1.0 ) / 6.0 ), ( ( ( ( nodeConst1 * 3.0 ) - ( nodeConst0 * 6.0 ) ) + 4.0 ) / 6.0 ), ( ( ( ( ( nodeConst1 * -3.0 ) + ( nodeConst0 * 3.0 ) ) + ( f * 3.0 ) ) + 1.0 ) / 6.0 ), ( nodeConst1 / 6.0 ) );
}


float2 atmoTransmittanceUV(float r, float mu) {
float nodeVar0 = (float)0;

	nodeVar0 = sqrt( max( ( ( r * r ) - 40449600.0 ), 0.0 ) );
	let nodeConst0 = ( 6460.0 - r );

	return float2( ( ( ( ( max( ( ( - ( r * mu ) ) + sqrt( max( ( ( ( r * r ) * ( ( mu * mu ) - 1.0 ) ) + 41731600.0 ), 0.0 ) ) ), 0.0 ) - nodeConst0 ) / max( ( ( nodeVar0 + 1132.2543883774529 ) - nodeConst0 ), 0.000001 ) ) * 0.99609375 ) + 0.001953125 ), ( ( ( nodeVar0 / 1132.2543883774529 ) * 0.984375 ) + 0.0078125 ) );
}


float atmoSkyRayleighPhase(float nu, float k) {
return ( ( ( ( nu * nu ) + 1.0 ) * 0.029841551829730376 ) + ( ( ( k * nu ) + 1.0 ) * 0.039788735772973836 ) );
}


float atmoShadowChord(float h, float mu, float muL, float dL, float T) {
float nodeVar0 = (float)0;
	float nodeVar1 = (float)0;
	float nodeVar2 = (float)0;
	float nodeVar3 = (float)0;
	float nodeVar4 = (float)0;
	float nodeVar5 = (float)0;
	float nodeVar6 = (float)0;
	float nodeVar7 = (float)0;
	float nodeVar8 = (float)0;
	float nodeVar9 = (float)0;
	float nodeVar10 = (float)0;
	float nodeVar11 = (float)0;
	float nodeVar12 = (float)0;

	nodeVar0 = ( h + 6360.0 );
	nodeVar1 = max( ( 1.0 - ( dL * dL ) ), 0.000001 );
	nodeVar2 = ( nodeVar0 * ( mu - ( muL * dL ) ) );
	nodeVar3 = ( nodeVar0 * muL );
	nodeVar4 = ( ( h * ( nodeVar0 + 6360.0 ) ) - ( nodeVar3 * nodeVar3 ) );
	nodeVar5 = ( ( nodeVar2 * nodeVar2 ) - ( nodeVar1 * nodeVar4 ) );
	nodeVar6 = sqrt( max( nodeVar5, 0.0 ) );
	nodeVar7 = max( ( ( ( - nodeVar2 ) - nodeVar6 ) / nodeVar1 ), 0.0 );
	nodeVar8 = min( ( ( ( - nodeVar2 ) + nodeVar6 ) / nodeVar1 ), T );
	nodeVar9 = step( 0.0, dL );
	nodeVar10 = ( ( - nodeVar3 ) / lerp( min( dL, -0.000001 ), max( dL, 0.000001 ), nodeVar9 ) );
	nodeVar11 = ( min( nodeVar8, nodeVar10 ) - nodeVar7 );
	nodeVar12 = ( nodeVar8 - max( nodeVar7, nodeVar10 ) );

	return ( max( lerp( nodeVar12, nodeVar11, nodeVar9 ), 0.0 ) * step( 0.0, nodeVar5 ) );
}


float atmoLitShare(float h, float3 dir, float3 light) {
float nodeVar0 = (float)0;
	float nodeVar1 = (float)0;
	float nodeVar2 = (float)0;
	float nodeVar3 = (float)0;
	float nodeVar4 = (float)0;
	float nodeVar5 = (float)0;
	float nodeVar6 = (float)0;
	float nodeVar7 = (float)0;
	float nodeVar8 = (float)0;
	float3 nodeVar9 = (float3)0;
	float3 nodeVar10 = (float3)0;
	float nodeVar11 = (float)0;

	nodeVar0 = ( h + 6360.0 );
	nodeVar1 = dir.y;
	nodeVar2 = ( nodeVar0 * nodeVar1 );
	nodeVar3 = ( ( - nodeVar2 ) + sqrt( max( ( ( nodeVar2 * nodeVar2 ) + ( ( 6460.0 - nodeVar0 ) * ( nodeVar0 + 6460.0 ) ) ), 0.0 ) ) );
	nodeVar4 = ( h * ( nodeVar0 + 6360.0 ) );
	nodeVar5 = ( ( nodeVar2 * nodeVar2 ) - nodeVar4 );
	nodeVar6 = ( nodeVar4 / max( ( ( - nodeVar2 ) + sqrt( max( nodeVar5, 0.0 ) ) ), 1e-9 ) );
	nodeVar7 = ( step( 0.0, nodeVar5 ) * step( nodeVar2, 0.0 ) );
	nodeVar8 = max( lerp( nodeVar3, min( nodeVar3, nodeVar6 ), nodeVar7 ), 0.000001 );
	nodeVar9 = ( float3( 0.0, 1.0, 0.0 ) - ( light * float3( light.y ) ) );
	nodeVar10 = ( ( nodeVar9 / float3( max( length( nodeVar9 ), 0.000001 ) ) ) * float3( 0.004675 ) );
	nodeVar11 = 0.0;
	let nodeConst0 = normalize( ( light + ( nodeVar10 * float3( -0.705 ) ) ) );
	nodeVar11 = ( nodeVar11 + ( atmoShadowChord( h, nodeVar1, nodeConst0.y, dot( dir, nodeConst0 ), nodeVar8 ) * 0.1955 ) );
	let nodeConst1 = normalize( ( light + ( nodeVar10 * float3( -0.244 ) ) ) );
	nodeVar11 = ( nodeVar11 + ( atmoShadowChord( h, nodeVar1, nodeConst1.y, dot( dir, nodeConst1 ), nodeVar8 ) * 0.3045 ) );
	let nodeConst2 = normalize( ( light + ( nodeVar10 * float3( 0.244 ) ) ) );
	nodeVar11 = ( nodeVar11 + ( atmoShadowChord( h, nodeVar1, nodeConst2.y, dot( dir, nodeConst2 ), nodeVar8 ) * 0.3045 ) );
	let nodeConst3 = normalize( ( light + ( nodeVar10 * float3( 0.705 ) ) ) );
	nodeVar11 = ( nodeVar11 + ( atmoShadowChord( h, nodeVar1, nodeConst3.y, dot( dir, nodeConst3 ), nodeVar8 ) * 0.1955 ) );

	return clamp( ( 1.0 - ( nodeVar11 / nodeVar8 ) ), 0.0, 1.0 );
}


[shader("compute")]
[numthreads(64, 1, 1)]
void main(uint3 globalId : SV_DispatchThreadID, uint3 workgroupId : SV_GroupID, uint3 localId : SV_GroupThreadID) {
let numWorkgroups = WorkgroupCount();

	
	

	
	instanceIndex = globalId.x
		+ globalId.y * ( 64 * numWorkgroups.x )
		+ globalId.z * ( 64 * numWorkgroups.x ) * ( 1 * numWorkgroups.y );

	
	


	
	if (( instanceIndex >= object.nodeUniform57 )) { return; }

	nodeVar0 = int2( int( ( instanceIndex % object.nodeUniform0 ) ), int( ( instanceIndex / object.nodeUniform0 ) ) );
	let nodeConst0 = ( ( ( ( ( float2( nodeVar0 ) * float2( 4.0 ) ) + object.nodeUniform3 ) + float2( 0.5 ) ) + object.nodeUniform4 ) / object.nodeUniform5 );
	let nodeConst1 = ( float2( ( ( nodeConst0.x * 2.0 ) - 1.0 ), ( 1.0 - ( nodeConst0.y * 2.0 ) ) ) * object.nodeUniform6 );
	nodeVar1 = normalize( ( ( object.nodeUniform1 + ( object.nodeUniform2 * float3( nodeConst1.x ) ) ) + ( object.nodeUniform7 * float3( nodeConst1.y ) ) ) );
	nodeVar2 = float4( 0.0, 0.0, 0.0, 1.0 );

	if (( ( nodeVar1.y > -0.01 ) )) {

		nodeVar3 = float4( 0.0, 0.0, 0.0, 1.0 );

		if (( ( ( object.nodeUniform8 > 0.01 ) && ( nodeVar1.y > 0.0 ) ) )) {

			nodeVar4 = cloudLayerDistance( object.nodeUniform9, nodeVar1.y, object.nodeUniform10 );
			nodeVar5 = ( nodeVar1.xz * float2( nodeVar4 ) );
			nodeVar6 = max( ( nodeVar1.y + ( dot( nodeVar1.xz, nodeVar5 ) / 6360000.0 ) ), 0.02 );
			nodeVar7 = normalize( ( nodeVar1.xz + float2( 0.000001, 0.0 ) ) );
			nodeVar8 = float2( ( ( object.nodeUniform11.x * 0.9781476007338057 ) - ( object.nodeUniform11.y * 0.20791169081775931 ) ), ( ( object.nodeUniform11.y * 0.9781476007338057 ) + ( object.nodeUniform11.x * 0.20791169081775931 ) ) );
			let nodeConst2 = ( nodeVar5 + object.nodeUniform12 );
			nodeVar9 = float2( dot( nodeConst2, nodeVar8 ), dot( nodeConst2, float2( ( - nodeVar8.y ), nodeVar8.x ) ) );
			let nodeConst3 = ( nodeVar9 + object.nodeUniform13 );
			nodeVar10 = ( float2( ( ( nodeConst3.x * 1.0 ) + ( nodeConst3.y * 0.0 ) ), ( ( nodeConst3.y * 1.0 ) - ( nodeConst3.x * 0.0 ) ) ) / float2( 40000.0 ) );
			let nodeConst4 = ( ( object.nodeUniform6.y * 2.0 ) / object.nodeUniform5.y );
			let nodeConst5 = ( float2( ( - nodeVar7.y ), nodeVar7.x ) * float2( ( nodeVar4 * nodeConst4 ) ) );
			let nodeConst6 = float2( dot( nodeConst5, nodeVar8 ), dot( nodeConst5, float2( ( - nodeVar8.y ), nodeVar8.x ) ) );
			nodeVar11 = ( float2( ( ( nodeConst6.x * 1.0 ) + ( nodeConst6.y * 0.0 ) ), ( ( nodeConst6.y * 1.0 ) - ( nodeConst6.x * 0.0 ) ) ) / float2( 40000.0 ) );
			let nodeConst7 = ( nodeVar7 * float2( ( ( nodeVar4 * nodeConst4 ) / nodeVar6 ) ) );
			let nodeConst8 = float2( dot( nodeConst7, nodeVar8 ), dot( nodeConst7, float2( ( - nodeVar8.y ), nodeVar8.x ) ) );
			nodeVar12 = ( float2( ( ( nodeConst8.x * 1.0 ) + ( nodeConst8.y * 0.0 ) ), ( ( nodeConst8.y * 1.0 ) - ( nodeConst8.x * 0.0 ) ) ) / float2( 40000.0 ) );
			let nodeConst9 = ( length( nodeVar11 ) * 1024.0 );
			let nodeConst10 = ( length( nodeVar12 ) * 1024.0 );

			if (( ( nodeConst9 > nodeConst10 ) )) {

				nodeVar13 = nodeVar11;

			} else {

				nodeVar13 = nodeVar12;

			}

			nodeVar14 = nodeVar13;
			nodeVar15 = max( log2( max( min( nodeConst9, nodeConst10 ), ( max( nodeConst9, nodeConst10 ) / 3.0 ) ) ), 0.0 );
			nodeVar16 = textureSampleLevel( nodeUniform14, nodeUniform14_sampler, ( nodeVar10 + ( nodeVar14 * float2( -0.33333333333333337 ) ) ), nodeVar15 ).xy;
			nodeVar17 = textureSampleLevel( nodeUniform14, nodeUniform14_sampler, ( nodeVar10 + ( nodeVar14 * float2( 0.0 ) ) ), nodeVar15 ).xy;
			nodeVar18 = textureSampleLevel( nodeUniform14, nodeUniform14_sampler, ( nodeVar10 + ( nodeVar14 * float2( 0.33333333333333337 ) ) ), nodeVar15 ).xy;
			nodeVar19 = float3( ( ( ( ( float2( 0.0, 0.0 ) + nodeVar16 ) + nodeVar17 ) + nodeVar18 ) / float2( 3.0 ) ), nodeVar15 );
			let nodeConst11 = ( nodeVar9 + object.nodeUniform15 );
			nodeVar20 = ( float2( ( ( nodeConst11.x * 0.8775825618903728 ) + ( nodeConst11.y * 0.479425538604203 ) ), ( ( nodeConst11.y * 0.8775825618903728 ) - ( nodeConst11.x * 0.479425538604203 ) ) ) / float2( 92000.0 ) );
			let nodeConst12 = float2( dot( nodeConst5, nodeVar8 ), dot( nodeConst5, float2( ( - nodeVar8.y ), nodeVar8.x ) ) );
			nodeVar21 = ( float2( ( ( nodeConst12.x * 0.8775825618903728 ) + ( nodeConst12.y * 0.479425538604203 ) ), ( ( nodeConst12.y * 0.8775825618903728 ) - ( nodeConst12.x * 0.479425538604203 ) ) ) / float2( 92000.0 ) );
			let nodeConst13 = float2( dot( nodeConst7, nodeVar8 ), dot( nodeConst7, float2( ( - nodeVar8.y ), nodeVar8.x ) ) );
			nodeVar22 = ( float2( ( ( nodeConst13.x * 0.8775825618903728 ) + ( nodeConst13.y * 0.479425538604203 ) ), ( ( nodeConst13.y * 0.8775825618903728 ) - ( nodeConst13.x * 0.479425538604203 ) ) ) / float2( 92000.0 ) );
			let nodeConst14 = ( length( nodeVar21 ) * 1024.0 );
			let nodeConst15 = ( length( nodeVar22 ) * 1024.0 );

			if (( ( nodeConst14 > nodeConst15 ) )) {

				nodeVar23 = nodeVar21;

			} else {

				nodeVar23 = nodeVar22;

			}

			nodeVar24 = nodeVar23;
			nodeVar25 = max( log2( max( min( nodeConst14, nodeConst15 ), ( max( nodeConst14, nodeConst15 ) / 3.0 ) ) ), 0.0 );
			nodeVar26 = textureSampleLevel( nodeUniform14, nodeUniform14_sampler, ( nodeVar20 + ( nodeVar24 * float2( -0.33333333333333337 ) ) ), nodeVar25 ).xy;
			nodeVar27 = textureSampleLevel( nodeUniform14, nodeUniform14_sampler, ( nodeVar20 + ( nodeVar24 * float2( 0.0 ) ) ), nodeVar25 ).xy;
			nodeVar28 = textureSampleLevel( nodeUniform14, nodeUniform14_sampler, ( nodeVar20 + ( nodeVar24 * float2( 0.33333333333333337 ) ) ), nodeVar25 ).xy;
			nodeVar29 = float3( ( ( ( ( float2( 0.0, 0.0 ) + nodeVar26 ) + nodeVar27 ) + nodeVar28 ) / float2( 3.0 ) ), nodeVar25 );
			nodeVar30 = textureSampleLevel( nodeUniform19, nodeUniform19_sampler, ( ( nodeVar9 + object.nodeUniform20 ) / float2( 409600.0 ) ), 0.0 );
			let nodeConst16 = ( ( nodeVar19.x * 0.6 ) + ( nodeVar29.x * 0.4 ) );
			nodeVar31 = ( ( ( ( ( object.nodeUniform8 * object.nodeUniform16 ) * clamp( ( ( smoothstep( object.nodeUniform17, object.nodeUniform18, nodeVar30.x ) - ( ( 1.0 - nodeConst16 ) * object.nodeUniform21 ) ) / ( 1.0 - object.nodeUniform21 ) ), 0.0, 1.0 ) ) * ( ( ( ( nodeVar19.y * 0.6 ) + ( nodeVar29.y * 0.4 ) ) * object.nodeUniform22 ) + ( nodeConst16 * ( 1.0 - object.nodeUniform22 ) ) ) ) * lerp( 1.0, object.nodeUniform23, smoothstep( 1.0, 4.0, nodeVar19.z ) ) ) * ( object.nodeUniform24 / max( ( ( nodeVar4 * 0.006135923151542565 ) / nodeVar6 ), object.nodeUniform24 ) ) );
			nodeVar32 = exp( ( ( - nodeVar31 ) / max( nodeVar6, object.nodeUniform25 ) ) );
			nodeVar33 = ( object.nodeUniform10 / 1000.0 );
			nodeVar34 = atmoBsplineTaps( ( ( atmoMuSUnit( object.nodeUniform26.y ) * 88.0 ) + 0.5 ) );
			let nodeConst17 = ( 6360.0 + nodeVar33 );
			nodeVar35 = atmoMuTexel( nodeVar1.y, nodeConst17, 96.0 );
			nodeVar36 = atmoBsplineTaps( nodeVar35.x );
			nodeVar37 = clamp( nodeVar34.x, 0.5, 88.5 );
			nodeVar38 = clamp( nodeVar34.y, 0.5, 88.5 );
			nodeVar39 = ( clamp( nodeVar36.x, nodeVar35.y, nodeVar35.z ) / 96.0 );
			nodeVar40 = ( clamp( nodeVar36.y, nodeVar35.y, nodeVar35.z ) / 96.0 );
			nodeVar41 = ( sqrt( clamp( ( ( nodeConst17 - 6360.0 ) / 100.0 ), 0.0, 1.0 ) ) * 20.0 );
			nodeVar42 = floor( nodeVar41 );
			nodeVar43 = atmoBsplineWeights( ( nodeVar41 - nodeVar42 ) );
			nodeVar44 = float4( 0.0, 0.0, 0.0, 0.0 );
			nodeVar45 = ( clamp( ( nodeVar42 + -1.0 ), 0.0, 20.0 ) * 89.0 );
			let nodeConst18 = float2( ( ( nodeVar45 + nodeVar38 ) / 1869.0 ), nodeVar40 );
			nodeVar46 = textureSampleLevel( nodeUniform27, nodeUniform27_sampler, nodeConst18, 0.0 );
			let nodeConst19 = float2( ( ( nodeVar45 + nodeVar37 ) / 1869.0 ), nodeVar40 );
			nodeVar47 = textureSampleLevel( nodeUniform27, nodeUniform27_sampler, nodeConst19, 0.0 );
			let nodeConst20 = float2( ( ( nodeVar45 + nodeVar38 ) / 1869.0 ), nodeVar39 );
			nodeVar48 = textureSampleLevel( nodeUniform27, nodeUniform27_sampler, nodeConst20, 0.0 );
			let nodeConst21 = float2( ( ( nodeVar45 + nodeVar37 ) / 1869.0 ), nodeVar39 );
			nodeVar49 = textureSampleLevel( nodeUniform27, nodeUniform27_sampler, nodeConst21, 0.0 );
			nodeVar44 = ( nodeVar44 + ( lerp( lerp( nodeVar46, nodeVar47, nodeVar34.z ), lerp( nodeVar48, nodeVar49, nodeVar34.z ), nodeVar36.z ) * float4( nodeVar43.x ) ) );
			nodeVar50 = ( clamp( ( nodeVar42 + 0.0 ), 0.0, 20.0 ) * 89.0 );
			let nodeConst22 = float2( ( ( nodeVar50 + nodeVar38 ) / 1869.0 ), nodeVar40 );
			nodeVar51 = textureSampleLevel( nodeUniform27, nodeUniform27_sampler, nodeConst22, 0.0 );
			let nodeConst23 = float2( ( ( nodeVar50 + nodeVar37 ) / 1869.0 ), nodeVar40 );
			nodeVar52 = textureSampleLevel( nodeUniform27, nodeUniform27_sampler, nodeConst23, 0.0 );
			let nodeConst24 = float2( ( ( nodeVar50 + nodeVar38 ) / 1869.0 ), nodeVar39 );
			nodeVar53 = textureSampleLevel( nodeUniform27, nodeUniform27_sampler, nodeConst24, 0.0 );
			let nodeConst25 = float2( ( ( nodeVar50 + nodeVar37 ) / 1869.0 ), nodeVar39 );
			nodeVar54 = textureSampleLevel( nodeUniform27, nodeUniform27_sampler, nodeConst25, 0.0 );
			nodeVar44 = ( nodeVar44 + ( lerp( lerp( nodeVar51, nodeVar52, nodeVar34.z ), lerp( nodeVar53, nodeVar54, nodeVar34.z ), nodeVar36.z ) * float4( nodeVar43.y ) ) );
			nodeVar55 = ( clamp( ( nodeVar42 + 1.0 ), 0.0, 20.0 ) * 89.0 );
			let nodeConst26 = float2( ( ( nodeVar55 + nodeVar38 ) / 1869.0 ), nodeVar40 );
			nodeVar56 = textureSampleLevel( nodeUniform27, nodeUniform27_sampler, nodeConst26, 0.0 );
			let nodeConst27 = float2( ( ( nodeVar55 + nodeVar37 ) / 1869.0 ), nodeVar40 );
			nodeVar57 = textureSampleLevel( nodeUniform27, nodeUniform27_sampler, nodeConst27, 0.0 );
			let nodeConst28 = float2( ( ( nodeVar55 + nodeVar38 ) / 1869.0 ), nodeVar39 );
			nodeVar58 = textureSampleLevel( nodeUniform27, nodeUniform27_sampler, nodeConst28, 0.0 );
			let nodeConst29 = float2( ( ( nodeVar55 + nodeVar37 ) / 1869.0 ), nodeVar39 );
			nodeVar59 = textureSampleLevel( nodeUniform27, nodeUniform27_sampler, nodeConst29, 0.0 );
			nodeVar44 = ( nodeVar44 + ( lerp( lerp( nodeVar56, nodeVar57, nodeVar34.z ), lerp( nodeVar58, nodeVar59, nodeVar34.z ), nodeVar36.z ) * float4( nodeVar43.z ) ) );
			nodeVar60 = ( clamp( ( nodeVar42 + 2.0 ), 0.0, 20.0 ) * 89.0 );
			let nodeConst30 = float2( ( ( nodeVar60 + nodeVar38 ) / 1869.0 ), nodeVar40 );
			nodeVar61 = textureSampleLevel( nodeUniform27, nodeUniform27_sampler, nodeConst30, 0.0 );
			let nodeConst31 = float2( ( ( nodeVar60 + nodeVar37 ) / 1869.0 ), nodeVar40 );
			nodeVar62 = textureSampleLevel( nodeUniform27, nodeUniform27_sampler, nodeConst31, 0.0 );
			let nodeConst32 = float2( ( ( nodeVar60 + nodeVar38 ) / 1869.0 ), nodeVar39 );
			nodeVar63 = textureSampleLevel( nodeUniform27, nodeUniform27_sampler, nodeConst32, 0.0 );
			let nodeConst33 = float2( ( ( nodeVar60 + nodeVar37 ) / 1869.0 ), nodeVar39 );
			nodeVar64 = textureSampleLevel( nodeUniform27, nodeUniform27_sampler, nodeConst33, 0.0 );
			nodeVar44 = ( nodeVar44 + ( lerp( lerp( nodeVar61, nodeVar62, nodeVar34.z ), lerp( nodeVar63, nodeVar64, nodeVar34.z ), nodeVar36.z ) * float4( nodeVar43.w ) ) );
			nodeVar65 = nodeVar44;
			nodeVar66 = atmoBsplineTaps( ( ( atmoMuSUnit( object.nodeUniform26.y ) * 88.0 ) + 0.5 ) );
			nodeVar67 = atmoMuTexel( nodeVar1.y, nodeConst17, 96.0 );
			nodeVar68 = atmoBsplineTaps( nodeVar67.x );
			nodeVar69 = clamp( nodeVar66.x, 0.5, 88.5 );
			nodeVar70 = clamp( nodeVar66.y, 0.5, 88.5 );
			nodeVar71 = ( clamp( nodeVar68.x, nodeVar67.y, nodeVar67.z ) / 96.0 );
			nodeVar72 = ( clamp( nodeVar68.y, nodeVar67.y, nodeVar67.z ) / 96.0 );
			nodeVar73 = ( sqrt( clamp( ( ( nodeConst17 - 6360.0 ) / 100.0 ), 0.0, 1.0 ) ) * 20.0 );
			nodeVar74 = floor( nodeVar73 );
			nodeVar75 = atmoBsplineWeights( ( nodeVar73 - nodeVar74 ) );
			nodeVar76 = float4( 0.0, 0.0, 0.0, 0.0 );
			nodeVar77 = ( clamp( ( nodeVar74 + -1.0 ), 0.0, 20.0 ) * 89.0 );
			let nodeConst34 = float2( ( ( nodeVar77 + nodeVar70 ) / 1869.0 ), nodeVar72 );
			nodeVar78 = textureSampleLevel( nodeUniform28, nodeUniform28_sampler, nodeConst34, 0.0 ).xy;
			let nodeConst35 = float2( ( ( nodeVar77 + nodeVar69 ) / 1869.0 ), nodeVar72 );
			nodeVar79 = textureSampleLevel( nodeUniform28, nodeUniform28_sampler, nodeConst35, 0.0 ).xy;
			let nodeConst36 = float2( ( ( nodeVar77 + nodeVar70 ) / 1869.0 ), nodeVar71 );
			nodeVar80 = textureSampleLevel( nodeUniform28, nodeUniform28_sampler, nodeConst36, 0.0 ).xy;
			let nodeConst37 = float2( ( ( nodeVar77 + nodeVar69 ) / 1869.0 ), nodeVar71 );
			nodeVar81 = textureSampleLevel( nodeUniform28, nodeUniform28_sampler, nodeConst37, 0.0 ).xy;
			nodeVar76 = ( nodeVar76 + float4( float3( ( lerp( lerp( nodeVar78, nodeVar79, nodeVar66.z ), lerp( nodeVar80, nodeVar81, nodeVar66.z ), nodeVar68.z ) * float2( nodeVar75.x ) ), 0.0 ), 1.0 ) );
			nodeVar82 = ( clamp( ( nodeVar74 + 0.0 ), 0.0, 20.0 ) * 89.0 );
			let nodeConst38 = float2( ( ( nodeVar82 + nodeVar70 ) / 1869.0 ), nodeVar72 );
			nodeVar83 = textureSampleLevel( nodeUniform28, nodeUniform28_sampler, nodeConst38, 0.0 ).xy;
			let nodeConst39 = float2( ( ( nodeVar82 + nodeVar69 ) / 1869.0 ), nodeVar72 );
			nodeVar84 = textureSampleLevel( nodeUniform28, nodeUniform28_sampler, nodeConst39, 0.0 ).xy;
			let nodeConst40 = float2( ( ( nodeVar82 + nodeVar70 ) / 1869.0 ), nodeVar71 );
			nodeVar85 = textureSampleLevel( nodeUniform28, nodeUniform28_sampler, nodeConst40, 0.0 ).xy;
			let nodeConst41 = float2( ( ( nodeVar82 + nodeVar69 ) / 1869.0 ), nodeVar71 );
			nodeVar86 = textureSampleLevel( nodeUniform28, nodeUniform28_sampler, nodeConst41, 0.0 ).xy;
			nodeVar76 = ( nodeVar76 + float4( float3( ( lerp( lerp( nodeVar83, nodeVar84, nodeVar66.z ), lerp( nodeVar85, nodeVar86, nodeVar66.z ), nodeVar68.z ) * float2( nodeVar75.y ) ), 0.0 ), 1.0 ) );
			nodeVar87 = ( clamp( ( nodeVar74 + 1.0 ), 0.0, 20.0 ) * 89.0 );
			let nodeConst42 = float2( ( ( nodeVar87 + nodeVar70 ) / 1869.0 ), nodeVar72 );
			nodeVar88 = textureSampleLevel( nodeUniform28, nodeUniform28_sampler, nodeConst42, 0.0 ).xy;
			let nodeConst43 = float2( ( ( nodeVar87 + nodeVar69 ) / 1869.0 ), nodeVar72 );
			nodeVar89 = textureSampleLevel( nodeUniform28, nodeUniform28_sampler, nodeConst43, 0.0 ).xy;
			let nodeConst44 = float2( ( ( nodeVar87 + nodeVar70 ) / 1869.0 ), nodeVar71 );
			nodeVar90 = textureSampleLevel( nodeUniform28, nodeUniform28_sampler, nodeConst44, 0.0 ).xy;
			let nodeConst45 = float2( ( ( nodeVar87 + nodeVar69 ) / 1869.0 ), nodeVar71 );
			nodeVar91 = textureSampleLevel( nodeUniform28, nodeUniform28_sampler, nodeConst45, 0.0 ).xy;
			nodeVar76 = ( nodeVar76 + float4( float3( ( lerp( lerp( nodeVar88, nodeVar89, nodeVar66.z ), lerp( nodeVar90, nodeVar91, nodeVar66.z ), nodeVar68.z ) * float2( nodeVar75.z ) ), 0.0 ), 1.0 ) );
			nodeVar92 = ( clamp( ( nodeVar74 + 2.0 ), 0.0, 20.0 ) * 89.0 );
			let nodeConst46 = float2( ( ( nodeVar92 + nodeVar70 ) / 1869.0 ), nodeVar72 );
			nodeVar93 = textureSampleLevel( nodeUniform28, nodeUniform28_sampler, nodeConst46, 0.0 ).xy;
			let nodeConst47 = float2( ( ( nodeVar92 + nodeVar69 ) / 1869.0 ), nodeVar72 );
			nodeVar94 = textureSampleLevel( nodeUniform28, nodeUniform28_sampler, nodeConst47, 0.0 ).xy;
			let nodeConst48 = float2( ( ( nodeVar92 + nodeVar70 ) / 1869.0 ), nodeVar71 );
			nodeVar95 = textureSampleLevel( nodeUniform28, nodeUniform28_sampler, nodeConst48, 0.0 ).xy;
			let nodeConst49 = float2( ( ( nodeVar92 + nodeVar69 ) / 1869.0 ), nodeVar71 );
			nodeVar96 = textureSampleLevel( nodeUniform28, nodeUniform28_sampler, nodeConst49, 0.0 ).xy;
			nodeVar76 = ( nodeVar76 + float4( float3( ( lerp( lerp( nodeVar93, nodeVar94, nodeVar66.z ), lerp( nodeVar95, nodeVar96, nodeVar66.z ), nodeVar68.z ) * float2( nodeVar75.w ) ), 0.0 ), 1.0 ) );
			nodeVar97 = nodeVar76;
			nodeVar98 = atmoBsplineTaps( ( ( atmoMuSUnit( object.nodeUniform29.y ) * 88.0 ) + 0.5 ) );
			let nodeConst50 = ( 6360.0 + nodeVar33 );
			nodeVar99 = atmoMuTexel( nodeVar1.y, nodeConst50, 96.0 );
			nodeVar100 = atmoBsplineTaps( nodeVar99.x );
			nodeVar101 = clamp( nodeVar98.x, 0.5, 88.5 );
			nodeVar102 = clamp( nodeVar98.y, 0.5, 88.5 );
			nodeVar103 = ( clamp( nodeVar100.x, nodeVar99.y, nodeVar99.z ) / 96.0 );
			nodeVar104 = ( clamp( nodeVar100.y, nodeVar99.y, nodeVar99.z ) / 96.0 );
			nodeVar105 = ( sqrt( clamp( ( ( nodeConst50 - 6360.0 ) / 100.0 ), 0.0, 1.0 ) ) * 20.0 );
			nodeVar106 = floor( nodeVar105 );
			nodeVar107 = atmoBsplineWeights( ( nodeVar105 - nodeVar106 ) );
			nodeVar108 = float4( 0.0, 0.0, 0.0, 0.0 );
			nodeVar109 = ( clamp( ( nodeVar106 + -1.0 ), 0.0, 20.0 ) * 89.0 );
			let nodeConst51 = float2( ( ( nodeVar109 + nodeVar102 ) / 1869.0 ), nodeVar104 );
			nodeVar110 = textureSampleLevel( nodeUniform27, nodeUniform27_sampler, nodeConst51, 0.0 );
			let nodeConst52 = float2( ( ( nodeVar109 + nodeVar101 ) / 1869.0 ), nodeVar104 );
			nodeVar111 = textureSampleLevel( nodeUniform27, nodeUniform27_sampler, nodeConst52, 0.0 );
			let nodeConst53 = float2( ( ( nodeVar109 + nodeVar102 ) / 1869.0 ), nodeVar103 );
			nodeVar112 = textureSampleLevel( nodeUniform27, nodeUniform27_sampler, nodeConst53, 0.0 );
			let nodeConst54 = float2( ( ( nodeVar109 + nodeVar101 ) / 1869.0 ), nodeVar103 );
			nodeVar113 = textureSampleLevel( nodeUniform27, nodeUniform27_sampler, nodeConst54, 0.0 );
			nodeVar108 = ( nodeVar108 + ( lerp( lerp( nodeVar110, nodeVar111, nodeVar98.z ), lerp( nodeVar112, nodeVar113, nodeVar98.z ), nodeVar100.z ) * float4( nodeVar107.x ) ) );
			nodeVar114 = ( clamp( ( nodeVar106 + 0.0 ), 0.0, 20.0 ) * 89.0 );
			let nodeConst55 = float2( ( ( nodeVar114 + nodeVar102 ) / 1869.0 ), nodeVar104 );
			nodeVar115 = textureSampleLevel( nodeUniform27, nodeUniform27_sampler, nodeConst55, 0.0 );
			let nodeConst56 = float2( ( ( nodeVar114 + nodeVar101 ) / 1869.0 ), nodeVar104 );
			nodeVar116 = textureSampleLevel( nodeUniform27, nodeUniform27_sampler, nodeConst56, 0.0 );
			let nodeConst57 = float2( ( ( nodeVar114 + nodeVar102 ) / 1869.0 ), nodeVar103 );
			nodeVar117 = textureSampleLevel( nodeUniform27, nodeUniform27_sampler, nodeConst57, 0.0 );
			let nodeConst58 = float2( ( ( nodeVar114 + nodeVar101 ) / 1869.0 ), nodeVar103 );
			nodeVar118 = textureSampleLevel( nodeUniform27, nodeUniform27_sampler, nodeConst58, 0.0 );
			nodeVar108 = ( nodeVar108 + ( lerp( lerp( nodeVar115, nodeVar116, nodeVar98.z ), lerp( nodeVar117, nodeVar118, nodeVar98.z ), nodeVar100.z ) * float4( nodeVar107.y ) ) );
			nodeVar119 = ( clamp( ( nodeVar106 + 1.0 ), 0.0, 20.0 ) * 89.0 );
			let nodeConst59 = float2( ( ( nodeVar119 + nodeVar102 ) / 1869.0 ), nodeVar104 );
			nodeVar120 = textureSampleLevel( nodeUniform27, nodeUniform27_sampler, nodeConst59, 0.0 );
			let nodeConst60 = float2( ( ( nodeVar119 + nodeVar101 ) / 1869.0 ), nodeVar104 );
			nodeVar121 = textureSampleLevel( nodeUniform27, nodeUniform27_sampler, nodeConst60, 0.0 );
			let nodeConst61 = float2( ( ( nodeVar119 + nodeVar102 ) / 1869.0 ), nodeVar103 );
			nodeVar122 = textureSampleLevel( nodeUniform27, nodeUniform27_sampler, nodeConst61, 0.0 );
			let nodeConst62 = float2( ( ( nodeVar119 + nodeVar101 ) / 1869.0 ), nodeVar103 );
			nodeVar123 = textureSampleLevel( nodeUniform27, nodeUniform27_sampler, nodeConst62, 0.0 );
			nodeVar108 = ( nodeVar108 + ( lerp( lerp( nodeVar120, nodeVar121, nodeVar98.z ), lerp( nodeVar122, nodeVar123, nodeVar98.z ), nodeVar100.z ) * float4( nodeVar107.z ) ) );
			nodeVar124 = ( clamp( ( nodeVar106 + 2.0 ), 0.0, 20.0 ) * 89.0 );
			let nodeConst63 = float2( ( ( nodeVar124 + nodeVar102 ) / 1869.0 ), nodeVar104 );
			nodeVar125 = textureSampleLevel( nodeUniform27, nodeUniform27_sampler, nodeConst63, 0.0 );
			let nodeConst64 = float2( ( ( nodeVar124 + nodeVar101 ) / 1869.0 ), nodeVar104 );
			nodeVar126 = textureSampleLevel( nodeUniform27, nodeUniform27_sampler, nodeConst64, 0.0 );
			let nodeConst65 = float2( ( ( nodeVar124 + nodeVar102 ) / 1869.0 ), nodeVar103 );
			nodeVar127 = textureSampleLevel( nodeUniform27, nodeUniform27_sampler, nodeConst65, 0.0 );
			let nodeConst66 = float2( ( ( nodeVar124 + nodeVar101 ) / 1869.0 ), nodeVar103 );
			nodeVar128 = textureSampleLevel( nodeUniform27, nodeUniform27_sampler, nodeConst66, 0.0 );
			nodeVar108 = ( nodeVar108 + ( lerp( lerp( nodeVar125, nodeVar126, nodeVar98.z ), lerp( nodeVar127, nodeVar128, nodeVar98.z ), nodeVar100.z ) * float4( nodeVar107.w ) ) );
			nodeVar129 = nodeVar108;
			nodeVar130 = atmoBsplineTaps( ( ( atmoMuSUnit( object.nodeUniform29.y ) * 88.0 ) + 0.5 ) );
			nodeVar131 = atmoMuTexel( nodeVar1.y, nodeConst50, 96.0 );
			nodeVar132 = atmoBsplineTaps( nodeVar131.x );
			nodeVar133 = clamp( nodeVar130.x, 0.5, 88.5 );
			nodeVar134 = clamp( nodeVar130.y, 0.5, 88.5 );
			nodeVar135 = ( clamp( nodeVar132.x, nodeVar131.y, nodeVar131.z ) / 96.0 );
			nodeVar136 = ( clamp( nodeVar132.y, nodeVar131.y, nodeVar131.z ) / 96.0 );
			nodeVar137 = ( sqrt( clamp( ( ( nodeConst50 - 6360.0 ) / 100.0 ), 0.0, 1.0 ) ) * 20.0 );
			nodeVar138 = floor( nodeVar137 );
			nodeVar139 = atmoBsplineWeights( ( nodeVar137 - nodeVar138 ) );
			nodeVar140 = float4( 0.0, 0.0, 0.0, 0.0 );
			nodeVar141 = ( clamp( ( nodeVar138 + -1.0 ), 0.0, 20.0 ) * 89.0 );
			let nodeConst67 = float2( ( ( nodeVar141 + nodeVar134 ) / 1869.0 ), nodeVar136 );
			nodeVar142 = textureSampleLevel( nodeUniform28, nodeUniform28_sampler, nodeConst67, 0.0 ).xy;
			let nodeConst68 = float2( ( ( nodeVar141 + nodeVar133 ) / 1869.0 ), nodeVar136 );
			nodeVar143 = textureSampleLevel( nodeUniform28, nodeUniform28_sampler, nodeConst68, 0.0 ).xy;
			let nodeConst69 = float2( ( ( nodeVar141 + nodeVar134 ) / 1869.0 ), nodeVar135 );
			nodeVar144 = textureSampleLevel( nodeUniform28, nodeUniform28_sampler, nodeConst69, 0.0 ).xy;
			let nodeConst70 = float2( ( ( nodeVar141 + nodeVar133 ) / 1869.0 ), nodeVar135 );
			nodeVar145 = textureSampleLevel( nodeUniform28, nodeUniform28_sampler, nodeConst70, 0.0 ).xy;
			nodeVar140 = ( nodeVar140 + float4( float3( ( lerp( lerp( nodeVar142, nodeVar143, nodeVar130.z ), lerp( nodeVar144, nodeVar145, nodeVar130.z ), nodeVar132.z ) * float2( nodeVar139.x ) ), 0.0 ), 1.0 ) );
			nodeVar146 = ( clamp( ( nodeVar138 + 0.0 ), 0.0, 20.0 ) * 89.0 );
			let nodeConst71 = float2( ( ( nodeVar146 + nodeVar134 ) / 1869.0 ), nodeVar136 );
			nodeVar147 = textureSampleLevel( nodeUniform28, nodeUniform28_sampler, nodeConst71, 0.0 ).xy;
			let nodeConst72 = float2( ( ( nodeVar146 + nodeVar133 ) / 1869.0 ), nodeVar136 );
			nodeVar148 = textureSampleLevel( nodeUniform28, nodeUniform28_sampler, nodeConst72, 0.0 ).xy;
			let nodeConst73 = float2( ( ( nodeVar146 + nodeVar134 ) / 1869.0 ), nodeVar135 );
			nodeVar149 = textureSampleLevel( nodeUniform28, nodeUniform28_sampler, nodeConst73, 0.0 ).xy;
			let nodeConst74 = float2( ( ( nodeVar146 + nodeVar133 ) / 1869.0 ), nodeVar135 );
			nodeVar150 = textureSampleLevel( nodeUniform28, nodeUniform28_sampler, nodeConst74, 0.0 ).xy;
			nodeVar140 = ( nodeVar140 + float4( float3( ( lerp( lerp( nodeVar147, nodeVar148, nodeVar130.z ), lerp( nodeVar149, nodeVar150, nodeVar130.z ), nodeVar132.z ) * float2( nodeVar139.y ) ), 0.0 ), 1.0 ) );
			nodeVar151 = ( clamp( ( nodeVar138 + 1.0 ), 0.0, 20.0 ) * 89.0 );
			let nodeConst75 = float2( ( ( nodeVar151 + nodeVar134 ) / 1869.0 ), nodeVar136 );
			nodeVar152 = textureSampleLevel( nodeUniform28, nodeUniform28_sampler, nodeConst75, 0.0 ).xy;
			let nodeConst76 = float2( ( ( nodeVar151 + nodeVar133 ) / 1869.0 ), nodeVar136 );
			nodeVar153 = textureSampleLevel( nodeUniform28, nodeUniform28_sampler, nodeConst76, 0.0 ).xy;
			let nodeConst77 = float2( ( ( nodeVar151 + nodeVar134 ) / 1869.0 ), nodeVar135 );
			nodeVar154 = textureSampleLevel( nodeUniform28, nodeUniform28_sampler, nodeConst77, 0.0 ).xy;
			let nodeConst78 = float2( ( ( nodeVar151 + nodeVar133 ) / 1869.0 ), nodeVar135 );
			nodeVar155 = textureSampleLevel( nodeUniform28, nodeUniform28_sampler, nodeConst78, 0.0 ).xy;
			nodeVar140 = ( nodeVar140 + float4( float3( ( lerp( lerp( nodeVar152, nodeVar153, nodeVar130.z ), lerp( nodeVar154, nodeVar155, nodeVar130.z ), nodeVar132.z ) * float2( nodeVar139.z ) ), 0.0 ), 1.0 ) );
			nodeVar156 = ( clamp( ( nodeVar138 + 2.0 ), 0.0, 20.0 ) * 89.0 );
			let nodeConst79 = float2( ( ( nodeVar156 + nodeVar134 ) / 1869.0 ), nodeVar136 );
			nodeVar157 = textureSampleLevel( nodeUniform28, nodeUniform28_sampler, nodeConst79, 0.0 ).xy;
			let nodeConst80 = float2( ( ( nodeVar156 + nodeVar133 ) / 1869.0 ), nodeVar136 );
			nodeVar158 = textureSampleLevel( nodeUniform28, nodeUniform28_sampler, nodeConst80, 0.0 ).xy;
			let nodeConst81 = float2( ( ( nodeVar156 + nodeVar134 ) / 1869.0 ), nodeVar135 );
			nodeVar159 = textureSampleLevel( nodeUniform28, nodeUniform28_sampler, nodeConst81, 0.0 ).xy;
			let nodeConst82 = float2( ( ( nodeVar156 + nodeVar133 ) / 1869.0 ), nodeVar135 );
			nodeVar160 = textureSampleLevel( nodeUniform28, nodeUniform28_sampler, nodeConst82, 0.0 ).xy;
			nodeVar140 = ( nodeVar140 + float4( float3( ( lerp( lerp( nodeVar157, nodeVar158, nodeVar130.z ), lerp( nodeVar159, nodeVar160, nodeVar130.z ), nodeVar132.z ) * float2( nodeVar139.w ) ), 0.0 ), 1.0 ) );
			nodeVar161 = nodeVar140;
			nodeVar162 = ( 0.2775000000000001 / ( pow( max( ( 1.7225 - ( object.nodeUniform30 * 1.7 ) ), 0.001 ), 1.5 ) * 12.566370614359172 ) );
			nodeVar163 = ( asin( clamp( object.nodeUniform26.y, -1.0, 1.0 ) ) + ( dot( nodeVar5, ( object.nodeUniform26.xz / float2( max( length( object.nodeUniform26.xz ), 0.0001 ) ) ) ) / object.nodeUniform31 ) );
			nodeVar164 = ( 6360.0 + nodeVar33 );
			nodeVar165 = exp( ( ( ( - nodeVar31 ) / max( object.nodeUniform26.y, 0.1 ) ) * 0.5 ) );
			nodeVar166 = dot( nodeVar1, object.nodeUniform26 );
			nodeVar167 = exp( ( ( ( - nodeVar31 ) / max( object.nodeUniform29.y, 0.1 ) ) * 0.5 ) );
			nodeVar168 = dot( nodeVar1, object.nodeUniform29 );
			let nodeConst83 = max( nodeVar33, 0.0 );
			nodeVar169 = atmoMuTexel( nodeVar1.y, ( nodeConst83 + 6360.0 ), 256.0 );
			let nodeConst84 = max( nodeVar33, 0.0 );
			nodeVar170 = atmoMuTexel( nodeVar1.y, ( nodeConst84 + 6360.0 ), 256.0 );
			let nodeConst85 = atmoTransmittanceUV( nodeVar164, max( sin( clamp( nodeVar163, -1.5707963267948966, 1.5707963267948966 ) ), ( ( - sqrt( max( ( 1.0 - ( 40449600.0 / ( nodeVar164 * nodeVar164 ) ) ), 0.0 ) ) ) + 0.0001 ) ) );
			nodeVar171 = textureSampleLevel( nodeUniform32, nodeUniform32_sampler, nodeConst85, 0.0 );
			let nodeConst86 = ( ( nodeVar171.xyz * object.nodeUniform33 ) * float3( smoothstep( 0.0, ( object.nodeUniform34 * 0.017453292519943295 ), ( ( nodeVar163 + acos( ( 6360000.0 / ( object.nodeUniform10 + 6360000.0 ) ) ) ) + 0.00935 ) ) ) );
			let nodeConst87 = ( float3( nodeVar129.w, nodeVar161.x, nodeVar161.y ) * float3( object.nodeUniform36 ) );
			let nodeConst88 = lerp( nodeConst87, float3( dot( nodeConst87, float3( 0.2126, 0.7152, 0.0722 ) ) ), object.nodeUniform35 );
			let nodeConst89 = ( nodeVar65.xyz * float3( atmoSkyRayleighPhase( dot( nodeVar1, object.nodeUniform26 ), object.nodeUniform39 ) ) );
			let nodeConst90 = float2( ( clamp( nodeVar169.x, nodeVar169.y, nodeVar169.z ) / 256.0 ), ( ( clamp( ( ( sqrt( sqrt( clamp( ( ( nodeConst83 - 0.002 ) / ( object.nodeUniform43 - 0.002 ) ), 0.0, 1.0 ) ) ) * 31.0 ) + 0.5 ), 0.5, 31.5 ) + 0.0 ) / 64.0 ) );
			nodeVar172 = textureSampleLevel( nodeUniform42, nodeUniform42_sampler, nodeConst90, 0.0 ).x;
			let nodeConst91 = ( ( nodeVar129.xyz * float3( object.nodeUniform45 ) ) * float3( atmoSkyRayleighPhase( dot( nodeVar1, object.nodeUniform29 ), object.nodeUniform39 ) ) );
			let nodeConst92 = float2( ( clamp( nodeVar170.x, nodeVar170.y, nodeVar170.z ) / 256.0 ), ( ( clamp( ( ( sqrt( sqrt( clamp( ( ( nodeConst84 - 0.002 ) / ( object.nodeUniform43 - 0.002 ) ), 0.0, 1.0 ) ) ) * 31.0 ) + 0.5 ), 0.5, 31.5 ) + 32.0 ) / 64.0 ) );
			nodeVar173 = textureSampleLevel( nodeUniform42, nodeUniform42_sampler, nodeConst92, 0.0 ).x;
			nodeVar3 = float4( ( ( ( ( ( lerp( nodeConst86, float3( dot( nodeConst86, float3( 0.2126, 0.7152, 0.0722 ) ) ), object.nodeUniform35 ) * float3( ( lerp( ( ( 0.9775 / ( pow( max( ( 1.0225 - ( nodeVar166 * -0.3 ) ), 0.001 ), 1.5 ) * 12.566370614359172 ) ) * 2.16 ), min( ( 0.2775000000000001 / ( pow( max( ( 1.7225 - ( nodeVar166 * 1.7 ) ), 0.001 ), 1.5 ) * 12.566370614359172 ) ), nodeVar162 ), smoothstep( 0.0, 1.0, ( nodeVar165 * nodeVar32 ) ) ) * nodeVar165 ) ) ) + ( ( nodeConst88 / float3( max( dot( nodeConst88, float3( 0.2126, 0.7152, 0.0722 ) ), 1e-20 ) ) ) * float3( ( object.nodeUniform37 * ( lerp( ( ( 0.9775 / ( pow( max( ( 1.0225 - ( nodeVar168 * -0.3 ) ), 0.001 ), 1.5 ) * 12.566370614359172 ) ) * 2.16 ), min( ( 0.2775000000000001 / ( pow( max( ( 1.7225 - ( nodeVar168 * 1.7 ) ), 0.001 ), 1.5 ) * 12.566370614359172 ) ), nodeVar162 ), smoothstep( 0.0, 1.0, ( nodeVar167 * nodeVar32 ) ) ) * nodeVar167 ) ) ) ) ) * object.nodeUniform38 ) + ( ( ( ( ( ( lerp( nodeConst89, float3( dot( nodeConst89, float3( 0.2126, 0.7152, 0.0722 ) ) ), object.nodeUniform40 ) * float3( ( ( atmoLitShare( nodeConst83, nodeVar1, object.nodeUniform26 ) + object.nodeUniform41 ) / max( ( nodeVar172 + object.nodeUniform41 ), 0.000001 ) ) ) ) * object.nodeUniform44 ) + ( ( lerp( nodeConst91, float3( dot( nodeConst91, float3( 0.2126, 0.7152, 0.0722 ) ) ), object.nodeUniform40 ) * float3( ( ( atmoLitShare( nodeConst84, nodeVar1, object.nodeUniform29 ) + object.nodeUniform41 ) / max( ( nodeVar173 + object.nodeUniform41 ), 0.000001 ) ) ) ) * object.nodeUniform46 ) ) + object.nodeUniform47 ) * float3( ( object.nodeUniform48 * object.nodeUniform49 ) ) ) * object.nodeUniform50 ) ) * float3( ( 1.0 - nodeVar32 ) ) ), nodeVar32 );
			

		}

		nodeVar2 = nodeVar3;
		

	}

	textureStore( nodeUniform51, uint2( nodeVar0 ), float4( min( ( nodeVar2.xyz * float3( object.nodeUniform52 ) ), float3( 65504.0, 65504.0, 65504.0 ) ), nodeVar2.w ) );
	nodeVar174 = float3( 1000000000.0, 0.0, 0.0 );
	let nodeConst93 = ( object.nodeUniform55 - float2( 1.0 ) );
	nodeVar175 = textureLoad( nodeUniform53, int2( ( mul(float3( float2( int2( clamp( ( float2( nodeVar0 ) + float2( -1.0, -1.0 ) ), float2( 0.0, 0.0 ), nodeConst93 ) ) ), 1.0 ), object.nodeUniform54) ).xy ), uint( 0u ) );
	nodeVar176 = nodeVar175;

	if (( ( nodeVar176.y > 0.15 ) )) {

		nodeVar177 = nodeVar176.x;

	} else {

		nodeVar177 = 1000000000.0;

	}


	if (( ( nodeVar177 < nodeVar174.x ) )) {

		nodeVar174 = float3( nodeVar177, nodeVar176.x, nodeVar176.y );
		

	}

	nodeVar178 = textureLoad( nodeUniform53, int2( ( mul(float3( float2( int2( clamp( ( float2( nodeVar0 ) + float2( 0.0, -1.0 ) ), float2( 0.0, 0.0 ), nodeConst93 ) ) ), 1.0 ), object.nodeUniform54) ).xy ), uint( 0u ) );
	nodeVar179 = nodeVar178;

	if (( ( nodeVar179.y > 0.15 ) )) {

		nodeVar180 = nodeVar179.x;

	} else {

		nodeVar180 = 1000000000.0;

	}


	if (( ( nodeVar180 < nodeVar174.x ) )) {

		nodeVar174 = float3( nodeVar180, nodeVar179.x, nodeVar179.y );
		

	}

	nodeVar181 = textureLoad( nodeUniform53, int2( ( mul(float3( float2( int2( clamp( ( float2( nodeVar0 ) + float2( 1.0, -1.0 ) ), float2( 0.0, 0.0 ), nodeConst93 ) ) ), 1.0 ), object.nodeUniform54) ).xy ), uint( 0u ) );
	nodeVar182 = nodeVar181;

	if (( ( nodeVar182.y > 0.15 ) )) {

		nodeVar183 = nodeVar182.x;

	} else {

		nodeVar183 = 1000000000.0;

	}


	if (( ( nodeVar183 < nodeVar174.x ) )) {

		nodeVar174 = float3( nodeVar183, nodeVar182.x, nodeVar182.y );
		

	}

	nodeVar184 = textureLoad( nodeUniform53, int2( ( mul(float3( float2( int2( clamp( ( float2( nodeVar0 ) + float2( -1.0, 0.0 ) ), float2( 0.0, 0.0 ), nodeConst93 ) ) ), 1.0 ), object.nodeUniform54) ).xy ), uint( 0u ) );
	nodeVar185 = nodeVar184;

	if (( ( nodeVar185.y > 0.15 ) )) {

		nodeVar186 = nodeVar185.x;

	} else {

		nodeVar186 = 1000000000.0;

	}


	if (( ( nodeVar186 < nodeVar174.x ) )) {

		nodeVar174 = float3( nodeVar186, nodeVar185.x, nodeVar185.y );
		

	}

	nodeVar187 = textureLoad( nodeUniform53, int2( ( mul(float3( float2( int2( clamp( ( float2( nodeVar0 ) + float2( 0.0, 0.0 ) ), float2( 0.0, 0.0 ), nodeConst93 ) ) ), 1.0 ), object.nodeUniform54) ).xy ), uint( 0u ) );
	nodeVar188 = nodeVar187;

	if (( ( nodeVar188.y > 0.15 ) )) {

		nodeVar189 = nodeVar188.x;

	} else {

		nodeVar189 = 1000000000.0;

	}


	if (( ( nodeVar189 < nodeVar174.x ) )) {

		nodeVar174 = float3( nodeVar189, nodeVar188.x, nodeVar188.y );
		

	}

	nodeVar190 = textureLoad( nodeUniform53, int2( ( mul(float3( float2( int2( clamp( ( float2( nodeVar0 ) + float2( 1.0, 0.0 ) ), float2( 0.0, 0.0 ), nodeConst93 ) ) ), 1.0 ), object.nodeUniform54) ).xy ), uint( 0u ) );
	nodeVar191 = nodeVar190;

	if (( ( nodeVar191.y > 0.15 ) )) {

		nodeVar192 = nodeVar191.x;

	} else {

		nodeVar192 = 1000000000.0;

	}


	if (( ( nodeVar192 < nodeVar174.x ) )) {

		nodeVar174 = float3( nodeVar192, nodeVar191.x, nodeVar191.y );
		

	}

	nodeVar193 = textureLoad( nodeUniform53, int2( ( mul(float3( float2( int2( clamp( ( float2( nodeVar0 ) + float2( -1.0, 1.0 ) ), float2( 0.0, 0.0 ), nodeConst93 ) ) ), 1.0 ), object.nodeUniform54) ).xy ), uint( 0u ) );
	nodeVar194 = nodeVar193;

	if (( ( nodeVar194.y > 0.15 ) )) {

		nodeVar195 = nodeVar194.x;

	} else {

		nodeVar195 = 1000000000.0;

	}


	if (( ( nodeVar195 < nodeVar174.x ) )) {

		nodeVar174 = float3( nodeVar195, nodeVar194.x, nodeVar194.y );
		

	}

	nodeVar196 = textureLoad( nodeUniform53, int2( ( mul(float3( float2( int2( clamp( ( float2( nodeVar0 ) + float2( 0.0, 1.0 ) ), float2( 0.0, 0.0 ), nodeConst93 ) ) ), 1.0 ), object.nodeUniform54) ).xy ), uint( 0u ) );
	nodeVar197 = nodeVar196;

	if (( ( nodeVar197.y > 0.15 ) )) {

		nodeVar198 = nodeVar197.x;

	} else {

		nodeVar198 = 1000000000.0;

	}


	if (( ( nodeVar198 < nodeVar174.x ) )) {

		nodeVar174 = float3( nodeVar198, nodeVar197.x, nodeVar197.y );
		

	}

	nodeVar199 = textureLoad( nodeUniform53, int2( ( mul(float3( float2( int2( clamp( ( float2( nodeVar0 ) + float2( 1.0, 1.0 ) ), float2( 0.0, 0.0 ), nodeConst93 ) ) ), 1.0 ), object.nodeUniform54) ).xy ), uint( 0u ) );
	nodeVar200 = nodeVar199;

	if (( ( nodeVar200.y > 0.15 ) )) {

		nodeVar201 = nodeVar200.x;

	} else {

		nodeVar201 = 1000000000.0;

	}


	if (( ( nodeVar201 < nodeVar174.x ) )) {

		nodeVar174 = float3( nodeVar201, nodeVar200.x, nodeVar200.y );
		

	}


	if (( ( nodeVar174.x > 100000000.0 ) )) {

		nodeVar202 = textureLoad( nodeUniform53, int2( ( mul(float3( float2( nodeVar0 ), 1.0 ), object.nodeUniform54) ).xy ), uint( 0u ) );
		nodeVar174 = float3( 0.0, nodeVar202.x, nodeVar202.y );
		

	}

	textureStore( nodeUniform56, uint2( nodeVar0 ), float4( nodeVar174.y, nodeVar174.z, 0.0, 1.0 ) );
}
