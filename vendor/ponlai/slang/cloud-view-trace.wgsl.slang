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
    float nodeUniform11;
    float3 nodeUniform12;
    float3 nodeUniform13;
    float nodeUniform14;
    float nodeUniform15;
    float nodeUniform16;
    float3 nodeUniform17;
    float nodeUniform18;
    float nodeUniform19;
    float nodeUniform20;
    float nodeUniform21;
    float2 nodeUniform22;
    float2 nodeUniform23;
    float3x3 nodeUniform25;
    float nodeUniform26;
    float2 nodeUniform28;
    float nodeUniform29;
    float4 nodeUniform31;
    float2 nodeUniform32;
    float4 nodeUniform33;
    float2 nodeUniform34;
    float4 nodeUniform35;
    float2 nodeUniform36;
    float4 nodeUniform37;
    float2 nodeUniform38;
    float4 nodeUniform39;
    float2 nodeUniform40;
    float4 nodeUniform41;
    float2 nodeUniform42;
    float nodeUniform43;
    float nodeUniform44;
    float nodeUniform45;
    float3 nodeUniform46;
    float4 nodeUniform47;
    float3 nodeUniform48;
    float4 nodeUniform49;
    float3 nodeUniform50;
    float4 nodeUniform51;
    float3 nodeUniform52;
    float4 nodeUniform53;
    float3 nodeUniform54;
    float nodeUniform55;
    float3 nodeUniform57;
    float nodeUniform58;
    float nodeUniform59;
    float nodeUniform60;
    float nodeUniform61;
    float nodeUniform62;
    float nodeUniform64;
    float nodeUniform65;
    float3 nodeUniform68;
    float3 nodeUniform69;
    float nodeUniform70;
    float nodeUniform71;
    float nodeUniform72;
    float nodeUniform73;
    float3 nodeUniform74;
    float nodeUniform75;
    float nodeUniform76;
    float3 nodeUniform77;
    float nodeUniform78;
    float nodeUniform80;
    uint nodeUniform83;
    float engineHorizonCloud;
    // DinurdoJK: first instance of a banded dispatch (0 for a whole dispatch).
    uint engineIndexBase;
};

static uint instanceIndex = (uint)0;

[[vk::binding(1, 0)]] Texture2D<float4> nodeUniform24 : register(t1, space0);

[[vk::binding(2, 0)]] SamplerState nodeUniform27_sampler : register(s2, space0);

[[vk::binding(3, 0)]] Texture2D<float4> nodeUniform27 : register(t3, space0);

[[vk::binding(4, 0)]] SamplerState nodeUniform30_sampler : register(s4, space0);

[[vk::binding(5, 0)]] Texture3D<float4> nodeUniform30 : register(t5, space0);

[[vk::binding(7, 0)]] SamplerState nodeUniform63_sampler : register(s7, space0);

[[vk::binding(8, 0)]] Texture2D<float4> nodeUniform63 : register(t8, space0);

[[vk::binding(9, 0)]] SamplerState nodeUniform66_sampler : register(s9, space0);

[[vk::binding(10, 0)]] Texture2D<float4> nodeUniform66 : register(t10, space0);

[[vk::binding(11, 0)]] SamplerState nodeUniform67_sampler : register(s11, space0);

[[vk::binding(12, 0)]] Texture2D<float4> nodeUniform67 : register(t12, space0);

[[vk::binding(13, 0)]] [[vk::image_format("rgba16f")]] RWTexture2D<float4> nodeUniform79 : register(u13, space0);

[[vk::binding(14, 0)]] [[vk::image_format("rgba16f")]] RWTexture2D<float4> nodeUniform81 : register(u14, space0);

[[vk::binding(15, 0)]] [[vk::image_format("rgba16f")]] RWTexture2D<float4> nodeUniform82 : register(u15, space0);

[[vk::binding(6, 0)]] StructuredBuffer<float4> cloudColumnTopRead : register(t6, space0);

uint djk_length_cloudColumnTopRead() { uint n, stride; cloudColumnTopRead.GetDimensions(n,stride); return n; }

[[vk::binding(0, 0)]] ConstantBuffer<objectStruct> object : register(b0, space0);

static int2 nodeVar0 = (int2)0;

static float3 nodeVar1 = (float3)0;

static float nodeVar2 = (float)0;

static float nodeVar3 = (float)0;

static float3 nodeVar4 = (float3)0;

static float3 nodeVar5 = (float3)0;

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

static float nodeVar16 = (float)0;

static float3 nodeVar17 = (float3)0;

static float nodeVar18 = (float)0;

static float nodeVar19 = (float)0;

static float nodeVar20 = (float)0;

static float nodeVar21 = (float)0;

static float nodeVar22 = (float)0;

static float nodeVar23 = (float)0;

static float nodeVar24 = (float)0;

static float nodeVar25 = (float)0;

static int nodeVar26 = (int)0;

static int nodeVar27 = (int)0;

static float nodeVar28 = (float)0;

static float nodeVar29 = (float)0;

static float nodeVar30 = (float)0;

static float nodeVar31 = (float)0;

static float nodeVar32 = (float)0;

static float nodeVar33 = (float)0;

static float nodeVar34 = (float)0;

static int nodeVar35 = (int)0;

static float nodeVar36 = (float)0;

static float nodeVar37 = (float)0;

static float2 nodeVar38 = (float2)0;

static float4 nodeVar39 = (float4)0;

static float2 nodeVar40 = (float2)0;

static float nodeVar41 = (float)0;

static float nodeVar42 = (float)0;

static float nodeVar43 = (float)0;

static float nodeVar44 = (float)0;

static float3 nodeVar45 = (float3)0;

static float nodeVar46 = (float)0;

static float2 nodeVar47 = (float2)0;

static float nodeVar48 = (float)0;

static float nodeVar49 = (float)0;

static float nodeVar50 = (float)0;

static float nodeVar51 = (float)0;

static float nodeVar52 = (float)0;

static float nodeVar53 = (float)0;

static float3 nodeVar54 = (float3)0;

static float4 nodeVar55 = (float4)0;

static float2 nodeVar56 = (float2)0;

static float nodeVar57 = (float)0;

static float4 nodeVar58 = (float4)0;

static float nodeVar59 = (float)0;

static float nodeVar60 = (float)0;

static float4 nodeVar61 = (float4)0;

static float nodeVar62 = (float)0;

static float nodeVar63 = (float)0;

static float nodeVar64 = (float)0;

static float nodeVar65 = (float)0;

static float nodeVar66 = (float)0;

static float nodeVar67 = (float)0;

static float nodeVar68 = (float)0;

static bool nodeVar69 = (bool)0;

static int nodeVar70 = (int)0;

static float nodeVar71 = (float)0;

static float nodeVar72 = (float)0;

static float nodeVar73 = (float)0;

static float nodeVar74 = (float)0;

static float nodeVar75 = (float)0;

static float nodeVar76 = (float)0;

static float nodeVar77 = (float)0;

static float3 nodeVar78 = (float3)0;

static float4 nodeVar79 = (float4)0;

static float2 nodeVar80 = (float2)0;

static float nodeVar81 = (float)0;

static float4 nodeVar82 = (float4)0;

static float nodeVar83 = (float)0;

static float nodeVar84 = (float)0;

static float nodeVar85 = (float)0;

static float4 nodeVar86 = (float4)0;

static float nodeVar87 = (float)0;

static float nodeVar88 = (float)0;

static float nodeVar89 = (float)0;

static float nodeVar90 = (float)0;

static float nodeVar91 = (float)0;

static float nodeVar92 = (float)0;

static float nodeVar93 = (float)0;

static float3 nodeVar94 = (float3)0;

static float4 nodeVar95 = (float4)0;

static float2 nodeVar96 = (float2)0;

static float nodeVar97 = (float)0;

static float4 nodeVar98 = (float4)0;

static float nodeVar99 = (float)0;

static float nodeVar100 = (float)0;

static float nodeVar101 = (float)0;

static float4 nodeVar102 = (float4)0;

static float nodeVar103 = (float)0;

static float nodeVar104 = (float)0;

static float nodeVar105 = (float)0;

static float nodeVar106 = (float)0;

static float nodeVar107 = (float)0;

static float nodeVar108 = (float)0;

static float nodeVar109 = (float)0;

static float3 nodeVar110 = (float3)0;

static float4 nodeVar111 = (float4)0;

static float2 nodeVar112 = (float2)0;

static float nodeVar113 = (float)0;

static float4 nodeVar114 = (float4)0;

static float nodeVar115 = (float)0;

static float nodeVar116 = (float)0;

static float nodeVar117 = (float)0;

static float4 nodeVar118 = (float4)0;

static float nodeVar119 = (float)0;

static float nodeVar120 = (float)0;

static float nodeVar121 = (float)0;

static float nodeVar122 = (float)0;

static float nodeVar123 = (float)0;

static float nodeVar124 = (float)0;

static float nodeVar125 = (float)0;

static float3 nodeVar126 = (float3)0;

static float4 nodeVar127 = (float4)0;

static float2 nodeVar128 = (float2)0;

static float nodeVar129 = (float)0;

static float4 nodeVar130 = (float4)0;

static float nodeVar131 = (float)0;

static float nodeVar132 = (float)0;

static float nodeVar133 = (float)0;

static float4 nodeVar134 = (float4)0;

static float nodeVar135 = (float)0;

static float nodeVar136 = (float)0;

static float nodeVar137 = (float)0;

static float nodeVar138 = (float)0;

static float nodeVar139 = (float)0;

static float nodeVar140 = (float)0;

static float nodeVar141 = (float)0;

static float3 nodeVar142 = (float3)0;

static float4 nodeVar143 = (float4)0;

static float2 nodeVar144 = (float2)0;

static float nodeVar145 = (float)0;

static float4 nodeVar146 = (float4)0;

static float nodeVar147 = (float)0;

static float nodeVar148 = (float)0;

static float nodeVar149 = (float)0;

static float4 nodeVar150 = (float4)0;

static float nodeVar151 = (float)0;

static float nodeVar152 = (float)0;

static float nodeVar153 = (float)0;

static float nodeVar154 = (float)0;

static float nodeVar155 = (float)0;

static float nodeVar156 = (float)0;

static float nodeVar157 = (float)0;

static float3 nodeVar158 = (float3)0;

static float4 nodeVar159 = (float4)0;

static float2 nodeVar160 = (float2)0;

static float nodeVar161 = (float)0;

static float4 nodeVar162 = (float4)0;

static float nodeVar163 = (float)0;

static float nodeVar164 = (float)0;

static float nodeVar165 = (float)0;

static float4 nodeVar166 = (float4)0;

static float nodeVar167 = (float)0;

static float nodeVar168 = (float)0;

static float nodeVar169 = (float)0;

static float nodeVar170 = (float)0;

static float nodeVar171 = (float)0;

static float nodeVar172 = (float)0;

static float nodeVar173 = (float)0;

static float nodeVar174 = (float)0;

static float3 nodeVar175 = (float3)0;

static float4 nodeVar176 = (float4)0;

static float2 nodeVar177 = (float2)0;

static float nodeVar178 = (float)0;

static float4 nodeVar179 = (float4)0;

static float nodeVar180 = (float)0;

static float nodeVar181 = (float)0;

static float nodeVar182 = (float)0;

static float nodeVar183 = (float)0;

static float nodeVar184 = (float)0;

static float nodeVar185 = (float)0;

static float3 nodeVar186 = (float3)0;

static float4 nodeVar187 = (float4)0;

static float2 nodeVar188 = (float2)0;

static float nodeVar189 = (float)0;

static float4 nodeVar190 = (float4)0;

static int nodeVar191 = (int)0;

static float nodeVar192 = (float)0;

static float nodeVar193 = (float)0;

static float nodeVar194 = (float)0;

static float nodeVar195 = (float)0;

static float nodeVar196 = (float)0;

static float3 nodeVar197 = (float3)0;

static float nodeVar198 = (float)0;

static float nodeVar199 = (float)0;

static float nodeVar200 = (float)0;

static float nodeVar201 = (float)0;

static float3 nodeVar202 = (float3)0;

static float3 nodeVar203 = (float3)0;

static float nodeVar204 = (float)0;

static float nodeVar205 = (float)0;

static float nodeVar206 = (float)0;

static float3 nodeVar207 = (float3)0;

static bool nodeVar208 = (bool)0;

static float nodeVar209 = (float)0;

static float4 nodeVar210 = (float4)0;

static float nodeVar211 = (float)0;

static float3 nodeVar212 = (float3)0;

static float3 nodeVar213 = (float3)0;

static float3 nodeVar214 = (float3)0;

static float nodeVar215 = (float)0;

static float nodeVar216 = (float)0;

static float4 nodeVar217 = (float4)0;

static float4 nodeVar218 = (float4)0;

static float4 nodeVar219 = (float4)0;

static float2 nodeVar220 = (float2)0;

static float2 nodeVar221 = (float2)0;

static float2 nodeVar222 = (float2)0;

static float nodeVar223 = (float)0;

static float3 nodeVar224 = (float3)0;

static float3 nodeVar225 = (float3)0;

static float nodeVar226 = (float)0;

static float nodeVar227 = (float)0;

static float4 nodeVar228 = (float4)0;

static float4 nodeVar229 = (float4)0;

static float4 nodeVar230 = (float4)0;

static float2 nodeVar231 = (float2)0;

static float2 nodeVar232 = (float2)0;

static float2 nodeVar233 = (float2)0;

static float nodeVar234 = (float)0;

static float3 nodeVar235 = (float3)0;

static float3 nodeVar236 = (float3)0;

static float nodeVar237 = (float)0;

static float nodeVar238 = (float)0;

static float nodeVar239 = (float)0;

static float nodeVar240 = (float)0;

static float3 nodeVar241 = (float3)0;

static float3 nodeVar242 = (float3)0;

static float3 nodeVar243 = (float3)0;

static float nodeVar244 = (float)0;

static float nodeVar245 = (float)0;

static float4 nodeVar246 = (float4)0;

static float4 nodeVar247 = (float4)0;

static float4 nodeVar248 = (float4)0;

static float2 nodeVar249 = (float2)0;

static float2 nodeVar250 = (float2)0;

static float2 nodeVar251 = (float2)0;

static float nodeVar252 = (float)0;

static float3 nodeVar253 = (float3)0;

static float3 nodeVar254 = (float3)0;

static float nodeVar255 = (float)0;

static float nodeVar256 = (float)0;

static float4 nodeVar257 = (float4)0;

static float4 nodeVar258 = (float4)0;

static float4 nodeVar259 = (float4)0;

static float2 nodeVar260 = (float2)0;

static float2 nodeVar261 = (float2)0;

static float2 nodeVar262 = (float2)0;

static float nodeVar263 = (float)0;

static float3 nodeVar264 = (float3)0;

static float3 nodeVar265 = (float3)0;

static float3 nodeVar266 = (float3)0;

static float nodeVar267 = (float)0;

static float nodeVar268 = (float)0;

static float4 nodeVar269 = (float4)0;

static float4 nodeVar270 = (float4)0;

static float4 nodeVar271 = (float4)0;

static float2 nodeVar272 = (float2)0;

static float2 nodeVar273 = (float2)0;

static float2 nodeVar274 = (float2)0;

static float nodeVar275 = (float)0;

static float3 nodeVar276 = (float3)0;

static float3 nodeVar277 = (float3)0;

static float nodeVar278 = (float)0;

static float nodeVar279 = (float)0;

static float4 nodeVar280 = (float4)0;

static float4 nodeVar281 = (float4)0;

static float4 nodeVar282 = (float4)0;

static float2 nodeVar283 = (float2)0;

static float2 nodeVar284 = (float2)0;

static float2 nodeVar285 = (float2)0;

static float nodeVar286 = (float)0;

static float3 nodeVar287 = (float3)0;

static float nodeVar288 = (float)0;

static float nodeVar289 = (float)0;

static float2 nodeVar290 = (float2)0;

static float nodeVar291 = (float)0;

static float nodeVar292 = (float)0;

static float nodeVar293 = (float)0;

static float nodeVar294 = (float)0;

static float nodeVar295 = (float)0;

static float nodeVar296 = (float)0;

static float nodeVar297 = (float)0;

static float2 nodeVar298 = (float2)0;

static float2 nodeVar299 = (float2)0;

static float4 nodeVar300 = (float4)0;

static float nodeVar301 = (float)0;

static float nodeVar302 = (float)0;

static float nodeVar303 = (float)0;

static float2 nodeVar304 = (float2)0;

static float nodeVar305 = (float)0;

static float4 nodeVar306 = (float4)0;

static float4 nodeVar307 = (float4)0;

static float nodeVar308 = (float)0;

static float nodeVar309 = (float)0;

static float4 nodeVar310 = (float4)0;

static float nodeVar311 = (float)0;

static float nodeVar312 = (float)0;

static float4 nodeVar313 = (float4)0;

static float nodeVar314 = (float)0;

static float nodeVar315 = (float)0;

static float4 nodeVar316 = (float4)0;

static float nodeVar317 = (float)0;

static float nodeVar318 = (float)0;

static float nodeVar319 = (float)0;

static float3 nodeVar320 = (float3)0;

static float4 nodeVar321 = (float4)0;

static float4 nodeVar322 = (float4)0;

static float nodeVar323 = (float)0;

static float nodeVar324 = (float)0;

float hazeExpShare(float x);

float hazeMeanExtinction(float a0, float b0, float3 layer, float3 ground);

float cloudLayerDistance(float h, float mu, float a);

float hazeReach(float dy, float y, float3 layer, float3 ground, float sigma, float t0, float t1);

float3 atmoMuTexel(float mu, float r, float n);

float3 atmoBsplineTaps(float c);

float atmoSkyRayleighPhase(float nu, float k);

float atmoCornetteShanks(float nu, float g);

float atmoSkyShadow(float3 dir, float3 light, float depth, float softness);


float hazeExpShare(float x) {
float nodeVar0 = (float)0;


	if (( ( x < 0.001 ) )) {

		nodeVar0 = ( ( 1.0 - ( x * 0.5 ) ) + ( ( x * x ) / 6.0 ) );

	} else {

		nodeVar0 = ( ( 1.0 - exp( ( - x ) ) ) / max( x, 1e-30 ) );

	}


	return nodeVar0;
}


float hazeMeanExtinction(float a0, float b0, float3 layer, float3 ground) {
float nodeVar0 = (float)0;
	float nodeVar1 = (float)0;
	float nodeVar2 = (float)0;
	float nodeVar3 = (float)0;
	float nodeVar4 = (float)0;
	float nodeVar5 = (float)0;
	float nodeVar6 = (float)0;

	nodeVar0 = max( min( a0, b0 ), 0.0 );
	nodeVar1 = max( max( a0, b0 ), 0.0 );
	nodeVar2 = ( nodeVar1 - nodeVar0 );
	let nodeConst0 = min( nodeVar0, layer.z );
	nodeVar3 = ( min( nodeVar1, layer.z ) - nodeConst0 );
	nodeVar4 = ( nodeVar0 - ground.y );
	nodeVar5 = ( nodeVar1 - ground.y );
	let nodeConst1 = ( ground.z * ground.z );

	return ( ( ( djk_select( layer.x, ( layer.x * ( nodeVar3 / max( nodeVar2, 1e-30 ) ) ), ( nodeVar1 > layer.z ) ) * exp( ( - ( nodeConst0 / layer.y ) ) ) ) * hazeExpShare( ( nodeVar3 / layer.y ) ) ) + ( ground.x * ( 1.0 - ( ( nodeVar4 + nodeVar5 ) / max( ( sqrt( ( ( nodeVar4 * nodeVar4 ) + nodeConst1 ) ) + sqrt( ( ( nodeVar5 * nodeVar5 ) + nodeConst1 ) ) ), 0.000001 ) ) ) ) );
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


float hazeReach(float dy, float y, float3 layer, float3 ground, float sigma, float t0, float t1) {
float nodeVar0 = (float)0;
	float nodeVar1 = (float)0;
	float nodeVar2 = (float)0;
	float nodeVar3 = (float)0;

	nodeVar0 = t1;

	if (( ( ( ( t1 * hazeMeanExtinction( y, ( y + ( dy * t1 ) ), layer, ground ) ) * sigma ) > 6.214608098422191 ) )) {

		nodeVar1 = log( max( t0, 1.0 ) );
		nodeVar2 = log( max( t1, 1.0 ) );

		for ( int i = 0; i < 12; i ++ ) {

			nodeVar3 = ( ( nodeVar1 + nodeVar2 ) * 0.5 );
			let nodeConst0 = exp( nodeVar3 );

			if (( ( ( ( nodeConst0 * hazeMeanExtinction( y, ( y + ( dy * nodeConst0 ) ), layer, ground ) ) * sigma ) > 6.214608098422191 ) )) {

				nodeVar2 = nodeVar3;
				

			} else {

				nodeVar1 = nodeVar3;
				

			}


		}

		nodeVar0 = exp( nodeVar2 );
		

	}


	return nodeVar0;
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


[shader("compute")]
[numthreads(64, 1, 1)]
void main(uint3 globalId : SV_DispatchThreadID, uint3 workgroupId : SV_GroupID, uint3 localId : SV_GroupThreadID) {
let numWorkgroups = WorkgroupCount();

	
	

	
	instanceIndex = object.engineIndexBase + globalId.x
		+ globalId.y * ( 64 * numWorkgroups.x )
		+ globalId.z * ( 64 * numWorkgroups.x ) * ( 1 * numWorkgroups.y );

	
	


	
	if (( instanceIndex >= object.nodeUniform83 )) { return; }

	nodeVar0 = int2( int( ( instanceIndex % object.nodeUniform0 ) ), int( ( instanceIndex / object.nodeUniform0 ) ) );
	let nodeConst0 = ( ( ( ( ( float2( nodeVar0 ) * float2( 4.0 ) ) + object.nodeUniform3 ) + float2( 0.5 ) ) + object.nodeUniform4 ) / object.nodeUniform5 );
	let nodeConst1 = ( float2( ( ( nodeConst0.x * 2.0 ) - 1.0 ), ( 1.0 - ( nodeConst0.y * 2.0 ) ) ) * object.nodeUniform6 );
	nodeVar1 = normalize( ( ( object.nodeUniform1 + ( object.nodeUniform2 * float3( nodeConst1.x ) ) ) + ( object.nodeUniform7 * float3( nodeConst1.y ) ) ) );
	nodeVar2 = cloudLayerDistance( object.nodeUniform8, nodeVar1.y, object.nodeUniform9 );
	// The legacy normalized authoring value now controls distance, not opacity.
	let cloudLimit = min(200000.0, lerp(250000.0, 45000.0, clamp(object.nodeUniform15, 0.0, 1.0)));
	let cloudShellExit = cloudLayerDistance(object.nodeUniform8, nodeVar1.y, object.nodeUniform9 + object.nodeUniform10);
	nodeVar3 = min(cloudShellExit, cloudLimit);

	if (( ( object.nodeUniform11 > 0.999 ) )) {

		nodeVar3 = min( nodeVar3, hazeReach( nodeVar1.y, object.nodeUniform8, object.nodeUniform12, object.nodeUniform13, object.nodeUniform14, max( nodeVar2, 100.0 ), nodeVar3 ) );
		

	}



	nodeVar4 = float3( 0.0, 0.0, 0.0 );
	nodeVar5 = float3( 0.0, 0.0, 0.0 );
	nodeVar6 = 0.0;
	nodeVar7 = 0.0;
	nodeVar8 = 0.0;
	nodeVar9 = 0.0;
	nodeVar10 = 0.0;
	nodeVar11 = 1.0;
	nodeVar12 = 0.0;

	if (( ( object.nodeUniform16 < 0.32 ) )) {

		nodeVar13 = ( object.nodeUniform16 * 1.53125 );

	} else {


		if (( ( object.nodeUniform16 < 0.8 ) )) {

			nodeVar14 = ( ( ( object.nodeUniform16 - 0.32 ) * 0.3541666666666667 ) + 0.49 );

		} else {

			nodeVar14 = ( ( ( object.nodeUniform16 - 0.8 ) * 1.7 ) + 0.66 );

		}

		nodeVar13 = nodeVar14;

	}

	nodeVar15 = nodeVar13;

	if (( ( ( ( nodeVar1.y > -0.001 ) && ( nodeVar3 > nodeVar2 ) ) && ( nodeVar15 > 0.0 ) ) )) {

		nodeVar16 = dot( nodeVar1, object.nodeUniform17 );
		nodeVar17 = ( ( float3( ( 0.3599999999999999 / ( pow( max( ( 1.6400000000000001 - ( nodeVar16 * 1.6 ) ), 0.001 ), 1.5 ) * 12.566370614359172 ) ), ( 0.84 / ( pow( max( ( 1.1600000000000001 - ( nodeVar16 * 0.8 ) ), 0.001 ), 1.5 ) * 12.566370614359172 ) ), ( 0.96 / ( pow( max( ( 1.04 - ( nodeVar16 * 0.4 ) ), 0.001 ), 1.5 ) * 12.566370614359172 ) ) ) * float3( 0.8 ) ) + ( float3( ( 0.96 / ( pow( max( ( 1.04 - ( nodeVar16 * -0.4 ) ), 0.001 ), 1.5 ) * 12.566370614359172 ) ), ( 0.99 / ( pow( max( ( 1.01 - ( nodeVar16 * -0.2 ) ), 0.001 ), 1.5 ) * 12.566370614359172 ) ), ( 0.9975 / ( pow( max( ( 1.0025 - ( nodeVar16 * -0.1 ) ), 0.001 ), 1.5 ) * 12.566370614359172 ) ) ) * float3( 0.2 ) ) );
		nodeVar18 = ( ( 1.0 - smoothstep( 0.2, 0.95, nodeVar16 ) ) * 0.7 );
		nodeVar19 = clamp( ( object.nodeUniform18 + ( ( 0.0 - 0.5 ) * object.nodeUniform19 ) ), 0.0, 1.0 );
		nodeVar20 = clamp( ( object.nodeUniform18 + ( ( 1.0 - 0.5 ) * object.nodeUniform19 ) ), 0.0, 1.0 );
		nodeVar21 = max( lerp( 0.2, 0.095, nodeVar19 ), lerp( 0.2, 0.095, nodeVar20 ) );
		nodeVar22 = min( lerp( 0.0, 0.54, nodeVar19 ), lerp( 0.0, 0.54, nodeVar20 ) );
		nodeVar23 = ( object.nodeUniform20 * 0.021111111111111112 );
		nodeVar24 = smoothstep( 0.4, 0.8, object.nodeUniform16 );
		let nodeConst2 = frac( ( frac( ( sin( dot( ( ( float2( nodeVar0 ) * float2( 4.0 ) ) + object.nodeUniform3 ), float2( 12.9898, 78.233 ) ) ) * 43758.5453 ) ) + object.nodeUniform21 ) );
		nodeVar25 = ( nodeVar2 + ( nodeConst2 * 25.0 ) );
		nodeVar26 = 1;
		nodeVar27 = 0;
		nodeVar28 = 0.0;
		nodeVar29 = -1.0;
		nodeVar30 = -1.0;
		nodeVar31 = -1.0;
		nodeVar32 = 1.0;
		nodeVar33 = -250000.0;
		nodeVar34 = -1.0;
		nodeVar35 = -1;
		nodeVar36 = 0.0;
		nodeVar37 = 0.0;

		for ( int i = 0; i < 256; i ++ ) {


			if (( ( ( nodeVar25 >= nodeVar3 ) || ( nodeVar11 < 0.003 ) ) )) {

				break;
				

			}


			if (( ( nodeVar26 == 1 ) )) {


				if (( ( ( nodeVar25 >= nodeVar31 ) || ( nodeVar25 < nodeVar30 ) ) )) {

					nodeVar38 = ( ( ( ( ( nodeVar1.xz * float2( nodeVar25 ) ) + object.nodeUniform22 ) + object.nodeUniform23 ) / float2( 28672.0 ) ) * float2( 64.0 ) );
					nodeVar39 = textureLoad( nodeUniform24, int2( ( mul(float3( float2( ( ( ( int2( floor( nodeVar38 ) ) % int2( int( 64.0 ) ) ) + int2( int( 64.0 ) ) ) % int2( int( 64.0 ) ) ) ), 1.0 ), object.nodeUniform25) ).xy ), uint( 0u ) );
					nodeVar32 = nodeVar39.x;
					nodeVar40 = frac( nodeVar38 );
					nodeVar30 = nodeVar25;

					if (( ( nodeVar1.x >= 0.0 ) )) {

						nodeVar41 = ( 1.0 - nodeVar40.x );

					} else {

						nodeVar41 = nodeVar40.x;

					}


					if (( ( nodeVar1.z >= 0.0 ) )) {

						nodeVar42 = ( 1.0 - nodeVar40.y );

					} else {

						nodeVar42 = nodeVar40.y;

					}

					let nodeConst3 = ( float2( nodeVar41, nodeVar42 ) / max( ( abs( nodeVar1.xz ) * float2( 0.002232142857142857 ) ), float2( 1e-7, 1e-7 ) ) );
					nodeVar31 = min( nodeVar3, ( nodeVar25 + max( min( nodeConst3.x, nodeConst3.y ), 0.05 ) ) );
					

				}

				let nodeConst4 = ( nodeVar15 + ( smoothstep( 20000.0, 65000.0, nodeVar31 ) * 0.12 ) );
				nodeVar43 = ( ( ( nodeVar32 + nodeConst4 ) - 1.0 ) + ( nodeConst4 * 0.9246 ) );
				let nodeConst5 = clamp( ( ( ( - nodeVar1.y ) * 6360000.0 ) / max( dot( nodeVar1.xz, nodeVar1.xz ), 0.000001 ) ), nodeVar25, nodeVar31 );

				if (( ( ( max( lerp( ( ( smoothstep( 0.0, 0.15, nodeVar43 ) * ( ( smoothstep( 0.45, 0.95, nodeVar43 ) * 0.92 ) + 0.07999999999999996 ) ) * 0.6 ), nodeVar43, nodeVar19 ), lerp( ( ( smoothstep( 0.0, 0.15, nodeVar43 ) * ( ( smoothstep( 0.45, 0.95, nodeVar43 ) * 0.92 ) + 0.07999999999999996 ) ) * 0.6 ), nodeVar43, nodeVar20 ) ) < ( ( ( ( ( object.nodeUniform8 + ( nodeVar1.y * nodeConst5 ) ) + ( ( ( dot( nodeVar1.xz, nodeVar1.xz ) * nodeConst5 ) * nodeConst5 ) / 12720000.0 ) ) - object.nodeUniform9 ) / object.nodeUniform10 ) - nodeVar21 ) ) || ( nodeVar32 <= ( ( ( 1.0 - smoothstep( 0.0, 0.13, max( ( ( ( ( object.nodeUniform8 + ( nodeVar1.y * nodeVar25 ) ) + ( ( ( dot( nodeVar1.xz, nodeVar1.xz ) * nodeVar25 ) * nodeVar25 ) / 12720000.0 ) ) - object.nodeUniform9 ) / object.nodeUniform10 ), ( ( ( ( object.nodeUniform8 + ( nodeVar1.y * nodeVar31 ) ) + ( ( ( dot( nodeVar1.xz, nodeVar1.xz ) * nodeVar31 ) * nodeVar31 ) / 12720000.0 ) ) - object.nodeUniform9 ) / object.nodeUniform10 ) ) ) ) * nodeVar22 ) - 0.1 ) ) ) )) {

					let nodeConst6 = ( ( object.nodeUniform6.y * 2.0 ) / object.nodeUniform5.y );
					nodeVar25 = ( nodeVar31 + ( ( max( 25.0, ( ( nodeVar31 * nodeConst6 ) * 1.5 ) ) * nodeConst2 ) + 0.05 ) );
					continue;
					

				}

				

			}

			let nodeConst6 = ( ( object.nodeUniform6.y * 2.0 ) / object.nodeUniform5.y );
			nodeVar44 = max( 25.0, ( ( nodeVar25 * nodeConst6 ) * 1.5 ) );
			nodeVar45 = float3( ( nodeVar1.x * nodeVar25 ), ( object.nodeUniform8 + ( nodeVar1.y * nodeVar25 ) ), ( nodeVar1.z * nodeVar25 ) );
			nodeVar46 = ( nodeVar15 + ( smoothstep( 20000.0, 65000.0, nodeVar25 ) * 0.12 ) );
			let nodeConst7 = ( nodeVar25 * ( ( object.nodeUniform6.y * 2.0 ) / object.nodeUniform26 ) );
			nodeVar47 = float2( max( log2( max( ( nodeConst7 * 0.008928571428571428 ), 1.0 ) ), 0.0 ), max( log2( max( ( nodeConst7 * 0.07142857142857142 ), 1.0 ) ), 0.0 ) );
			nodeVar48 = ( ( ( nodeVar45.y + ( dot( nodeVar45.xz, nodeVar45.xz ) / 12720000.0 ) ) - object.nodeUniform9 ) / object.nodeUniform10 );
			nodeVar49 = 0.0;
			nodeVar50 = 0.0;
			nodeVar51 = 0.0;
			nodeVar52 = 0.0;
			nodeVar53 = 0.095;
			nodeVar54 = float3( 0.0, 0.0, 0.0 );

			if (( ( ( ( nodeVar48 > -0.1 ) && ( nodeVar48 < 1.3 ) ) && ( nodeVar46 > 0.0 ) ) )) {

				nodeVar55 = textureSampleLevel( nodeUniform27, nodeUniform27_sampler, ( ( ( nodeVar45.xz + object.nodeUniform22 ) + object.nodeUniform23 ) / float2( 28672.0 ) ), 0.0 );
				nodeVar56 = nodeVar55.xy;
				nodeVar52 = clamp( ( object.nodeUniform18 + ( ( nodeVar56.y - 0.5 ) * object.nodeUniform19 ) ), 0.0, 1.0 );
				nodeVar53 = lerp( 0.2, 0.095, nodeVar52 );
				nodeVar57 = ( ( 1.0 - smoothstep( 0.0, 0.13, nodeVar48 ) ) * lerp( 0.0, 0.54, nodeVar52 ) );
				nodeVar51 = smoothstep( ( nodeVar57 - 0.1 ), nodeVar57, nodeVar56.x );
				let nodeConst8 = ( ( ( nodeVar56.x + nodeVar46 ) - 1.0 ) + ( nodeVar46 * 0.9246 ) );

				if (( ( ( lerp( ( ( smoothstep( 0.0, 0.15, nodeConst8 ) * ( ( smoothstep( 0.45, 0.95, nodeConst8 ) * 0.92 ) + 0.07999999999999996 ) ) * 0.6 ), nodeConst8, nodeVar52 ) >= ( nodeVar48 - nodeVar53 ) ) && ( nodeVar51 > 0.0 ) ) )) {

					let nodeConst9 = ( ( nodeVar45.xz + object.nodeUniform22 ) + object.nodeUniform23 );
					let nodeConst10 = ( object.nodeUniform28 * float2( ( max( nodeVar48, 0.0 ) * 1750.0 ) ) );
					nodeVar54 = float3( ( nodeConst9.x - nodeConst10.x ), ( ( nodeVar48 * object.nodeUniform10 ) - object.nodeUniform29 ), ( nodeConst9.y - nodeConst10.y ) );
					nodeVar58 = textureSampleLevel( nodeUniform30, nodeUniform30_sampler, ( nodeVar54 / float3( 7168.0 ) ), nodeVar47.x );
					let nodeConst11 = ( ( ( nodeVar56.x + nodeVar46 ) - 1.0 ) + ( ( dot( nodeVar58.xyz, float3( 0.7, 0.41, 0.23 ) ) * 0.69 ) * nodeVar46 ) );
					nodeVar50 = lerp( ( ( smoothstep( 0.0, 0.15, nodeConst11 ) * ( ( smoothstep( 0.45, 0.95, nodeConst11 ) * 0.92 ) + 0.07999999999999996 ) ) * 0.6 ), nodeConst11, nodeVar52 );
					nodeVar49 = ( ( smoothstep( ( - nodeVar53 ), nodeVar53, ( nodeVar50 - nodeVar48 ) ) * smoothstep( ( - nodeVar53 ), nodeVar53, nodeVar48 ) ) * nodeVar51 );
					

				}

				

			}

			nodeVar59 = 0.0;

			if (( ( nodeVar49 > 0.0 ) )) {

				nodeVar60 = lerp( lerp( 0.6, 0.24, nodeVar52 ), lerp( 1.0, 2.15, nodeVar52 ), clamp( ( nodeVar48 / max( nodeVar50, 0.001 ) ), 0.0, 1.0 ) );
				nodeVar59 = nodeVar49;

				if (( ( min( ( nodeVar50 - nodeVar48 ), nodeVar48 ) < ( ( ( nodeVar60 * nodeVar46 ) * 0.173 ) + nodeVar53 ) ) )) {

					nodeVar61 = textureSampleLevel( nodeUniform30, nodeUniform30_sampler, ( nodeVar54 / float3( 896.0 ) ), nodeVar47.y );
					nodeVar62 = ( ( dot( nodeVar61.xyz, float3( 0.113, 0.04, 0.02 ) ) * nodeVar60 ) * nodeVar46 );
					nodeVar59 = ( ( smoothstep( ( - nodeVar53 ), nodeVar53, ( ( nodeVar50 - nodeVar62 ) - nodeVar48 ) ) * smoothstep( ( - nodeVar53 ), nodeVar53, ( nodeVar48 - nodeVar62 ) ) ) * nodeVar51 );
					

				}

				

			}

			nodeVar63 = nodeVar59;

			if (( ( nodeVar26 == 1 ) )) {


				if (( ( nodeVar63 > 0.0 ) )) {

					nodeVar29 = nodeVar25;
					nodeVar25 = min( ( max( nodeVar2, ( nodeVar25 - ( nodeVar44 * 4.0 ) ) ) + nodeVar44 ), nodeVar29 );
					nodeVar26 = 0;
					nodeVar27 = 0;
					

				} else {

					nodeVar25 = ( nodeVar25 + ( nodeVar44 * 4.0 ) );
					

				}

				continue;
				

			}


			if (( ( nodeVar63 <= 0.0 ) )) {

				nodeVar33 = -250000.0;
				nodeVar27 = ( nodeVar27 + 1 );

				if (( ( nodeVar25 < nodeVar29 ) )) {

					nodeVar25 = min( ( nodeVar25 + nodeVar44 ), nodeVar29 );
					

				} else {


					if (( ( nodeVar27 >= 4 ) )) {

						nodeVar26 = 1;
						

					}


					if (( ( nodeVar26 == 1 ) )) {

						nodeVar64 = ( nodeVar44 * 4.0 );

					} else {

						nodeVar64 = nodeVar44;

					}

					nodeVar25 = ( nodeVar25 + nodeVar64 );
					

				}

				continue;
				

			}

			nodeVar27 = 0;
			nodeVar29 = -1.0;
			nodeVar65 = ( ( nodeVar63 * nodeVar23 ) * ( exp2(-max(nodeVar25 - 25000.0, 0.0) / 10000.0) * (1.0 - smoothstep(cloudLimit - 20000.0, cloudLimit, nodeVar25)) ) );
			nodeVar66 = min( lerp( clamp( ( 0.5 / max( nodeVar65, 0.000001 ) ), ( nodeVar44 * 0.15 ), nodeVar44 ), ( nodeVar44 * 3.0 ), smoothstep( 1.0, 3.0, nodeVar28 ) ), ( nodeVar3 - nodeVar25 ) );
			nodeVar67 = clamp( nodeVar48, 0.0, 1.0 );
			nodeVar68 = exp( ( - ( nodeVar65 * nodeVar66 ) ) );
			nodeVar69 = ( ( 1.0 - nodeVar11 ) >= 0.5 );

			if (( nodeVar69 )) {

				nodeVar70 = 1;

			} else {

				nodeVar70 = 0;

			}


			if (( ( ( ( abs( ( nodeVar25 - nodeVar33 ) ) >= min( ( nodeVar44 * 3.0 ), 26.88 ) ) || ( abs( ( nodeVar63 - nodeVar34 ) ) > 0.08 ) ) || ( nodeVar70 != nodeVar35 ) ) )) {

				nodeVar71 = 0.0;

				if (( ( nodeVar71 < 32.0 ) )) {

					let nodeConst12 = ( nodeVar45 + object.nodeUniform31.xyz );
					nodeVar72 = ( ( ( nodeConst12.y + ( dot( nodeConst12.xz, nodeConst12.xz ) / 12720000.0 ) ) - object.nodeUniform9 ) / object.nodeUniform10 );
					nodeVar73 = 0.0;
					nodeVar74 = 0.0;
					nodeVar75 = 0.0;
					nodeVar76 = 0.0;
					nodeVar77 = 0.095;
					nodeVar78 = float3( 0.0, 0.0, 0.0 );

					if (( ( ( ( nodeVar72 > -0.1 ) && ( nodeVar72 < 1.3 ) ) && ( nodeVar46 > 0.0 ) ) )) {

						nodeVar79 = textureSampleLevel( nodeUniform27, nodeUniform27_sampler, ( ( ( nodeConst12.xz + object.nodeUniform22 ) + object.nodeUniform23 ) / float2( 28672.0 ) ), 0.0 );
						nodeVar80 = nodeVar79.xy;
						nodeVar76 = clamp( ( object.nodeUniform18 + ( ( nodeVar80.y - 0.5 ) * object.nodeUniform19 ) ), 0.0, 1.0 );
						nodeVar77 = lerp( 0.2, 0.095, nodeVar76 );
						nodeVar81 = ( ( 1.0 - smoothstep( 0.0, 0.13, nodeVar72 ) ) * lerp( 0.0, 0.54, nodeVar76 ) );
						nodeVar75 = smoothstep( ( nodeVar81 - 0.1 ), nodeVar81, nodeVar80.x );
						let nodeConst13 = ( ( ( nodeVar80.x + nodeVar46 ) - 1.0 ) + ( nodeVar46 * 0.9246 ) );

						if (( ( ( lerp( ( ( smoothstep( 0.0, 0.15, nodeConst13 ) * ( ( smoothstep( 0.45, 0.95, nodeConst13 ) * 0.92 ) + 0.07999999999999996 ) ) * 0.6 ), nodeConst13, nodeVar76 ) >= ( nodeVar72 - nodeVar77 ) ) && ( nodeVar75 > 0.0 ) ) )) {

							let nodeConst14 = ( ( nodeConst12.xz + object.nodeUniform22 ) + object.nodeUniform23 );
							let nodeConst15 = ( object.nodeUniform28 * float2( ( max( nodeVar72, 0.0 ) * 1750.0 ) ) );
							nodeVar78 = float3( ( nodeConst14.x - nodeConst15.x ), ( ( nodeVar72 * object.nodeUniform10 ) - object.nodeUniform29 ), ( nodeConst14.y - nodeConst15.y ) );
							let nodeConst16 = max( nodeVar47, object.nodeUniform32 );
							nodeVar82 = textureSampleLevel( nodeUniform30, nodeUniform30_sampler, ( nodeVar78 / float3( 7168.0 ) ), nodeConst16.x );
							let nodeConst17 = ( ( ( nodeVar80.x + nodeVar46 ) - 1.0 ) + ( ( dot( nodeVar82.xyz, float3( 0.7, 0.41, 0.23 ) ) * 0.69 ) * nodeVar46 ) );
							nodeVar74 = lerp( ( ( smoothstep( 0.0, 0.15, nodeConst17 ) * ( ( smoothstep( 0.45, 0.95, nodeConst17 ) * 0.92 ) + 0.07999999999999996 ) ) * 0.6 ), nodeConst17, nodeVar76 );
							nodeVar73 = ( ( smoothstep( ( - nodeVar77 ), nodeVar77, ( nodeVar74 - nodeVar72 ) ) * smoothstep( ( - nodeVar77 ), nodeVar77, nodeVar72 ) ) * nodeVar75 );
							

						}

						

					}

					nodeVar83 = nodeVar73;

					if (( ( ! nodeVar69 ) )) {

						nodeVar84 = 0.0;

						if (( ( nodeVar73 > 0.0 ) )) {

							nodeVar85 = lerp( lerp( 0.6, 0.24, nodeVar76 ), lerp( 1.0, 2.15, nodeVar76 ), clamp( ( nodeVar72 / max( nodeVar74, 0.001 ) ), 0.0, 1.0 ) );
							nodeVar84 = nodeVar73;

							if (( ( min( ( nodeVar74 - nodeVar72 ), nodeVar72 ) < ( ( ( nodeVar85 * nodeVar46 ) * 0.173 ) + nodeVar77 ) ) )) {

								let nodeConst16 = max( nodeVar47, object.nodeUniform32 );
								nodeVar86 = textureSampleLevel( nodeUniform30, nodeUniform30_sampler, ( nodeVar78 / float3( 896.0 ) ), nodeConst16.y );
								nodeVar87 = ( ( dot( nodeVar86.xyz, float3( 0.113, 0.04, 0.02 ) ) * nodeVar85 ) * nodeVar46 );
								nodeVar84 = ( ( smoothstep( ( - nodeVar77 ), nodeVar77, ( ( nodeVar74 - nodeVar87 ) - nodeVar72 ) ) * smoothstep( ( - nodeVar77 ), nodeVar77, ( nodeVar72 - nodeVar87 ) ) ) * nodeVar75 );
								

							}

							

						}

						nodeVar83 = nodeVar84;
						

					}

					nodeVar71 = ( nodeVar71 + ( ( nodeVar83 * object.nodeUniform31.w ) * nodeVar23 ) );
					

				}


				if (( ( nodeVar71 < 32.0 ) )) {

					let nodeConst18 = ( nodeVar45 + object.nodeUniform33.xyz );
					nodeVar88 = ( ( ( nodeConst18.y + ( dot( nodeConst18.xz, nodeConst18.xz ) / 12720000.0 ) ) - object.nodeUniform9 ) / object.nodeUniform10 );
					nodeVar89 = 0.0;
					nodeVar90 = 0.0;
					nodeVar91 = 0.0;
					nodeVar92 = 0.0;
					nodeVar93 = 0.095;
					nodeVar94 = float3( 0.0, 0.0, 0.0 );

					if (( ( ( ( nodeVar88 > -0.1 ) && ( nodeVar88 < 1.3 ) ) && ( nodeVar46 > 0.0 ) ) )) {

						nodeVar95 = textureSampleLevel( nodeUniform27, nodeUniform27_sampler, ( ( ( nodeConst18.xz + object.nodeUniform22 ) + object.nodeUniform23 ) / float2( 28672.0 ) ), 0.0 );
						nodeVar96 = nodeVar95.xy;
						nodeVar92 = clamp( ( object.nodeUniform18 + ( ( nodeVar96.y - 0.5 ) * object.nodeUniform19 ) ), 0.0, 1.0 );
						nodeVar93 = lerp( 0.2, 0.095, nodeVar92 );
						nodeVar97 = ( ( 1.0 - smoothstep( 0.0, 0.13, nodeVar88 ) ) * lerp( 0.0, 0.54, nodeVar92 ) );
						nodeVar91 = smoothstep( ( nodeVar97 - 0.1 ), nodeVar97, nodeVar96.x );
						let nodeConst19 = ( ( ( nodeVar96.x + nodeVar46 ) - 1.0 ) + ( nodeVar46 * 0.9246 ) );

						if (( ( ( lerp( ( ( smoothstep( 0.0, 0.15, nodeConst19 ) * ( ( smoothstep( 0.45, 0.95, nodeConst19 ) * 0.92 ) + 0.07999999999999996 ) ) * 0.6 ), nodeConst19, nodeVar92 ) >= ( nodeVar88 - nodeVar93 ) ) && ( nodeVar91 > 0.0 ) ) )) {

							let nodeConst20 = ( ( nodeConst18.xz + object.nodeUniform22 ) + object.nodeUniform23 );
							let nodeConst21 = ( object.nodeUniform28 * float2( ( max( nodeVar88, 0.0 ) * 1750.0 ) ) );
							nodeVar94 = float3( ( nodeConst20.x - nodeConst21.x ), ( ( nodeVar88 * object.nodeUniform10 ) - object.nodeUniform29 ), ( nodeConst20.y - nodeConst21.y ) );
							let nodeConst22 = max( nodeVar47, object.nodeUniform34 );
							nodeVar98 = textureSampleLevel( nodeUniform30, nodeUniform30_sampler, ( nodeVar94 / float3( 7168.0 ) ), nodeConst22.x );
							let nodeConst23 = ( ( ( nodeVar96.x + nodeVar46 ) - 1.0 ) + ( ( dot( nodeVar98.xyz, float3( 0.7, 0.41, 0.23 ) ) * 0.69 ) * nodeVar46 ) );
							nodeVar90 = lerp( ( ( smoothstep( 0.0, 0.15, nodeConst23 ) * ( ( smoothstep( 0.45, 0.95, nodeConst23 ) * 0.92 ) + 0.07999999999999996 ) ) * 0.6 ), nodeConst23, nodeVar92 );
							nodeVar89 = ( ( smoothstep( ( - nodeVar93 ), nodeVar93, ( nodeVar90 - nodeVar88 ) ) * smoothstep( ( - nodeVar93 ), nodeVar93, nodeVar88 ) ) * nodeVar91 );
							

						}

						

					}

					nodeVar99 = nodeVar89;

					if (( ( ! nodeVar69 ) )) {

						nodeVar100 = 0.0;

						if (( ( nodeVar89 > 0.0 ) )) {

							nodeVar101 = lerp( lerp( 0.6, 0.24, nodeVar92 ), lerp( 1.0, 2.15, nodeVar92 ), clamp( ( nodeVar88 / max( nodeVar90, 0.001 ) ), 0.0, 1.0 ) );
							nodeVar100 = nodeVar89;

							if (( ( min( ( nodeVar90 - nodeVar88 ), nodeVar88 ) < ( ( ( nodeVar101 * nodeVar46 ) * 0.173 ) + nodeVar93 ) ) )) {

								let nodeConst22 = max( nodeVar47, object.nodeUniform34 );
								nodeVar102 = textureSampleLevel( nodeUniform30, nodeUniform30_sampler, ( nodeVar94 / float3( 896.0 ) ), nodeConst22.y );
								nodeVar103 = ( ( dot( nodeVar102.xyz, float3( 0.113, 0.04, 0.02 ) ) * nodeVar101 ) * nodeVar46 );
								nodeVar100 = ( ( smoothstep( ( - nodeVar93 ), nodeVar93, ( ( nodeVar90 - nodeVar103 ) - nodeVar88 ) ) * smoothstep( ( - nodeVar93 ), nodeVar93, ( nodeVar88 - nodeVar103 ) ) ) * nodeVar91 );
								

							}

							

						}

						nodeVar99 = nodeVar100;
						

					}

					nodeVar71 = ( nodeVar71 + ( ( nodeVar99 * object.nodeUniform33.w ) * nodeVar23 ) );
					

				}


				if (( ( nodeVar71 < 32.0 ) )) {

					let nodeConst24 = ( nodeVar45 + object.nodeUniform35.xyz );
					nodeVar104 = ( ( ( nodeConst24.y + ( dot( nodeConst24.xz, nodeConst24.xz ) / 12720000.0 ) ) - object.nodeUniform9 ) / object.nodeUniform10 );
					nodeVar105 = 0.0;
					nodeVar106 = 0.0;
					nodeVar107 = 0.0;
					nodeVar108 = 0.0;
					nodeVar109 = 0.095;
					nodeVar110 = float3( 0.0, 0.0, 0.0 );

					if (( ( ( ( nodeVar104 > -0.1 ) && ( nodeVar104 < 1.3 ) ) && ( nodeVar46 > 0.0 ) ) )) {

						nodeVar111 = textureSampleLevel( nodeUniform27, nodeUniform27_sampler, ( ( ( nodeConst24.xz + object.nodeUniform22 ) + object.nodeUniform23 ) / float2( 28672.0 ) ), 0.0 );
						nodeVar112 = nodeVar111.xy;
						nodeVar108 = clamp( ( object.nodeUniform18 + ( ( nodeVar112.y - 0.5 ) * object.nodeUniform19 ) ), 0.0, 1.0 );
						nodeVar109 = lerp( 0.2, 0.095, nodeVar108 );
						nodeVar113 = ( ( 1.0 - smoothstep( 0.0, 0.13, nodeVar104 ) ) * lerp( 0.0, 0.54, nodeVar108 ) );
						nodeVar107 = smoothstep( ( nodeVar113 - 0.1 ), nodeVar113, nodeVar112.x );
						let nodeConst25 = ( ( ( nodeVar112.x + nodeVar46 ) - 1.0 ) + ( nodeVar46 * 0.9246 ) );

						if (( ( ( lerp( ( ( smoothstep( 0.0, 0.15, nodeConst25 ) * ( ( smoothstep( 0.45, 0.95, nodeConst25 ) * 0.92 ) + 0.07999999999999996 ) ) * 0.6 ), nodeConst25, nodeVar108 ) >= ( nodeVar104 - nodeVar109 ) ) && ( nodeVar107 > 0.0 ) ) )) {

							let nodeConst26 = ( ( nodeConst24.xz + object.nodeUniform22 ) + object.nodeUniform23 );
							let nodeConst27 = ( object.nodeUniform28 * float2( ( max( nodeVar104, 0.0 ) * 1750.0 ) ) );
							nodeVar110 = float3( ( nodeConst26.x - nodeConst27.x ), ( ( nodeVar104 * object.nodeUniform10 ) - object.nodeUniform29 ), ( nodeConst26.y - nodeConst27.y ) );
							let nodeConst28 = max( nodeVar47, object.nodeUniform36 );
							nodeVar114 = textureSampleLevel( nodeUniform30, nodeUniform30_sampler, ( nodeVar110 / float3( 7168.0 ) ), nodeConst28.x );
							let nodeConst29 = ( ( ( nodeVar112.x + nodeVar46 ) - 1.0 ) + ( ( dot( nodeVar114.xyz, float3( 0.7, 0.41, 0.23 ) ) * 0.69 ) * nodeVar46 ) );
							nodeVar106 = lerp( ( ( smoothstep( 0.0, 0.15, nodeConst29 ) * ( ( smoothstep( 0.45, 0.95, nodeConst29 ) * 0.92 ) + 0.07999999999999996 ) ) * 0.6 ), nodeConst29, nodeVar108 );
							nodeVar105 = ( ( smoothstep( ( - nodeVar109 ), nodeVar109, ( nodeVar106 - nodeVar104 ) ) * smoothstep( ( - nodeVar109 ), nodeVar109, nodeVar104 ) ) * nodeVar107 );
							

						}

						

					}

					nodeVar115 = nodeVar105;

					if (( ( ! nodeVar69 ) )) {

						nodeVar116 = 0.0;

						if (( ( nodeVar105 > 0.0 ) )) {

							nodeVar117 = lerp( lerp( 0.6, 0.24, nodeVar108 ), lerp( 1.0, 2.15, nodeVar108 ), clamp( ( nodeVar104 / max( nodeVar106, 0.001 ) ), 0.0, 1.0 ) );
							nodeVar116 = nodeVar105;

							if (( ( min( ( nodeVar106 - nodeVar104 ), nodeVar104 ) < ( ( ( nodeVar117 * nodeVar46 ) * 0.173 ) + nodeVar109 ) ) )) {

								let nodeConst28 = max( nodeVar47, object.nodeUniform36 );
								nodeVar118 = textureSampleLevel( nodeUniform30, nodeUniform30_sampler, ( nodeVar110 / float3( 896.0 ) ), nodeConst28.y );
								nodeVar119 = ( ( dot( nodeVar118.xyz, float3( 0.113, 0.04, 0.02 ) ) * nodeVar117 ) * nodeVar46 );
								nodeVar116 = ( ( smoothstep( ( - nodeVar109 ), nodeVar109, ( ( nodeVar106 - nodeVar119 ) - nodeVar104 ) ) * smoothstep( ( - nodeVar109 ), nodeVar109, ( nodeVar104 - nodeVar119 ) ) ) * nodeVar107 );
								

							}

							

						}

						nodeVar115 = nodeVar116;
						

					}

					nodeVar71 = ( nodeVar71 + ( ( nodeVar115 * object.nodeUniform35.w ) * nodeVar23 ) );
					

				}


				if (( ( nodeVar71 < 32.0 ) )) {

					let nodeConst30 = ( nodeVar45 + object.nodeUniform37.xyz );
					nodeVar120 = ( ( ( nodeConst30.y + ( dot( nodeConst30.xz, nodeConst30.xz ) / 12720000.0 ) ) - object.nodeUniform9 ) / object.nodeUniform10 );
					nodeVar121 = 0.0;
					nodeVar122 = 0.0;
					nodeVar123 = 0.0;
					nodeVar124 = 0.0;
					nodeVar125 = 0.095;
					nodeVar126 = float3( 0.0, 0.0, 0.0 );

					if (( ( ( ( nodeVar120 > -0.1 ) && ( nodeVar120 < 1.3 ) ) && ( nodeVar46 > 0.0 ) ) )) {

						nodeVar127 = textureSampleLevel( nodeUniform27, nodeUniform27_sampler, ( ( ( nodeConst30.xz + object.nodeUniform22 ) + object.nodeUniform23 ) / float2( 28672.0 ) ), 0.0 );
						nodeVar128 = nodeVar127.xy;
						nodeVar124 = clamp( ( object.nodeUniform18 + ( ( nodeVar128.y - 0.5 ) * object.nodeUniform19 ) ), 0.0, 1.0 );
						nodeVar125 = lerp( 0.2, 0.095, nodeVar124 );
						nodeVar129 = ( ( 1.0 - smoothstep( 0.0, 0.13, nodeVar120 ) ) * lerp( 0.0, 0.54, nodeVar124 ) );
						nodeVar123 = smoothstep( ( nodeVar129 - 0.1 ), nodeVar129, nodeVar128.x );
						let nodeConst31 = ( ( ( nodeVar128.x + nodeVar46 ) - 1.0 ) + ( nodeVar46 * 0.9246 ) );

						if (( ( ( lerp( ( ( smoothstep( 0.0, 0.15, nodeConst31 ) * ( ( smoothstep( 0.45, 0.95, nodeConst31 ) * 0.92 ) + 0.07999999999999996 ) ) * 0.6 ), nodeConst31, nodeVar124 ) >= ( nodeVar120 - nodeVar125 ) ) && ( nodeVar123 > 0.0 ) ) )) {

							let nodeConst32 = ( ( nodeConst30.xz + object.nodeUniform22 ) + object.nodeUniform23 );
							let nodeConst33 = ( object.nodeUniform28 * float2( ( max( nodeVar120, 0.0 ) * 1750.0 ) ) );
							nodeVar126 = float3( ( nodeConst32.x - nodeConst33.x ), ( ( nodeVar120 * object.nodeUniform10 ) - object.nodeUniform29 ), ( nodeConst32.y - nodeConst33.y ) );
							let nodeConst34 = max( nodeVar47, object.nodeUniform38 );
							nodeVar130 = textureSampleLevel( nodeUniform30, nodeUniform30_sampler, ( nodeVar126 / float3( 7168.0 ) ), nodeConst34.x );
							let nodeConst35 = ( ( ( nodeVar128.x + nodeVar46 ) - 1.0 ) + ( ( dot( nodeVar130.xyz, float3( 0.7, 0.41, 0.23 ) ) * 0.69 ) * nodeVar46 ) );
							nodeVar122 = lerp( ( ( smoothstep( 0.0, 0.15, nodeConst35 ) * ( ( smoothstep( 0.45, 0.95, nodeConst35 ) * 0.92 ) + 0.07999999999999996 ) ) * 0.6 ), nodeConst35, nodeVar124 );
							nodeVar121 = ( ( smoothstep( ( - nodeVar125 ), nodeVar125, ( nodeVar122 - nodeVar120 ) ) * smoothstep( ( - nodeVar125 ), nodeVar125, nodeVar120 ) ) * nodeVar123 );
							

						}

						

					}

					nodeVar131 = nodeVar121;

					if (( ( ! nodeVar69 ) )) {

						nodeVar132 = 0.0;

						if (( ( nodeVar121 > 0.0 ) )) {

							nodeVar133 = lerp( lerp( 0.6, 0.24, nodeVar124 ), lerp( 1.0, 2.15, nodeVar124 ), clamp( ( nodeVar120 / max( nodeVar122, 0.001 ) ), 0.0, 1.0 ) );
							nodeVar132 = nodeVar121;

							if (( ( min( ( nodeVar122 - nodeVar120 ), nodeVar120 ) < ( ( ( nodeVar133 * nodeVar46 ) * 0.173 ) + nodeVar125 ) ) )) {

								let nodeConst34 = max( nodeVar47, object.nodeUniform38 );
								nodeVar134 = textureSampleLevel( nodeUniform30, nodeUniform30_sampler, ( nodeVar126 / float3( 896.0 ) ), nodeConst34.y );
								nodeVar135 = ( ( dot( nodeVar134.xyz, float3( 0.113, 0.04, 0.02 ) ) * nodeVar133 ) * nodeVar46 );
								nodeVar132 = ( ( smoothstep( ( - nodeVar125 ), nodeVar125, ( ( nodeVar122 - nodeVar135 ) - nodeVar120 ) ) * smoothstep( ( - nodeVar125 ), nodeVar125, ( nodeVar120 - nodeVar135 ) ) ) * nodeVar123 );
								

							}

							

						}

						nodeVar131 = nodeVar132;
						

					}

					nodeVar71 = ( nodeVar71 + ( ( nodeVar131 * object.nodeUniform37.w ) * nodeVar23 ) );
					

				}


				if (( ( nodeVar71 < 32.0 ) )) {

					let nodeConst36 = ( nodeVar45 + object.nodeUniform39.xyz );
					nodeVar136 = ( ( ( nodeConst36.y + ( dot( nodeConst36.xz, nodeConst36.xz ) / 12720000.0 ) ) - object.nodeUniform9 ) / object.nodeUniform10 );
					nodeVar137 = 0.0;
					nodeVar138 = 0.0;
					nodeVar139 = 0.0;
					nodeVar140 = 0.0;
					nodeVar141 = 0.095;
					nodeVar142 = float3( 0.0, 0.0, 0.0 );

					if (( ( ( ( nodeVar136 > -0.1 ) && ( nodeVar136 < 1.3 ) ) && ( nodeVar46 > 0.0 ) ) )) {

						nodeVar143 = textureSampleLevel( nodeUniform27, nodeUniform27_sampler, ( ( ( nodeConst36.xz + object.nodeUniform22 ) + object.nodeUniform23 ) / float2( 28672.0 ) ), 0.0 );
						nodeVar144 = nodeVar143.xy;
						nodeVar140 = clamp( ( object.nodeUniform18 + ( ( nodeVar144.y - 0.5 ) * object.nodeUniform19 ) ), 0.0, 1.0 );
						nodeVar141 = lerp( 0.2, 0.095, nodeVar140 );
						nodeVar145 = ( ( 1.0 - smoothstep( 0.0, 0.13, nodeVar136 ) ) * lerp( 0.0, 0.54, nodeVar140 ) );
						nodeVar139 = smoothstep( ( nodeVar145 - 0.1 ), nodeVar145, nodeVar144.x );
						let nodeConst37 = ( ( ( nodeVar144.x + nodeVar46 ) - 1.0 ) + ( nodeVar46 * 0.9246 ) );

						if (( ( ( lerp( ( ( smoothstep( 0.0, 0.15, nodeConst37 ) * ( ( smoothstep( 0.45, 0.95, nodeConst37 ) * 0.92 ) + 0.07999999999999996 ) ) * 0.6 ), nodeConst37, nodeVar140 ) >= ( nodeVar136 - nodeVar141 ) ) && ( nodeVar139 > 0.0 ) ) )) {

							let nodeConst38 = ( ( nodeConst36.xz + object.nodeUniform22 ) + object.nodeUniform23 );
							let nodeConst39 = ( object.nodeUniform28 * float2( ( max( nodeVar136, 0.0 ) * 1750.0 ) ) );
							nodeVar142 = float3( ( nodeConst38.x - nodeConst39.x ), ( ( nodeVar136 * object.nodeUniform10 ) - object.nodeUniform29 ), ( nodeConst38.y - nodeConst39.y ) );
							let nodeConst40 = max( nodeVar47, object.nodeUniform40 );
							nodeVar146 = textureSampleLevel( nodeUniform30, nodeUniform30_sampler, ( nodeVar142 / float3( 7168.0 ) ), nodeConst40.x );
							let nodeConst41 = ( ( ( nodeVar144.x + nodeVar46 ) - 1.0 ) + ( ( dot( nodeVar146.xyz, float3( 0.7, 0.41, 0.23 ) ) * 0.69 ) * nodeVar46 ) );
							nodeVar138 = lerp( ( ( smoothstep( 0.0, 0.15, nodeConst41 ) * ( ( smoothstep( 0.45, 0.95, nodeConst41 ) * 0.92 ) + 0.07999999999999996 ) ) * 0.6 ), nodeConst41, nodeVar140 );
							nodeVar137 = ( ( smoothstep( ( - nodeVar141 ), nodeVar141, ( nodeVar138 - nodeVar136 ) ) * smoothstep( ( - nodeVar141 ), nodeVar141, nodeVar136 ) ) * nodeVar139 );
							

						}

						

					}

					nodeVar147 = nodeVar137;

					if (( ( ! nodeVar69 ) )) {

						nodeVar148 = 0.0;

						if (( ( nodeVar137 > 0.0 ) )) {

							nodeVar149 = lerp( lerp( 0.6, 0.24, nodeVar140 ), lerp( 1.0, 2.15, nodeVar140 ), clamp( ( nodeVar136 / max( nodeVar138, 0.001 ) ), 0.0, 1.0 ) );
							nodeVar148 = nodeVar137;

							if (( ( min( ( nodeVar138 - nodeVar136 ), nodeVar136 ) < ( ( ( nodeVar149 * nodeVar46 ) * 0.173 ) + nodeVar141 ) ) )) {

								let nodeConst40 = max( nodeVar47, object.nodeUniform40 );
								nodeVar150 = textureSampleLevel( nodeUniform30, nodeUniform30_sampler, ( nodeVar142 / float3( 896.0 ) ), nodeConst40.y );
								nodeVar151 = ( ( dot( nodeVar150.xyz, float3( 0.113, 0.04, 0.02 ) ) * nodeVar149 ) * nodeVar46 );
								nodeVar148 = ( ( smoothstep( ( - nodeVar141 ), nodeVar141, ( ( nodeVar138 - nodeVar151 ) - nodeVar136 ) ) * smoothstep( ( - nodeVar141 ), nodeVar141, ( nodeVar136 - nodeVar151 ) ) ) * nodeVar139 );
								

							}

							

						}

						nodeVar147 = nodeVar148;
						

					}

					nodeVar71 = ( nodeVar71 + ( ( nodeVar147 * object.nodeUniform39.w ) * nodeVar23 ) );
					

				}


				if (( ( nodeVar71 < 32.0 ) )) {

					let nodeConst42 = ( nodeVar45 + object.nodeUniform41.xyz );
					nodeVar152 = ( ( ( nodeConst42.y + ( dot( nodeConst42.xz, nodeConst42.xz ) / 12720000.0 ) ) - object.nodeUniform9 ) / object.nodeUniform10 );
					nodeVar153 = 0.0;
					nodeVar154 = 0.0;
					nodeVar155 = 0.0;
					nodeVar156 = 0.0;
					nodeVar157 = 0.095;
					nodeVar158 = float3( 0.0, 0.0, 0.0 );

					if (( ( ( ( nodeVar152 > -0.1 ) && ( nodeVar152 < 1.3 ) ) && ( nodeVar46 > 0.0 ) ) )) {

						nodeVar159 = textureSampleLevel( nodeUniform27, nodeUniform27_sampler, ( ( ( nodeConst42.xz + object.nodeUniform22 ) + object.nodeUniform23 ) / float2( 28672.0 ) ), 0.0 );
						nodeVar160 = nodeVar159.xy;
						nodeVar156 = clamp( ( object.nodeUniform18 + ( ( nodeVar160.y - 0.5 ) * object.nodeUniform19 ) ), 0.0, 1.0 );
						nodeVar157 = lerp( 0.2, 0.095, nodeVar156 );
						nodeVar161 = ( ( 1.0 - smoothstep( 0.0, 0.13, nodeVar152 ) ) * lerp( 0.0, 0.54, nodeVar156 ) );
						nodeVar155 = smoothstep( ( nodeVar161 - 0.1 ), nodeVar161, nodeVar160.x );
						let nodeConst43 = ( ( ( nodeVar160.x + nodeVar46 ) - 1.0 ) + ( nodeVar46 * 0.9246 ) );

						if (( ( ( lerp( ( ( smoothstep( 0.0, 0.15, nodeConst43 ) * ( ( smoothstep( 0.45, 0.95, nodeConst43 ) * 0.92 ) + 0.07999999999999996 ) ) * 0.6 ), nodeConst43, nodeVar156 ) >= ( nodeVar152 - nodeVar157 ) ) && ( nodeVar155 > 0.0 ) ) )) {

							let nodeConst44 = ( ( nodeConst42.xz + object.nodeUniform22 ) + object.nodeUniform23 );
							let nodeConst45 = ( object.nodeUniform28 * float2( ( max( nodeVar152, 0.0 ) * 1750.0 ) ) );
							nodeVar158 = float3( ( nodeConst44.x - nodeConst45.x ), ( ( nodeVar152 * object.nodeUniform10 ) - object.nodeUniform29 ), ( nodeConst44.y - nodeConst45.y ) );
							let nodeConst46 = max( nodeVar47, object.nodeUniform42 );
							nodeVar162 = textureSampleLevel( nodeUniform30, nodeUniform30_sampler, ( nodeVar158 / float3( 7168.0 ) ), nodeConst46.x );
							let nodeConst47 = ( ( ( nodeVar160.x + nodeVar46 ) - 1.0 ) + ( ( dot( nodeVar162.xyz, float3( 0.7, 0.41, 0.23 ) ) * 0.69 ) * nodeVar46 ) );
							nodeVar154 = lerp( ( ( smoothstep( 0.0, 0.15, nodeConst47 ) * ( ( smoothstep( 0.45, 0.95, nodeConst47 ) * 0.92 ) + 0.07999999999999996 ) ) * 0.6 ), nodeConst47, nodeVar156 );
							nodeVar153 = ( ( smoothstep( ( - nodeVar157 ), nodeVar157, ( nodeVar154 - nodeVar152 ) ) * smoothstep( ( - nodeVar157 ), nodeVar157, nodeVar152 ) ) * nodeVar155 );
							

						}

						

					}

					nodeVar163 = nodeVar153;

					if (( ( ! nodeVar69 ) )) {

						nodeVar164 = 0.0;

						if (( ( nodeVar153 > 0.0 ) )) {

							nodeVar165 = lerp( lerp( 0.6, 0.24, nodeVar156 ), lerp( 1.0, 2.15, nodeVar156 ), clamp( ( nodeVar152 / max( nodeVar154, 0.001 ) ), 0.0, 1.0 ) );
							nodeVar164 = nodeVar153;

							if (( ( min( ( nodeVar154 - nodeVar152 ), nodeVar152 ) < ( ( ( nodeVar165 * nodeVar46 ) * 0.173 ) + nodeVar157 ) ) )) {

								let nodeConst46 = max( nodeVar47, object.nodeUniform42 );
								nodeVar166 = textureSampleLevel( nodeUniform30, nodeUniform30_sampler, ( nodeVar158 / float3( 896.0 ) ), nodeConst46.y );
								nodeVar167 = ( ( dot( nodeVar166.xyz, float3( 0.113, 0.04, 0.02 ) ) * nodeVar165 ) * nodeVar46 );
								nodeVar164 = ( ( smoothstep( ( - nodeVar157 ), nodeVar157, ( ( nodeVar154 - nodeVar167 ) - nodeVar152 ) ) * smoothstep( ( - nodeVar157 ), nodeVar157, ( nodeVar152 - nodeVar167 ) ) ) * nodeVar155 );
								

							}

							

						}

						nodeVar163 = nodeVar164;
						

					}

					nodeVar71 = ( nodeVar71 + ( ( nodeVar163 * object.nodeUniform41.w ) * nodeVar23 ) );
					

				}

				nodeVar36 = nodeVar71;
				nodeVar168 = 0.0;
				let nodeConst48 = ( nodeVar45 + float3( 0.0, 125.0, 0.0 ) );
				nodeVar169 = ( ( ( nodeConst48.y + ( dot( nodeConst48.xz, nodeConst48.xz ) / 12720000.0 ) ) - object.nodeUniform9 ) / object.nodeUniform10 );
				nodeVar170 = 0.0;
				nodeVar171 = 0.0;
				nodeVar172 = 0.0;
				nodeVar173 = 0.0;
				nodeVar174 = 0.095;
				nodeVar175 = float3( 0.0, 0.0, 0.0 );

				if (( ( ( ( nodeVar169 > -0.1 ) && ( nodeVar169 < 1.3 ) ) && ( nodeVar46 > 0.0 ) ) )) {

					nodeVar176 = textureSampleLevel( nodeUniform27, nodeUniform27_sampler, ( ( ( nodeConst48.xz + object.nodeUniform22 ) + object.nodeUniform23 ) / float2( 28672.0 ) ), 0.0 );
					nodeVar177 = nodeVar176.xy;
					nodeVar173 = clamp( ( object.nodeUniform18 + ( ( nodeVar177.y - 0.5 ) * object.nodeUniform19 ) ), 0.0, 1.0 );
					nodeVar174 = lerp( 0.2, 0.095, nodeVar173 );
					nodeVar178 = ( ( 1.0 - smoothstep( 0.0, 0.13, nodeVar169 ) ) * lerp( 0.0, 0.54, nodeVar173 ) );
					nodeVar172 = smoothstep( ( nodeVar178 - 0.1 ), nodeVar178, nodeVar177.x );
					let nodeConst49 = ( ( ( nodeVar177.x + nodeVar46 ) - 1.0 ) + ( nodeVar46 * 0.9246 ) );

					if (( ( ( lerp( ( ( smoothstep( 0.0, 0.15, nodeConst49 ) * ( ( smoothstep( 0.45, 0.95, nodeConst49 ) * 0.92 ) + 0.07999999999999996 ) ) * 0.6 ), nodeConst49, nodeVar173 ) >= ( nodeVar169 - nodeVar174 ) ) && ( nodeVar172 > 0.0 ) ) )) {

						let nodeConst50 = ( ( nodeConst48.xz + object.nodeUniform22 ) + object.nodeUniform23 );
						let nodeConst51 = ( object.nodeUniform28 * float2( ( max( nodeVar169, 0.0 ) * 1750.0 ) ) );
						nodeVar175 = float3( ( nodeConst50.x - nodeConst51.x ), ( ( nodeVar169 * object.nodeUniform10 ) - object.nodeUniform29 ), ( nodeConst50.y - nodeConst51.y ) );
						nodeVar179 = textureSampleLevel( nodeUniform30, nodeUniform30_sampler, ( nodeVar175 / float3( 7168.0 ) ), ( nodeVar47 + float2( 1.0 ) ).x );
						let nodeConst52 = ( ( ( nodeVar177.x + nodeVar46 ) - 1.0 ) + ( ( dot( nodeVar179.xyz, float3( 0.7, 0.41, 0.23 ) ) * 0.69 ) * nodeVar46 ) );
						nodeVar171 = lerp( ( ( smoothstep( 0.0, 0.15, nodeConst52 ) * ( ( smoothstep( 0.45, 0.95, nodeConst52 ) * 0.92 ) + 0.07999999999999996 ) ) * 0.6 ), nodeConst52, nodeVar173 );
						nodeVar170 = ( ( smoothstep( ( - nodeVar174 ), nodeVar174, ( nodeVar171 - nodeVar169 ) ) * smoothstep( ( - nodeVar174 ), nodeVar174, nodeVar169 ) ) * nodeVar172 );
						

					}

					

				}

				nodeVar168 = ( nodeVar168 + ( nodeVar170 * 250.0 ) );
				let nodeConst53 = ( nodeVar45 + float3( 0.0, 600.0, 0.0 ) );
				nodeVar180 = ( ( ( nodeConst53.y + ( dot( nodeConst53.xz, nodeConst53.xz ) / 12720000.0 ) ) - object.nodeUniform9 ) / object.nodeUniform10 );
				nodeVar181 = 0.0;
				nodeVar182 = 0.0;
				nodeVar183 = 0.0;
				nodeVar184 = 0.0;
				nodeVar185 = 0.095;
				nodeVar186 = float3( 0.0, 0.0, 0.0 );

				if (( ( ( ( nodeVar180 > -0.1 ) && ( nodeVar180 < 1.3 ) ) && ( nodeVar46 > 0.0 ) ) )) {

					nodeVar187 = textureSampleLevel( nodeUniform27, nodeUniform27_sampler, ( ( ( nodeConst53.xz + object.nodeUniform22 ) + object.nodeUniform23 ) / float2( 28672.0 ) ), 0.0 );
					nodeVar188 = nodeVar187.xy;
					nodeVar184 = clamp( ( object.nodeUniform18 + ( ( nodeVar188.y - 0.5 ) * object.nodeUniform19 ) ), 0.0, 1.0 );
					nodeVar185 = lerp( 0.2, 0.095, nodeVar184 );
					nodeVar189 = ( ( 1.0 - smoothstep( 0.0, 0.13, nodeVar180 ) ) * lerp( 0.0, 0.54, nodeVar184 ) );
					nodeVar183 = smoothstep( ( nodeVar189 - 0.1 ), nodeVar189, nodeVar188.x );
					let nodeConst54 = ( ( ( nodeVar188.x + nodeVar46 ) - 1.0 ) + ( nodeVar46 * 0.9246 ) );

					if (( ( ( lerp( ( ( smoothstep( 0.0, 0.15, nodeConst54 ) * ( ( smoothstep( 0.45, 0.95, nodeConst54 ) * 0.92 ) + 0.07999999999999996 ) ) * 0.6 ), nodeConst54, nodeVar184 ) >= ( nodeVar180 - nodeVar185 ) ) && ( nodeVar183 > 0.0 ) ) )) {

						let nodeConst55 = ( ( nodeConst53.xz + object.nodeUniform22 ) + object.nodeUniform23 );
						let nodeConst56 = ( object.nodeUniform28 * float2( ( max( nodeVar180, 0.0 ) * 1750.0 ) ) );
						nodeVar186 = float3( ( nodeConst55.x - nodeConst56.x ), ( ( nodeVar180 * object.nodeUniform10 ) - object.nodeUniform29 ), ( nodeConst55.y - nodeConst56.y ) );
						nodeVar190 = textureSampleLevel( nodeUniform30, nodeUniform30_sampler, ( nodeVar186 / float3( 7168.0 ) ), ( nodeVar47 + float2( 1.0 ) ).x );
						let nodeConst57 = ( ( ( nodeVar188.x + nodeVar46 ) - 1.0 ) + ( ( dot( nodeVar190.xyz, float3( 0.7, 0.41, 0.23 ) ) * 0.69 ) * nodeVar46 ) );
						nodeVar182 = lerp( ( ( smoothstep( 0.0, 0.15, nodeConst57 ) * ( ( smoothstep( 0.45, 0.95, nodeConst57 ) * 0.92 ) + 0.07999999999999996 ) ) * 0.6 ), nodeConst57, nodeVar184 );
						nodeVar181 = ( ( smoothstep( ( - nodeVar185 ), nodeVar185, ( nodeVar182 - nodeVar180 ) ) * smoothstep( ( - nodeVar185 ), nodeVar185, nodeVar180 ) ) * nodeVar183 );
						

					}

					

				}

				nodeVar168 = ( nodeVar168 + ( nodeVar181 * 700.0 ) );
				nodeVar37 = ( nodeVar168 * nodeVar23 );
				nodeVar33 = nodeVar25;
				nodeVar34 = nodeVar63;

				if (( nodeVar69 )) {

					nodeVar191 = 1;

				} else {

					nodeVar191 = 0;

				}

				nodeVar35 = nodeVar191;
				

			}

			let nodeConst58 = ( nodeVar65 * 25.0 );
			nodeVar192 = exp( ( ( nodeVar36 + nodeConst58 ) * -0.25 ) );
			nodeVar193 = ( nodeVar192 * nodeVar192 );
			nodeVar194 = ( nodeVar11 * ( 1.0 - nodeVar68 ) );
			nodeVar6 = ( nodeVar6 + ( ( ( nodeVar194 * dot( float3( ( nodeVar193 * nodeVar193 ), ( nodeVar193 * 0.5 ), ( nodeVar192 * 0.25 ) ), nodeVar17 ) ) * lerp( 1.0, ( 1.0 - exp( ( nodeVar63 * -2.0 ) ) ), nodeVar18 ) ) * lerp( 1.0, lerp( 0.15, 1.0, smoothstep( 0.0, 0.13, nodeVar67 ) ), 0.88 ) ) );
			nodeVar195 = ( ( ( 0.8 / ( ( ( nodeVar37 + nodeConst58 ) * 0.35 ) + 1.0 ) ) + 0.2 ) * nodeVar194 );
			nodeVar196 = sqrt( nodeVar67 );
			nodeVar7 = ( nodeVar7 + ( nodeVar195 * ( ( nodeVar196 * 0.55 ) + 0.44999999999999996 ) ) );
			nodeVar8 = ( nodeVar8 + ( nodeVar195 * ( ( 1.0 - nodeVar196 ) * 0.55 ) ) );
			nodeVar9 = ( nodeVar9 + ( nodeVar194 * ( 1.0 - nodeVar67 ) ) );
			nodeVar10 = ( nodeVar10 + ( ( ( ( nodeVar194 * ( 1.0 - nodeVar192 ) ) * ( 1.0 / ( ( ( ( max( ( ( min( nodeVar50, 1.0 ) - ( ( nodeVar46 * lerp( 1.0, 2.15, nodeVar52 ) ) * 0.08287866586423415 ) ) - nodeVar48 ), 0.0 ) * object.nodeUniform10 ) * nodeVar23 ) * 0.14999999999999997 ) + 1.0 ) ) ) * lerp( ( lerp( 1.0, 0.3, nodeVar52 ) * lerp( 1.0, object.nodeUniform43, nodeVar52 ) ), 1.0, nodeVar24 ) ) * object.nodeUniform44 ) );

			if (( ( object.nodeUniform45 > 0.5 ) )) {

				nodeVar197 = float3( ( nodeVar45.x + object.nodeUniform22.x ), nodeVar45.y, ( nodeVar45.z + object.nodeUniform22.y ) );
				let nodeConst59 = length( ( nodeVar197 - object.nodeUniform47.xyz ) );
				let nodeConst60 = ( object.nodeUniform47.w * 0.2 );
				let nodeConst61 = length( ( nodeVar197 - object.nodeUniform49.xyz ) );
				let nodeConst62 = ( object.nodeUniform49.w * 0.2 );
				let nodeConst63 = length( ( nodeVar197 - object.nodeUniform51.xyz ) );
				let nodeConst64 = ( object.nodeUniform51.w * 0.2 );
				let nodeConst65 = length( ( nodeVar197 - object.nodeUniform53.xyz ) );
				let nodeConst66 = ( object.nodeUniform53.w * 0.2 );
				nodeVar5 = ( nodeVar5 + ( ( ( ( ( float3( 0.0, 0.0, 0.0 ) + ( object.nodeUniform46 * float3( ( exp( ( - ( nodeConst59 / object.nodeUniform47.w ) ) ) / ( ( ( nodeConst59 * nodeConst59 ) / ( nodeConst60 * nodeConst60 ) ) + 1.0 ) ) ) ) ) + ( object.nodeUniform48 * float3( ( exp( ( - ( nodeConst61 / object.nodeUniform49.w ) ) ) / ( ( ( nodeConst61 * nodeConst61 ) / ( nodeConst62 * nodeConst62 ) ) + 1.0 ) ) ) ) ) + ( object.nodeUniform50 * float3( ( exp( ( - ( nodeConst63 / object.nodeUniform51.w ) ) ) / ( ( ( nodeConst63 * nodeConst63 ) / ( nodeConst64 * nodeConst64 ) ) + 1.0 ) ) ) ) ) + ( object.nodeUniform52 * float3( ( exp( ( - ( nodeConst65 / object.nodeUniform53.w ) ) ) / ( ( ( nodeConst65 * nodeConst65 ) / ( nodeConst66 * nodeConst66 ) ) + 1.0 ) ) ) ) ) * float3( nodeVar194 ) ) );
				

			}

			nodeVar12 = ( nodeVar12 + ( nodeVar194 * nodeVar25 ) );
			nodeVar11 = ( nodeVar11 * nodeVar68 );
			nodeVar28 = ( nodeVar28 + ( nodeVar65 * nodeVar66 ) );
			nodeVar25 = ( nodeVar25 + nodeVar66 );

		}

		

	}

	nodeVar198 = ( 1.0 - nodeVar11 );

	if (( ( nodeVar198 > 0.0 ) )) {

		nodeVar199 = ( ( max( nodeVar1.y, 0.0 ) * 0.8571428571428571 ) + 0.42857142857142855 );
		nodeVar4 = ( ( ( object.nodeUniform54 * float3( ( nodeVar6 * object.nodeUniform55 ) ) ) + ( ( ( ( ( cloudColumnTopRead[ 1u ].xyz + object.nodeUniform57 ) * float3( nodeVar7 ) ) + ( ( cloudColumnTopRead[ 3u ].xyz + object.nodeUniform57 ) * float3( nodeVar8 ) ) ) + ( ( ( cloudColumnTopRead[ 0u ].xyz + cloudColumnTopRead[ 1u ].xyz ) * float3( 0.0091, 0.0152, 0.0185 ) ) * float3( nodeVar9 ) ) ) * float3( ( object.nodeUniform58 * 1.393 ) ) ) ) + ( cloudColumnTopRead[ 0u ].xyz * float3( ( nodeVar10 * ( nodeVar199 + ( ( 1.0 - nodeVar199 ) * object.nodeUniform59 ) ) ) ) ) );
		

	}


	if (( ( nodeVar198 > 0.0001 ) )) {

		nodeVar200 = ( nodeVar12 / max( nodeVar198, 0.0001 ) );

	} else {

		nodeVar200 = ( nodeVar2 + 4000.0 );

	}

	nodeVar201 = nodeVar200;
	nodeVar202 = float3( 0.0, 0.0, 0.0 );
	nodeVar203 = float3( 0.0, 0.0, 0.0 );
	nodeVar204 = 1.0;
	nodeVar205 = min( cloudLayerDistance( object.nodeUniform8, nodeVar1.y, object.nodeUniform9 ), 42000.0 );

	if (( ( ( ( nodeVar205 > 1400.0 ) && ( nodeVar1.y > 0.0 ) ) && ( max( object.nodeUniform60, max( object.nodeUniform61, ( ( object.nodeUniform16 - 0.5 ) * object.nodeUniform62 ) ) ) > 0.0 ) ) )) {

		nodeVar206 = dot( nodeVar1, object.nodeUniform17 );
		nodeVar207 = ( object.nodeUniform54 * float3( object.nodeUniform55 ) );
		nodeVar208 = ( ( object.nodeUniform17.y > 0.01 ) && ( max( nodeVar207.x, max( nodeVar207.y, nodeVar207.z ) ) > 0.00001 ) );
		nodeVar209 = ( acos( clamp( ( - nodeVar206 ), -1.0, 1.0 ) ) * 0.8952465548919113 );
		nodeVar210 = textureSampleLevel( nodeUniform63, nodeUniform63_sampler, float2( min( nodeVar209, 1.0 ), 0.5 ), 0.0 );

		if (( ( nodeVar209 < 1.0 ) )) {

			nodeVar211 = object.nodeUniform64;

		} else {

			nodeVar211 = 0.0;

		}

		nodeVar212 = ( ( ( ( ( nodeVar210.xyz * float3( ( ( smoothstep( 0.71875, 0.75, nodeVar209 ) * 0.8 ) + 1.0 ) ) ) * float3( nodeVar211 ) ) * float3( 1.0 ) ) + float3( ( ( min( ( ( 0.4375 / ( pow( max( ( 1.5625 - ( nodeVar206 * 1.5 ) ), 0.001 ), 1.5 ) * 12.566370614359172 ) ) * 12.566370614359172 ), 8.0 ) * 0.85 ) + 0.15 ) ) ) * float3( 0.07957747154594767 ) );
		nodeVar213 = atmoMuTexel( float3( 0.0, 1.0, 0.0 ).y, object.nodeUniform65, 512.0 );
		nodeVar214 = atmoBsplineTaps( nodeVar213.x );
		nodeVar215 = ( clamp( nodeVar214.x, nodeVar213.y, nodeVar213.z ) / 512.0 );
		nodeVar216 = ( clamp( nodeVar214.y, nodeVar213.y, nodeVar213.z ) / 512.0 );
		let nodeConst67 = float2( nodeVar216, 0.25 );
		nodeVar217 = textureSampleLevel( nodeUniform66, nodeUniform66_sampler, nodeConst67, 0.0 );
		let nodeConst68 = float2( nodeVar215, 0.25 );
		nodeVar218 = textureSampleLevel( nodeUniform66, nodeUniform66_sampler, nodeConst68, 0.0 );
		nodeVar219 = lerp( nodeVar217, nodeVar218, nodeVar214.z );
		let nodeConst69 = float2( nodeVar216, 0.25 );
		nodeVar220 = textureSampleLevel( nodeUniform67, nodeUniform67_sampler, nodeConst69, 0.0 ).xy;
		let nodeConst70 = float2( nodeVar215, 0.25 );
		nodeVar221 = textureSampleLevel( nodeUniform67, nodeUniform67_sampler, nodeConst70, 0.0 ).xy;
		nodeVar222 = lerp( nodeVar220, nodeVar221, nodeVar214.z );
		nodeVar223 = dot( float3( 0.0, 1.0, 0.0 ), object.nodeUniform68 );
		nodeVar224 = atmoMuTexel( float3( 0.0, 1.0, 0.0 ).y, object.nodeUniform65, 512.0 );
		nodeVar225 = atmoBsplineTaps( nodeVar224.x );
		nodeVar226 = ( clamp( nodeVar225.x, nodeVar224.y, nodeVar224.z ) / 512.0 );
		nodeVar227 = ( clamp( nodeVar225.y, nodeVar224.y, nodeVar224.z ) / 512.0 );
		let nodeConst71 = float2( nodeVar227, 0.75 );
		nodeVar228 = textureSampleLevel( nodeUniform66, nodeUniform66_sampler, nodeConst71, 0.0 );
		let nodeConst72 = float2( nodeVar226, 0.75 );
		nodeVar229 = textureSampleLevel( nodeUniform66, nodeUniform66_sampler, nodeConst72, 0.0 );
		nodeVar230 = lerp( nodeVar228, nodeVar229, nodeVar225.z );
		let nodeConst73 = float2( nodeVar227, 0.75 );
		nodeVar231 = textureSampleLevel( nodeUniform67, nodeUniform67_sampler, nodeConst73, 0.0 ).xy;
		let nodeConst74 = float2( nodeVar226, 0.75 );
		nodeVar232 = textureSampleLevel( nodeUniform67, nodeUniform67_sampler, nodeConst74, 0.0 ).xy;
		nodeVar233 = lerp( nodeVar231, nodeVar232, nodeVar225.z );
		nodeVar234 = dot( float3( 0.0, 1.0, 0.0 ), object.nodeUniform69 );
		nodeVar235 = ( ( ( ( ( ( nodeVar219.xyz * float3( atmoSkyRayleighPhase( nodeVar223, object.nodeUniform70 ) ) ) + ( float3( nodeVar219.w, nodeVar222.x, nodeVar222.y ) * float3( atmoCornetteShanks( nodeVar223, object.nodeUniform71 ) ) ) ) * float3( atmoSkyShadow( float3( 0.0, 1.0, 0.0 ), object.nodeUniform68, object.nodeUniform72, ( object.nodeUniform73 * 0.017453292519943295 ) ) ) ) * object.nodeUniform74 ) + ( ( ( ( ( nodeVar230.xyz * float3( object.nodeUniform75 ) ) * float3( atmoSkyRayleighPhase( nodeVar234, object.nodeUniform70 ) ) ) + ( ( float3( nodeVar230.w, nodeVar233.x, nodeVar233.y ) * float3( object.nodeUniform76 ) ) * float3( atmoCornetteShanks( nodeVar234, object.nodeUniform71 ) ) ) ) * float3( atmoSkyShadow( float3( 0.0, 1.0, 0.0 ), object.nodeUniform69, object.nodeUniform72, ( object.nodeUniform73 * 0.017453292519943295 ) ) ) ) * object.nodeUniform77 ) ) + object.nodeUniform57 );
		nodeVar236 = ( cloudColumnTopRead[ 3u ].xyz + object.nodeUniform57 );

		if (( ( object.nodeUniform16 < 0.32 ) )) {

			nodeVar237 = ( object.nodeUniform16 * 1.53125 );

		} else {


			if (( ( object.nodeUniform16 < 0.8 ) )) {

				nodeVar238 = ( ( ( object.nodeUniform16 - 0.32 ) * 0.3541666666666667 ) + 0.49 );

			} else {

				nodeVar238 = ( ( ( object.nodeUniform16 - 0.8 ) * 1.7 ) + 0.66 );

			}

			nodeVar237 = nodeVar238;

		}

		nodeVar239 = smoothstep( 0.7, 0.95, nodeVar237 );
		nodeVar240 = lerp( 1.0, 0.3, nodeVar239 );
		nodeVar241 = ( ( lerp( nodeVar235, nodeVar236, 0.55 ) * float3( 0.34825 ) ) * float3( nodeVar240 ) );
		let nodeConst75 = normalize( float3( ( nodeVar1.x + 0.00001 ), 0.03, nodeVar1.z ) );
		nodeVar242 = atmoMuTexel( nodeConst75.y, object.nodeUniform65, 512.0 );
		nodeVar243 = atmoBsplineTaps( nodeVar242.x );
		nodeVar244 = ( clamp( nodeVar243.x, nodeVar242.y, nodeVar242.z ) / 512.0 );
		nodeVar245 = ( clamp( nodeVar243.y, nodeVar242.y, nodeVar242.z ) / 512.0 );
		let nodeConst76 = float2( nodeVar245, 0.25 );
		nodeVar246 = textureSampleLevel( nodeUniform66, nodeUniform66_sampler, nodeConst76, 0.0 );
		let nodeConst77 = float2( nodeVar244, 0.25 );
		nodeVar247 = textureSampleLevel( nodeUniform66, nodeUniform66_sampler, nodeConst77, 0.0 );
		nodeVar248 = lerp( nodeVar246, nodeVar247, nodeVar243.z );
		let nodeConst78 = float2( nodeVar245, 0.25 );
		nodeVar249 = textureSampleLevel( nodeUniform67, nodeUniform67_sampler, nodeConst78, 0.0 ).xy;
		let nodeConst79 = float2( nodeVar244, 0.25 );
		nodeVar250 = textureSampleLevel( nodeUniform67, nodeUniform67_sampler, nodeConst79, 0.0 ).xy;
		nodeVar251 = lerp( nodeVar249, nodeVar250, nodeVar243.z );
		nodeVar252 = dot( nodeConst75, object.nodeUniform68 );
		nodeVar253 = atmoMuTexel( nodeConst75.y, object.nodeUniform65, 512.0 );
		nodeVar254 = atmoBsplineTaps( nodeVar253.x );
		nodeVar255 = ( clamp( nodeVar254.x, nodeVar253.y, nodeVar253.z ) / 512.0 );
		nodeVar256 = ( clamp( nodeVar254.y, nodeVar253.y, nodeVar253.z ) / 512.0 );
		let nodeConst80 = float2( nodeVar256, 0.75 );
		nodeVar257 = textureSampleLevel( nodeUniform66, nodeUniform66_sampler, nodeConst80, 0.0 );
		let nodeConst81 = float2( nodeVar255, 0.75 );
		nodeVar258 = textureSampleLevel( nodeUniform66, nodeUniform66_sampler, nodeConst81, 0.0 );
		nodeVar259 = lerp( nodeVar257, nodeVar258, nodeVar254.z );
		let nodeConst82 = float2( nodeVar256, 0.75 );
		nodeVar260 = textureSampleLevel( nodeUniform67, nodeUniform67_sampler, nodeConst82, 0.0 ).xy;
		let nodeConst83 = float2( nodeVar255, 0.75 );
		nodeVar261 = textureSampleLevel( nodeUniform67, nodeUniform67_sampler, nodeConst83, 0.0 ).xy;
		nodeVar262 = lerp( nodeVar260, nodeVar261, nodeVar254.z );
		nodeVar263 = dot( nodeConst75, object.nodeUniform69 );
		nodeVar264 = ( ( ( ( ( ( ( nodeVar248.xyz * float3( atmoSkyRayleighPhase( nodeVar252, object.nodeUniform70 ) ) ) + ( float3( nodeVar248.w, nodeVar251.x, nodeVar251.y ) * float3( atmoCornetteShanks( nodeVar252, object.nodeUniform71 ) ) ) ) * float3( atmoSkyShadow( nodeConst75, object.nodeUniform68, object.nodeUniform72, ( object.nodeUniform73 * 0.017453292519943295 ) ) ) ) * object.nodeUniform74 ) + ( ( ( ( ( nodeVar259.xyz * float3( object.nodeUniform75 ) ) * float3( atmoSkyRayleighPhase( nodeVar263, object.nodeUniform70 ) ) ) + ( ( float3( nodeVar259.w, nodeVar262.x, nodeVar262.y ) * float3( object.nodeUniform76 ) ) * float3( atmoCornetteShanks( nodeVar263, object.nodeUniform71 ) ) ) ) * float3( atmoSkyShadow( nodeConst75, object.nodeUniform69, object.nodeUniform72, ( object.nodeUniform73 * 0.017453292519943295 ) ) ) ) * object.nodeUniform77 ) ) + object.nodeUniform57 ) * float3( nodeVar240 ) );
		nodeVar265 = atmoMuTexel( nodeVar1.y, object.nodeUniform65, 512.0 );
		nodeVar266 = atmoBsplineTaps( nodeVar265.x );
		nodeVar267 = ( clamp( nodeVar266.x, nodeVar265.y, nodeVar265.z ) / 512.0 );
		nodeVar268 = ( clamp( nodeVar266.y, nodeVar265.y, nodeVar265.z ) / 512.0 );
		let nodeConst84 = float2( nodeVar268, 0.25 );
		nodeVar269 = textureSampleLevel( nodeUniform66, nodeUniform66_sampler, nodeConst84, 0.0 );
		let nodeConst85 = float2( nodeVar267, 0.25 );
		nodeVar270 = textureSampleLevel( nodeUniform66, nodeUniform66_sampler, nodeConst85, 0.0 );
		nodeVar271 = lerp( nodeVar269, nodeVar270, nodeVar266.z );
		let nodeConst86 = float2( nodeVar268, 0.25 );
		nodeVar272 = textureSampleLevel( nodeUniform67, nodeUniform67_sampler, nodeConst86, 0.0 ).xy;
		let nodeConst87 = float2( nodeVar267, 0.25 );
		nodeVar273 = textureSampleLevel( nodeUniform67, nodeUniform67_sampler, nodeConst87, 0.0 ).xy;
		nodeVar274 = lerp( nodeVar272, nodeVar273, nodeVar266.z );
		nodeVar275 = dot( nodeVar1, object.nodeUniform68 );
		nodeVar276 = atmoMuTexel( nodeVar1.y, object.nodeUniform65, 512.0 );
		nodeVar277 = atmoBsplineTaps( nodeVar276.x );
		nodeVar278 = ( clamp( nodeVar277.x, nodeVar276.y, nodeVar276.z ) / 512.0 );
		nodeVar279 = ( clamp( nodeVar277.y, nodeVar276.y, nodeVar276.z ) / 512.0 );
		let nodeConst88 = float2( nodeVar279, 0.75 );
		nodeVar280 = textureSampleLevel( nodeUniform66, nodeUniform66_sampler, nodeConst88, 0.0 );
		let nodeConst89 = float2( nodeVar278, 0.75 );
		nodeVar281 = textureSampleLevel( nodeUniform66, nodeUniform66_sampler, nodeConst89, 0.0 );
		nodeVar282 = lerp( nodeVar280, nodeVar281, nodeVar277.z );
		let nodeConst90 = float2( nodeVar279, 0.75 );
		nodeVar283 = textureSampleLevel( nodeUniform67, nodeUniform67_sampler, nodeConst90, 0.0 ).xy;
		let nodeConst91 = float2( nodeVar278, 0.75 );
		nodeVar284 = textureSampleLevel( nodeUniform67, nodeUniform67_sampler, nodeConst91, 0.0 ).xy;
		nodeVar285 = lerp( nodeVar283, nodeVar284, nodeVar277.z );
		nodeVar286 = dot( nodeVar1, object.nodeUniform69 );
		nodeVar287 = lerp( ( ( ( ( ( ( nodeVar271.xyz * float3( atmoSkyRayleighPhase( nodeVar275, object.nodeUniform70 ) ) ) + ( float3( nodeVar271.w, nodeVar274.x, nodeVar274.y ) * float3( atmoCornetteShanks( nodeVar275, object.nodeUniform71 ) ) ) ) * float3( atmoSkyShadow( nodeVar1, object.nodeUniform68, object.nodeUniform72, ( object.nodeUniform73 * 0.017453292519943295 ) ) ) ) * object.nodeUniform74 ) + ( ( ( ( ( nodeVar282.xyz * float3( object.nodeUniform75 ) ) * float3( atmoSkyRayleighPhase( nodeVar286, object.nodeUniform70 ) ) ) + ( ( float3( nodeVar282.w, nodeVar285.x, nodeVar285.y ) * float3( object.nodeUniform76 ) ) * float3( atmoCornetteShanks( nodeVar286, object.nodeUniform71 ) ) ) ) * float3( atmoSkyShadow( nodeVar1, object.nodeUniform69, object.nodeUniform72, ( object.nodeUniform73 * 0.017453292519943295 ) ) ) ) * object.nodeUniform77 ) ) + object.nodeUniform57 ), nodeVar241, nodeVar239 );
		nodeVar288 = ( -0.000033333333333333335 / ( ( nodeVar239 * 5.0 ) + 1.0 ) );
		nodeVar289 = ( nodeVar205 - 700.0 );
		nodeVar290 = ( object.nodeUniform28 * float2( object.nodeUniform78 ) );
		nodeVar291 = ( object.nodeUniform29 * 3.2 );
		nodeVar292 = max( object.nodeUniform17.y, 0.03 );

		for ( int i = 0; i < 16; i ++ ) {


			if (( ( nodeVar204 < 0.01 ) )) {

				break;
				

			}

			nodeVar293 = ( ( pow( ( float( i ) / 16.0 ), 1.8 ) * nodeVar289 ) + 700.0 );
			nodeVar294 = ( ( ( pow( ( ( float( i ) + 1.0 ) / 16.0 ), 1.8 ) * nodeVar289 ) + 700.0 ) - nodeVar293 );
			let nodeConst2 = frac( ( frac( ( sin( dot( ( ( float2( nodeVar0 ) * float2( 4.0 ) ) + object.nodeUniform3 ), float2( 12.9898, 78.233 ) ) ) * 43758.5453 ) ) + object.nodeUniform21 ) );
			nodeVar295 = ( nodeVar293 + ( nodeVar294 * nodeConst2 ) );
			nodeVar296 = ( ( object.nodeUniform8 + ( nodeVar1.y * nodeVar295 ) ) + ( ( ( dot( nodeVar1.xz, nodeVar1.xz ) * nodeVar295 ) * nodeVar295 ) / 12720000.0 ) );
			nodeVar297 = max( ( object.nodeUniform9 - nodeVar296 ), 0.0 );
			nodeVar298 = ( nodeVar1.xz * float2( nodeVar295 ) );
			nodeVar299 = ( nodeVar298 - ( nodeVar290 * float2( nodeVar297 ) ) );
			nodeVar300 = textureSampleLevel( nodeUniform27, nodeUniform27_sampler, ( ( ( nodeVar299 + object.nodeUniform22 ) + object.nodeUniform23 ) / float2( 28672.0 ) ), 0.0 );
			let nodeConst92 = smoothstep( 0.25, 0.45, nodeVar300.x );
			let nodeConst93 = lerp( 0.2, 0.095, object.nodeUniform18 );

			if (( ( object.nodeUniform16 < 0.32 ) )) {

				nodeVar301 = ( object.nodeUniform16 * 1.53125 );

			} else {


				if (( ( object.nodeUniform16 < 0.8 ) )) {

					nodeVar302 = ( ( ( object.nodeUniform16 - 0.32 ) * 0.3541666666666667 ) + 0.49 );

				} else {

					nodeVar302 = ( ( ( object.nodeUniform16 - 0.8 ) * 1.7 ) + 0.66 );

				}

				nodeVar301 = nodeVar302;

			}

			let nodeConst94 = ( ( ( nodeVar300.x + nodeVar301 ) - 1.0 ) + ( nodeVar301 * 0.45 ) );
			let nodeConst95 = lerp( ( ( smoothstep( 0.0, 0.15, nodeConst94 ) * ( ( smoothstep( 0.45, 0.95, nodeConst94 ) * 0.92 ) + 0.07999999999999996 ) ) * 0.6 ), nodeConst94, object.nodeUniform18 );
			let nodeConst96 = ( ( 1.0 - smoothstep( 0.0, 0.13, 0.13 ) ) * lerp( 0.0, 0.54, object.nodeUniform18 ) );
			let nodeConst97 = ( smoothstep( ( - nodeConst93 ), nodeConst93, ( nodeConst95 - 0.13 ) ) * smoothstep( ( nodeConst96 - 0.1 ), nodeConst96, nodeVar300.x ) );
			nodeVar303 = max( ( ( object.nodeUniform60 * ( ( ( nodeConst92 * nodeConst92 ) * 0.75 ) + 0.25 ) ) * nodeConst97 ), max( ( ( ( ( smoothstep( 0.2, 0.35, nodeConst95 ) * nodeConst97 ) * ( smoothstep( 0.55, 0.62, nodeVar301 ) * ( 1.0 - smoothstep( 0.7, 0.85, nodeVar301 ) ) ) ) * object.nodeUniform62 ) * 0.4 ), ( ( ( max( ( object.nodeUniform61 - object.nodeUniform60 ), 0.0 ) * smoothstep( 0.12, 0.3, nodeConst95 ) ) * nodeConst97 ) * 0.5 ) ) );

			if (( ( nodeVar303 > 0.003 ) )) {

				nodeVar304 = ( ( nodeVar299 + object.nodeUniform22 ) + object.nodeUniform23 );
				nodeVar305 = ( ( nodeVar296 + nodeVar291 ) / 3822.933333333334 );
				let nodeConst98 = ( nodeVar295 * ( ( object.nodeUniform6.y * 2.0 ) / object.nodeUniform26 ) );
				nodeVar306 = textureSampleLevel( nodeUniform30, nodeUniform30_sampler, float3( ( nodeVar304.x / 2048.0 ), ( nodeVar305 / 6.0 ), ( nodeVar304.y / 2048.0 ) ), max( log2( max( ( nodeConst98 * 0.03125 ), 1.0 ) ), 0.0 ) );
				nodeVar307 = textureSampleLevel( nodeUniform30, nodeUniform30_sampler, float3( ( nodeVar304.x / 512.0 ), nodeVar305, ( nodeVar304.y / 512.0 ) ), max( log2( max( ( nodeConst98 * 0.125 ), 1.0 ) ), 0.0 ) );
				let nodeConst99 = ( ( ( 1.0 - clamp( ( nodeVar303 * 2.5 ), 0.0, 1.0 ) ) * 2600.0 ) - 1500.0 );
				nodeVar308 = ( ( ( nodeVar303 * ( clamp( ( ( nodeVar306.x * 3.0 ) - 1.2 ), 0.0, 1.0 ) * ( ( ( nodeVar307.y * nodeVar307.y ) * 2.6 ) + 0.15 ) ) ) * ( ( smoothstep( nodeConst99, ( nodeConst99 + 1500.0 ), nodeVar296 ) * smoothstep( 0.0, 300.0, nodeVar297 ) ) * smoothstep( 700.0, 1750.0, nodeVar295 ) ) ) * 0.0004 );
				nodeVar309 = 0.0;

				if (( nodeVar208 )) {

					let nodeConst100 = lerp( 0.2, 0.095, object.nodeUniform18 );
					nodeVar310 = textureSampleLevel( nodeUniform27, nodeUniform27_sampler, ( ( ( ( nodeVar298 + ( object.nodeUniform17.xz * float2( ( ( nodeVar297 + ( object.nodeUniform10 * 0.02 ) ) / nodeVar292 ) ) ) ) + object.nodeUniform22 ) + object.nodeUniform23 ) / float2( 28672.0 ) ), 0.0 );

					if (( ( object.nodeUniform16 < 0.32 ) )) {

						nodeVar311 = ( object.nodeUniform16 * 1.53125 );

					} else {


						if (( ( object.nodeUniform16 < 0.8 ) )) {

							nodeVar312 = ( ( ( object.nodeUniform16 - 0.32 ) * 0.3541666666666667 ) + 0.49 );

						} else {

							nodeVar312 = ( ( ( object.nodeUniform16 - 0.8 ) * 1.7 ) + 0.66 );

						}

						nodeVar311 = nodeVar312;

					}

					let nodeConst101 = ( ( ( nodeVar310.x + nodeVar311 ) - 1.0 ) + ( nodeVar311 * 0.45 ) );
					let nodeConst102 = ( ( 1.0 - smoothstep( 0.0, 0.13, 0.02 ) ) * lerp( 0.0, 0.54, object.nodeUniform18 ) );
					let nodeConst103 = lerp( 0.2, 0.095, object.nodeUniform18 );
					nodeVar313 = textureSampleLevel( nodeUniform27, nodeUniform27_sampler, ( ( ( ( nodeVar298 + ( object.nodeUniform17.xz * float2( ( ( nodeVar297 + ( object.nodeUniform10 * 0.18 ) ) / nodeVar292 ) ) ) ) + object.nodeUniform22 ) + object.nodeUniform23 ) / float2( 28672.0 ) ), 0.0 );

					if (( ( object.nodeUniform16 < 0.32 ) )) {

						nodeVar314 = ( object.nodeUniform16 * 1.53125 );

					} else {


						if (( ( object.nodeUniform16 < 0.8 ) )) {

							nodeVar315 = ( ( ( object.nodeUniform16 - 0.32 ) * 0.3541666666666667 ) + 0.49 );

						} else {

							nodeVar315 = ( ( ( object.nodeUniform16 - 0.8 ) * 1.7 ) + 0.66 );

						}

						nodeVar314 = nodeVar315;

					}

					let nodeConst104 = ( ( ( nodeVar313.x + nodeVar314 ) - 1.0 ) + ( nodeVar314 * 0.45 ) );
					let nodeConst105 = ( ( 1.0 - smoothstep( 0.0, 0.13, 0.18 ) ) * lerp( 0.0, 0.54, object.nodeUniform18 ) );
					let nodeConst106 = lerp( 0.2, 0.095, object.nodeUniform18 );
					nodeVar316 = textureSampleLevel( nodeUniform27, nodeUniform27_sampler, ( ( ( ( nodeVar298 + ( object.nodeUniform17.xz * float2( ( ( nodeVar297 + ( object.nodeUniform10 * 0.4 ) ) / nodeVar292 ) ) ) ) + object.nodeUniform22 ) + object.nodeUniform23 ) / float2( 28672.0 ) ), 0.0 );

					if (( ( object.nodeUniform16 < 0.32 ) )) {

						nodeVar317 = ( object.nodeUniform16 * 1.53125 );

					} else {


						if (( ( object.nodeUniform16 < 0.8 ) )) {

							nodeVar318 = ( ( ( object.nodeUniform16 - 0.32 ) * 0.3541666666666667 ) + 0.49 );

						} else {

							nodeVar318 = ( ( ( object.nodeUniform16 - 0.8 ) * 1.7 ) + 0.66 );

						}

						nodeVar317 = nodeVar318;

					}

					let nodeConst107 = ( ( ( nodeVar316.x + nodeVar317 ) - 1.0 ) + ( nodeVar317 * 0.45 ) );
					let nodeConst108 = ( ( 1.0 - smoothstep( 0.0, 0.13, 0.4 ) ) * lerp( 0.0, 0.54, object.nodeUniform18 ) );
					nodeVar309 = exp( ( - ( ( ( ( smoothstep( ( - nodeConst100 ), nodeConst100, ( lerp( ( ( smoothstep( 0.0, 0.15, nodeConst101 ) * ( ( smoothstep( 0.45, 0.95, nodeConst101 ) * 0.92 ) + 0.07999999999999996 ) ) * 0.6 ), nodeConst101, object.nodeUniform18 ) - 0.02 ) ) * smoothstep( ( nodeConst102 - 0.1 ), nodeConst102, nodeVar310.x ) ) + ( smoothstep( ( - nodeConst103 ), nodeConst103, ( lerp( ( ( smoothstep( 0.0, 0.15, nodeConst104 ) * ( ( smoothstep( 0.45, 0.95, nodeConst104 ) * 0.92 ) + 0.07999999999999996 ) ) * 0.6 ), nodeConst104, object.nodeUniform18 ) - 0.18 ) ) * smoothstep( ( nodeConst105 - 0.1 ), nodeConst105, nodeVar313.x ) ) ) + ( smoothstep( ( - nodeConst106 ), nodeConst106, ( lerp( ( ( smoothstep( 0.0, 0.15, nodeConst107 ) * ( ( smoothstep( 0.45, 0.95, nodeConst107 ) * 0.92 ) + 0.07999999999999996 ) ) * 0.6 ), nodeConst107, object.nodeUniform18 ) - 0.4 ) ) * smoothstep( ( nodeConst108 - 0.1 ), nodeConst108, nodeVar316.x ) ) ) * 3.0 ) ) );
					

				}

				nodeVar319 = ( 1.0 - exp( ( - ( nodeVar308 * nodeVar294 ) ) ) );
				let nodeConst109 = exp( ( nodeVar295 * nodeVar288 ) );
				nodeVar202 = ( nodeVar202 + ( ( lerp( nodeVar287, ( ( ( nodeVar207 * nodeVar212 ) * float3( nodeVar309 ) ) + ( ( ( ( nodeVar241 * float3( 0.4 ) ) + ( nodeVar264 * float3( 0.2 ) ) ) * float3( object.nodeUniform58 ) ) + ( object.nodeUniform57 * float3( 0.3 ) ) ) ), nodeConst109 ) * float3( nodeVar204 ) ) * float3( nodeVar319 ) ) );

				if (( ( object.nodeUniform45 > 0.5 ) )) {

					let nodeConst110 = float3( nodeVar298.x, nodeVar296, nodeVar298.y );
					nodeVar320 = float3( ( nodeConst110.x + object.nodeUniform22.x ), nodeConst110.y, ( nodeConst110.z + object.nodeUniform22.y ) );
					let nodeConst111 = length( ( nodeVar320 - object.nodeUniform47.xyz ) );
					let nodeConst112 = ( object.nodeUniform47.w * 0.2 );
					let nodeConst113 = length( ( nodeVar320 - object.nodeUniform49.xyz ) );
					let nodeConst114 = ( object.nodeUniform49.w * 0.2 );
					let nodeConst115 = length( ( nodeVar320 - object.nodeUniform51.xyz ) );
					let nodeConst116 = ( object.nodeUniform51.w * 0.2 );
					let nodeConst117 = length( ( nodeVar320 - object.nodeUniform53.xyz ) );
					let nodeConst118 = ( object.nodeUniform53.w * 0.2 );
					nodeVar203 = ( nodeVar203 + ( ( ( ( ( ( ( ( float3( 0.0, 0.0, 0.0 ) + ( object.nodeUniform46 * float3( ( exp( ( - ( nodeConst111 / object.nodeUniform47.w ) ) ) / ( ( ( nodeConst111 * nodeConst111 ) / ( nodeConst112 * nodeConst112 ) ) + 1.0 ) ) ) ) ) + ( object.nodeUniform48 * float3( ( exp( ( - ( nodeConst113 / object.nodeUniform49.w ) ) ) / ( ( ( nodeConst113 * nodeConst113 ) / ( nodeConst114 * nodeConst114 ) ) + 1.0 ) ) ) ) ) + ( object.nodeUniform50 * float3( ( exp( ( - ( nodeConst115 / object.nodeUniform51.w ) ) ) / ( ( ( nodeConst115 * nodeConst115 ) / ( nodeConst116 * nodeConst116 ) ) + 1.0 ) ) ) ) ) + ( object.nodeUniform52 * float3( ( exp( ( - ( nodeConst117 / object.nodeUniform53.w ) ) ) / ( ( ( nodeConst117 * nodeConst117 ) / ( nodeConst118 * nodeConst118 ) ) + 1.0 ) ) ) ) ) * float3( 0.5 ) ) * float3( nodeConst109 ) ) * float3( nodeVar204 ) ) * float3( nodeVar319 ) ) );
					

				}

				nodeVar204 = ( nodeVar204 * ( 1.0 - nodeVar319 ) );
				

			}


		}

		

	}

	nodeVar321 = float4( nodeVar202, nodeVar204 );
	// Far-field artistic aerial fade: preserve nearby clouds, but do not let
	// long grazing rays turn the periodic weather field into a dense carpet.
	// Scale premultiplied radiance and opacity together to preserve compositing.
	let distantVisibility = exp2(-max(nodeVar2 - 35000.0, 0.0) / 20000.0);
	nodeVar4 = nodeVar4 * distantVisibility;
	nodeVar11 = 1.0 - (1.0 - nodeVar11) * distantVisibility;
	nodeVar5 = nodeVar5 * distantVisibility;
	// Cheap continuation of the cloud layer beyond the useful detailed march.
	// Optical depth, rather than linear coverage, makes the veil visible even
	// for fair-weather presets. Begin the transition before the hard limit.
	let veilStart = min(cloudLimit - 20000.0, 45000.0);
	let veilEnd = min(cloudLimit, 100000.0);
	let veilLength = max(cloudShellExit - max(nodeVar2, veilStart), 0.0);
	let veilOpticalDepth = clamp(object.nodeUniform16, 0.0, 1.0) * veilLength / 10000.0;
	let horizonStrength = clamp(object.engineHorizonCloud, 0.0, 1.0)
	    * (1.0 - exp(-veilOpticalDepth))
	    * smoothstep(veilStart, veilEnd, nodeVar2)
	    * smoothstep(-0.003, 0.0, nodeVar1.y);
	let horizonColor = max((cloudColumnTopRead[1u].xyz + object.nodeUniform57) * object.nodeUniform58 * 1.393, float3(0.0));
	// Add radiance behind the detailed clouds without inventing opacity or depth.
	// The sky, including sun/moon glow, retains its existing transmittance.
	let horizonWeight = nodeVar11 * horizonStrength;
	nodeVar4 = nodeVar4 + horizonColor * horizonWeight;
	let nodeConst119 = clamp( ( ( nodeVar11 - 0.003 ) / 0.997 ), 0.0, 1.0 );
	let nodeConst120 = float4( nodeVar4, nodeConst119 );
	nodeVar322 = float4( ( nodeVar321.xyz + ( nodeConst120.xyz * float3( nodeVar321.w ) ) ), ( nodeVar321.w * nodeConst120.w ) );
	textureStore( nodeUniform79, uint2( nodeVar0 ), float4( min( ( nodeVar322.xyz * float3( object.nodeUniform80 ) ), float3( 65504.0, 65504.0, 65504.0 ) ), nodeVar322.w ) );
	textureStore( nodeUniform81, uint2( nodeVar0 ), float4( ( ( nodeVar5 * float3( nodeVar321.w ) ) + nodeVar203 ), 1.0 ) );
	nodeVar323 = min( nodeVar201, 65000.0 );
	nodeVar324 = ( 1.0 - nodeConst119 );
	textureStore( nodeUniform82, uint2( nodeVar0 ), float4( nodeVar323, nodeVar324, ( ( nodeVar323 * nodeVar324 ) / 1000.0 ), 1.0 ) );
}
