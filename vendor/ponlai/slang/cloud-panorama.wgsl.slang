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
    float2 nodeUniform0;
    float nodeUniform1;
    float nodeUniform2;
    float nodeUniform3;
    float nodeUniform4;
    float nodeUniform5;
    float3 nodeUniform6;
    float nodeUniform7;
    float nodeUniform8;
    float nodeUniform9;
    float2 nodeUniform10;
    float2 nodeUniform11;
    float3x3 nodeUniform13;
    float2 nodeUniform15;
    float nodeUniform16;
    float4 nodeUniform18;
    float2 nodeUniform19;
    float4 nodeUniform20;
    float2 nodeUniform21;
    float4 nodeUniform22;
    float2 nodeUniform23;
    float4 nodeUniform24;
    float2 nodeUniform25;
    float4 nodeUniform26;
    float2 nodeUniform27;
    float4 nodeUniform28;
    float2 nodeUniform29;
    float nodeUniform30;
    float nodeUniform31;
    float3 nodeUniform32;
    float nodeUniform33;
    float3 nodeUniform35;
    float nodeUniform36;
    float nodeUniform37;
    float nodeUniform38;
    float nodeUniform39;
    float nodeUniform40;
    float nodeUniform42;
    float nodeUniform43;
    float3 nodeUniform46;
    float3 nodeUniform47;
    float nodeUniform48;
    float nodeUniform49;
    float nodeUniform50;
    float nodeUniform51;
    float3 nodeUniform52;
    float nodeUniform53;
    float nodeUniform54;
    float3 nodeUniform55;
    float nodeUniform56;
    float nodeUniform57;
    float nodeUniform58;
    float2 nodeUniform59;
    float2 nodeUniform60;
    float2 nodeUniform62;
    float nodeUniform63;
    float nodeUniform64;
    float nodeUniform65;
    float2 nodeUniform67;
    float nodeUniform68;
    float nodeUniform69;
    float nodeUniform70;
    float nodeUniform71;
    float nodeUniform72;
    float nodeUniform75;
    float nodeUniform76;
    float3 nodeUniform78;
    float nodeUniform79;
    float nodeUniform80;
    float nodeUniform81;
    float3 nodeUniform82;
    float nodeUniform83;
    float nodeUniform84;
    float nodeUniform86;
    float nodeUniform87;
    float3 nodeUniform88;
    float nodeUniform90;
    float nodeUniform91;
    uint nodeUniform92;
    float engineHorizonCloud;
};

static uint instanceIndex = (uint)0;

[[vk::binding(1, 0)]] Texture2D<float4> nodeUniform12 : register(t1, space0);

[[vk::binding(2, 0)]] SamplerState nodeUniform14_sampler : register(s2, space0);

[[vk::binding(3, 0)]] Texture2D<float4> nodeUniform14 : register(t3, space0);

[[vk::binding(4, 0)]] SamplerState nodeUniform17_sampler : register(s4, space0);

[[vk::binding(5, 0)]] Texture3D<float4> nodeUniform17 : register(t5, space0);

[[vk::binding(7, 0)]] SamplerState nodeUniform41_sampler : register(s7, space0);

[[vk::binding(8, 0)]] Texture2D<float4> nodeUniform41 : register(t8, space0);

[[vk::binding(9, 0)]] SamplerState nodeUniform44_sampler : register(s9, space0);

[[vk::binding(10, 0)]] Texture2D<float4> nodeUniform44 : register(t10, space0);

[[vk::binding(11, 0)]] SamplerState nodeUniform45_sampler : register(s11, space0);

[[vk::binding(12, 0)]] Texture2D<float4> nodeUniform45 : register(t12, space0);

[[vk::binding(13, 0)]] SamplerState nodeUniform61_sampler : register(s13, space0);

[[vk::binding(14, 0)]] Texture2D<float4> nodeUniform61 : register(t14, space0);

[[vk::binding(15, 0)]] SamplerState nodeUniform66_sampler : register(s15, space0);

[[vk::binding(16, 0)]] Texture2D<float4> nodeUniform66 : register(t16, space0);

[[vk::binding(17, 0)]] SamplerState nodeUniform73_sampler : register(s17, space0);

[[vk::binding(18, 0)]] Texture2D<float4> nodeUniform73 : register(t18, space0);

[[vk::binding(19, 0)]] SamplerState nodeUniform74_sampler : register(s19, space0);

[[vk::binding(20, 0)]] Texture2D<float4> nodeUniform74 : register(t20, space0);

[[vk::binding(21, 0)]] SamplerState nodeUniform77_sampler : register(s21, space0);

[[vk::binding(22, 0)]] Texture2D<float4> nodeUniform77 : register(t22, space0);

[[vk::binding(23, 0)]] SamplerState nodeUniform85_sampler : register(s23, space0);

[[vk::binding(24, 0)]] Texture2D<float4> nodeUniform85 : register(t24, space0);

[[vk::binding(25, 0)]] [[vk::image_format("rgba16f")]] RWTexture2D<float4> nodeUniform89 : register(u25, space0);

[[vk::binding(6, 0)]] StructuredBuffer<float4> cloudColumnTopRead : register(t6, space0);

uint djk_length_cloudColumnTopRead() { uint n, stride; cloudColumnTopRead.GetDimensions(n,stride); return n; }

[[vk::binding(0, 0)]] ConstantBuffer<objectStruct> object : register(b0, space0);

static float3 nodeVar0 = (float3)0;

static float nodeVar1 = (float)0;

static float nodeVar2 = (float)0;

static float3 nodeVar3 = (float3)0;

static float3 nodeVar4 = (float3)0;

static float nodeVar5 = (float)0;

static float nodeVar6 = (float)0;

static float nodeVar7 = (float)0;

static float nodeVar8 = (float)0;

static float nodeVar9 = (float)0;

static float nodeVar10 = (float)0;

static float nodeVar11 = (float)0;

static float nodeVar12 = (float)0;

static float nodeVar13 = (float)0;

static float nodeVar14 = (float)0;

static float nodeVar15 = (float)0;

static float3 nodeVar16 = (float3)0;

static float nodeVar17 = (float)0;

static float nodeVar18 = (float)0;

static float nodeVar19 = (float)0;

static float nodeVar20 = (float)0;

static float nodeVar21 = (float)0;

static float nodeVar22 = (float)0;

static float nodeVar23 = (float)0;

static float nodeVar24 = (float)0;

static int nodeVar25 = (int)0;

static int nodeVar26 = (int)0;

static float nodeVar27 = (float)0;

static float nodeVar28 = (float)0;

static float nodeVar29 = (float)0;

static float nodeVar30 = (float)0;

static float nodeVar31 = (float)0;

static float nodeVar32 = (float)0;

static float nodeVar33 = (float)0;

static int nodeVar34 = (int)0;

static float nodeVar35 = (float)0;

static float nodeVar36 = (float)0;

static float2 nodeVar37 = (float2)0;

static float4 nodeVar38 = (float4)0;

static float2 nodeVar39 = (float2)0;

static float nodeVar40 = (float)0;

static float nodeVar41 = (float)0;

static float nodeVar42 = (float)0;

static float nodeVar43 = (float)0;

static float3 nodeVar44 = (float3)0;

static float nodeVar45 = (float)0;

static float2 nodeVar46 = (float2)0;

static float nodeVar47 = (float)0;

static float nodeVar48 = (float)0;

static float nodeVar49 = (float)0;

static float nodeVar50 = (float)0;

static float nodeVar51 = (float)0;

static float nodeVar52 = (float)0;

static float3 nodeVar53 = (float3)0;

static float4 nodeVar54 = (float4)0;

static float2 nodeVar55 = (float2)0;

static float nodeVar56 = (float)0;

static float4 nodeVar57 = (float4)0;

static float nodeVar58 = (float)0;

static float nodeVar59 = (float)0;

static float4 nodeVar60 = (float4)0;

static float nodeVar61 = (float)0;

static float nodeVar62 = (float)0;

static float nodeVar63 = (float)0;

static float nodeVar64 = (float)0;

static float nodeVar65 = (float)0;

static float nodeVar66 = (float)0;

static float nodeVar67 = (float)0;

static bool nodeVar68 = (bool)0;

static int nodeVar69 = (int)0;

static float nodeVar70 = (float)0;

static float nodeVar71 = (float)0;

static float nodeVar72 = (float)0;

static float nodeVar73 = (float)0;

static float nodeVar74 = (float)0;

static float nodeVar75 = (float)0;

static float nodeVar76 = (float)0;

static float3 nodeVar77 = (float3)0;

static float4 nodeVar78 = (float4)0;

static float2 nodeVar79 = (float2)0;

static float nodeVar80 = (float)0;

static float4 nodeVar81 = (float4)0;

static float nodeVar82 = (float)0;

static float nodeVar83 = (float)0;

static float nodeVar84 = (float)0;

static float4 nodeVar85 = (float4)0;

static float nodeVar86 = (float)0;

static float nodeVar87 = (float)0;

static float nodeVar88 = (float)0;

static float nodeVar89 = (float)0;

static float nodeVar90 = (float)0;

static float nodeVar91 = (float)0;

static float nodeVar92 = (float)0;

static float3 nodeVar93 = (float3)0;

static float4 nodeVar94 = (float4)0;

static float2 nodeVar95 = (float2)0;

static float nodeVar96 = (float)0;

static float4 nodeVar97 = (float4)0;

static float nodeVar98 = (float)0;

static float nodeVar99 = (float)0;

static float nodeVar100 = (float)0;

static float4 nodeVar101 = (float4)0;

static float nodeVar102 = (float)0;

static float nodeVar103 = (float)0;

static float nodeVar104 = (float)0;

static float nodeVar105 = (float)0;

static float nodeVar106 = (float)0;

static float nodeVar107 = (float)0;

static float nodeVar108 = (float)0;

static float3 nodeVar109 = (float3)0;

static float4 nodeVar110 = (float4)0;

static float2 nodeVar111 = (float2)0;

static float nodeVar112 = (float)0;

static float4 nodeVar113 = (float4)0;

static float nodeVar114 = (float)0;

static float nodeVar115 = (float)0;

static float nodeVar116 = (float)0;

static float4 nodeVar117 = (float4)0;

static float nodeVar118 = (float)0;

static float nodeVar119 = (float)0;

static float nodeVar120 = (float)0;

static float nodeVar121 = (float)0;

static float nodeVar122 = (float)0;

static float nodeVar123 = (float)0;

static float nodeVar124 = (float)0;

static float3 nodeVar125 = (float3)0;

static float4 nodeVar126 = (float4)0;

static float2 nodeVar127 = (float2)0;

static float nodeVar128 = (float)0;

static float4 nodeVar129 = (float4)0;

static float nodeVar130 = (float)0;

static float nodeVar131 = (float)0;

static float nodeVar132 = (float)0;

static float4 nodeVar133 = (float4)0;

static float nodeVar134 = (float)0;

static float nodeVar135 = (float)0;

static float nodeVar136 = (float)0;

static float nodeVar137 = (float)0;

static float nodeVar138 = (float)0;

static float nodeVar139 = (float)0;

static float nodeVar140 = (float)0;

static float3 nodeVar141 = (float3)0;

static float4 nodeVar142 = (float4)0;

static float2 nodeVar143 = (float2)0;

static float nodeVar144 = (float)0;

static float4 nodeVar145 = (float4)0;

static float nodeVar146 = (float)0;

static float nodeVar147 = (float)0;

static float nodeVar148 = (float)0;

static float4 nodeVar149 = (float4)0;

static float nodeVar150 = (float)0;

static float nodeVar151 = (float)0;

static float nodeVar152 = (float)0;

static float nodeVar153 = (float)0;

static float nodeVar154 = (float)0;

static float nodeVar155 = (float)0;

static float nodeVar156 = (float)0;

static float3 nodeVar157 = (float3)0;

static float4 nodeVar158 = (float4)0;

static float2 nodeVar159 = (float2)0;

static float nodeVar160 = (float)0;

static float4 nodeVar161 = (float4)0;

static float nodeVar162 = (float)0;

static float nodeVar163 = (float)0;

static float nodeVar164 = (float)0;

static float4 nodeVar165 = (float4)0;

static float nodeVar166 = (float)0;

static float nodeVar167 = (float)0;

static float nodeVar168 = (float)0;

static float nodeVar169 = (float)0;

static float nodeVar170 = (float)0;

static float nodeVar171 = (float)0;

static float nodeVar172 = (float)0;

static float nodeVar173 = (float)0;

static float3 nodeVar174 = (float3)0;

static float4 nodeVar175 = (float4)0;

static float2 nodeVar176 = (float2)0;

static float nodeVar177 = (float)0;

static float4 nodeVar178 = (float4)0;

static float nodeVar179 = (float)0;

static float nodeVar180 = (float)0;

static float nodeVar181 = (float)0;

static float nodeVar182 = (float)0;

static float nodeVar183 = (float)0;

static float nodeVar184 = (float)0;

static float3 nodeVar185 = (float3)0;

static float4 nodeVar186 = (float4)0;

static float2 nodeVar187 = (float2)0;

static float nodeVar188 = (float)0;

static float4 nodeVar189 = (float4)0;

static int nodeVar190 = (int)0;

static float nodeVar191 = (float)0;

static float nodeVar192 = (float)0;

static float nodeVar193 = (float)0;

static float nodeVar194 = (float)0;

static float nodeVar195 = (float)0;

static float nodeVar196 = (float)0;

static float nodeVar197 = (float)0;

static float nodeVar198 = (float)0;

static float nodeVar199 = (float)0;

static float3 nodeVar200 = (float3)0;

static float3 nodeVar201 = (float3)0;

static float nodeVar202 = (float)0;

static float nodeVar203 = (float)0;

static float nodeVar204 = (float)0;

static float3 nodeVar205 = (float3)0;

static bool nodeVar206 = (bool)0;

static float nodeVar207 = (float)0;

static float4 nodeVar208 = (float4)0;

static float nodeVar209 = (float)0;

static float3 nodeVar210 = (float3)0;

static float3 nodeVar211 = (float3)0;

static float3 nodeVar212 = (float3)0;

static float nodeVar213 = (float)0;

static float nodeVar214 = (float)0;

static float4 nodeVar215 = (float4)0;

static float4 nodeVar216 = (float4)0;

static float4 nodeVar217 = (float4)0;

static float2 nodeVar218 = (float2)0;

static float2 nodeVar219 = (float2)0;

static float2 nodeVar220 = (float2)0;

static float nodeVar221 = (float)0;

static float3 nodeVar222 = (float3)0;

static float3 nodeVar223 = (float3)0;

static float nodeVar224 = (float)0;

static float nodeVar225 = (float)0;

static float4 nodeVar226 = (float4)0;

static float4 nodeVar227 = (float4)0;

static float4 nodeVar228 = (float4)0;

static float2 nodeVar229 = (float2)0;

static float2 nodeVar230 = (float2)0;

static float2 nodeVar231 = (float2)0;

static float nodeVar232 = (float)0;

static float3 nodeVar233 = (float3)0;

static float3 nodeVar234 = (float3)0;

static float nodeVar235 = (float)0;

static float nodeVar236 = (float)0;

static float nodeVar237 = (float)0;

static float nodeVar238 = (float)0;

static float3 nodeVar239 = (float3)0;

static float3 nodeVar240 = (float3)0;

static float3 nodeVar241 = (float3)0;

static float nodeVar242 = (float)0;

static float nodeVar243 = (float)0;

static float4 nodeVar244 = (float4)0;

static float4 nodeVar245 = (float4)0;

static float4 nodeVar246 = (float4)0;

static float2 nodeVar247 = (float2)0;

static float2 nodeVar248 = (float2)0;

static float2 nodeVar249 = (float2)0;

static float nodeVar250 = (float)0;

static float3 nodeVar251 = (float3)0;

static float3 nodeVar252 = (float3)0;

static float nodeVar253 = (float)0;

static float nodeVar254 = (float)0;

static float4 nodeVar255 = (float4)0;

static float4 nodeVar256 = (float4)0;

static float4 nodeVar257 = (float4)0;

static float2 nodeVar258 = (float2)0;

static float2 nodeVar259 = (float2)0;

static float2 nodeVar260 = (float2)0;

static float nodeVar261 = (float)0;

static float3 nodeVar262 = (float3)0;

static float3 nodeVar263 = (float3)0;

static float3 nodeVar264 = (float3)0;

static float nodeVar265 = (float)0;

static float nodeVar266 = (float)0;

static float4 nodeVar267 = (float4)0;

static float4 nodeVar268 = (float4)0;

static float4 nodeVar269 = (float4)0;

static float2 nodeVar270 = (float2)0;

static float2 nodeVar271 = (float2)0;

static float2 nodeVar272 = (float2)0;

static float nodeVar273 = (float)0;

static float3 nodeVar274 = (float3)0;

static float3 nodeVar275 = (float3)0;

static float nodeVar276 = (float)0;

static float nodeVar277 = (float)0;

static float4 nodeVar278 = (float4)0;

static float4 nodeVar279 = (float4)0;

static float4 nodeVar280 = (float4)0;

static float2 nodeVar281 = (float2)0;

static float2 nodeVar282 = (float2)0;

static float2 nodeVar283 = (float2)0;

static float nodeVar284 = (float)0;

static float3 nodeVar285 = (float3)0;

static float nodeVar286 = (float)0;

static float nodeVar287 = (float)0;

static float2 nodeVar288 = (float2)0;

static float nodeVar289 = (float)0;

static float nodeVar290 = (float)0;

static float nodeVar291 = (float)0;

static float nodeVar292 = (float)0;

static float nodeVar293 = (float)0;

static float nodeVar294 = (float)0;

static float nodeVar295 = (float)0;

static float2 nodeVar296 = (float2)0;

static float2 nodeVar297 = (float2)0;

static float4 nodeVar298 = (float4)0;

static float nodeVar299 = (float)0;

static float nodeVar300 = (float)0;

static float nodeVar301 = (float)0;

static float2 nodeVar302 = (float2)0;

static float nodeVar303 = (float)0;

static float4 nodeVar304 = (float4)0;

static float4 nodeVar305 = (float4)0;

static float nodeVar306 = (float)0;

static float nodeVar307 = (float)0;

static float4 nodeVar308 = (float4)0;

static float nodeVar309 = (float)0;

static float nodeVar310 = (float)0;

static float4 nodeVar311 = (float4)0;

static float nodeVar312 = (float)0;

static float nodeVar313 = (float)0;

static float4 nodeVar314 = (float4)0;

static float nodeVar315 = (float)0;

static float nodeVar316 = (float)0;

static float nodeVar317 = (float)0;

static float4 nodeVar318 = (float4)0;

static float nodeVar319 = (float)0;

static float2 nodeVar320 = (float2)0;

static float nodeVar321 = (float)0;

static float2 nodeVar322 = (float2)0;

static float2 nodeVar323 = (float2)0;

static float2 nodeVar324 = (float2)0;

static float2 nodeVar325 = (float2)0;

static float2 nodeVar326 = (float2)0;

static float2 nodeVar327 = (float2)0;

static float2 nodeVar328 = (float2)0;

static float2 nodeVar329 = (float2)0;

static float nodeVar330 = (float)0;

static float2 nodeVar331 = (float2)0;

static float2 nodeVar332 = (float2)0;

static float2 nodeVar333 = (float2)0;

static float3 nodeVar334 = (float3)0;

static float2 nodeVar335 = (float2)0;

static float2 nodeVar336 = (float2)0;

static float2 nodeVar337 = (float2)0;

static float2 nodeVar338 = (float2)0;

static float2 nodeVar339 = (float2)0;

static float nodeVar340 = (float)0;

static float2 nodeVar341 = (float2)0;

static float2 nodeVar342 = (float2)0;

static float2 nodeVar343 = (float2)0;

static float3 nodeVar344 = (float3)0;

static float4 nodeVar345 = (float4)0;

static float nodeVar346 = (float)0;

static float nodeVar347 = (float)0;

static float nodeVar348 = (float)0;

static float3 nodeVar349 = (float3)0;

static float3 nodeVar350 = (float3)0;

static float3 nodeVar351 = (float3)0;

static float nodeVar352 = (float)0;

static float nodeVar353 = (float)0;

static float nodeVar354 = (float)0;

static float nodeVar355 = (float)0;

static float nodeVar356 = (float)0;

static float nodeVar357 = (float)0;

static float4 nodeVar358 = (float4)0;

static float4 nodeVar359 = (float4)0;

static float nodeVar360 = (float)0;

static float4 nodeVar361 = (float4)0;

static float4 nodeVar362 = (float4)0;

static float4 nodeVar363 = (float4)0;

static float4 nodeVar364 = (float4)0;

static float nodeVar365 = (float)0;

static float4 nodeVar366 = (float4)0;

static float4 nodeVar367 = (float4)0;

static float4 nodeVar368 = (float4)0;

static float4 nodeVar369 = (float4)0;

static float nodeVar370 = (float)0;

static float4 nodeVar371 = (float4)0;

static float4 nodeVar372 = (float4)0;

static float4 nodeVar373 = (float4)0;

static float4 nodeVar374 = (float4)0;

static float nodeVar375 = (float)0;

static float4 nodeVar376 = (float4)0;

static float4 nodeVar377 = (float4)0;

static float4 nodeVar378 = (float4)0;

static float4 nodeVar379 = (float4)0;

static float4 nodeVar380 = (float4)0;

static float3 nodeVar381 = (float3)0;

static float3 nodeVar382 = (float3)0;

static float3 nodeVar383 = (float3)0;

static float nodeVar384 = (float)0;

static float nodeVar385 = (float)0;

static float nodeVar386 = (float)0;

static float nodeVar387 = (float)0;

static float nodeVar388 = (float)0;

static float nodeVar389 = (float)0;

static float4 nodeVar390 = (float4)0;

static float4 nodeVar391 = (float4)0;

static float nodeVar392 = (float)0;

static float2 nodeVar393 = (float2)0;

static float2 nodeVar394 = (float2)0;

static float2 nodeVar395 = (float2)0;

static float2 nodeVar396 = (float2)0;

static float nodeVar397 = (float)0;

static float2 nodeVar398 = (float2)0;

static float2 nodeVar399 = (float2)0;

static float2 nodeVar400 = (float2)0;

static float2 nodeVar401 = (float2)0;

static float nodeVar402 = (float)0;

static float2 nodeVar403 = (float2)0;

static float2 nodeVar404 = (float2)0;

static float2 nodeVar405 = (float2)0;

static float2 nodeVar406 = (float2)0;

static float nodeVar407 = (float)0;

static float2 nodeVar408 = (float2)0;

static float2 nodeVar409 = (float2)0;

static float2 nodeVar410 = (float2)0;

static float2 nodeVar411 = (float2)0;

static float4 nodeVar412 = (float4)0;

static float3 nodeVar413 = (float3)0;

static float3 nodeVar414 = (float3)0;

static float3 nodeVar415 = (float3)0;

static float nodeVar416 = (float)0;

static float nodeVar417 = (float)0;

static float nodeVar418 = (float)0;

static float nodeVar419 = (float)0;

static float nodeVar420 = (float)0;

static float nodeVar421 = (float)0;

static float4 nodeVar422 = (float4)0;

static float4 nodeVar423 = (float4)0;

static float nodeVar424 = (float)0;

static float4 nodeVar425 = (float4)0;

static float4 nodeVar426 = (float4)0;

static float4 nodeVar427 = (float4)0;

static float4 nodeVar428 = (float4)0;

static float nodeVar429 = (float)0;

static float4 nodeVar430 = (float4)0;

static float4 nodeVar431 = (float4)0;

static float4 nodeVar432 = (float4)0;

static float4 nodeVar433 = (float4)0;

static float nodeVar434 = (float)0;

static float4 nodeVar435 = (float4)0;

static float4 nodeVar436 = (float4)0;

static float4 nodeVar437 = (float4)0;

static float4 nodeVar438 = (float4)0;

static float nodeVar439 = (float)0;

static float4 nodeVar440 = (float4)0;

static float4 nodeVar441 = (float4)0;

static float4 nodeVar442 = (float4)0;

static float4 nodeVar443 = (float4)0;

static float4 nodeVar444 = (float4)0;

static float3 nodeVar445 = (float3)0;

static float3 nodeVar446 = (float3)0;

static float3 nodeVar447 = (float3)0;

static float nodeVar448 = (float)0;

static float nodeVar449 = (float)0;

static float nodeVar450 = (float)0;

static float nodeVar451 = (float)0;

static float nodeVar452 = (float)0;

static float nodeVar453 = (float)0;

static float4 nodeVar454 = (float4)0;

static float4 nodeVar455 = (float4)0;

static float nodeVar456 = (float)0;

static float2 nodeVar457 = (float2)0;

static float2 nodeVar458 = (float2)0;

static float2 nodeVar459 = (float2)0;

static float2 nodeVar460 = (float2)0;

static float nodeVar461 = (float)0;

static float2 nodeVar462 = (float2)0;

static float2 nodeVar463 = (float2)0;

static float2 nodeVar464 = (float2)0;

static float2 nodeVar465 = (float2)0;

static float nodeVar466 = (float)0;

static float2 nodeVar467 = (float2)0;

static float2 nodeVar468 = (float2)0;

static float2 nodeVar469 = (float2)0;

static float2 nodeVar470 = (float2)0;

static float nodeVar471 = (float)0;

static float2 nodeVar472 = (float2)0;

static float2 nodeVar473 = (float2)0;

static float2 nodeVar474 = (float2)0;

static float2 nodeVar475 = (float2)0;

static float4 nodeVar476 = (float4)0;

static float nodeVar477 = (float)0;

static float nodeVar478 = (float)0;

static float nodeVar479 = (float)0;

static float nodeVar480 = (float)0;

static float nodeVar481 = (float)0;

static float nodeVar482 = (float)0;

static float nodeVar483 = (float)0;

static float3 nodeVar484 = (float3)0;

static float3 nodeVar485 = (float3)0;

static float4 nodeVar486 = (float4)0;

static float nodeVar487 = (float)0;

static float nodeVar488 = (float)0;

float3 cloudDomeToDirection(float2 q);

float cloudLayerDistance(float h, float mu, float a);

float3 atmoMuTexel(float mu, float r, float n);

float3 atmoBsplineTaps(float c);

float atmoSkyRayleighPhase(float nu, float k);

float atmoCornetteShanks(float nu, float g);

float atmoSkyShadow(float3 dir, float3 light, float depth, float softness);

float atmoMuSUnit(float muS);

float4 atmoBsplineWeights(float f);

float2 atmoTransmittanceUV(float r, float mu);

float atmoShadowChord(float h, float mu, float muL, float dL, float T);

float atmoLitShare(float h, float3 dir, float3 light);


float3 cloudDomeToDirection(float2 q) {
float nodeVar0 = (float)0;
	float nodeVar1 = (float)0;

	nodeVar0 = ( ( q.y * q.y ) * 1.5707963267948966 );
	nodeVar1 = ( ( q.x - 0.5 ) * 6.283185307179586 );

	return float3( ( cos( nodeVar0 ) * cos( nodeVar1 ) ), sin( nodeVar0 ), ( cos( nodeVar0 ) * sin( nodeVar1 ) ) );
}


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


float atmoSkyRayleighPhase(float nu, float k) {
return ( ( ( ( nu * nu ) + 1.0 ) * 0.029841551829730376 ) + ( ( ( k * nu ) + 1.0 ) * 0.039788735772973836 ) );
}


float atmoCornetteShanks(float nu, float g) {
float nodeVar0 = (float)0;

	nodeVar0 = ( g * g );

	return ( ( ( ( 1.0 - nodeVar0 ) * ( ( nu * nu ) + 1.0 ) ) * 0.1193662073189215 ) / ( ( nodeVar0 + 2.0 ) * pow( max( ( ( nodeVar0 + 1.0 ) - ( ( g * nu ) * 2.0 ) ), 0.0001 ), 1.5 ) ) );
}


float atmoSkyShadow(float3 dir, float3 light, float depth, float softness) {
float3 nodeVar0 = (float3)0;

	nodeVar0 = ( float3( 0.0, 1.0, 0.0 ) - ( light * float3( light.y ) ) );

	return ( 1.0 - ( ( depth * max( ( - dot( dir, light ) ), 0.0 ) ) * exp( ( - ( max( dot( dir, ( nodeVar0 / float3( max( length( nodeVar0 ), 0.000001 ) ) ) ), 0.0 ) / softness ) ) ) ) );
}


float atmoMuSUnit(float muS) {
return clamp( ( ( 1.0 - exp( ( ( muS * -3.0 ) - 0.9270509831248421 ) ) ) / 0.980298312423489 ), 0.0, 1.0 );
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

	
	


	
	if (( instanceIndex >= object.nodeUniform92 )) { return; }

	let nodeConst0 = ( ( ( instanceIndex % 256u ) * 4u ) + uint( object.nodeUniform0.x ) );
	let nodeConst1 = ( ( ( instanceIndex / 256u ) * 8u ) + uint( object.nodeUniform0.y ) );
	nodeVar0 = cloudDomeToDirection( float2( ( ( float( nodeConst0 ) + 0.5 ) / 1024.0 ), ( ( float( nodeConst1 ) + 0.5 ) / 256.0 ) ) );
	nodeVar1 = cloudLayerDistance( object.nodeUniform1, nodeVar0.y, object.nodeUniform2 );
	// The legacy normalized authoring value now controls distance, not opacity.
	let cloudLimit = min(200000.0, lerp(250000.0, 45000.0, clamp(object.nodeUniform4, 0.0, 1.0)));
	let cloudShellExit = cloudLayerDistance(object.nodeUniform1, nodeVar0.y, object.nodeUniform2 + object.nodeUniform3);
	nodeVar2 = min(cloudShellExit, cloudLimit);


	nodeVar3 = float3( 0.0, 0.0, 0.0 );
	nodeVar4 = float3( 0.0, 0.0, 0.0 );
	nodeVar5 = 0.0;
	nodeVar6 = 0.0;
	nodeVar7 = 0.0;
	nodeVar8 = 0.0;
	nodeVar9 = 0.0;
	nodeVar10 = 1.0;
	nodeVar11 = 0.0;

	if (( ( object.nodeUniform5 < 0.32 ) )) {

		nodeVar12 = ( object.nodeUniform5 * 1.53125 );

	} else {


		if (( ( object.nodeUniform5 < 0.8 ) )) {

			nodeVar13 = ( ( ( object.nodeUniform5 - 0.32 ) * 0.3541666666666667 ) + 0.49 );

		} else {

			nodeVar13 = ( ( ( object.nodeUniform5 - 0.8 ) * 1.7 ) + 0.66 );

		}

		nodeVar12 = nodeVar13;

	}

	nodeVar14 = nodeVar12;

	if (( ( ( ( nodeVar0.y > -0.001 ) && ( nodeVar2 > nodeVar1 ) ) && ( nodeVar14 > 0.0 ) ) )) {

		nodeVar15 = dot( nodeVar0, object.nodeUniform6 );
		nodeVar16 = ( ( float3( ( 0.3599999999999999 / ( pow( max( ( 1.6400000000000001 - ( nodeVar15 * 1.6 ) ), 0.001 ), 1.5 ) * 12.566370614359172 ) ), ( 0.84 / ( pow( max( ( 1.1600000000000001 - ( nodeVar15 * 0.8 ) ), 0.001 ), 1.5 ) * 12.566370614359172 ) ), ( 0.96 / ( pow( max( ( 1.04 - ( nodeVar15 * 0.4 ) ), 0.001 ), 1.5 ) * 12.566370614359172 ) ) ) * float3( 0.8 ) ) + ( float3( ( 0.96 / ( pow( max( ( 1.04 - ( nodeVar15 * -0.4 ) ), 0.001 ), 1.5 ) * 12.566370614359172 ) ), ( 0.99 / ( pow( max( ( 1.01 - ( nodeVar15 * -0.2 ) ), 0.001 ), 1.5 ) * 12.566370614359172 ) ), ( 0.9975 / ( pow( max( ( 1.0025 - ( nodeVar15 * -0.1 ) ), 0.001 ), 1.5 ) * 12.566370614359172 ) ) ) * float3( 0.2 ) ) );
		nodeVar17 = ( ( 1.0 - smoothstep( 0.2, 0.95, nodeVar15 ) ) * 0.7 );
		nodeVar18 = clamp( ( object.nodeUniform7 + ( ( 0.0 - 0.5 ) * object.nodeUniform8 ) ), 0.0, 1.0 );
		nodeVar19 = clamp( ( object.nodeUniform7 + ( ( 1.0 - 0.5 ) * object.nodeUniform8 ) ), 0.0, 1.0 );
		nodeVar20 = max( lerp( 0.2, 0.095, nodeVar18 ), lerp( 0.2, 0.095, nodeVar19 ) );
		nodeVar21 = min( lerp( 0.0, 0.54, nodeVar18 ), lerp( 0.0, 0.54, nodeVar19 ) );
		nodeVar22 = ( object.nodeUniform9 * 0.021111111111111112 );
		nodeVar23 = smoothstep( 0.4, 0.8, object.nodeUniform5 );
		let nodeConst2 = frac( ( sin( dot( float2( float( nodeConst0 ), float( nodeConst1 ) ), float2( 12.9898, 78.233 ) ) ) * 43758.5453 ) );
		nodeVar24 = ( nodeVar1 + ( nodeConst2 * 25.0 ) );
		nodeVar25 = 1;
		nodeVar26 = 0;
		nodeVar27 = 0.0;
		nodeVar28 = -1.0;
		nodeVar29 = -1.0;
		nodeVar30 = -1.0;
		nodeVar31 = 1.0;
		nodeVar32 = -250000.0;
		nodeVar33 = -1.0;
		nodeVar34 = -1;
		nodeVar35 = 0.0;
		nodeVar36 = 0.0;

		for ( int i = 0; i < 128; i ++ ) {


			if (( ( ( nodeVar24 >= nodeVar2 ) || ( nodeVar10 < 0.003 ) ) )) {

				break;
				

			}


			if (( ( nodeVar25 == 1 ) )) {


				if (( ( ( nodeVar24 >= nodeVar30 ) || ( nodeVar24 < nodeVar29 ) ) )) {

					nodeVar37 = ( ( ( ( ( nodeVar0.xz * float2( nodeVar24 ) ) + object.nodeUniform10 ) + object.nodeUniform11 ) / float2( 28672.0 ) ) * float2( 64.0 ) );
					nodeVar38 = textureLoad( nodeUniform12, int2( ( mul(float3( float2( ( ( ( int2( floor( nodeVar37 ) ) % int2( int( 64.0 ) ) ) + int2( int( 64.0 ) ) ) % int2( int( 64.0 ) ) ) ), 1.0 ), object.nodeUniform13) ).xy ), uint( 0u ) );
					nodeVar31 = nodeVar38.x;
					nodeVar39 = frac( nodeVar37 );
					nodeVar29 = nodeVar24;

					if (( ( nodeVar0.x >= 0.0 ) )) {

						nodeVar40 = ( 1.0 - nodeVar39.x );

					} else {

						nodeVar40 = nodeVar39.x;

					}


					if (( ( nodeVar0.z >= 0.0 ) )) {

						nodeVar41 = ( 1.0 - nodeVar39.y );

					} else {

						nodeVar41 = nodeVar39.y;

					}

					let nodeConst3 = ( float2( nodeVar40, nodeVar41 ) / max( ( abs( nodeVar0.xz ) * float2( 0.002232142857142857 ) ), float2( 1e-7, 1e-7 ) ) );
					nodeVar30 = min( nodeVar2, ( nodeVar24 + max( min( nodeConst3.x, nodeConst3.y ), 0.05 ) ) );
					

				}

				let nodeConst4 = ( nodeVar14 + ( smoothstep( 20000.0, 65000.0, nodeVar30 ) * 0.12 ) );
				nodeVar42 = ( ( ( nodeVar31 + nodeConst4 ) - 1.0 ) + ( nodeConst4 * 0.9246 ) );
				let nodeConst5 = clamp( ( ( ( - nodeVar0.y ) * 6360000.0 ) / max( dot( nodeVar0.xz, nodeVar0.xz ), 0.000001 ) ), nodeVar24, nodeVar30 );

				if (( ( ( max( lerp( ( ( smoothstep( 0.0, 0.15, nodeVar42 ) * ( ( smoothstep( 0.45, 0.95, nodeVar42 ) * 0.92 ) + 0.07999999999999996 ) ) * 0.6 ), nodeVar42, nodeVar18 ), lerp( ( ( smoothstep( 0.0, 0.15, nodeVar42 ) * ( ( smoothstep( 0.45, 0.95, nodeVar42 ) * 0.92 ) + 0.07999999999999996 ) ) * 0.6 ), nodeVar42, nodeVar19 ) ) < ( ( ( ( ( object.nodeUniform1 + ( nodeVar0.y * nodeConst5 ) ) + ( ( ( dot( nodeVar0.xz, nodeVar0.xz ) * nodeConst5 ) * nodeConst5 ) / 12720000.0 ) ) - object.nodeUniform2 ) / object.nodeUniform3 ) - nodeVar20 ) ) || ( nodeVar31 <= ( ( ( 1.0 - smoothstep( 0.0, 0.13, max( ( ( ( ( object.nodeUniform1 + ( nodeVar0.y * nodeVar24 ) ) + ( ( ( dot( nodeVar0.xz, nodeVar0.xz ) * nodeVar24 ) * nodeVar24 ) / 12720000.0 ) ) - object.nodeUniform2 ) / object.nodeUniform3 ), ( ( ( ( object.nodeUniform1 + ( nodeVar0.y * nodeVar30 ) ) + ( ( ( dot( nodeVar0.xz, nodeVar0.xz ) * nodeVar30 ) * nodeVar30 ) / 12720000.0 ) ) - object.nodeUniform2 ) / object.nodeUniform3 ) ) ) ) * nodeVar21 ) - 0.1 ) ) ) )) {

					nodeVar24 = ( nodeVar30 + ( ( max( 25.0, ( ( nodeVar30 * 0.006135923151542565 ) * 1.5 ) ) * nodeConst2 ) + 0.05 ) );
					continue;
					

				}

				

			}

			nodeVar43 = max( 25.0, ( ( nodeVar24 * 0.006135923151542565 ) * 1.5 ) );
			nodeVar44 = float3( ( nodeVar0.x * nodeVar24 ), ( object.nodeUniform1 + ( nodeVar0.y * nodeVar24 ) ), ( nodeVar0.z * nodeVar24 ) );
			nodeVar45 = ( nodeVar14 + ( smoothstep( 20000.0, 65000.0, nodeVar24 ) * 0.12 ) );
			let nodeConst6 = ( nodeVar24 * 0.006135923151542565 );
			nodeVar46 = float2( max( log2( max( ( nodeConst6 * 0.008928571428571428 ), 1.0 ) ), 0.0 ), max( log2( max( ( nodeConst6 * 0.07142857142857142 ), 1.0 ) ), 0.0 ) );
			nodeVar47 = ( ( ( nodeVar44.y + ( dot( nodeVar44.xz, nodeVar44.xz ) / 12720000.0 ) ) - object.nodeUniform2 ) / object.nodeUniform3 );
			nodeVar48 = 0.0;
			nodeVar49 = 0.0;
			nodeVar50 = 0.0;
			nodeVar51 = 0.0;
			nodeVar52 = 0.095;
			nodeVar53 = float3( 0.0, 0.0, 0.0 );

			if (( ( ( ( nodeVar47 > -0.1 ) && ( nodeVar47 < 1.3 ) ) && ( nodeVar45 > 0.0 ) ) )) {

				nodeVar54 = textureSampleLevel( nodeUniform14, nodeUniform14_sampler, ( ( ( nodeVar44.xz + object.nodeUniform10 ) + object.nodeUniform11 ) / float2( 28672.0 ) ), 0.0 );
				nodeVar55 = nodeVar54.xy;
				nodeVar51 = clamp( ( object.nodeUniform7 + ( ( nodeVar55.y - 0.5 ) * object.nodeUniform8 ) ), 0.0, 1.0 );
				nodeVar52 = lerp( 0.2, 0.095, nodeVar51 );
				nodeVar56 = ( ( 1.0 - smoothstep( 0.0, 0.13, nodeVar47 ) ) * lerp( 0.0, 0.54, nodeVar51 ) );
				nodeVar50 = smoothstep( ( nodeVar56 - 0.1 ), nodeVar56, nodeVar55.x );
				let nodeConst7 = ( ( ( nodeVar55.x + nodeVar45 ) - 1.0 ) + ( nodeVar45 * 0.9246 ) );

				if (( ( ( lerp( ( ( smoothstep( 0.0, 0.15, nodeConst7 ) * ( ( smoothstep( 0.45, 0.95, nodeConst7 ) * 0.92 ) + 0.07999999999999996 ) ) * 0.6 ), nodeConst7, nodeVar51 ) >= ( nodeVar47 - nodeVar52 ) ) && ( nodeVar50 > 0.0 ) ) )) {

					let nodeConst8 = ( ( nodeVar44.xz + object.nodeUniform10 ) + object.nodeUniform11 );
					let nodeConst9 = ( object.nodeUniform15 * float2( ( max( nodeVar47, 0.0 ) * 1750.0 ) ) );
					nodeVar53 = float3( ( nodeConst8.x - nodeConst9.x ), ( ( nodeVar47 * object.nodeUniform3 ) - object.nodeUniform16 ), ( nodeConst8.y - nodeConst9.y ) );
					nodeVar57 = textureSampleLevel( nodeUniform17, nodeUniform17_sampler, ( nodeVar53 / float3( 7168.0 ) ), nodeVar46.x );
					let nodeConst10 = ( ( ( nodeVar55.x + nodeVar45 ) - 1.0 ) + ( ( dot( nodeVar57.xyz, float3( 0.7, 0.41, 0.23 ) ) * 0.69 ) * nodeVar45 ) );
					nodeVar49 = lerp( ( ( smoothstep( 0.0, 0.15, nodeConst10 ) * ( ( smoothstep( 0.45, 0.95, nodeConst10 ) * 0.92 ) + 0.07999999999999996 ) ) * 0.6 ), nodeConst10, nodeVar51 );
					nodeVar48 = ( ( smoothstep( ( - nodeVar52 ), nodeVar52, ( nodeVar49 - nodeVar47 ) ) * smoothstep( ( - nodeVar52 ), nodeVar52, nodeVar47 ) ) * nodeVar50 );
					

				}

				

			}

			nodeVar58 = 0.0;

			if (( ( nodeVar48 > 0.0 ) )) {

				nodeVar59 = lerp( lerp( 0.6, 0.24, nodeVar51 ), lerp( 1.0, 2.15, nodeVar51 ), clamp( ( nodeVar47 / max( nodeVar49, 0.001 ) ), 0.0, 1.0 ) );
				nodeVar58 = nodeVar48;

				if (( ( min( ( nodeVar49 - nodeVar47 ), nodeVar47 ) < ( ( ( nodeVar59 * nodeVar45 ) * 0.173 ) + nodeVar52 ) ) )) {

					nodeVar60 = textureSampleLevel( nodeUniform17, nodeUniform17_sampler, ( nodeVar53 / float3( 896.0 ) ), nodeVar46.y );
					nodeVar61 = ( ( dot( nodeVar60.xyz, float3( 0.113, 0.04, 0.02 ) ) * nodeVar59 ) * nodeVar45 );
					nodeVar58 = ( ( smoothstep( ( - nodeVar52 ), nodeVar52, ( ( nodeVar49 - nodeVar61 ) - nodeVar47 ) ) * smoothstep( ( - nodeVar52 ), nodeVar52, ( nodeVar47 - nodeVar61 ) ) ) * nodeVar50 );
					

				}

				

			}

			nodeVar62 = nodeVar58;

			if (( ( nodeVar25 == 1 ) )) {


				if (( ( nodeVar62 > 0.0 ) )) {

					nodeVar28 = nodeVar24;
					nodeVar24 = min( ( max( nodeVar1, ( nodeVar24 - ( nodeVar43 * 4.0 ) ) ) + nodeVar43 ), nodeVar28 );
					nodeVar25 = 0;
					nodeVar26 = 0;
					

				} else {

					nodeVar24 = ( nodeVar24 + ( nodeVar43 * 4.0 ) );
					

				}

				continue;
				

			}


			if (( ( nodeVar62 <= 0.0 ) )) {

				nodeVar32 = -250000.0;
				nodeVar26 = ( nodeVar26 + 1 );

				if (( ( nodeVar24 < nodeVar28 ) )) {

					nodeVar24 = min( ( nodeVar24 + nodeVar43 ), nodeVar28 );
					

				} else {


					if (( ( nodeVar26 >= 4 ) )) {

						nodeVar25 = 1;
						

					}


					if (( ( nodeVar25 == 1 ) )) {

						nodeVar63 = ( nodeVar43 * 4.0 );

					} else {

						nodeVar63 = nodeVar43;

					}

					nodeVar24 = ( nodeVar24 + nodeVar63 );
					

				}

				continue;
				

			}

			nodeVar26 = 0;
			nodeVar28 = -1.0;
			nodeVar64 = ( ( nodeVar62 * nodeVar22 ) * ( exp2(-max(nodeVar24 - 25000.0, 0.0) / 10000.0) * (1.0 - smoothstep(cloudLimit - 20000.0, cloudLimit, nodeVar24)) ) );
			nodeVar65 = min( lerp( clamp( ( 0.5 / max( nodeVar64, 0.000001 ) ), ( nodeVar43 * 0.15 ), nodeVar43 ), ( nodeVar43 * 3.0 ), smoothstep( 1.0, 3.0, nodeVar27 ) ), ( nodeVar2 - nodeVar24 ) );
			nodeVar66 = clamp( nodeVar47, 0.0, 1.0 );
			nodeVar67 = exp( ( - ( nodeVar64 * nodeVar65 ) ) );
			nodeVar68 = ( ( 1.0 - nodeVar10 ) >= 0.5 );

			if (( nodeVar68 )) {

				nodeVar69 = 1;

			} else {

				nodeVar69 = 0;

			}


			if (( ( ( ( abs( ( nodeVar24 - nodeVar32 ) ) >= min( ( nodeVar43 * 3.0 ), 26.88 ) ) || ( abs( ( nodeVar62 - nodeVar33 ) ) > 0.08 ) ) || ( nodeVar69 != nodeVar34 ) ) )) {

				nodeVar70 = 0.0;

				if (( ( nodeVar70 < 32.0 ) )) {

					let nodeConst11 = ( nodeVar44 + object.nodeUniform18.xyz );
					nodeVar71 = ( ( ( nodeConst11.y + ( dot( nodeConst11.xz, nodeConst11.xz ) / 12720000.0 ) ) - object.nodeUniform2 ) / object.nodeUniform3 );
					nodeVar72 = 0.0;
					nodeVar73 = 0.0;
					nodeVar74 = 0.0;
					nodeVar75 = 0.0;
					nodeVar76 = 0.095;
					nodeVar77 = float3( 0.0, 0.0, 0.0 );

					if (( ( ( ( nodeVar71 > -0.1 ) && ( nodeVar71 < 1.3 ) ) && ( nodeVar45 > 0.0 ) ) )) {

						nodeVar78 = textureSampleLevel( nodeUniform14, nodeUniform14_sampler, ( ( ( nodeConst11.xz + object.nodeUniform10 ) + object.nodeUniform11 ) / float2( 28672.0 ) ), 0.0 );
						nodeVar79 = nodeVar78.xy;
						nodeVar75 = clamp( ( object.nodeUniform7 + ( ( nodeVar79.y - 0.5 ) * object.nodeUniform8 ) ), 0.0, 1.0 );
						nodeVar76 = lerp( 0.2, 0.095, nodeVar75 );
						nodeVar80 = ( ( 1.0 - smoothstep( 0.0, 0.13, nodeVar71 ) ) * lerp( 0.0, 0.54, nodeVar75 ) );
						nodeVar74 = smoothstep( ( nodeVar80 - 0.1 ), nodeVar80, nodeVar79.x );
						let nodeConst12 = ( ( ( nodeVar79.x + nodeVar45 ) - 1.0 ) + ( nodeVar45 * 0.9246 ) );

						if (( ( ( lerp( ( ( smoothstep( 0.0, 0.15, nodeConst12 ) * ( ( smoothstep( 0.45, 0.95, nodeConst12 ) * 0.92 ) + 0.07999999999999996 ) ) * 0.6 ), nodeConst12, nodeVar75 ) >= ( nodeVar71 - nodeVar76 ) ) && ( nodeVar74 > 0.0 ) ) )) {

							let nodeConst13 = ( ( nodeConst11.xz + object.nodeUniform10 ) + object.nodeUniform11 );
							let nodeConst14 = ( object.nodeUniform15 * float2( ( max( nodeVar71, 0.0 ) * 1750.0 ) ) );
							nodeVar77 = float3( ( nodeConst13.x - nodeConst14.x ), ( ( nodeVar71 * object.nodeUniform3 ) - object.nodeUniform16 ), ( nodeConst13.y - nodeConst14.y ) );
							let nodeConst15 = max( nodeVar46, object.nodeUniform19 );
							nodeVar81 = textureSampleLevel( nodeUniform17, nodeUniform17_sampler, ( nodeVar77 / float3( 7168.0 ) ), nodeConst15.x );
							let nodeConst16 = ( ( ( nodeVar79.x + nodeVar45 ) - 1.0 ) + ( ( dot( nodeVar81.xyz, float3( 0.7, 0.41, 0.23 ) ) * 0.69 ) * nodeVar45 ) );
							nodeVar73 = lerp( ( ( smoothstep( 0.0, 0.15, nodeConst16 ) * ( ( smoothstep( 0.45, 0.95, nodeConst16 ) * 0.92 ) + 0.07999999999999996 ) ) * 0.6 ), nodeConst16, nodeVar75 );
							nodeVar72 = ( ( smoothstep( ( - nodeVar76 ), nodeVar76, ( nodeVar73 - nodeVar71 ) ) * smoothstep( ( - nodeVar76 ), nodeVar76, nodeVar71 ) ) * nodeVar74 );
							

						}

						

					}

					nodeVar82 = nodeVar72;

					if (( ( ! nodeVar68 ) )) {

						nodeVar83 = 0.0;

						if (( ( nodeVar72 > 0.0 ) )) {

							nodeVar84 = lerp( lerp( 0.6, 0.24, nodeVar75 ), lerp( 1.0, 2.15, nodeVar75 ), clamp( ( nodeVar71 / max( nodeVar73, 0.001 ) ), 0.0, 1.0 ) );
							nodeVar83 = nodeVar72;

							if (( ( min( ( nodeVar73 - nodeVar71 ), nodeVar71 ) < ( ( ( nodeVar84 * nodeVar45 ) * 0.173 ) + nodeVar76 ) ) )) {

								let nodeConst15 = max( nodeVar46, object.nodeUniform19 );
								nodeVar85 = textureSampleLevel( nodeUniform17, nodeUniform17_sampler, ( nodeVar77 / float3( 896.0 ) ), nodeConst15.y );
								nodeVar86 = ( ( dot( nodeVar85.xyz, float3( 0.113, 0.04, 0.02 ) ) * nodeVar84 ) * nodeVar45 );
								nodeVar83 = ( ( smoothstep( ( - nodeVar76 ), nodeVar76, ( ( nodeVar73 - nodeVar86 ) - nodeVar71 ) ) * smoothstep( ( - nodeVar76 ), nodeVar76, ( nodeVar71 - nodeVar86 ) ) ) * nodeVar74 );
								

							}

							

						}

						nodeVar82 = nodeVar83;
						

					}

					nodeVar70 = ( nodeVar70 + ( ( nodeVar82 * object.nodeUniform18.w ) * nodeVar22 ) );
					

				}


				if (( ( nodeVar70 < 32.0 ) )) {

					let nodeConst17 = ( nodeVar44 + object.nodeUniform20.xyz );
					nodeVar87 = ( ( ( nodeConst17.y + ( dot( nodeConst17.xz, nodeConst17.xz ) / 12720000.0 ) ) - object.nodeUniform2 ) / object.nodeUniform3 );
					nodeVar88 = 0.0;
					nodeVar89 = 0.0;
					nodeVar90 = 0.0;
					nodeVar91 = 0.0;
					nodeVar92 = 0.095;
					nodeVar93 = float3( 0.0, 0.0, 0.0 );

					if (( ( ( ( nodeVar87 > -0.1 ) && ( nodeVar87 < 1.3 ) ) && ( nodeVar45 > 0.0 ) ) )) {

						nodeVar94 = textureSampleLevel( nodeUniform14, nodeUniform14_sampler, ( ( ( nodeConst17.xz + object.nodeUniform10 ) + object.nodeUniform11 ) / float2( 28672.0 ) ), 0.0 );
						nodeVar95 = nodeVar94.xy;
						nodeVar91 = clamp( ( object.nodeUniform7 + ( ( nodeVar95.y - 0.5 ) * object.nodeUniform8 ) ), 0.0, 1.0 );
						nodeVar92 = lerp( 0.2, 0.095, nodeVar91 );
						nodeVar96 = ( ( 1.0 - smoothstep( 0.0, 0.13, nodeVar87 ) ) * lerp( 0.0, 0.54, nodeVar91 ) );
						nodeVar90 = smoothstep( ( nodeVar96 - 0.1 ), nodeVar96, nodeVar95.x );
						let nodeConst18 = ( ( ( nodeVar95.x + nodeVar45 ) - 1.0 ) + ( nodeVar45 * 0.9246 ) );

						if (( ( ( lerp( ( ( smoothstep( 0.0, 0.15, nodeConst18 ) * ( ( smoothstep( 0.45, 0.95, nodeConst18 ) * 0.92 ) + 0.07999999999999996 ) ) * 0.6 ), nodeConst18, nodeVar91 ) >= ( nodeVar87 - nodeVar92 ) ) && ( nodeVar90 > 0.0 ) ) )) {

							let nodeConst19 = ( ( nodeConst17.xz + object.nodeUniform10 ) + object.nodeUniform11 );
							let nodeConst20 = ( object.nodeUniform15 * float2( ( max( nodeVar87, 0.0 ) * 1750.0 ) ) );
							nodeVar93 = float3( ( nodeConst19.x - nodeConst20.x ), ( ( nodeVar87 * object.nodeUniform3 ) - object.nodeUniform16 ), ( nodeConst19.y - nodeConst20.y ) );
							let nodeConst21 = max( nodeVar46, object.nodeUniform21 );
							nodeVar97 = textureSampleLevel( nodeUniform17, nodeUniform17_sampler, ( nodeVar93 / float3( 7168.0 ) ), nodeConst21.x );
							let nodeConst22 = ( ( ( nodeVar95.x + nodeVar45 ) - 1.0 ) + ( ( dot( nodeVar97.xyz, float3( 0.7, 0.41, 0.23 ) ) * 0.69 ) * nodeVar45 ) );
							nodeVar89 = lerp( ( ( smoothstep( 0.0, 0.15, nodeConst22 ) * ( ( smoothstep( 0.45, 0.95, nodeConst22 ) * 0.92 ) + 0.07999999999999996 ) ) * 0.6 ), nodeConst22, nodeVar91 );
							nodeVar88 = ( ( smoothstep( ( - nodeVar92 ), nodeVar92, ( nodeVar89 - nodeVar87 ) ) * smoothstep( ( - nodeVar92 ), nodeVar92, nodeVar87 ) ) * nodeVar90 );
							

						}

						

					}

					nodeVar98 = nodeVar88;

					if (( ( ! nodeVar68 ) )) {

						nodeVar99 = 0.0;

						if (( ( nodeVar88 > 0.0 ) )) {

							nodeVar100 = lerp( lerp( 0.6, 0.24, nodeVar91 ), lerp( 1.0, 2.15, nodeVar91 ), clamp( ( nodeVar87 / max( nodeVar89, 0.001 ) ), 0.0, 1.0 ) );
							nodeVar99 = nodeVar88;

							if (( ( min( ( nodeVar89 - nodeVar87 ), nodeVar87 ) < ( ( ( nodeVar100 * nodeVar45 ) * 0.173 ) + nodeVar92 ) ) )) {

								let nodeConst21 = max( nodeVar46, object.nodeUniform21 );
								nodeVar101 = textureSampleLevel( nodeUniform17, nodeUniform17_sampler, ( nodeVar93 / float3( 896.0 ) ), nodeConst21.y );
								nodeVar102 = ( ( dot( nodeVar101.xyz, float3( 0.113, 0.04, 0.02 ) ) * nodeVar100 ) * nodeVar45 );
								nodeVar99 = ( ( smoothstep( ( - nodeVar92 ), nodeVar92, ( ( nodeVar89 - nodeVar102 ) - nodeVar87 ) ) * smoothstep( ( - nodeVar92 ), nodeVar92, ( nodeVar87 - nodeVar102 ) ) ) * nodeVar90 );
								

							}

							

						}

						nodeVar98 = nodeVar99;
						

					}

					nodeVar70 = ( nodeVar70 + ( ( nodeVar98 * object.nodeUniform20.w ) * nodeVar22 ) );
					

				}


				if (( ( nodeVar70 < 32.0 ) )) {

					let nodeConst23 = ( nodeVar44 + object.nodeUniform22.xyz );
					nodeVar103 = ( ( ( nodeConst23.y + ( dot( nodeConst23.xz, nodeConst23.xz ) / 12720000.0 ) ) - object.nodeUniform2 ) / object.nodeUniform3 );
					nodeVar104 = 0.0;
					nodeVar105 = 0.0;
					nodeVar106 = 0.0;
					nodeVar107 = 0.0;
					nodeVar108 = 0.095;
					nodeVar109 = float3( 0.0, 0.0, 0.0 );

					if (( ( ( ( nodeVar103 > -0.1 ) && ( nodeVar103 < 1.3 ) ) && ( nodeVar45 > 0.0 ) ) )) {

						nodeVar110 = textureSampleLevel( nodeUniform14, nodeUniform14_sampler, ( ( ( nodeConst23.xz + object.nodeUniform10 ) + object.nodeUniform11 ) / float2( 28672.0 ) ), 0.0 );
						nodeVar111 = nodeVar110.xy;
						nodeVar107 = clamp( ( object.nodeUniform7 + ( ( nodeVar111.y - 0.5 ) * object.nodeUniform8 ) ), 0.0, 1.0 );
						nodeVar108 = lerp( 0.2, 0.095, nodeVar107 );
						nodeVar112 = ( ( 1.0 - smoothstep( 0.0, 0.13, nodeVar103 ) ) * lerp( 0.0, 0.54, nodeVar107 ) );
						nodeVar106 = smoothstep( ( nodeVar112 - 0.1 ), nodeVar112, nodeVar111.x );
						let nodeConst24 = ( ( ( nodeVar111.x + nodeVar45 ) - 1.0 ) + ( nodeVar45 * 0.9246 ) );

						if (( ( ( lerp( ( ( smoothstep( 0.0, 0.15, nodeConst24 ) * ( ( smoothstep( 0.45, 0.95, nodeConst24 ) * 0.92 ) + 0.07999999999999996 ) ) * 0.6 ), nodeConst24, nodeVar107 ) >= ( nodeVar103 - nodeVar108 ) ) && ( nodeVar106 > 0.0 ) ) )) {

							let nodeConst25 = ( ( nodeConst23.xz + object.nodeUniform10 ) + object.nodeUniform11 );
							let nodeConst26 = ( object.nodeUniform15 * float2( ( max( nodeVar103, 0.0 ) * 1750.0 ) ) );
							nodeVar109 = float3( ( nodeConst25.x - nodeConst26.x ), ( ( nodeVar103 * object.nodeUniform3 ) - object.nodeUniform16 ), ( nodeConst25.y - nodeConst26.y ) );
							let nodeConst27 = max( nodeVar46, object.nodeUniform23 );
							nodeVar113 = textureSampleLevel( nodeUniform17, nodeUniform17_sampler, ( nodeVar109 / float3( 7168.0 ) ), nodeConst27.x );
							let nodeConst28 = ( ( ( nodeVar111.x + nodeVar45 ) - 1.0 ) + ( ( dot( nodeVar113.xyz, float3( 0.7, 0.41, 0.23 ) ) * 0.69 ) * nodeVar45 ) );
							nodeVar105 = lerp( ( ( smoothstep( 0.0, 0.15, nodeConst28 ) * ( ( smoothstep( 0.45, 0.95, nodeConst28 ) * 0.92 ) + 0.07999999999999996 ) ) * 0.6 ), nodeConst28, nodeVar107 );
							nodeVar104 = ( ( smoothstep( ( - nodeVar108 ), nodeVar108, ( nodeVar105 - nodeVar103 ) ) * smoothstep( ( - nodeVar108 ), nodeVar108, nodeVar103 ) ) * nodeVar106 );
							

						}

						

					}

					nodeVar114 = nodeVar104;

					if (( ( ! nodeVar68 ) )) {

						nodeVar115 = 0.0;

						if (( ( nodeVar104 > 0.0 ) )) {

							nodeVar116 = lerp( lerp( 0.6, 0.24, nodeVar107 ), lerp( 1.0, 2.15, nodeVar107 ), clamp( ( nodeVar103 / max( nodeVar105, 0.001 ) ), 0.0, 1.0 ) );
							nodeVar115 = nodeVar104;

							if (( ( min( ( nodeVar105 - nodeVar103 ), nodeVar103 ) < ( ( ( nodeVar116 * nodeVar45 ) * 0.173 ) + nodeVar108 ) ) )) {

								let nodeConst27 = max( nodeVar46, object.nodeUniform23 );
								nodeVar117 = textureSampleLevel( nodeUniform17, nodeUniform17_sampler, ( nodeVar109 / float3( 896.0 ) ), nodeConst27.y );
								nodeVar118 = ( ( dot( nodeVar117.xyz, float3( 0.113, 0.04, 0.02 ) ) * nodeVar116 ) * nodeVar45 );
								nodeVar115 = ( ( smoothstep( ( - nodeVar108 ), nodeVar108, ( ( nodeVar105 - nodeVar118 ) - nodeVar103 ) ) * smoothstep( ( - nodeVar108 ), nodeVar108, ( nodeVar103 - nodeVar118 ) ) ) * nodeVar106 );
								

							}

							

						}

						nodeVar114 = nodeVar115;
						

					}

					nodeVar70 = ( nodeVar70 + ( ( nodeVar114 * object.nodeUniform22.w ) * nodeVar22 ) );
					

				}


				if (( ( nodeVar70 < 32.0 ) )) {

					let nodeConst29 = ( nodeVar44 + object.nodeUniform24.xyz );
					nodeVar119 = ( ( ( nodeConst29.y + ( dot( nodeConst29.xz, nodeConst29.xz ) / 12720000.0 ) ) - object.nodeUniform2 ) / object.nodeUniform3 );
					nodeVar120 = 0.0;
					nodeVar121 = 0.0;
					nodeVar122 = 0.0;
					nodeVar123 = 0.0;
					nodeVar124 = 0.095;
					nodeVar125 = float3( 0.0, 0.0, 0.0 );

					if (( ( ( ( nodeVar119 > -0.1 ) && ( nodeVar119 < 1.3 ) ) && ( nodeVar45 > 0.0 ) ) )) {

						nodeVar126 = textureSampleLevel( nodeUniform14, nodeUniform14_sampler, ( ( ( nodeConst29.xz + object.nodeUniform10 ) + object.nodeUniform11 ) / float2( 28672.0 ) ), 0.0 );
						nodeVar127 = nodeVar126.xy;
						nodeVar123 = clamp( ( object.nodeUniform7 + ( ( nodeVar127.y - 0.5 ) * object.nodeUniform8 ) ), 0.0, 1.0 );
						nodeVar124 = lerp( 0.2, 0.095, nodeVar123 );
						nodeVar128 = ( ( 1.0 - smoothstep( 0.0, 0.13, nodeVar119 ) ) * lerp( 0.0, 0.54, nodeVar123 ) );
						nodeVar122 = smoothstep( ( nodeVar128 - 0.1 ), nodeVar128, nodeVar127.x );
						let nodeConst30 = ( ( ( nodeVar127.x + nodeVar45 ) - 1.0 ) + ( nodeVar45 * 0.9246 ) );

						if (( ( ( lerp( ( ( smoothstep( 0.0, 0.15, nodeConst30 ) * ( ( smoothstep( 0.45, 0.95, nodeConst30 ) * 0.92 ) + 0.07999999999999996 ) ) * 0.6 ), nodeConst30, nodeVar123 ) >= ( nodeVar119 - nodeVar124 ) ) && ( nodeVar122 > 0.0 ) ) )) {

							let nodeConst31 = ( ( nodeConst29.xz + object.nodeUniform10 ) + object.nodeUniform11 );
							let nodeConst32 = ( object.nodeUniform15 * float2( ( max( nodeVar119, 0.0 ) * 1750.0 ) ) );
							nodeVar125 = float3( ( nodeConst31.x - nodeConst32.x ), ( ( nodeVar119 * object.nodeUniform3 ) - object.nodeUniform16 ), ( nodeConst31.y - nodeConst32.y ) );
							let nodeConst33 = max( nodeVar46, object.nodeUniform25 );
							nodeVar129 = textureSampleLevel( nodeUniform17, nodeUniform17_sampler, ( nodeVar125 / float3( 7168.0 ) ), nodeConst33.x );
							let nodeConst34 = ( ( ( nodeVar127.x + nodeVar45 ) - 1.0 ) + ( ( dot( nodeVar129.xyz, float3( 0.7, 0.41, 0.23 ) ) * 0.69 ) * nodeVar45 ) );
							nodeVar121 = lerp( ( ( smoothstep( 0.0, 0.15, nodeConst34 ) * ( ( smoothstep( 0.45, 0.95, nodeConst34 ) * 0.92 ) + 0.07999999999999996 ) ) * 0.6 ), nodeConst34, nodeVar123 );
							nodeVar120 = ( ( smoothstep( ( - nodeVar124 ), nodeVar124, ( nodeVar121 - nodeVar119 ) ) * smoothstep( ( - nodeVar124 ), nodeVar124, nodeVar119 ) ) * nodeVar122 );
							

						}

						

					}

					nodeVar130 = nodeVar120;

					if (( ( ! nodeVar68 ) )) {

						nodeVar131 = 0.0;

						if (( ( nodeVar120 > 0.0 ) )) {

							nodeVar132 = lerp( lerp( 0.6, 0.24, nodeVar123 ), lerp( 1.0, 2.15, nodeVar123 ), clamp( ( nodeVar119 / max( nodeVar121, 0.001 ) ), 0.0, 1.0 ) );
							nodeVar131 = nodeVar120;

							if (( ( min( ( nodeVar121 - nodeVar119 ), nodeVar119 ) < ( ( ( nodeVar132 * nodeVar45 ) * 0.173 ) + nodeVar124 ) ) )) {

								let nodeConst33 = max( nodeVar46, object.nodeUniform25 );
								nodeVar133 = textureSampleLevel( nodeUniform17, nodeUniform17_sampler, ( nodeVar125 / float3( 896.0 ) ), nodeConst33.y );
								nodeVar134 = ( ( dot( nodeVar133.xyz, float3( 0.113, 0.04, 0.02 ) ) * nodeVar132 ) * nodeVar45 );
								nodeVar131 = ( ( smoothstep( ( - nodeVar124 ), nodeVar124, ( ( nodeVar121 - nodeVar134 ) - nodeVar119 ) ) * smoothstep( ( - nodeVar124 ), nodeVar124, ( nodeVar119 - nodeVar134 ) ) ) * nodeVar122 );
								

							}

							

						}

						nodeVar130 = nodeVar131;
						

					}

					nodeVar70 = ( nodeVar70 + ( ( nodeVar130 * object.nodeUniform24.w ) * nodeVar22 ) );
					

				}


				if (( ( nodeVar70 < 32.0 ) )) {

					let nodeConst35 = ( nodeVar44 + object.nodeUniform26.xyz );
					nodeVar135 = ( ( ( nodeConst35.y + ( dot( nodeConst35.xz, nodeConst35.xz ) / 12720000.0 ) ) - object.nodeUniform2 ) / object.nodeUniform3 );
					nodeVar136 = 0.0;
					nodeVar137 = 0.0;
					nodeVar138 = 0.0;
					nodeVar139 = 0.0;
					nodeVar140 = 0.095;
					nodeVar141 = float3( 0.0, 0.0, 0.0 );

					if (( ( ( ( nodeVar135 > -0.1 ) && ( nodeVar135 < 1.3 ) ) && ( nodeVar45 > 0.0 ) ) )) {

						nodeVar142 = textureSampleLevel( nodeUniform14, nodeUniform14_sampler, ( ( ( nodeConst35.xz + object.nodeUniform10 ) + object.nodeUniform11 ) / float2( 28672.0 ) ), 0.0 );
						nodeVar143 = nodeVar142.xy;
						nodeVar139 = clamp( ( object.nodeUniform7 + ( ( nodeVar143.y - 0.5 ) * object.nodeUniform8 ) ), 0.0, 1.0 );
						nodeVar140 = lerp( 0.2, 0.095, nodeVar139 );
						nodeVar144 = ( ( 1.0 - smoothstep( 0.0, 0.13, nodeVar135 ) ) * lerp( 0.0, 0.54, nodeVar139 ) );
						nodeVar138 = smoothstep( ( nodeVar144 - 0.1 ), nodeVar144, nodeVar143.x );
						let nodeConst36 = ( ( ( nodeVar143.x + nodeVar45 ) - 1.0 ) + ( nodeVar45 * 0.9246 ) );

						if (( ( ( lerp( ( ( smoothstep( 0.0, 0.15, nodeConst36 ) * ( ( smoothstep( 0.45, 0.95, nodeConst36 ) * 0.92 ) + 0.07999999999999996 ) ) * 0.6 ), nodeConst36, nodeVar139 ) >= ( nodeVar135 - nodeVar140 ) ) && ( nodeVar138 > 0.0 ) ) )) {

							let nodeConst37 = ( ( nodeConst35.xz + object.nodeUniform10 ) + object.nodeUniform11 );
							let nodeConst38 = ( object.nodeUniform15 * float2( ( max( nodeVar135, 0.0 ) * 1750.0 ) ) );
							nodeVar141 = float3( ( nodeConst37.x - nodeConst38.x ), ( ( nodeVar135 * object.nodeUniform3 ) - object.nodeUniform16 ), ( nodeConst37.y - nodeConst38.y ) );
							let nodeConst39 = max( nodeVar46, object.nodeUniform27 );
							nodeVar145 = textureSampleLevel( nodeUniform17, nodeUniform17_sampler, ( nodeVar141 / float3( 7168.0 ) ), nodeConst39.x );
							let nodeConst40 = ( ( ( nodeVar143.x + nodeVar45 ) - 1.0 ) + ( ( dot( nodeVar145.xyz, float3( 0.7, 0.41, 0.23 ) ) * 0.69 ) * nodeVar45 ) );
							nodeVar137 = lerp( ( ( smoothstep( 0.0, 0.15, nodeConst40 ) * ( ( smoothstep( 0.45, 0.95, nodeConst40 ) * 0.92 ) + 0.07999999999999996 ) ) * 0.6 ), nodeConst40, nodeVar139 );
							nodeVar136 = ( ( smoothstep( ( - nodeVar140 ), nodeVar140, ( nodeVar137 - nodeVar135 ) ) * smoothstep( ( - nodeVar140 ), nodeVar140, nodeVar135 ) ) * nodeVar138 );
							

						}

						

					}

					nodeVar146 = nodeVar136;

					if (( ( ! nodeVar68 ) )) {

						nodeVar147 = 0.0;

						if (( ( nodeVar136 > 0.0 ) )) {

							nodeVar148 = lerp( lerp( 0.6, 0.24, nodeVar139 ), lerp( 1.0, 2.15, nodeVar139 ), clamp( ( nodeVar135 / max( nodeVar137, 0.001 ) ), 0.0, 1.0 ) );
							nodeVar147 = nodeVar136;

							if (( ( min( ( nodeVar137 - nodeVar135 ), nodeVar135 ) < ( ( ( nodeVar148 * nodeVar45 ) * 0.173 ) + nodeVar140 ) ) )) {

								let nodeConst39 = max( nodeVar46, object.nodeUniform27 );
								nodeVar149 = textureSampleLevel( nodeUniform17, nodeUniform17_sampler, ( nodeVar141 / float3( 896.0 ) ), nodeConst39.y );
								nodeVar150 = ( ( dot( nodeVar149.xyz, float3( 0.113, 0.04, 0.02 ) ) * nodeVar148 ) * nodeVar45 );
								nodeVar147 = ( ( smoothstep( ( - nodeVar140 ), nodeVar140, ( ( nodeVar137 - nodeVar150 ) - nodeVar135 ) ) * smoothstep( ( - nodeVar140 ), nodeVar140, ( nodeVar135 - nodeVar150 ) ) ) * nodeVar138 );
								

							}

							

						}

						nodeVar146 = nodeVar147;
						

					}

					nodeVar70 = ( nodeVar70 + ( ( nodeVar146 * object.nodeUniform26.w ) * nodeVar22 ) );
					

				}


				if (( ( nodeVar70 < 32.0 ) )) {

					let nodeConst41 = ( nodeVar44 + object.nodeUniform28.xyz );
					nodeVar151 = ( ( ( nodeConst41.y + ( dot( nodeConst41.xz, nodeConst41.xz ) / 12720000.0 ) ) - object.nodeUniform2 ) / object.nodeUniform3 );
					nodeVar152 = 0.0;
					nodeVar153 = 0.0;
					nodeVar154 = 0.0;
					nodeVar155 = 0.0;
					nodeVar156 = 0.095;
					nodeVar157 = float3( 0.0, 0.0, 0.0 );

					if (( ( ( ( nodeVar151 > -0.1 ) && ( nodeVar151 < 1.3 ) ) && ( nodeVar45 > 0.0 ) ) )) {

						nodeVar158 = textureSampleLevel( nodeUniform14, nodeUniform14_sampler, ( ( ( nodeConst41.xz + object.nodeUniform10 ) + object.nodeUniform11 ) / float2( 28672.0 ) ), 0.0 );
						nodeVar159 = nodeVar158.xy;
						nodeVar155 = clamp( ( object.nodeUniform7 + ( ( nodeVar159.y - 0.5 ) * object.nodeUniform8 ) ), 0.0, 1.0 );
						nodeVar156 = lerp( 0.2, 0.095, nodeVar155 );
						nodeVar160 = ( ( 1.0 - smoothstep( 0.0, 0.13, nodeVar151 ) ) * lerp( 0.0, 0.54, nodeVar155 ) );
						nodeVar154 = smoothstep( ( nodeVar160 - 0.1 ), nodeVar160, nodeVar159.x );
						let nodeConst42 = ( ( ( nodeVar159.x + nodeVar45 ) - 1.0 ) + ( nodeVar45 * 0.9246 ) );

						if (( ( ( lerp( ( ( smoothstep( 0.0, 0.15, nodeConst42 ) * ( ( smoothstep( 0.45, 0.95, nodeConst42 ) * 0.92 ) + 0.07999999999999996 ) ) * 0.6 ), nodeConst42, nodeVar155 ) >= ( nodeVar151 - nodeVar156 ) ) && ( nodeVar154 > 0.0 ) ) )) {

							let nodeConst43 = ( ( nodeConst41.xz + object.nodeUniform10 ) + object.nodeUniform11 );
							let nodeConst44 = ( object.nodeUniform15 * float2( ( max( nodeVar151, 0.0 ) * 1750.0 ) ) );
							nodeVar157 = float3( ( nodeConst43.x - nodeConst44.x ), ( ( nodeVar151 * object.nodeUniform3 ) - object.nodeUniform16 ), ( nodeConst43.y - nodeConst44.y ) );
							let nodeConst45 = max( nodeVar46, object.nodeUniform29 );
							nodeVar161 = textureSampleLevel( nodeUniform17, nodeUniform17_sampler, ( nodeVar157 / float3( 7168.0 ) ), nodeConst45.x );
							let nodeConst46 = ( ( ( nodeVar159.x + nodeVar45 ) - 1.0 ) + ( ( dot( nodeVar161.xyz, float3( 0.7, 0.41, 0.23 ) ) * 0.69 ) * nodeVar45 ) );
							nodeVar153 = lerp( ( ( smoothstep( 0.0, 0.15, nodeConst46 ) * ( ( smoothstep( 0.45, 0.95, nodeConst46 ) * 0.92 ) + 0.07999999999999996 ) ) * 0.6 ), nodeConst46, nodeVar155 );
							nodeVar152 = ( ( smoothstep( ( - nodeVar156 ), nodeVar156, ( nodeVar153 - nodeVar151 ) ) * smoothstep( ( - nodeVar156 ), nodeVar156, nodeVar151 ) ) * nodeVar154 );
							

						}

						

					}

					nodeVar162 = nodeVar152;

					if (( ( ! nodeVar68 ) )) {

						nodeVar163 = 0.0;

						if (( ( nodeVar152 > 0.0 ) )) {

							nodeVar164 = lerp( lerp( 0.6, 0.24, nodeVar155 ), lerp( 1.0, 2.15, nodeVar155 ), clamp( ( nodeVar151 / max( nodeVar153, 0.001 ) ), 0.0, 1.0 ) );
							nodeVar163 = nodeVar152;

							if (( ( min( ( nodeVar153 - nodeVar151 ), nodeVar151 ) < ( ( ( nodeVar164 * nodeVar45 ) * 0.173 ) + nodeVar156 ) ) )) {

								let nodeConst45 = max( nodeVar46, object.nodeUniform29 );
								nodeVar165 = textureSampleLevel( nodeUniform17, nodeUniform17_sampler, ( nodeVar157 / float3( 896.0 ) ), nodeConst45.y );
								nodeVar166 = ( ( dot( nodeVar165.xyz, float3( 0.113, 0.04, 0.02 ) ) * nodeVar164 ) * nodeVar45 );
								nodeVar163 = ( ( smoothstep( ( - nodeVar156 ), nodeVar156, ( ( nodeVar153 - nodeVar166 ) - nodeVar151 ) ) * smoothstep( ( - nodeVar156 ), nodeVar156, ( nodeVar151 - nodeVar166 ) ) ) * nodeVar154 );
								

							}

							

						}

						nodeVar162 = nodeVar163;
						

					}

					nodeVar70 = ( nodeVar70 + ( ( nodeVar162 * object.nodeUniform28.w ) * nodeVar22 ) );
					

				}

				nodeVar35 = nodeVar70;
				nodeVar167 = 0.0;
				let nodeConst47 = ( nodeVar44 + float3( 0.0, 125.0, 0.0 ) );
				nodeVar168 = ( ( ( nodeConst47.y + ( dot( nodeConst47.xz, nodeConst47.xz ) / 12720000.0 ) ) - object.nodeUniform2 ) / object.nodeUniform3 );
				nodeVar169 = 0.0;
				nodeVar170 = 0.0;
				nodeVar171 = 0.0;
				nodeVar172 = 0.0;
				nodeVar173 = 0.095;
				nodeVar174 = float3( 0.0, 0.0, 0.0 );

				if (( ( ( ( nodeVar168 > -0.1 ) && ( nodeVar168 < 1.3 ) ) && ( nodeVar45 > 0.0 ) ) )) {

					nodeVar175 = textureSampleLevel( nodeUniform14, nodeUniform14_sampler, ( ( ( nodeConst47.xz + object.nodeUniform10 ) + object.nodeUniform11 ) / float2( 28672.0 ) ), 0.0 );
					nodeVar176 = nodeVar175.xy;
					nodeVar172 = clamp( ( object.nodeUniform7 + ( ( nodeVar176.y - 0.5 ) * object.nodeUniform8 ) ), 0.0, 1.0 );
					nodeVar173 = lerp( 0.2, 0.095, nodeVar172 );
					nodeVar177 = ( ( 1.0 - smoothstep( 0.0, 0.13, nodeVar168 ) ) * lerp( 0.0, 0.54, nodeVar172 ) );
					nodeVar171 = smoothstep( ( nodeVar177 - 0.1 ), nodeVar177, nodeVar176.x );
					let nodeConst48 = ( ( ( nodeVar176.x + nodeVar45 ) - 1.0 ) + ( nodeVar45 * 0.9246 ) );

					if (( ( ( lerp( ( ( smoothstep( 0.0, 0.15, nodeConst48 ) * ( ( smoothstep( 0.45, 0.95, nodeConst48 ) * 0.92 ) + 0.07999999999999996 ) ) * 0.6 ), nodeConst48, nodeVar172 ) >= ( nodeVar168 - nodeVar173 ) ) && ( nodeVar171 > 0.0 ) ) )) {

						let nodeConst49 = ( ( nodeConst47.xz + object.nodeUniform10 ) + object.nodeUniform11 );
						let nodeConst50 = ( object.nodeUniform15 * float2( ( max( nodeVar168, 0.0 ) * 1750.0 ) ) );
						nodeVar174 = float3( ( nodeConst49.x - nodeConst50.x ), ( ( nodeVar168 * object.nodeUniform3 ) - object.nodeUniform16 ), ( nodeConst49.y - nodeConst50.y ) );
						nodeVar178 = textureSampleLevel( nodeUniform17, nodeUniform17_sampler, ( nodeVar174 / float3( 7168.0 ) ), ( nodeVar46 + float2( 1.0 ) ).x );
						let nodeConst51 = ( ( ( nodeVar176.x + nodeVar45 ) - 1.0 ) + ( ( dot( nodeVar178.xyz, float3( 0.7, 0.41, 0.23 ) ) * 0.69 ) * nodeVar45 ) );
						nodeVar170 = lerp( ( ( smoothstep( 0.0, 0.15, nodeConst51 ) * ( ( smoothstep( 0.45, 0.95, nodeConst51 ) * 0.92 ) + 0.07999999999999996 ) ) * 0.6 ), nodeConst51, nodeVar172 );
						nodeVar169 = ( ( smoothstep( ( - nodeVar173 ), nodeVar173, ( nodeVar170 - nodeVar168 ) ) * smoothstep( ( - nodeVar173 ), nodeVar173, nodeVar168 ) ) * nodeVar171 );
						

					}

					

				}

				nodeVar167 = ( nodeVar167 + ( nodeVar169 * 250.0 ) );
				let nodeConst52 = ( nodeVar44 + float3( 0.0, 600.0, 0.0 ) );
				nodeVar179 = ( ( ( nodeConst52.y + ( dot( nodeConst52.xz, nodeConst52.xz ) / 12720000.0 ) ) - object.nodeUniform2 ) / object.nodeUniform3 );
				nodeVar180 = 0.0;
				nodeVar181 = 0.0;
				nodeVar182 = 0.0;
				nodeVar183 = 0.0;
				nodeVar184 = 0.095;
				nodeVar185 = float3( 0.0, 0.0, 0.0 );

				if (( ( ( ( nodeVar179 > -0.1 ) && ( nodeVar179 < 1.3 ) ) && ( nodeVar45 > 0.0 ) ) )) {

					nodeVar186 = textureSampleLevel( nodeUniform14, nodeUniform14_sampler, ( ( ( nodeConst52.xz + object.nodeUniform10 ) + object.nodeUniform11 ) / float2( 28672.0 ) ), 0.0 );
					nodeVar187 = nodeVar186.xy;
					nodeVar183 = clamp( ( object.nodeUniform7 + ( ( nodeVar187.y - 0.5 ) * object.nodeUniform8 ) ), 0.0, 1.0 );
					nodeVar184 = lerp( 0.2, 0.095, nodeVar183 );
					nodeVar188 = ( ( 1.0 - smoothstep( 0.0, 0.13, nodeVar179 ) ) * lerp( 0.0, 0.54, nodeVar183 ) );
					nodeVar182 = smoothstep( ( nodeVar188 - 0.1 ), nodeVar188, nodeVar187.x );
					let nodeConst53 = ( ( ( nodeVar187.x + nodeVar45 ) - 1.0 ) + ( nodeVar45 * 0.9246 ) );

					if (( ( ( lerp( ( ( smoothstep( 0.0, 0.15, nodeConst53 ) * ( ( smoothstep( 0.45, 0.95, nodeConst53 ) * 0.92 ) + 0.07999999999999996 ) ) * 0.6 ), nodeConst53, nodeVar183 ) >= ( nodeVar179 - nodeVar184 ) ) && ( nodeVar182 > 0.0 ) ) )) {

						let nodeConst54 = ( ( nodeConst52.xz + object.nodeUniform10 ) + object.nodeUniform11 );
						let nodeConst55 = ( object.nodeUniform15 * float2( ( max( nodeVar179, 0.0 ) * 1750.0 ) ) );
						nodeVar185 = float3( ( nodeConst54.x - nodeConst55.x ), ( ( nodeVar179 * object.nodeUniform3 ) - object.nodeUniform16 ), ( nodeConst54.y - nodeConst55.y ) );
						nodeVar189 = textureSampleLevel( nodeUniform17, nodeUniform17_sampler, ( nodeVar185 / float3( 7168.0 ) ), ( nodeVar46 + float2( 1.0 ) ).x );
						let nodeConst56 = ( ( ( nodeVar187.x + nodeVar45 ) - 1.0 ) + ( ( dot( nodeVar189.xyz, float3( 0.7, 0.41, 0.23 ) ) * 0.69 ) * nodeVar45 ) );
						nodeVar181 = lerp( ( ( smoothstep( 0.0, 0.15, nodeConst56 ) * ( ( smoothstep( 0.45, 0.95, nodeConst56 ) * 0.92 ) + 0.07999999999999996 ) ) * 0.6 ), nodeConst56, nodeVar183 );
						nodeVar180 = ( ( smoothstep( ( - nodeVar184 ), nodeVar184, ( nodeVar181 - nodeVar179 ) ) * smoothstep( ( - nodeVar184 ), nodeVar184, nodeVar179 ) ) * nodeVar182 );
						

					}

					

				}

				nodeVar167 = ( nodeVar167 + ( nodeVar180 * 700.0 ) );
				nodeVar36 = ( nodeVar167 * nodeVar22 );
				nodeVar32 = nodeVar24;
				nodeVar33 = nodeVar62;

				if (( nodeVar68 )) {

					nodeVar190 = 1;

				} else {

					nodeVar190 = 0;

				}

				nodeVar34 = nodeVar190;
				

			}

			let nodeConst57 = ( nodeVar64 * 25.0 );
			nodeVar191 = exp( ( ( nodeVar35 + nodeConst57 ) * -0.25 ) );
			nodeVar192 = ( nodeVar191 * nodeVar191 );
			nodeVar193 = ( nodeVar10 * ( 1.0 - nodeVar67 ) );
			nodeVar5 = ( nodeVar5 + ( ( ( nodeVar193 * dot( float3( ( nodeVar192 * nodeVar192 ), ( nodeVar192 * 0.5 ), ( nodeVar191 * 0.25 ) ), nodeVar16 ) ) * lerp( 1.0, ( 1.0 - exp( ( nodeVar62 * -2.0 ) ) ), nodeVar17 ) ) * lerp( 1.0, lerp( 0.15, 1.0, smoothstep( 0.0, 0.13, nodeVar66 ) ), 0.88 ) ) );
			nodeVar194 = ( ( ( 0.8 / ( ( ( nodeVar36 + nodeConst57 ) * 0.35 ) + 1.0 ) ) + 0.2 ) * nodeVar193 );
			nodeVar195 = sqrt( nodeVar66 );
			nodeVar6 = ( nodeVar6 + ( nodeVar194 * ( ( nodeVar195 * 0.55 ) + 0.44999999999999996 ) ) );
			nodeVar7 = ( nodeVar7 + ( nodeVar194 * ( ( 1.0 - nodeVar195 ) * 0.55 ) ) );
			nodeVar8 = ( nodeVar8 + ( nodeVar193 * ( 1.0 - nodeVar66 ) ) );
			nodeVar9 = ( nodeVar9 + ( ( ( ( nodeVar193 * ( 1.0 - nodeVar191 ) ) * ( 1.0 / ( ( ( ( max( ( ( min( nodeVar49, 1.0 ) - ( ( nodeVar45 * lerp( 1.0, 2.15, nodeVar51 ) ) * 0.08287866586423415 ) ) - nodeVar47 ), 0.0 ) * object.nodeUniform3 ) * nodeVar22 ) * 0.14999999999999997 ) + 1.0 ) ) ) * lerp( ( lerp( 1.0, 0.3, nodeVar51 ) * lerp( 1.0, object.nodeUniform30, nodeVar51 ) ), 1.0, nodeVar23 ) ) * object.nodeUniform31 ) );
			nodeVar11 = ( nodeVar11 + ( nodeVar193 * nodeVar24 ) );
			nodeVar10 = ( nodeVar10 * nodeVar67 );
			nodeVar27 = ( nodeVar27 + ( nodeVar64 * nodeVar65 ) );
			nodeVar24 = ( nodeVar24 + nodeVar65 );

		}

		

	}

	nodeVar196 = ( 1.0 - nodeVar10 );

	if (( ( nodeVar196 > 0.0 ) )) {

		nodeVar197 = ( ( max( nodeVar0.y, 0.0 ) * 0.8571428571428571 ) + 0.42857142857142855 );
		nodeVar3 = ( ( ( object.nodeUniform32 * float3( ( nodeVar5 * object.nodeUniform33 ) ) ) + ( ( ( ( ( cloudColumnTopRead[ 1u ].xyz + object.nodeUniform35 ) * float3( nodeVar6 ) ) + ( ( cloudColumnTopRead[ 3u ].xyz + object.nodeUniform35 ) * float3( nodeVar7 ) ) ) + ( ( ( cloudColumnTopRead[ 0u ].xyz + cloudColumnTopRead[ 1u ].xyz ) * float3( 0.0091, 0.0152, 0.0185 ) ) * float3( nodeVar8 ) ) ) * float3( ( object.nodeUniform36 * 1.393 ) ) ) ) + ( cloudColumnTopRead[ 0u ].xyz * float3( ( nodeVar9 * ( nodeVar197 + ( ( 1.0 - nodeVar197 ) * object.nodeUniform37 ) ) ) ) ) );
		

	}


	if (( ( nodeVar196 > 0.0001 ) )) {

		nodeVar198 = ( nodeVar11 / max( nodeVar196, 0.0001 ) );

	} else {

		nodeVar198 = ( nodeVar1 + 4000.0 );

	}

	nodeVar199 = nodeVar198;
	nodeVar200 = float3( 0.0, 0.0, 0.0 );
	nodeVar201 = float3( 0.0, 0.0, 0.0 );
	nodeVar202 = 1.0;
	nodeVar203 = min( cloudLayerDistance( object.nodeUniform1, nodeVar0.y, object.nodeUniform2 ), 42000.0 );

	if (( ( ( ( nodeVar203 > 1400.0 ) && ( nodeVar0.y > 0.0 ) ) && ( max( object.nodeUniform38, max( object.nodeUniform39, ( ( object.nodeUniform5 - 0.5 ) * object.nodeUniform40 ) ) ) > 0.0 ) ) )) {

		nodeVar204 = dot( nodeVar0, object.nodeUniform6 );
		nodeVar205 = ( object.nodeUniform32 * float3( object.nodeUniform33 ) );
		nodeVar206 = ( ( object.nodeUniform6.y > 0.01 ) && ( max( nodeVar205.x, max( nodeVar205.y, nodeVar205.z ) ) > 0.00001 ) );
		nodeVar207 = ( acos( clamp( ( - nodeVar204 ), -1.0, 1.0 ) ) * 0.8952465548919113 );
		nodeVar208 = textureSampleLevel( nodeUniform41, nodeUniform41_sampler, float2( min( nodeVar207, 1.0 ), 0.5 ), 0.0 );

		if (( ( nodeVar207 < 1.0 ) )) {

			nodeVar209 = object.nodeUniform42;

		} else {

			nodeVar209 = 0.0;

		}

		nodeVar210 = ( ( ( ( ( nodeVar208.xyz * float3( ( ( smoothstep( 0.71875, 0.75, nodeVar207 ) * 0.8 ) + 1.0 ) ) ) * float3( nodeVar209 ) ) * float3( 1.0 ) ) + float3( ( ( min( ( ( 0.4375 / ( pow( max( ( 1.5625 - ( nodeVar204 * 1.5 ) ), 0.001 ), 1.5 ) * 12.566370614359172 ) ) * 12.566370614359172 ), 8.0 ) * 0.85 ) + 0.15 ) ) ) * float3( 0.07957747154594767 ) );
		nodeVar211 = atmoMuTexel( float3( 0.0, 1.0, 0.0 ).y, object.nodeUniform43, 512.0 );
		nodeVar212 = atmoBsplineTaps( nodeVar211.x );
		nodeVar213 = ( clamp( nodeVar212.x, nodeVar211.y, nodeVar211.z ) / 512.0 );
		nodeVar214 = ( clamp( nodeVar212.y, nodeVar211.y, nodeVar211.z ) / 512.0 );
		let nodeConst58 = float2( nodeVar214, 0.25 );
		nodeVar215 = textureSampleLevel( nodeUniform44, nodeUniform44_sampler, nodeConst58, 0.0 );
		let nodeConst59 = float2( nodeVar213, 0.25 );
		nodeVar216 = textureSampleLevel( nodeUniform44, nodeUniform44_sampler, nodeConst59, 0.0 );
		nodeVar217 = lerp( nodeVar215, nodeVar216, nodeVar212.z );
		let nodeConst60 = float2( nodeVar214, 0.25 );
		nodeVar218 = textureSampleLevel( nodeUniform45, nodeUniform45_sampler, nodeConst60, 0.0 ).xy;
		let nodeConst61 = float2( nodeVar213, 0.25 );
		nodeVar219 = textureSampleLevel( nodeUniform45, nodeUniform45_sampler, nodeConst61, 0.0 ).xy;
		nodeVar220 = lerp( nodeVar218, nodeVar219, nodeVar212.z );
		nodeVar221 = dot( float3( 0.0, 1.0, 0.0 ), object.nodeUniform46 );
		nodeVar222 = atmoMuTexel( float3( 0.0, 1.0, 0.0 ).y, object.nodeUniform43, 512.0 );
		nodeVar223 = atmoBsplineTaps( nodeVar222.x );
		nodeVar224 = ( clamp( nodeVar223.x, nodeVar222.y, nodeVar222.z ) / 512.0 );
		nodeVar225 = ( clamp( nodeVar223.y, nodeVar222.y, nodeVar222.z ) / 512.0 );
		let nodeConst62 = float2( nodeVar225, 0.75 );
		nodeVar226 = textureSampleLevel( nodeUniform44, nodeUniform44_sampler, nodeConst62, 0.0 );
		let nodeConst63 = float2( nodeVar224, 0.75 );
		nodeVar227 = textureSampleLevel( nodeUniform44, nodeUniform44_sampler, nodeConst63, 0.0 );
		nodeVar228 = lerp( nodeVar226, nodeVar227, nodeVar223.z );
		let nodeConst64 = float2( nodeVar225, 0.75 );
		nodeVar229 = textureSampleLevel( nodeUniform45, nodeUniform45_sampler, nodeConst64, 0.0 ).xy;
		let nodeConst65 = float2( nodeVar224, 0.75 );
		nodeVar230 = textureSampleLevel( nodeUniform45, nodeUniform45_sampler, nodeConst65, 0.0 ).xy;
		nodeVar231 = lerp( nodeVar229, nodeVar230, nodeVar223.z );
		nodeVar232 = dot( float3( 0.0, 1.0, 0.0 ), object.nodeUniform47 );
		nodeVar233 = ( ( ( ( ( ( nodeVar217.xyz * float3( atmoSkyRayleighPhase( nodeVar221, object.nodeUniform48 ) ) ) + ( float3( nodeVar217.w, nodeVar220.x, nodeVar220.y ) * float3( atmoCornetteShanks( nodeVar221, object.nodeUniform49 ) ) ) ) * float3( atmoSkyShadow( float3( 0.0, 1.0, 0.0 ), object.nodeUniform46, object.nodeUniform50, ( object.nodeUniform51 * 0.017453292519943295 ) ) ) ) * object.nodeUniform52 ) + ( ( ( ( ( nodeVar228.xyz * float3( object.nodeUniform53 ) ) * float3( atmoSkyRayleighPhase( nodeVar232, object.nodeUniform48 ) ) ) + ( ( float3( nodeVar228.w, nodeVar231.x, nodeVar231.y ) * float3( object.nodeUniform54 ) ) * float3( atmoCornetteShanks( nodeVar232, object.nodeUniform49 ) ) ) ) * float3( atmoSkyShadow( float3( 0.0, 1.0, 0.0 ), object.nodeUniform47, object.nodeUniform50, ( object.nodeUniform51 * 0.017453292519943295 ) ) ) ) * object.nodeUniform55 ) ) + object.nodeUniform35 );
		nodeVar234 = ( cloudColumnTopRead[ 3u ].xyz + object.nodeUniform35 );

		if (( ( object.nodeUniform5 < 0.32 ) )) {

			nodeVar235 = ( object.nodeUniform5 * 1.53125 );

		} else {


			if (( ( object.nodeUniform5 < 0.8 ) )) {

				nodeVar236 = ( ( ( object.nodeUniform5 - 0.32 ) * 0.3541666666666667 ) + 0.49 );

			} else {

				nodeVar236 = ( ( ( object.nodeUniform5 - 0.8 ) * 1.7 ) + 0.66 );

			}

			nodeVar235 = nodeVar236;

		}

		nodeVar237 = smoothstep( 0.7, 0.95, nodeVar235 );
		nodeVar238 = lerp( 1.0, 0.3, nodeVar237 );
		nodeVar239 = ( ( lerp( nodeVar233, nodeVar234, 0.55 ) * float3( 0.34825 ) ) * float3( nodeVar238 ) );
		let nodeConst66 = normalize( float3( ( nodeVar0.x + 0.00001 ), 0.03, nodeVar0.z ) );
		nodeVar240 = atmoMuTexel( nodeConst66.y, object.nodeUniform43, 512.0 );
		nodeVar241 = atmoBsplineTaps( nodeVar240.x );
		nodeVar242 = ( clamp( nodeVar241.x, nodeVar240.y, nodeVar240.z ) / 512.0 );
		nodeVar243 = ( clamp( nodeVar241.y, nodeVar240.y, nodeVar240.z ) / 512.0 );
		let nodeConst67 = float2( nodeVar243, 0.25 );
		nodeVar244 = textureSampleLevel( nodeUniform44, nodeUniform44_sampler, nodeConst67, 0.0 );
		let nodeConst68 = float2( nodeVar242, 0.25 );
		nodeVar245 = textureSampleLevel( nodeUniform44, nodeUniform44_sampler, nodeConst68, 0.0 );
		nodeVar246 = lerp( nodeVar244, nodeVar245, nodeVar241.z );
		let nodeConst69 = float2( nodeVar243, 0.25 );
		nodeVar247 = textureSampleLevel( nodeUniform45, nodeUniform45_sampler, nodeConst69, 0.0 ).xy;
		let nodeConst70 = float2( nodeVar242, 0.25 );
		nodeVar248 = textureSampleLevel( nodeUniform45, nodeUniform45_sampler, nodeConst70, 0.0 ).xy;
		nodeVar249 = lerp( nodeVar247, nodeVar248, nodeVar241.z );
		nodeVar250 = dot( nodeConst66, object.nodeUniform46 );
		nodeVar251 = atmoMuTexel( nodeConst66.y, object.nodeUniform43, 512.0 );
		nodeVar252 = atmoBsplineTaps( nodeVar251.x );
		nodeVar253 = ( clamp( nodeVar252.x, nodeVar251.y, nodeVar251.z ) / 512.0 );
		nodeVar254 = ( clamp( nodeVar252.y, nodeVar251.y, nodeVar251.z ) / 512.0 );
		let nodeConst71 = float2( nodeVar254, 0.75 );
		nodeVar255 = textureSampleLevel( nodeUniform44, nodeUniform44_sampler, nodeConst71, 0.0 );
		let nodeConst72 = float2( nodeVar253, 0.75 );
		nodeVar256 = textureSampleLevel( nodeUniform44, nodeUniform44_sampler, nodeConst72, 0.0 );
		nodeVar257 = lerp( nodeVar255, nodeVar256, nodeVar252.z );
		let nodeConst73 = float2( nodeVar254, 0.75 );
		nodeVar258 = textureSampleLevel( nodeUniform45, nodeUniform45_sampler, nodeConst73, 0.0 ).xy;
		let nodeConst74 = float2( nodeVar253, 0.75 );
		nodeVar259 = textureSampleLevel( nodeUniform45, nodeUniform45_sampler, nodeConst74, 0.0 ).xy;
		nodeVar260 = lerp( nodeVar258, nodeVar259, nodeVar252.z );
		nodeVar261 = dot( nodeConst66, object.nodeUniform47 );
		nodeVar262 = ( ( ( ( ( ( ( nodeVar246.xyz * float3( atmoSkyRayleighPhase( nodeVar250, object.nodeUniform48 ) ) ) + ( float3( nodeVar246.w, nodeVar249.x, nodeVar249.y ) * float3( atmoCornetteShanks( nodeVar250, object.nodeUniform49 ) ) ) ) * float3( atmoSkyShadow( nodeConst66, object.nodeUniform46, object.nodeUniform50, ( object.nodeUniform51 * 0.017453292519943295 ) ) ) ) * object.nodeUniform52 ) + ( ( ( ( ( nodeVar257.xyz * float3( object.nodeUniform53 ) ) * float3( atmoSkyRayleighPhase( nodeVar261, object.nodeUniform48 ) ) ) + ( ( float3( nodeVar257.w, nodeVar260.x, nodeVar260.y ) * float3( object.nodeUniform54 ) ) * float3( atmoCornetteShanks( nodeVar261, object.nodeUniform49 ) ) ) ) * float3( atmoSkyShadow( nodeConst66, object.nodeUniform47, object.nodeUniform50, ( object.nodeUniform51 * 0.017453292519943295 ) ) ) ) * object.nodeUniform55 ) ) + object.nodeUniform35 ) * float3( nodeVar238 ) );
		nodeVar263 = atmoMuTexel( nodeVar0.y, object.nodeUniform43, 512.0 );
		nodeVar264 = atmoBsplineTaps( nodeVar263.x );
		nodeVar265 = ( clamp( nodeVar264.x, nodeVar263.y, nodeVar263.z ) / 512.0 );
		nodeVar266 = ( clamp( nodeVar264.y, nodeVar263.y, nodeVar263.z ) / 512.0 );
		let nodeConst75 = float2( nodeVar266, 0.25 );
		nodeVar267 = textureSampleLevel( nodeUniform44, nodeUniform44_sampler, nodeConst75, 0.0 );
		let nodeConst76 = float2( nodeVar265, 0.25 );
		nodeVar268 = textureSampleLevel( nodeUniform44, nodeUniform44_sampler, nodeConst76, 0.0 );
		nodeVar269 = lerp( nodeVar267, nodeVar268, nodeVar264.z );
		let nodeConst77 = float2( nodeVar266, 0.25 );
		nodeVar270 = textureSampleLevel( nodeUniform45, nodeUniform45_sampler, nodeConst77, 0.0 ).xy;
		let nodeConst78 = float2( nodeVar265, 0.25 );
		nodeVar271 = textureSampleLevel( nodeUniform45, nodeUniform45_sampler, nodeConst78, 0.0 ).xy;
		nodeVar272 = lerp( nodeVar270, nodeVar271, nodeVar264.z );
		nodeVar273 = dot( nodeVar0, object.nodeUniform46 );
		nodeVar274 = atmoMuTexel( nodeVar0.y, object.nodeUniform43, 512.0 );
		nodeVar275 = atmoBsplineTaps( nodeVar274.x );
		nodeVar276 = ( clamp( nodeVar275.x, nodeVar274.y, nodeVar274.z ) / 512.0 );
		nodeVar277 = ( clamp( nodeVar275.y, nodeVar274.y, nodeVar274.z ) / 512.0 );
		let nodeConst79 = float2( nodeVar277, 0.75 );
		nodeVar278 = textureSampleLevel( nodeUniform44, nodeUniform44_sampler, nodeConst79, 0.0 );
		let nodeConst80 = float2( nodeVar276, 0.75 );
		nodeVar279 = textureSampleLevel( nodeUniform44, nodeUniform44_sampler, nodeConst80, 0.0 );
		nodeVar280 = lerp( nodeVar278, nodeVar279, nodeVar275.z );
		let nodeConst81 = float2( nodeVar277, 0.75 );
		nodeVar281 = textureSampleLevel( nodeUniform45, nodeUniform45_sampler, nodeConst81, 0.0 ).xy;
		let nodeConst82 = float2( nodeVar276, 0.75 );
		nodeVar282 = textureSampleLevel( nodeUniform45, nodeUniform45_sampler, nodeConst82, 0.0 ).xy;
		nodeVar283 = lerp( nodeVar281, nodeVar282, nodeVar275.z );
		nodeVar284 = dot( nodeVar0, object.nodeUniform47 );
		nodeVar285 = lerp( ( ( ( ( ( ( nodeVar269.xyz * float3( atmoSkyRayleighPhase( nodeVar273, object.nodeUniform48 ) ) ) + ( float3( nodeVar269.w, nodeVar272.x, nodeVar272.y ) * float3( atmoCornetteShanks( nodeVar273, object.nodeUniform49 ) ) ) ) * float3( atmoSkyShadow( nodeVar0, object.nodeUniform46, object.nodeUniform50, ( object.nodeUniform51 * 0.017453292519943295 ) ) ) ) * object.nodeUniform52 ) + ( ( ( ( ( nodeVar280.xyz * float3( object.nodeUniform53 ) ) * float3( atmoSkyRayleighPhase( nodeVar284, object.nodeUniform48 ) ) ) + ( ( float3( nodeVar280.w, nodeVar283.x, nodeVar283.y ) * float3( object.nodeUniform54 ) ) * float3( atmoCornetteShanks( nodeVar284, object.nodeUniform49 ) ) ) ) * float3( atmoSkyShadow( nodeVar0, object.nodeUniform47, object.nodeUniform50, ( object.nodeUniform51 * 0.017453292519943295 ) ) ) ) * object.nodeUniform55 ) ) + object.nodeUniform35 ), nodeVar239, nodeVar237 );
		nodeVar286 = ( -0.000033333333333333335 / ( ( nodeVar237 * 5.0 ) + 1.0 ) );
		nodeVar287 = ( nodeVar203 - 700.0 );
		nodeVar288 = ( object.nodeUniform15 * float2( object.nodeUniform56 ) );
		nodeVar289 = ( object.nodeUniform16 * 3.2 );
		nodeVar290 = max( object.nodeUniform6.y, 0.03 );

		for ( int i = 0; i < 16; i ++ ) {


			if (( ( nodeVar202 < 0.01 ) )) {

				break;
				

			}

			nodeVar291 = ( ( pow( ( float( i ) / 16.0 ), 1.8 ) * nodeVar287 ) + 700.0 );
			nodeVar292 = ( ( ( pow( ( ( float( i ) + 1.0 ) / 16.0 ), 1.8 ) * nodeVar287 ) + 700.0 ) - nodeVar291 );
			let nodeConst2 = frac( ( sin( dot( float2( float( nodeConst0 ), float( nodeConst1 ) ), float2( 12.9898, 78.233 ) ) ) * 43758.5453 ) );
			nodeVar293 = ( nodeVar291 + ( nodeVar292 * nodeConst2 ) );
			nodeVar294 = ( ( object.nodeUniform1 + ( nodeVar0.y * nodeVar293 ) ) + ( ( ( dot( nodeVar0.xz, nodeVar0.xz ) * nodeVar293 ) * nodeVar293 ) / 12720000.0 ) );
			nodeVar295 = max( ( object.nodeUniform2 - nodeVar294 ), 0.0 );
			nodeVar296 = ( nodeVar0.xz * float2( nodeVar293 ) );
			nodeVar297 = ( nodeVar296 - ( nodeVar288 * float2( nodeVar295 ) ) );
			nodeVar298 = textureSampleLevel( nodeUniform14, nodeUniform14_sampler, ( ( ( nodeVar297 + object.nodeUniform10 ) + object.nodeUniform11 ) / float2( 28672.0 ) ), 0.0 );
			let nodeConst83 = smoothstep( 0.25, 0.45, nodeVar298.x );
			let nodeConst84 = lerp( 0.2, 0.095, object.nodeUniform7 );

			if (( ( object.nodeUniform5 < 0.32 ) )) {

				nodeVar299 = ( object.nodeUniform5 * 1.53125 );

			} else {


				if (( ( object.nodeUniform5 < 0.8 ) )) {

					nodeVar300 = ( ( ( object.nodeUniform5 - 0.32 ) * 0.3541666666666667 ) + 0.49 );

				} else {

					nodeVar300 = ( ( ( object.nodeUniform5 - 0.8 ) * 1.7 ) + 0.66 );

				}

				nodeVar299 = nodeVar300;

			}

			let nodeConst85 = ( ( ( nodeVar298.x + nodeVar299 ) - 1.0 ) + ( nodeVar299 * 0.45 ) );
			let nodeConst86 = lerp( ( ( smoothstep( 0.0, 0.15, nodeConst85 ) * ( ( smoothstep( 0.45, 0.95, nodeConst85 ) * 0.92 ) + 0.07999999999999996 ) ) * 0.6 ), nodeConst85, object.nodeUniform7 );
			let nodeConst87 = ( ( 1.0 - smoothstep( 0.0, 0.13, 0.13 ) ) * lerp( 0.0, 0.54, object.nodeUniform7 ) );
			let nodeConst88 = ( smoothstep( ( - nodeConst84 ), nodeConst84, ( nodeConst86 - 0.13 ) ) * smoothstep( ( nodeConst87 - 0.1 ), nodeConst87, nodeVar298.x ) );
			nodeVar301 = max( ( ( object.nodeUniform38 * ( ( ( nodeConst83 * nodeConst83 ) * 0.75 ) + 0.25 ) ) * nodeConst88 ), max( ( ( ( ( smoothstep( 0.2, 0.35, nodeConst86 ) * nodeConst88 ) * ( smoothstep( 0.55, 0.62, nodeVar299 ) * ( 1.0 - smoothstep( 0.7, 0.85, nodeVar299 ) ) ) ) * object.nodeUniform40 ) * 0.4 ), ( ( ( max( ( object.nodeUniform39 - object.nodeUniform38 ), 0.0 ) * smoothstep( 0.12, 0.3, nodeConst86 ) ) * nodeConst88 ) * 0.5 ) ) );

			if (( ( nodeVar301 > 0.003 ) )) {

				nodeVar302 = ( ( nodeVar297 + object.nodeUniform10 ) + object.nodeUniform11 );
				nodeVar303 = ( ( nodeVar294 + nodeVar289 ) / 3822.933333333334 );
				let nodeConst89 = ( nodeVar293 * 0.006135923151542565 );
				nodeVar304 = textureSampleLevel( nodeUniform17, nodeUniform17_sampler, float3( ( nodeVar302.x / 2048.0 ), ( nodeVar303 / 6.0 ), ( nodeVar302.y / 2048.0 ) ), max( log2( max( ( nodeConst89 * 0.03125 ), 1.0 ) ), 0.0 ) );
				nodeVar305 = textureSampleLevel( nodeUniform17, nodeUniform17_sampler, float3( ( nodeVar302.x / 512.0 ), nodeVar303, ( nodeVar302.y / 512.0 ) ), max( log2( max( ( nodeConst89 * 0.125 ), 1.0 ) ), 0.0 ) );
				let nodeConst90 = ( ( ( 1.0 - clamp( ( nodeVar301 * 2.5 ), 0.0, 1.0 ) ) * 2600.0 ) - 1500.0 );
				nodeVar306 = ( ( ( nodeVar301 * ( clamp( ( ( nodeVar304.x * 3.0 ) - 1.2 ), 0.0, 1.0 ) * ( ( ( nodeVar305.y * nodeVar305.y ) * 2.6 ) + 0.15 ) ) ) * ( ( smoothstep( nodeConst90, ( nodeConst90 + 1500.0 ), nodeVar294 ) * smoothstep( 0.0, 300.0, nodeVar295 ) ) * smoothstep( 700.0, 1750.0, nodeVar293 ) ) ) * 0.0004 );
				nodeVar307 = 0.0;

				if (( nodeVar206 )) {

					let nodeConst91 = lerp( 0.2, 0.095, object.nodeUniform7 );
					nodeVar308 = textureSampleLevel( nodeUniform14, nodeUniform14_sampler, ( ( ( ( nodeVar296 + ( object.nodeUniform6.xz * float2( ( ( nodeVar295 + ( object.nodeUniform3 * 0.02 ) ) / nodeVar290 ) ) ) ) + object.nodeUniform10 ) + object.nodeUniform11 ) / float2( 28672.0 ) ), 0.0 );

					if (( ( object.nodeUniform5 < 0.32 ) )) {

						nodeVar309 = ( object.nodeUniform5 * 1.53125 );

					} else {


						if (( ( object.nodeUniform5 < 0.8 ) )) {

							nodeVar310 = ( ( ( object.nodeUniform5 - 0.32 ) * 0.3541666666666667 ) + 0.49 );

						} else {

							nodeVar310 = ( ( ( object.nodeUniform5 - 0.8 ) * 1.7 ) + 0.66 );

						}

						nodeVar309 = nodeVar310;

					}

					let nodeConst92 = ( ( ( nodeVar308.x + nodeVar309 ) - 1.0 ) + ( nodeVar309 * 0.45 ) );
					let nodeConst93 = ( ( 1.0 - smoothstep( 0.0, 0.13, 0.02 ) ) * lerp( 0.0, 0.54, object.nodeUniform7 ) );
					let nodeConst94 = lerp( 0.2, 0.095, object.nodeUniform7 );
					nodeVar311 = textureSampleLevel( nodeUniform14, nodeUniform14_sampler, ( ( ( ( nodeVar296 + ( object.nodeUniform6.xz * float2( ( ( nodeVar295 + ( object.nodeUniform3 * 0.18 ) ) / nodeVar290 ) ) ) ) + object.nodeUniform10 ) + object.nodeUniform11 ) / float2( 28672.0 ) ), 0.0 );

					if (( ( object.nodeUniform5 < 0.32 ) )) {

						nodeVar312 = ( object.nodeUniform5 * 1.53125 );

					} else {


						if (( ( object.nodeUniform5 < 0.8 ) )) {

							nodeVar313 = ( ( ( object.nodeUniform5 - 0.32 ) * 0.3541666666666667 ) + 0.49 );

						} else {

							nodeVar313 = ( ( ( object.nodeUniform5 - 0.8 ) * 1.7 ) + 0.66 );

						}

						nodeVar312 = nodeVar313;

					}

					let nodeConst95 = ( ( ( nodeVar311.x + nodeVar312 ) - 1.0 ) + ( nodeVar312 * 0.45 ) );
					let nodeConst96 = ( ( 1.0 - smoothstep( 0.0, 0.13, 0.18 ) ) * lerp( 0.0, 0.54, object.nodeUniform7 ) );
					let nodeConst97 = lerp( 0.2, 0.095, object.nodeUniform7 );
					nodeVar314 = textureSampleLevel( nodeUniform14, nodeUniform14_sampler, ( ( ( ( nodeVar296 + ( object.nodeUniform6.xz * float2( ( ( nodeVar295 + ( object.nodeUniform3 * 0.4 ) ) / nodeVar290 ) ) ) ) + object.nodeUniform10 ) + object.nodeUniform11 ) / float2( 28672.0 ) ), 0.0 );

					if (( ( object.nodeUniform5 < 0.32 ) )) {

						nodeVar315 = ( object.nodeUniform5 * 1.53125 );

					} else {


						if (( ( object.nodeUniform5 < 0.8 ) )) {

							nodeVar316 = ( ( ( object.nodeUniform5 - 0.32 ) * 0.3541666666666667 ) + 0.49 );

						} else {

							nodeVar316 = ( ( ( object.nodeUniform5 - 0.8 ) * 1.7 ) + 0.66 );

						}

						nodeVar315 = nodeVar316;

					}

					let nodeConst98 = ( ( ( nodeVar314.x + nodeVar315 ) - 1.0 ) + ( nodeVar315 * 0.45 ) );
					let nodeConst99 = ( ( 1.0 - smoothstep( 0.0, 0.13, 0.4 ) ) * lerp( 0.0, 0.54, object.nodeUniform7 ) );
					nodeVar307 = exp( ( - ( ( ( ( smoothstep( ( - nodeConst91 ), nodeConst91, ( lerp( ( ( smoothstep( 0.0, 0.15, nodeConst92 ) * ( ( smoothstep( 0.45, 0.95, nodeConst92 ) * 0.92 ) + 0.07999999999999996 ) ) * 0.6 ), nodeConst92, object.nodeUniform7 ) - 0.02 ) ) * smoothstep( ( nodeConst93 - 0.1 ), nodeConst93, nodeVar308.x ) ) + ( smoothstep( ( - nodeConst94 ), nodeConst94, ( lerp( ( ( smoothstep( 0.0, 0.15, nodeConst95 ) * ( ( smoothstep( 0.45, 0.95, nodeConst95 ) * 0.92 ) + 0.07999999999999996 ) ) * 0.6 ), nodeConst95, object.nodeUniform7 ) - 0.18 ) ) * smoothstep( ( nodeConst96 - 0.1 ), nodeConst96, nodeVar311.x ) ) ) + ( smoothstep( ( - nodeConst97 ), nodeConst97, ( lerp( ( ( smoothstep( 0.0, 0.15, nodeConst98 ) * ( ( smoothstep( 0.45, 0.95, nodeConst98 ) * 0.92 ) + 0.07999999999999996 ) ) * 0.6 ), nodeConst98, object.nodeUniform7 ) - 0.4 ) ) * smoothstep( ( nodeConst99 - 0.1 ), nodeConst99, nodeVar314.x ) ) ) * 3.0 ) ) );
					

				}

				nodeVar317 = ( 1.0 - exp( ( - ( nodeVar306 * nodeVar292 ) ) ) );
				nodeVar200 = ( nodeVar200 + ( ( lerp( nodeVar285, ( ( ( nodeVar205 * nodeVar210 ) * float3( nodeVar307 ) ) + ( ( ( ( nodeVar239 * float3( 0.4 ) ) + ( nodeVar262 * float3( 0.2 ) ) ) * float3( object.nodeUniform36 ) ) + ( object.nodeUniform35 * float3( 0.3 ) ) ) ), exp( ( nodeVar293 * nodeVar286 ) ) ) * float3( nodeVar202 ) ) * float3( nodeVar317 ) ) );
				nodeVar202 = ( nodeVar202 * ( 1.0 - nodeVar317 ) );
				

			}


		}

		

	}

	nodeVar318 = float4( 0.0, 0.0, 0.0, 1.0 );

	if (( ( ( object.nodeUniform57 > 0.01 ) && ( nodeVar0.y > 0.0 ) ) )) {

		nodeVar319 = cloudLayerDistance( object.nodeUniform1, nodeVar0.y, object.nodeUniform58 );
		nodeVar320 = ( nodeVar0.xz * float2( nodeVar319 ) );
		nodeVar321 = max( ( nodeVar0.y + ( dot( nodeVar0.xz, nodeVar320 ) / 6360000.0 ) ), 0.02 );
		nodeVar322 = normalize( ( nodeVar0.xz + float2( 0.000001, 0.0 ) ) );
		nodeVar323 = float2( ( ( object.nodeUniform59.x * 0.9781476007338057 ) - ( object.nodeUniform59.y * 0.20791169081775931 ) ), ( ( object.nodeUniform59.y * 0.9781476007338057 ) + ( object.nodeUniform59.x * 0.20791169081775931 ) ) );
		let nodeConst100 = ( nodeVar320 + object.nodeUniform10 );
		nodeVar324 = float2( dot( nodeConst100, nodeVar323 ), dot( nodeConst100, float2( ( - nodeVar323.y ), nodeVar323.x ) ) );
		let nodeConst101 = ( nodeVar324 + object.nodeUniform60 );
		nodeVar325 = ( float2( ( ( nodeConst101.x * 1.0 ) + ( nodeConst101.y * 0.0 ) ), ( ( nodeConst101.y * 1.0 ) - ( nodeConst101.x * 0.0 ) ) ) / float2( 40000.0 ) );
		let nodeConst102 = ( float2( ( - nodeVar322.y ), nodeVar322.x ) * float2( ( nodeVar319 * 0.006135923151542565 ) ) );
		let nodeConst103 = float2( dot( nodeConst102, nodeVar323 ), dot( nodeConst102, float2( ( - nodeVar323.y ), nodeVar323.x ) ) );
		nodeVar326 = ( float2( ( ( nodeConst103.x * 1.0 ) + ( nodeConst103.y * 0.0 ) ), ( ( nodeConst103.y * 1.0 ) - ( nodeConst103.x * 0.0 ) ) ) / float2( 40000.0 ) );
		let nodeConst104 = ( nodeVar322 * float2( ( ( nodeVar319 * 0.006135923151542565 ) / nodeVar321 ) ) );
		let nodeConst105 = float2( dot( nodeConst104, nodeVar323 ), dot( nodeConst104, float2( ( - nodeVar323.y ), nodeVar323.x ) ) );
		nodeVar327 = ( float2( ( ( nodeConst105.x * 1.0 ) + ( nodeConst105.y * 0.0 ) ), ( ( nodeConst105.y * 1.0 ) - ( nodeConst105.x * 0.0 ) ) ) / float2( 40000.0 ) );
		let nodeConst106 = ( length( nodeVar326 ) * 1024.0 );
		let nodeConst107 = ( length( nodeVar327 ) * 1024.0 );

		if (( ( nodeConst106 > nodeConst107 ) )) {

			nodeVar328 = nodeVar326;

		} else {

			nodeVar328 = nodeVar327;

		}

		nodeVar329 = nodeVar328;
		nodeVar330 = max( log2( max( min( nodeConst106, nodeConst107 ), ( max( nodeConst106, nodeConst107 ) / 3.0 ) ) ), 0.0 );
		nodeVar331 = textureSampleLevel( nodeUniform61, nodeUniform61_sampler, ( nodeVar325 + ( nodeVar329 * float2( -0.33333333333333337 ) ) ), nodeVar330 ).xy;
		nodeVar332 = textureSampleLevel( nodeUniform61, nodeUniform61_sampler, ( nodeVar325 + ( nodeVar329 * float2( 0.0 ) ) ), nodeVar330 ).xy;
		nodeVar333 = textureSampleLevel( nodeUniform61, nodeUniform61_sampler, ( nodeVar325 + ( nodeVar329 * float2( 0.33333333333333337 ) ) ), nodeVar330 ).xy;
		nodeVar334 = float3( ( ( ( ( float2( 0.0, 0.0 ) + nodeVar331 ) + nodeVar332 ) + nodeVar333 ) / float2( 3.0 ) ), nodeVar330 );
		let nodeConst108 = ( nodeVar324 + object.nodeUniform62 );
		nodeVar335 = ( float2( ( ( nodeConst108.x * 0.8775825618903728 ) + ( nodeConst108.y * 0.479425538604203 ) ), ( ( nodeConst108.y * 0.8775825618903728 ) - ( nodeConst108.x * 0.479425538604203 ) ) ) / float2( 92000.0 ) );
		let nodeConst109 = float2( dot( nodeConst102, nodeVar323 ), dot( nodeConst102, float2( ( - nodeVar323.y ), nodeVar323.x ) ) );
		nodeVar336 = ( float2( ( ( nodeConst109.x * 0.8775825618903728 ) + ( nodeConst109.y * 0.479425538604203 ) ), ( ( nodeConst109.y * 0.8775825618903728 ) - ( nodeConst109.x * 0.479425538604203 ) ) ) / float2( 92000.0 ) );
		let nodeConst110 = float2( dot( nodeConst104, nodeVar323 ), dot( nodeConst104, float2( ( - nodeVar323.y ), nodeVar323.x ) ) );
		nodeVar337 = ( float2( ( ( nodeConst110.x * 0.8775825618903728 ) + ( nodeConst110.y * 0.479425538604203 ) ), ( ( nodeConst110.y * 0.8775825618903728 ) - ( nodeConst110.x * 0.479425538604203 ) ) ) / float2( 92000.0 ) );
		let nodeConst111 = ( length( nodeVar336 ) * 1024.0 );
		let nodeConst112 = ( length( nodeVar337 ) * 1024.0 );

		if (( ( nodeConst111 > nodeConst112 ) )) {

			nodeVar338 = nodeVar336;

		} else {

			nodeVar338 = nodeVar337;

		}

		nodeVar339 = nodeVar338;
		nodeVar340 = max( log2( max( min( nodeConst111, nodeConst112 ), ( max( nodeConst111, nodeConst112 ) / 3.0 ) ) ), 0.0 );
		nodeVar341 = textureSampleLevel( nodeUniform61, nodeUniform61_sampler, ( nodeVar335 + ( nodeVar339 * float2( -0.33333333333333337 ) ) ), nodeVar340 ).xy;
		nodeVar342 = textureSampleLevel( nodeUniform61, nodeUniform61_sampler, ( nodeVar335 + ( nodeVar339 * float2( 0.0 ) ) ), nodeVar340 ).xy;
		nodeVar343 = textureSampleLevel( nodeUniform61, nodeUniform61_sampler, ( nodeVar335 + ( nodeVar339 * float2( 0.33333333333333337 ) ) ), nodeVar340 ).xy;
		nodeVar344 = float3( ( ( ( ( float2( 0.0, 0.0 ) + nodeVar341 ) + nodeVar342 ) + nodeVar343 ) / float2( 3.0 ) ), nodeVar340 );
		nodeVar345 = textureSampleLevel( nodeUniform66, nodeUniform66_sampler, ( ( nodeVar324 + object.nodeUniform67 ) / float2( 409600.0 ) ), 0.0 );
		let nodeConst113 = ( ( nodeVar334.x * 0.6 ) + ( nodeVar344.x * 0.4 ) );
		nodeVar346 = ( ( ( ( ( object.nodeUniform57 * object.nodeUniform63 ) * clamp( ( ( smoothstep( object.nodeUniform64, object.nodeUniform65, nodeVar345.x ) - ( ( 1.0 - nodeConst113 ) * object.nodeUniform68 ) ) / ( 1.0 - object.nodeUniform68 ) ), 0.0, 1.0 ) ) * ( ( ( ( nodeVar334.y * 0.6 ) + ( nodeVar344.y * 0.4 ) ) * object.nodeUniform69 ) + ( nodeConst113 * ( 1.0 - object.nodeUniform69 ) ) ) ) * lerp( 1.0, object.nodeUniform70, smoothstep( 1.0, 4.0, nodeVar334.z ) ) ) * ( object.nodeUniform71 / max( ( ( nodeVar319 * 0.006135923151542565 ) / nodeVar321 ), object.nodeUniform71 ) ) );
		nodeVar347 = exp( ( ( - nodeVar346 ) / max( nodeVar321, object.nodeUniform72 ) ) );
		nodeVar348 = ( object.nodeUniform58 / 1000.0 );
		nodeVar349 = atmoBsplineTaps( ( ( atmoMuSUnit( object.nodeUniform46.y ) * 88.0 ) + 0.5 ) );
		let nodeConst114 = ( 6360.0 + nodeVar348 );
		nodeVar350 = atmoMuTexel( nodeVar0.y, nodeConst114, 96.0 );
		nodeVar351 = atmoBsplineTaps( nodeVar350.x );
		nodeVar352 = clamp( nodeVar349.x, 0.5, 88.5 );
		nodeVar353 = clamp( nodeVar349.y, 0.5, 88.5 );
		nodeVar354 = ( clamp( nodeVar351.x, nodeVar350.y, nodeVar350.z ) / 96.0 );
		nodeVar355 = ( clamp( nodeVar351.y, nodeVar350.y, nodeVar350.z ) / 96.0 );
		nodeVar356 = ( sqrt( clamp( ( ( nodeConst114 - 6360.0 ) / 100.0 ), 0.0, 1.0 ) ) * 20.0 );
		nodeVar357 = floor( nodeVar356 );
		nodeVar358 = atmoBsplineWeights( ( nodeVar356 - nodeVar357 ) );
		nodeVar359 = float4( 0.0, 0.0, 0.0, 0.0 );
		nodeVar360 = ( clamp( ( nodeVar357 + -1.0 ), 0.0, 20.0 ) * 89.0 );
		let nodeConst115 = float2( ( ( nodeVar360 + nodeVar353 ) / 1869.0 ), nodeVar355 );
		nodeVar361 = textureSampleLevel( nodeUniform73, nodeUniform73_sampler, nodeConst115, 0.0 );
		let nodeConst116 = float2( ( ( nodeVar360 + nodeVar352 ) / 1869.0 ), nodeVar355 );
		nodeVar362 = textureSampleLevel( nodeUniform73, nodeUniform73_sampler, nodeConst116, 0.0 );
		let nodeConst117 = float2( ( ( nodeVar360 + nodeVar353 ) / 1869.0 ), nodeVar354 );
		nodeVar363 = textureSampleLevel( nodeUniform73, nodeUniform73_sampler, nodeConst117, 0.0 );
		let nodeConst118 = float2( ( ( nodeVar360 + nodeVar352 ) / 1869.0 ), nodeVar354 );
		nodeVar364 = textureSampleLevel( nodeUniform73, nodeUniform73_sampler, nodeConst118, 0.0 );
		nodeVar359 = ( nodeVar359 + ( lerp( lerp( nodeVar361, nodeVar362, nodeVar349.z ), lerp( nodeVar363, nodeVar364, nodeVar349.z ), nodeVar351.z ) * float4( nodeVar358.x ) ) );
		nodeVar365 = ( clamp( ( nodeVar357 + 0.0 ), 0.0, 20.0 ) * 89.0 );
		let nodeConst119 = float2( ( ( nodeVar365 + nodeVar353 ) / 1869.0 ), nodeVar355 );
		nodeVar366 = textureSampleLevel( nodeUniform73, nodeUniform73_sampler, nodeConst119, 0.0 );
		let nodeConst120 = float2( ( ( nodeVar365 + nodeVar352 ) / 1869.0 ), nodeVar355 );
		nodeVar367 = textureSampleLevel( nodeUniform73, nodeUniform73_sampler, nodeConst120, 0.0 );
		let nodeConst121 = float2( ( ( nodeVar365 + nodeVar353 ) / 1869.0 ), nodeVar354 );
		nodeVar368 = textureSampleLevel( nodeUniform73, nodeUniform73_sampler, nodeConst121, 0.0 );
		let nodeConst122 = float2( ( ( nodeVar365 + nodeVar352 ) / 1869.0 ), nodeVar354 );
		nodeVar369 = textureSampleLevel( nodeUniform73, nodeUniform73_sampler, nodeConst122, 0.0 );
		nodeVar359 = ( nodeVar359 + ( lerp( lerp( nodeVar366, nodeVar367, nodeVar349.z ), lerp( nodeVar368, nodeVar369, nodeVar349.z ), nodeVar351.z ) * float4( nodeVar358.y ) ) );
		nodeVar370 = ( clamp( ( nodeVar357 + 1.0 ), 0.0, 20.0 ) * 89.0 );
		let nodeConst123 = float2( ( ( nodeVar370 + nodeVar353 ) / 1869.0 ), nodeVar355 );
		nodeVar371 = textureSampleLevel( nodeUniform73, nodeUniform73_sampler, nodeConst123, 0.0 );
		let nodeConst124 = float2( ( ( nodeVar370 + nodeVar352 ) / 1869.0 ), nodeVar355 );
		nodeVar372 = textureSampleLevel( nodeUniform73, nodeUniform73_sampler, nodeConst124, 0.0 );
		let nodeConst125 = float2( ( ( nodeVar370 + nodeVar353 ) / 1869.0 ), nodeVar354 );
		nodeVar373 = textureSampleLevel( nodeUniform73, nodeUniform73_sampler, nodeConst125, 0.0 );
		let nodeConst126 = float2( ( ( nodeVar370 + nodeVar352 ) / 1869.0 ), nodeVar354 );
		nodeVar374 = textureSampleLevel( nodeUniform73, nodeUniform73_sampler, nodeConst126, 0.0 );
		nodeVar359 = ( nodeVar359 + ( lerp( lerp( nodeVar371, nodeVar372, nodeVar349.z ), lerp( nodeVar373, nodeVar374, nodeVar349.z ), nodeVar351.z ) * float4( nodeVar358.z ) ) );
		nodeVar375 = ( clamp( ( nodeVar357 + 2.0 ), 0.0, 20.0 ) * 89.0 );
		let nodeConst127 = float2( ( ( nodeVar375 + nodeVar353 ) / 1869.0 ), nodeVar355 );
		nodeVar376 = textureSampleLevel( nodeUniform73, nodeUniform73_sampler, nodeConst127, 0.0 );
		let nodeConst128 = float2( ( ( nodeVar375 + nodeVar352 ) / 1869.0 ), nodeVar355 );
		nodeVar377 = textureSampleLevel( nodeUniform73, nodeUniform73_sampler, nodeConst128, 0.0 );
		let nodeConst129 = float2( ( ( nodeVar375 + nodeVar353 ) / 1869.0 ), nodeVar354 );
		nodeVar378 = textureSampleLevel( nodeUniform73, nodeUniform73_sampler, nodeConst129, 0.0 );
		let nodeConst130 = float2( ( ( nodeVar375 + nodeVar352 ) / 1869.0 ), nodeVar354 );
		nodeVar379 = textureSampleLevel( nodeUniform73, nodeUniform73_sampler, nodeConst130, 0.0 );
		nodeVar359 = ( nodeVar359 + ( lerp( lerp( nodeVar376, nodeVar377, nodeVar349.z ), lerp( nodeVar378, nodeVar379, nodeVar349.z ), nodeVar351.z ) * float4( nodeVar358.w ) ) );
		nodeVar380 = nodeVar359;
		nodeVar381 = atmoBsplineTaps( ( ( atmoMuSUnit( object.nodeUniform46.y ) * 88.0 ) + 0.5 ) );
		nodeVar382 = atmoMuTexel( nodeVar0.y, nodeConst114, 96.0 );
		nodeVar383 = atmoBsplineTaps( nodeVar382.x );
		nodeVar384 = clamp( nodeVar381.x, 0.5, 88.5 );
		nodeVar385 = clamp( nodeVar381.y, 0.5, 88.5 );
		nodeVar386 = ( clamp( nodeVar383.x, nodeVar382.y, nodeVar382.z ) / 96.0 );
		nodeVar387 = ( clamp( nodeVar383.y, nodeVar382.y, nodeVar382.z ) / 96.0 );
		nodeVar388 = ( sqrt( clamp( ( ( nodeConst114 - 6360.0 ) / 100.0 ), 0.0, 1.0 ) ) * 20.0 );
		nodeVar389 = floor( nodeVar388 );
		nodeVar390 = atmoBsplineWeights( ( nodeVar388 - nodeVar389 ) );
		nodeVar391 = float4( 0.0, 0.0, 0.0, 0.0 );
		nodeVar392 = ( clamp( ( nodeVar389 + -1.0 ), 0.0, 20.0 ) * 89.0 );
		let nodeConst131 = float2( ( ( nodeVar392 + nodeVar385 ) / 1869.0 ), nodeVar387 );
		nodeVar393 = textureSampleLevel( nodeUniform74, nodeUniform74_sampler, nodeConst131, 0.0 ).xy;
		let nodeConst132 = float2( ( ( nodeVar392 + nodeVar384 ) / 1869.0 ), nodeVar387 );
		nodeVar394 = textureSampleLevel( nodeUniform74, nodeUniform74_sampler, nodeConst132, 0.0 ).xy;
		let nodeConst133 = float2( ( ( nodeVar392 + nodeVar385 ) / 1869.0 ), nodeVar386 );
		nodeVar395 = textureSampleLevel( nodeUniform74, nodeUniform74_sampler, nodeConst133, 0.0 ).xy;
		let nodeConst134 = float2( ( ( nodeVar392 + nodeVar384 ) / 1869.0 ), nodeVar386 );
		nodeVar396 = textureSampleLevel( nodeUniform74, nodeUniform74_sampler, nodeConst134, 0.0 ).xy;
		nodeVar391 = ( nodeVar391 + float4( float3( ( lerp( lerp( nodeVar393, nodeVar394, nodeVar381.z ), lerp( nodeVar395, nodeVar396, nodeVar381.z ), nodeVar383.z ) * float2( nodeVar390.x ) ), 0.0 ), 1.0 ) );
		nodeVar397 = ( clamp( ( nodeVar389 + 0.0 ), 0.0, 20.0 ) * 89.0 );
		let nodeConst135 = float2( ( ( nodeVar397 + nodeVar385 ) / 1869.0 ), nodeVar387 );
		nodeVar398 = textureSampleLevel( nodeUniform74, nodeUniform74_sampler, nodeConst135, 0.0 ).xy;
		let nodeConst136 = float2( ( ( nodeVar397 + nodeVar384 ) / 1869.0 ), nodeVar387 );
		nodeVar399 = textureSampleLevel( nodeUniform74, nodeUniform74_sampler, nodeConst136, 0.0 ).xy;
		let nodeConst137 = float2( ( ( nodeVar397 + nodeVar385 ) / 1869.0 ), nodeVar386 );
		nodeVar400 = textureSampleLevel( nodeUniform74, nodeUniform74_sampler, nodeConst137, 0.0 ).xy;
		let nodeConst138 = float2( ( ( nodeVar397 + nodeVar384 ) / 1869.0 ), nodeVar386 );
		nodeVar401 = textureSampleLevel( nodeUniform74, nodeUniform74_sampler, nodeConst138, 0.0 ).xy;
		nodeVar391 = ( nodeVar391 + float4( float3( ( lerp( lerp( nodeVar398, nodeVar399, nodeVar381.z ), lerp( nodeVar400, nodeVar401, nodeVar381.z ), nodeVar383.z ) * float2( nodeVar390.y ) ), 0.0 ), 1.0 ) );
		nodeVar402 = ( clamp( ( nodeVar389 + 1.0 ), 0.0, 20.0 ) * 89.0 );
		let nodeConst139 = float2( ( ( nodeVar402 + nodeVar385 ) / 1869.0 ), nodeVar387 );
		nodeVar403 = textureSampleLevel( nodeUniform74, nodeUniform74_sampler, nodeConst139, 0.0 ).xy;
		let nodeConst140 = float2( ( ( nodeVar402 + nodeVar384 ) / 1869.0 ), nodeVar387 );
		nodeVar404 = textureSampleLevel( nodeUniform74, nodeUniform74_sampler, nodeConst140, 0.0 ).xy;
		let nodeConst141 = float2( ( ( nodeVar402 + nodeVar385 ) / 1869.0 ), nodeVar386 );
		nodeVar405 = textureSampleLevel( nodeUniform74, nodeUniform74_sampler, nodeConst141, 0.0 ).xy;
		let nodeConst142 = float2( ( ( nodeVar402 + nodeVar384 ) / 1869.0 ), nodeVar386 );
		nodeVar406 = textureSampleLevel( nodeUniform74, nodeUniform74_sampler, nodeConst142, 0.0 ).xy;
		nodeVar391 = ( nodeVar391 + float4( float3( ( lerp( lerp( nodeVar403, nodeVar404, nodeVar381.z ), lerp( nodeVar405, nodeVar406, nodeVar381.z ), nodeVar383.z ) * float2( nodeVar390.z ) ), 0.0 ), 1.0 ) );
		nodeVar407 = ( clamp( ( nodeVar389 + 2.0 ), 0.0, 20.0 ) * 89.0 );
		let nodeConst143 = float2( ( ( nodeVar407 + nodeVar385 ) / 1869.0 ), nodeVar387 );
		nodeVar408 = textureSampleLevel( nodeUniform74, nodeUniform74_sampler, nodeConst143, 0.0 ).xy;
		let nodeConst144 = float2( ( ( nodeVar407 + nodeVar384 ) / 1869.0 ), nodeVar387 );
		nodeVar409 = textureSampleLevel( nodeUniform74, nodeUniform74_sampler, nodeConst144, 0.0 ).xy;
		let nodeConst145 = float2( ( ( nodeVar407 + nodeVar385 ) / 1869.0 ), nodeVar386 );
		nodeVar410 = textureSampleLevel( nodeUniform74, nodeUniform74_sampler, nodeConst145, 0.0 ).xy;
		let nodeConst146 = float2( ( ( nodeVar407 + nodeVar384 ) / 1869.0 ), nodeVar386 );
		nodeVar411 = textureSampleLevel( nodeUniform74, nodeUniform74_sampler, nodeConst146, 0.0 ).xy;
		nodeVar391 = ( nodeVar391 + float4( float3( ( lerp( lerp( nodeVar408, nodeVar409, nodeVar381.z ), lerp( nodeVar410, nodeVar411, nodeVar381.z ), nodeVar383.z ) * float2( nodeVar390.w ) ), 0.0 ), 1.0 ) );
		nodeVar412 = nodeVar391;
		nodeVar413 = atmoBsplineTaps( ( ( atmoMuSUnit( object.nodeUniform47.y ) * 88.0 ) + 0.5 ) );
		let nodeConst147 = ( 6360.0 + nodeVar348 );
		nodeVar414 = atmoMuTexel( nodeVar0.y, nodeConst147, 96.0 );
		nodeVar415 = atmoBsplineTaps( nodeVar414.x );
		nodeVar416 = clamp( nodeVar413.x, 0.5, 88.5 );
		nodeVar417 = clamp( nodeVar413.y, 0.5, 88.5 );
		nodeVar418 = ( clamp( nodeVar415.x, nodeVar414.y, nodeVar414.z ) / 96.0 );
		nodeVar419 = ( clamp( nodeVar415.y, nodeVar414.y, nodeVar414.z ) / 96.0 );
		nodeVar420 = ( sqrt( clamp( ( ( nodeConst147 - 6360.0 ) / 100.0 ), 0.0, 1.0 ) ) * 20.0 );
		nodeVar421 = floor( nodeVar420 );
		nodeVar422 = atmoBsplineWeights( ( nodeVar420 - nodeVar421 ) );
		nodeVar423 = float4( 0.0, 0.0, 0.0, 0.0 );
		nodeVar424 = ( clamp( ( nodeVar421 + -1.0 ), 0.0, 20.0 ) * 89.0 );
		let nodeConst148 = float2( ( ( nodeVar424 + nodeVar417 ) / 1869.0 ), nodeVar419 );
		nodeVar425 = textureSampleLevel( nodeUniform73, nodeUniform73_sampler, nodeConst148, 0.0 );
		let nodeConst149 = float2( ( ( nodeVar424 + nodeVar416 ) / 1869.0 ), nodeVar419 );
		nodeVar426 = textureSampleLevel( nodeUniform73, nodeUniform73_sampler, nodeConst149, 0.0 );
		let nodeConst150 = float2( ( ( nodeVar424 + nodeVar417 ) / 1869.0 ), nodeVar418 );
		nodeVar427 = textureSampleLevel( nodeUniform73, nodeUniform73_sampler, nodeConst150, 0.0 );
		let nodeConst151 = float2( ( ( nodeVar424 + nodeVar416 ) / 1869.0 ), nodeVar418 );
		nodeVar428 = textureSampleLevel( nodeUniform73, nodeUniform73_sampler, nodeConst151, 0.0 );
		nodeVar423 = ( nodeVar423 + ( lerp( lerp( nodeVar425, nodeVar426, nodeVar413.z ), lerp( nodeVar427, nodeVar428, nodeVar413.z ), nodeVar415.z ) * float4( nodeVar422.x ) ) );
		nodeVar429 = ( clamp( ( nodeVar421 + 0.0 ), 0.0, 20.0 ) * 89.0 );
		let nodeConst152 = float2( ( ( nodeVar429 + nodeVar417 ) / 1869.0 ), nodeVar419 );
		nodeVar430 = textureSampleLevel( nodeUniform73, nodeUniform73_sampler, nodeConst152, 0.0 );
		let nodeConst153 = float2( ( ( nodeVar429 + nodeVar416 ) / 1869.0 ), nodeVar419 );
		nodeVar431 = textureSampleLevel( nodeUniform73, nodeUniform73_sampler, nodeConst153, 0.0 );
		let nodeConst154 = float2( ( ( nodeVar429 + nodeVar417 ) / 1869.0 ), nodeVar418 );
		nodeVar432 = textureSampleLevel( nodeUniform73, nodeUniform73_sampler, nodeConst154, 0.0 );
		let nodeConst155 = float2( ( ( nodeVar429 + nodeVar416 ) / 1869.0 ), nodeVar418 );
		nodeVar433 = textureSampleLevel( nodeUniform73, nodeUniform73_sampler, nodeConst155, 0.0 );
		nodeVar423 = ( nodeVar423 + ( lerp( lerp( nodeVar430, nodeVar431, nodeVar413.z ), lerp( nodeVar432, nodeVar433, nodeVar413.z ), nodeVar415.z ) * float4( nodeVar422.y ) ) );
		nodeVar434 = ( clamp( ( nodeVar421 + 1.0 ), 0.0, 20.0 ) * 89.0 );
		let nodeConst156 = float2( ( ( nodeVar434 + nodeVar417 ) / 1869.0 ), nodeVar419 );
		nodeVar435 = textureSampleLevel( nodeUniform73, nodeUniform73_sampler, nodeConst156, 0.0 );
		let nodeConst157 = float2( ( ( nodeVar434 + nodeVar416 ) / 1869.0 ), nodeVar419 );
		nodeVar436 = textureSampleLevel( nodeUniform73, nodeUniform73_sampler, nodeConst157, 0.0 );
		let nodeConst158 = float2( ( ( nodeVar434 + nodeVar417 ) / 1869.0 ), nodeVar418 );
		nodeVar437 = textureSampleLevel( nodeUniform73, nodeUniform73_sampler, nodeConst158, 0.0 );
		let nodeConst159 = float2( ( ( nodeVar434 + nodeVar416 ) / 1869.0 ), nodeVar418 );
		nodeVar438 = textureSampleLevel( nodeUniform73, nodeUniform73_sampler, nodeConst159, 0.0 );
		nodeVar423 = ( nodeVar423 + ( lerp( lerp( nodeVar435, nodeVar436, nodeVar413.z ), lerp( nodeVar437, nodeVar438, nodeVar413.z ), nodeVar415.z ) * float4( nodeVar422.z ) ) );
		nodeVar439 = ( clamp( ( nodeVar421 + 2.0 ), 0.0, 20.0 ) * 89.0 );
		let nodeConst160 = float2( ( ( nodeVar439 + nodeVar417 ) / 1869.0 ), nodeVar419 );
		nodeVar440 = textureSampleLevel( nodeUniform73, nodeUniform73_sampler, nodeConst160, 0.0 );
		let nodeConst161 = float2( ( ( nodeVar439 + nodeVar416 ) / 1869.0 ), nodeVar419 );
		nodeVar441 = textureSampleLevel( nodeUniform73, nodeUniform73_sampler, nodeConst161, 0.0 );
		let nodeConst162 = float2( ( ( nodeVar439 + nodeVar417 ) / 1869.0 ), nodeVar418 );
		nodeVar442 = textureSampleLevel( nodeUniform73, nodeUniform73_sampler, nodeConst162, 0.0 );
		let nodeConst163 = float2( ( ( nodeVar439 + nodeVar416 ) / 1869.0 ), nodeVar418 );
		nodeVar443 = textureSampleLevel( nodeUniform73, nodeUniform73_sampler, nodeConst163, 0.0 );
		nodeVar423 = ( nodeVar423 + ( lerp( lerp( nodeVar440, nodeVar441, nodeVar413.z ), lerp( nodeVar442, nodeVar443, nodeVar413.z ), nodeVar415.z ) * float4( nodeVar422.w ) ) );
		nodeVar444 = nodeVar423;
		nodeVar445 = atmoBsplineTaps( ( ( atmoMuSUnit( object.nodeUniform47.y ) * 88.0 ) + 0.5 ) );
		nodeVar446 = atmoMuTexel( nodeVar0.y, nodeConst147, 96.0 );
		nodeVar447 = atmoBsplineTaps( nodeVar446.x );
		nodeVar448 = clamp( nodeVar445.x, 0.5, 88.5 );
		nodeVar449 = clamp( nodeVar445.y, 0.5, 88.5 );
		nodeVar450 = ( clamp( nodeVar447.x, nodeVar446.y, nodeVar446.z ) / 96.0 );
		nodeVar451 = ( clamp( nodeVar447.y, nodeVar446.y, nodeVar446.z ) / 96.0 );
		nodeVar452 = ( sqrt( clamp( ( ( nodeConst147 - 6360.0 ) / 100.0 ), 0.0, 1.0 ) ) * 20.0 );
		nodeVar453 = floor( nodeVar452 );
		nodeVar454 = atmoBsplineWeights( ( nodeVar452 - nodeVar453 ) );
		nodeVar455 = float4( 0.0, 0.0, 0.0, 0.0 );
		nodeVar456 = ( clamp( ( nodeVar453 + -1.0 ), 0.0, 20.0 ) * 89.0 );
		let nodeConst164 = float2( ( ( nodeVar456 + nodeVar449 ) / 1869.0 ), nodeVar451 );
		nodeVar457 = textureSampleLevel( nodeUniform74, nodeUniform74_sampler, nodeConst164, 0.0 ).xy;
		let nodeConst165 = float2( ( ( nodeVar456 + nodeVar448 ) / 1869.0 ), nodeVar451 );
		nodeVar458 = textureSampleLevel( nodeUniform74, nodeUniform74_sampler, nodeConst165, 0.0 ).xy;
		let nodeConst166 = float2( ( ( nodeVar456 + nodeVar449 ) / 1869.0 ), nodeVar450 );
		nodeVar459 = textureSampleLevel( nodeUniform74, nodeUniform74_sampler, nodeConst166, 0.0 ).xy;
		let nodeConst167 = float2( ( ( nodeVar456 + nodeVar448 ) / 1869.0 ), nodeVar450 );
		nodeVar460 = textureSampleLevel( nodeUniform74, nodeUniform74_sampler, nodeConst167, 0.0 ).xy;
		nodeVar455 = ( nodeVar455 + float4( float3( ( lerp( lerp( nodeVar457, nodeVar458, nodeVar445.z ), lerp( nodeVar459, nodeVar460, nodeVar445.z ), nodeVar447.z ) * float2( nodeVar454.x ) ), 0.0 ), 1.0 ) );
		nodeVar461 = ( clamp( ( nodeVar453 + 0.0 ), 0.0, 20.0 ) * 89.0 );
		let nodeConst168 = float2( ( ( nodeVar461 + nodeVar449 ) / 1869.0 ), nodeVar451 );
		nodeVar462 = textureSampleLevel( nodeUniform74, nodeUniform74_sampler, nodeConst168, 0.0 ).xy;
		let nodeConst169 = float2( ( ( nodeVar461 + nodeVar448 ) / 1869.0 ), nodeVar451 );
		nodeVar463 = textureSampleLevel( nodeUniform74, nodeUniform74_sampler, nodeConst169, 0.0 ).xy;
		let nodeConst170 = float2( ( ( nodeVar461 + nodeVar449 ) / 1869.0 ), nodeVar450 );
		nodeVar464 = textureSampleLevel( nodeUniform74, nodeUniform74_sampler, nodeConst170, 0.0 ).xy;
		let nodeConst171 = float2( ( ( nodeVar461 + nodeVar448 ) / 1869.0 ), nodeVar450 );
		nodeVar465 = textureSampleLevel( nodeUniform74, nodeUniform74_sampler, nodeConst171, 0.0 ).xy;
		nodeVar455 = ( nodeVar455 + float4( float3( ( lerp( lerp( nodeVar462, nodeVar463, nodeVar445.z ), lerp( nodeVar464, nodeVar465, nodeVar445.z ), nodeVar447.z ) * float2( nodeVar454.y ) ), 0.0 ), 1.0 ) );
		nodeVar466 = ( clamp( ( nodeVar453 + 1.0 ), 0.0, 20.0 ) * 89.0 );
		let nodeConst172 = float2( ( ( nodeVar466 + nodeVar449 ) / 1869.0 ), nodeVar451 );
		nodeVar467 = textureSampleLevel( nodeUniform74, nodeUniform74_sampler, nodeConst172, 0.0 ).xy;
		let nodeConst173 = float2( ( ( nodeVar466 + nodeVar448 ) / 1869.0 ), nodeVar451 );
		nodeVar468 = textureSampleLevel( nodeUniform74, nodeUniform74_sampler, nodeConst173, 0.0 ).xy;
		let nodeConst174 = float2( ( ( nodeVar466 + nodeVar449 ) / 1869.0 ), nodeVar450 );
		nodeVar469 = textureSampleLevel( nodeUniform74, nodeUniform74_sampler, nodeConst174, 0.0 ).xy;
		let nodeConst175 = float2( ( ( nodeVar466 + nodeVar448 ) / 1869.0 ), nodeVar450 );
		nodeVar470 = textureSampleLevel( nodeUniform74, nodeUniform74_sampler, nodeConst175, 0.0 ).xy;
		nodeVar455 = ( nodeVar455 + float4( float3( ( lerp( lerp( nodeVar467, nodeVar468, nodeVar445.z ), lerp( nodeVar469, nodeVar470, nodeVar445.z ), nodeVar447.z ) * float2( nodeVar454.z ) ), 0.0 ), 1.0 ) );
		nodeVar471 = ( clamp( ( nodeVar453 + 2.0 ), 0.0, 20.0 ) * 89.0 );
		let nodeConst176 = float2( ( ( nodeVar471 + nodeVar449 ) / 1869.0 ), nodeVar451 );
		nodeVar472 = textureSampleLevel( nodeUniform74, nodeUniform74_sampler, nodeConst176, 0.0 ).xy;
		let nodeConst177 = float2( ( ( nodeVar471 + nodeVar448 ) / 1869.0 ), nodeVar451 );
		nodeVar473 = textureSampleLevel( nodeUniform74, nodeUniform74_sampler, nodeConst177, 0.0 ).xy;
		let nodeConst178 = float2( ( ( nodeVar471 + nodeVar449 ) / 1869.0 ), nodeVar450 );
		nodeVar474 = textureSampleLevel( nodeUniform74, nodeUniform74_sampler, nodeConst178, 0.0 ).xy;
		let nodeConst179 = float2( ( ( nodeVar471 + nodeVar448 ) / 1869.0 ), nodeVar450 );
		nodeVar475 = textureSampleLevel( nodeUniform74, nodeUniform74_sampler, nodeConst179, 0.0 ).xy;
		nodeVar455 = ( nodeVar455 + float4( float3( ( lerp( lerp( nodeVar472, nodeVar473, nodeVar445.z ), lerp( nodeVar474, nodeVar475, nodeVar445.z ), nodeVar447.z ) * float2( nodeVar454.w ) ), 0.0 ), 1.0 ) );
		nodeVar476 = nodeVar455;
		nodeVar477 = ( 0.2775000000000001 / ( pow( max( ( 1.7225 - ( object.nodeUniform75 * 1.7 ) ), 0.001 ), 1.5 ) * 12.566370614359172 ) );
		nodeVar478 = ( asin( clamp( object.nodeUniform46.y, -1.0, 1.0 ) ) + ( dot( nodeVar320, ( object.nodeUniform46.xz / float2( max( length( object.nodeUniform46.xz ), 0.0001 ) ) ) ) / object.nodeUniform76 ) );
		nodeVar479 = ( 6360.0 + nodeVar348 );
		nodeVar480 = exp( ( ( ( - nodeVar346 ) / max( object.nodeUniform46.y, 0.1 ) ) * 0.5 ) );
		nodeVar481 = dot( nodeVar0, object.nodeUniform46 );
		nodeVar482 = exp( ( ( ( - nodeVar346 ) / max( object.nodeUniform47.y, 0.1 ) ) * 0.5 ) );
		nodeVar483 = dot( nodeVar0, object.nodeUniform47 );
		let nodeConst180 = max( nodeVar348, 0.0 );
		nodeVar484 = atmoMuTexel( nodeVar0.y, ( nodeConst180 + 6360.0 ), 256.0 );
		let nodeConst181 = max( nodeVar348, 0.0 );
		nodeVar485 = atmoMuTexel( nodeVar0.y, ( nodeConst181 + 6360.0 ), 256.0 );
		let nodeConst182 = atmoTransmittanceUV( nodeVar479, max( sin( clamp( nodeVar478, -1.5707963267948966, 1.5707963267948966 ) ), ( ( - sqrt( max( ( 1.0 - ( 40449600.0 / ( nodeVar479 * nodeVar479 ) ) ), 0.0 ) ) ) + 0.0001 ) ) );
		nodeVar486 = textureSampleLevel( nodeUniform77, nodeUniform77_sampler, nodeConst182, 0.0 );
		let nodeConst183 = ( ( nodeVar486.xyz * object.nodeUniform78 ) * float3( smoothstep( 0.0, ( object.nodeUniform79 * 0.017453292519943295 ), ( ( nodeVar478 + acos( ( 6360000.0 / ( object.nodeUniform58 + 6360000.0 ) ) ) ) + 0.00935 ) ) ) );
		let nodeConst184 = ( float3( nodeVar444.w, nodeVar476.x, nodeVar476.y ) * float3( object.nodeUniform54 ) );
		let nodeConst185 = lerp( nodeConst184, float3( dot( nodeConst184, float3( 0.2126, 0.7152, 0.0722 ) ) ), object.nodeUniform80 );
		let nodeConst186 = ( nodeVar380.xyz * float3( atmoSkyRayleighPhase( dot( nodeVar0, object.nodeUniform46 ), object.nodeUniform48 ) ) );
		let nodeConst187 = float2( ( clamp( nodeVar484.x, nodeVar484.y, nodeVar484.z ) / 256.0 ), ( ( clamp( ( ( sqrt( sqrt( clamp( ( ( nodeConst180 - 0.002 ) / ( object.nodeUniform86 - 0.002 ) ), 0.0, 1.0 ) ) ) * 31.0 ) + 0.5 ), 0.5, 31.5 ) + 0.0 ) / 64.0 ) );
		nodeVar487 = textureSampleLevel( nodeUniform85, nodeUniform85_sampler, nodeConst187, 0.0 ).x;
		let nodeConst188 = ( ( nodeVar444.xyz * float3( object.nodeUniform53 ) ) * float3( atmoSkyRayleighPhase( dot( nodeVar0, object.nodeUniform47 ), object.nodeUniform48 ) ) );
		let nodeConst189 = float2( ( clamp( nodeVar485.x, nodeVar485.y, nodeVar485.z ) / 256.0 ), ( ( clamp( ( ( sqrt( sqrt( clamp( ( ( nodeConst181 - 0.002 ) / ( object.nodeUniform86 - 0.002 ) ), 0.0, 1.0 ) ) ) * 31.0 ) + 0.5 ), 0.5, 31.5 ) + 32.0 ) / 64.0 ) );
		nodeVar488 = textureSampleLevel( nodeUniform85, nodeUniform85_sampler, nodeConst189, 0.0 ).x;
		nodeVar318 = float4( ( ( ( ( ( lerp( nodeConst183, float3( dot( nodeConst183, float3( 0.2126, 0.7152, 0.0722 ) ) ), object.nodeUniform80 ) * float3( ( lerp( ( ( 0.9775 / ( pow( max( ( 1.0225 - ( nodeVar481 * -0.3 ) ), 0.001 ), 1.5 ) * 12.566370614359172 ) ) * 2.16 ), min( ( 0.2775000000000001 / ( pow( max( ( 1.7225 - ( nodeVar481 * 1.7 ) ), 0.001 ), 1.5 ) * 12.566370614359172 ) ), nodeVar477 ), smoothstep( 0.0, 1.0, ( nodeVar480 * nodeVar347 ) ) ) * nodeVar480 ) ) ) + ( ( nodeConst185 / float3( max( dot( nodeConst185, float3( 0.2126, 0.7152, 0.0722 ) ), 1e-20 ) ) ) * float3( ( object.nodeUniform81 * ( lerp( ( ( 0.9775 / ( pow( max( ( 1.0225 - ( nodeVar483 * -0.3 ) ), 0.001 ), 1.5 ) * 12.566370614359172 ) ) * 2.16 ), min( ( 0.2775000000000001 / ( pow( max( ( 1.7225 - ( nodeVar483 * 1.7 ) ), 0.001 ), 1.5 ) * 12.566370614359172 ) ), nodeVar477 ), smoothstep( 0.0, 1.0, ( nodeVar482 * nodeVar347 ) ) ) * nodeVar482 ) ) ) ) ) * object.nodeUniform82 ) + ( ( ( ( ( ( lerp( nodeConst186, float3( dot( nodeConst186, float3( 0.2126, 0.7152, 0.0722 ) ) ), object.nodeUniform83 ) * float3( ( ( atmoLitShare( nodeConst180, nodeVar0, object.nodeUniform46 ) + object.nodeUniform84 ) / max( ( nodeVar487 + object.nodeUniform84 ), 0.000001 ) ) ) ) * object.nodeUniform52 ) + ( ( lerp( nodeConst188, float3( dot( nodeConst188, float3( 0.2126, 0.7152, 0.0722 ) ) ), object.nodeUniform83 ) * float3( ( ( atmoLitShare( nodeConst181, nodeVar0, object.nodeUniform47 ) + object.nodeUniform84 ) / max( ( nodeVar488 + object.nodeUniform84 ), 0.000001 ) ) ) ) * object.nodeUniform55 ) ) + object.nodeUniform35 ) * float3( ( object.nodeUniform87 * object.nodeUniform36 ) ) ) * object.nodeUniform88 ) ) * float3( ( 1.0 - nodeVar347 ) ) ), nodeVar347 );
		

	}

	// Far-field artistic aerial fade: preserve nearby clouds, but do not let
	// long grazing rays turn the periodic weather field into a dense carpet.
	// Scale premultiplied radiance and opacity together to preserve compositing.
	let distantVisibility = exp2(-max(nodeVar1 - 35000.0, 0.0) / 20000.0);
	nodeVar3 = nodeVar3 * distantVisibility;
	nodeVar10 = 1.0 - (1.0 - nodeVar10) * distantVisibility;
	// Cheap continuation of the cloud layer beyond the useful detailed march.
	// Optical depth, rather than linear coverage, makes the veil visible even
	// for fair-weather presets. Begin the transition before the hard limit.
	let veilStart = min(cloudLimit - 20000.0, 45000.0);
	let veilEnd = min(cloudLimit, 100000.0);
	let veilLength = max(cloudShellExit - max(nodeVar1, veilStart), 0.0);
	let veilOpticalDepth = clamp(object.nodeUniform5, 0.0, 1.0) * veilLength / 10000.0;
	let horizonStrength = clamp(object.engineHorizonCloud, 0.0, 1.0)
	    * (1.0 - exp(-veilOpticalDepth))
	    * smoothstep(veilStart, veilEnd, nodeVar1)
	    * smoothstep(-0.003, 0.0, nodeVar0.y);
	let horizonColor = max((cloudColumnTopRead[1u].xyz + object.nodeUniform35) * object.nodeUniform36 * 1.393, float3(0.0));
	// Add radiance behind the detailed clouds without inventing opacity or depth.
	// The sky, including sun/moon glow, retains its existing transmittance.
	let horizonWeight = nodeVar10 * horizonStrength;
	nodeVar3 = nodeVar3 + horizonColor * horizonWeight;
	let nodeConst190 = float4( nodeVar200, nodeVar202 );
	let nodeConst191 = float4( nodeVar3, clamp( ( ( nodeVar10 - 0.003 ) / 0.997 ), 0.0, 1.0 ) );
	let nodeConst192 = float4( ( nodeConst191.xyz + ( nodeVar318.xyz * float3( nodeConst191.w ) ) ), ( nodeConst191.w * nodeVar318.w ) );
	let nodeConst193 = float4( ( nodeConst190.xyz + ( nodeConst192.xyz * float3( nodeConst190.w ) ) ), ( nodeConst190.w * nodeConst192.w ) );
	textureStore( nodeUniform89, uint2( int2( int( nodeConst0 ), int( nodeConst1 ) ) ), float4( min( ( ( nodeConst193.xyz * float3( object.nodeUniform90 ) ) * float3( object.nodeUniform91 ) ), float3( 32768.0, 32768.0, 32768.0 ) ), nodeConst193.w ) );
}
