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


struct OutputType {
    [[vk::location(0)]] float4 m0 : SV_Target0;
    [[vk::location(1)]] float4 m1 : SV_Target1;
    [[vk::location(2)]] float4 m2 : SV_Target2;
};

struct renderStruct {
    float2 nodeUniform110;
    float4x4 nodeUniform107;
    float4x4 cameraProjectionMatrix;
    float4x4 cameraViewMatrix;
    float3 cameraPosition;
    float2 nodeUniform109;
};

struct objectStruct {
    float4x4 nodeUniform0;
    float3 nodeUniform2;
    float nodeUniform3;
    float nodeUniform6;
    float nodeUniform7;
    float nodeUniform8;
    float3 nodeUniform9;
    float3 nodeUniform10;
    float3 nodeUniform11;
    float2 nodeUniform12;
    float nodeUniform13;
    float2 nodeUniform14;
    float nodeUniform16;
    float2 nodeUniform18;
    float2 nodeUniform19;
    float2 nodeUniform20;
    float nodeUniform21;
    float2 nodeUniform23;
    float nodeUniform24;
    float nodeUniform25;
    float nodeUniform26;
    float nodeUniform27;
    float2 nodeUniform28;
    float3 nodeUniform29;
    float4 nodeUniform30;
    float3 nodeUniform31;
    float4 nodeUniform32;
    float3 nodeUniform33;
    float4 nodeUniform34;
    float3 nodeUniform35;
    float4 nodeUniform36;
    float nodeUniform37;
    float3x3 nodeUniform38;
    float nodeUniform41;
    float nodeUniform42;
    float3 nodeUniform45;
    float3 nodeUniform46;
    float nodeUniform47;
    float3x3 nodeUniform49;
    float nodeUniform50;
    float3 nodeUniform51;
    float nodeUniform53;
    float nodeUniform54;
    float nodeUniform55;
    float nodeUniform56;
    float nodeUniform57;
    float nodeUniform58;
    float nodeUniform59;
    float nodeUniform60;
    float nodeUniform61;
    float nodeUniform62;
    float nodeUniform63;
    float nodeUniform64;
    float4x4 nodeUniform65;
    float4x4 nodeUniform66;
    float3 nodeUniform67;
    float nodeUniform68;
    float4 nodeUniform69;
    float3 nodeUniform70;
    float4 nodeUniform71;
    float nodeUniform73;
    float3 nodeUniform74;
    float3 nodeUniform75;
    float3 nodeUniform76;
    float nodeUniform77;
    float nodeUniform78;
    float nodeUniform80;
    float nodeUniform81;
    float nodeUniform82;
    float nodeUniform83;
    float nodeUniform84;
    float nodeUniform85;
    float nodeUniform86;
    float3 nodeUniform87;
    float nodeUniform88;
    float nodeUniform89;
    float nodeUniform90;
    float3 nodeUniform91;
    float nodeUniform92;
    float nodeUniform93;
    float nodeUniform94;
    float nodeUniform95;
    float3 nodeUniform96;
    float3 nodeUniform97;
    float nodeUniform99;
    float3 nodeUniform101;
    float3 nodeUniform102;
    float nodeUniform103;
    float nodeUniform104;
    float nodeUniform105;
    float nodeUniform106;
    float4x4 nodeUniform108;
    float3x3 nodeUniform112;
    float4 engineSkyControls;
};

static OutputType output = (OutputType)0;

[[vk::binding(1, 1)]] SamplerState nodeUniform4_sampler : register(s1, space1);

[[vk::binding(2, 1)]] Texture2D<float4> nodeUniform4 : register(t2, space1);

[[vk::binding(3, 1)]] SamplerState nodeUniform5_sampler : register(s3, space1);

[[vk::binding(4, 1)]] Texture2D<float4> nodeUniform5 : register(t4, space1);

[[vk::binding(5, 1)]] SamplerState nodeUniform15_sampler : register(s5, space1);

[[vk::binding(6, 1)]] Texture2D<float4> nodeUniform15 : register(t6, space1);

[[vk::binding(7, 1)]] SamplerState nodeUniform17_sampler : register(s7, space1);

[[vk::binding(8, 1)]] Texture2D<float4> nodeUniform17 : register(t8, space1);

[[vk::binding(9, 1)]] SamplerState nodeUniform22_sampler : register(s9, space1);

[[vk::binding(10, 1)]] Texture2D<float4> nodeUniform22 : register(t10, space1);

[[vk::binding(13, 1)]] SamplerState nodeUniform43_sampler : register(s13, space1);

[[vk::binding(14, 1)]] Texture2D<float4> nodeUniform43 : register(t14, space1);

[[vk::binding(15, 1)]] SamplerState nodeUniform44_sampler : register(s15, space1);

[[vk::binding(16, 1)]] Texture2D<float4> nodeUniform44 : register(t16, space1);

[[vk::binding(17, 1)]] Texture2D<float4> nodeUniform48 : register(t17, space1);

[[vk::binding(19, 1)]] SamplerState nodeUniform72_sampler : register(s19, space1);

[[vk::binding(20, 1)]] Texture3D<float4> nodeUniform72 : register(t20, space1);

[[vk::binding(21, 1)]] SamplerState nodeUniform79_sampler : register(s21, space1);

[[vk::binding(22, 1)]] Texture2D<float4> nodeUniform79 : register(t22, space1);

[[vk::binding(23, 1)]] SamplerState nodeUniform98_sampler : register(s23, space1);

[[vk::binding(24, 1)]] Texture2D<float4> nodeUniform98 : register(t24, space1);

[[vk::binding(25, 1)]] SamplerState nodeUniform100_sampler : register(s25, space1);

[[vk::binding(26, 1)]] Texture2D<float4> nodeUniform100 : register(t26, space1);

[[vk::binding(27, 1)]] Texture2D<float4> nodeUniform111 : register(t27, space1);

[[vk::binding(11, 1)]] StructuredBuffer<uint> nodeUniform39 : register(t11, space1);

uint djk_length_nodeUniform39() { uint n, stride; nodeUniform39.GetDimensions(n,stride); return n; }

[[vk::binding(12, 1)]] StructuredBuffer<float4> nodeUniform40 : register(t12, space1);

uint djk_length_nodeUniform40() { uint n, stride; nodeUniform40.GetDimensions(n,stride); return n; }

[[vk::binding(18, 1)]] StructuredBuffer<float4> cloudColumnTopRead : register(t18, space1);

uint djk_length_cloudColumnTopRead() { uint n, stride; cloudColumnTopRead.GetDimensions(n,stride); return n; }

[[vk::binding(0, 0)]] ConstantBuffer<renderStruct> render : register(b0, space0);

[[vk::binding(0, 1)]] ConstantBuffer<objectStruct> object : register(b0, space1);

static float4 DiffuseColor = (float4)0;

static float3 nodeVar0 = (float3)0;

static float nodeVar1 = (float)0;

static float nodeVar2 = (float)0;

static float nodeVar3 = (float)0;

static float nodeVar4 = (float)0;

static float4 nodeVar5 = (float4)0;

static float4 nodeVar6 = (float4)0;

static float4 nodeVar7 = (float4)0;

static float4 nodeVar8 = (float4)0;

static float4 nodeVar9 = (float4)0;

static float4 nodeVar10 = (float4)0;

static float nodeVar11 = (float)0;

static float2 nodeVar12 = (float2)0;

static float2 nodeVar13 = (float2)0;

static float2 nodeVar14 = (float2)0;

static float2 nodeVar15 = (float2)0;

static float2 nodeVar16 = (float2)0;

static float2 nodeVar17 = (float2)0;

static float4 nodeVar18 = (float4)0;

static float4 nodeVar19 = (float4)0;

static float4 nodeVar20 = (float4)0;

static float4 nodeVar21 = (float4)0;

static float4 nodeVar22 = (float4)0;

static float4 nodeVar23 = (float4)0;

static float2 nodeVar24 = (float2)0;

static float4 nodeVar25 = (float4)0;

static float4 nodeVar26 = (float4)0;

static float4 nodeVar27 = (float4)0;

static float4 nodeVar28 = (float4)0;

static float4 nodeVar29 = (float4)0;

static float4 nodeVar30 = (float4)0;

static float3 nodeVar31 = (float3)0;

static float nodeVar32 = (float)0;

static float3 nodeVar33 = (float3)0;

static float4 nodeVar34 = (float4)0;

static bool nodeVar35 = (bool)0;

static float nodeVar36 = (float)0;

static float3 nodeVar37 = (float3)0;

static float nodeVar38 = (float)0;

static float3 nodeVar39 = (float3)0;

static float nodeVar40 = (float)0;

static float nodeVar41 = (float)0;

static float nodeVar42 = (float)0;

static float nodeVar43 = (float)0;

static int nodeVar44 = (int)0;

static int nodeVar45 = (int)0;

static int nodeVar46 = (int)0;

static int nodeVar47 = (int)0;

static int nodeVar48 = (int)0;

static int nodeVar49 = (int)0;

static int nodeVar50 = (int)0;

static int nodeVar51 = (int)0;

static float nodeVar52 = (float)0;

static float3 nodeVar53 = (float3)0;

static float3 nodeVar54 = (float3)0;

static float nodeVar55 = (float)0;

static float nodeVar56 = (float)0;

static float nodeVar57 = (float)0;

static float nodeVar58 = (float)0;

static float nodeVar59 = (float)0;

static float nodeVar60 = (float)0;

static float2 nodeVar61 = (float2)0;

static float2 nodeVar62 = (float2)0;

static float nodeVar63 = (float)0;

static float nodeVar64 = (float)0;

static float2 nodeVar65 = (float2)0;

static float2 nodeVar66 = (float2)0;

static uint nodeVar67 = (uint)0;

static int nodeVar68 = (int)0;

static int nodeVar69 = (int)0;

static int nodeVar70 = (int)0;

static float4 nodeVar71 = (float4)0;

static float nodeVar72 = (float)0;

static float3 nodeVar73 = (float3)0;

static float nodeVar74 = (float)0;

static float4 nodeVar75 = (float4)0;

static float4 nodeVar76 = (float4)0;

static float nodeVar77 = (float)0;

static float3 nodeVar78 = (float3)0;

static float nodeVar79 = (float)0;

static float3 nodeVar80 = (float3)0;

static float3 nodeVar81 = (float3)0;

static float nodeVar82 = (float)0;

static float nodeVar83 = (float)0;

static float nodeVar84 = (float)0;

static float nodeVar85 = (float)0;

static float nodeVar86 = (float)0;

static float nodeVar87 = (float)0;

static float2 nodeVar88 = (float2)0;

static float2 nodeVar89 = (float2)0;

static float nodeVar90 = (float)0;

static float nodeVar91 = (float)0;

static float2 nodeVar92 = (float2)0;

static float2 nodeVar93 = (float2)0;

static float2 nodeVar94 = (float2)0;

static float2 nodeVar95 = (float2)0;

static float nodeVar96 = (float)0;

static float nodeVar97 = (float)0;

static float3 nodeVar98 = (float3)0;

static float nodeVar99 = (float)0;

static float3 nodeVar100 = (float3)0;

static float nodeVar101 = (float)0;

static float nodeVar102 = (float)0;

static float3 nodeVar103 = (float3)0;

static float nodeVar104 = (float)0;

static float nodeVar105 = (float)0;

static float3 nodeVar106 = (float3)0;

static float3 nodeVar107 = (float3)0;

static float nodeVar108 = (float)0;

static float nodeVar109 = (float)0;

static float nodeVar110 = (float)0;

static float nodeVar111 = (float)0;

static float nodeVar112 = (float)0;

static float nodeVar113 = (float)0;

static float2 nodeVar114 = (float2)0;

static float2 nodeVar115 = (float2)0;

static float nodeVar116 = (float)0;

static float nodeVar117 = (float)0;

static float2 nodeVar118 = (float2)0;

static float2 nodeVar119 = (float2)0;

static float2 nodeVar120 = (float2)0;

static float2 nodeVar121 = (float2)0;

static float nodeVar122 = (float)0;

static float nodeVar123 = (float)0;

static float3 nodeVar124 = (float3)0;

static float nodeVar125 = (float)0;

static float3 nodeVar126 = (float3)0;

static float nodeVar127 = (float)0;

static float nodeVar128 = (float)0;

static float3 nodeVar129 = (float3)0;

static float nodeVar130 = (float)0;

static float nodeVar131 = (float)0;

static float3 nodeVar132 = (float3)0;

static float3 nodeVar133 = (float3)0;

static float nodeVar134 = (float)0;

static float nodeVar135 = (float)0;

static float4 nodeVar136 = (float4)0;

static float4 nodeVar137 = (float4)0;

static float4 nodeVar138 = (float4)0;

static float2 nodeVar139 = (float2)0;

static float2 nodeVar140 = (float2)0;

static float2 nodeVar141 = (float2)0;

static float nodeVar142 = (float)0;

static float3 nodeVar143 = (float3)0;

static float3 nodeVar144 = (float3)0;

static float nodeVar145 = (float)0;

static float nodeVar146 = (float)0;

static float4 nodeVar147 = (float4)0;

static float4 nodeVar148 = (float4)0;

static float4 nodeVar149 = (float4)0;

static float2 nodeVar150 = (float2)0;

static float2 nodeVar151 = (float2)0;

static float2 nodeVar152 = (float2)0;

static float nodeVar153 = (float)0;

static float nodeVar154 = (float)0;

static float nodeVar155 = (float)0;

static float4 nodeVar156 = (float4)0;

static float nodeVar157 = (float)0;

static float3 nodeVar158 = (float3)0;

static float3 nodeVar159 = (float3)0;

static float3 nodeVar160 = (float3)0;

static float3 nodeVar161 = (float3)0;

static float4 nodeVar162 = (float4)0;

static float nodeVar163 = (float)0;

static float nodeVar164 = (float)0;

static bool nodeVar165 = (bool)0;

static float nodeVar166 = (float)0;

static float nodeVar167 = (float)0;

static float nodeVar168 = (float)0;

static float nodeVar169 = (float)0;

static float3 nodeVar170 = (float3)0;

static float3 nodeVar171 = (float3)0;

static float3 nodeVar172 = (float3)0;

static float3 nodeVar173 = (float3)0;

static float3 nodeVar174 = (float3)0;

static float3 nodeVar175 = (float3)0;

static float3 nodeVar176 = (float3)0;

static float4 nodeVar177 = (float4)0;

static float4 nodeVar178 = (float4)0;

static float4 nodeVar179 = (float4)0;

static float4 nodeVar180 = (float4)0;

static float4 nodeVar181 = (float4)0;

static float4 nodeVar182 = (float4)0;

static float4 nodeVar183 = (float4)0;

static float4 nodeVar184 = (float4)0;

static float4 nodeVar185 = (float4)0;

static float4 nodeVar186 = (float4)0;

static float4 nodeVar187 = (float4)0;

static float3 nodeVar188 = (float3)0;

static float3 nodeVar189 = (float3)0;

static float3 nodeVar190 = (float3)0;

static float3 nodeVar191 = (float3)0;

static float3 nodeVar192 = (float3)0;

static float3 nodeVar193 = (float3)0;

static float3 nodeVar194 = (float3)0;

static float nodeVar195 = (float)0;

static float nodeVar196 = (float)0;

static float nodeVar197 = (float)0;

static float nodeVar198 = (float)0;

static float nodeVar199 = (float)0;

static float nodeVar200 = (float)0;

static float nodeVar201 = (float)0;

static float nodeVar202 = (float)0;

static float2 nodeVar203 = (float2)0;

static float4 nodeVar204 = (float4)0;

static float4 nodeVar205 = (float4)0;

static float nodeVar206 = (float)0;

static float nodeVar207 = (float)0;

static float3 nodeVar208 = (float3)0;

static float4 nodeVar209 = (float4)0;

static float nodeVar210 = (float)0;

static float nodeVar211 = (float)0;

static bool nodeVar212 = (bool)0;

static float nodeVar213 = (float)0;

static float nodeVar214 = (float)0;

static float nodeVar215 = (float)0;

static float nodeVar216 = (float)0;

static float3 nodeVar217 = (float3)0;

static float3 nodeVar218 = (float3)0;

static float3 nodeVar219 = (float3)0;

static float3 nodeVar220 = (float3)0;

static float3 nodeVar221 = (float3)0;

static float3 nodeVar222 = (float3)0;

static float3 nodeVar223 = (float3)0;

static float4 nodeVar224 = (float4)0;

static float4 nodeVar225 = (float4)0;

static float4 nodeVar226 = (float4)0;

static float4 nodeVar227 = (float4)0;

static float4 nodeVar228 = (float4)0;

static float4 nodeVar229 = (float4)0;

static float4 nodeVar230 = (float4)0;

static float4 nodeVar231 = (float4)0;

static float4 nodeVar232 = (float4)0;

static float4 nodeVar233 = (float4)0;

static float4 nodeVar234 = (float4)0;

static float3 nodeVar235 = (float3)0;

static float3 nodeVar236 = (float3)0;

static float3 nodeVar237 = (float3)0;

static float3 nodeVar238 = (float3)0;

static float3 nodeVar239 = (float3)0;

static float3 nodeVar240 = (float3)0;

static float3 nodeVar241 = (float3)0;

static float3 nodeVar242 = (float3)0;

static float3 nodeVar243 = (float3)0;

static float3 nodeVar244 = (float3)0;

static float3 nodeVar245 = (float3)0;

static float3 nodeVar246 = (float3)0;

static float3 nodeVar247 = (float3)0;

static float nodeVar248 = (float)0;

static float nodeVar249 = (float)0;

static float3 nodeVar250 = (float3)0;

static float3 nodeVar251 = (float3)0;

static float3 nodeVar252 = (float3)0;

static float3 nodeVar253 = (float3)0;

static float3 nodeVar254 = (float3)0;

static float2 nodeVar255 = (float2)0;

static float nodeVar256 = (float)0;

static float2 nodeVar257 = (float2)0;

static float2 nodeVar258 = (float2)0;

static float3 nodeVar259 = (float3)0;

static float3 nodeVar260 = (float3)0;

static float3 nodeVar261 = (float3)0;

static float3 nodeVar262 = (float3)0;

static float3 nodeVar263 = (float3)0;

static float nodeVar264 = (float)0;

static float4 nodeVar265 = (float4)0;

static float4 nodeVar266 = (float4)0;

static float4 nodeVar267 = (float4)0;

static float4 nodeVar268 = (float4)0;

static float3 nodeVar269 = (float3)0;

static float3 nodeVar270 = (float3)0;

static float3 nodeVar271 = (float3)0;

static float4 nodeVar272 = (float4)0;

static float3 nodeVar273 = (float3)0;

static float3 nodeVar274 = (float3)0;

static float nodeVar275 = (float)0;

static float nodeVar276 = (float)0;

static float nodeVar277 = (float)0;

static float nodeVar278 = (float)0;

static float nodeVar279 = (float)0;

static float3 nodeVar280 = (float3)0;

static float3 nodeVar281 = (float3)0;

static float3 nodeVar282 = (float3)0;

static float3 nodeVar283 = (float3)0;

static float3 nodeVar284 = (float3)0;

static float4 Output = (float4)0;

static float2 nodeVar285 = (float2)0;

static float4 nodeVar286 = (float4)0;

float ponlaiNightHash3(float3 p);

float ponlaiNightNoise3(float3 p);

float ponlaiNightHash(float2 p);

float hazeExpShare(float x);

float2 dirToEquirect(float3 d);

float2 cloudDirectionToDome(float3 d);

float cloudLayerDistance(float h, float mu, float a);

float ponlaiMilkyWay(float3 c, float mask, float fine);

float ponlaiNightNoise(float2 p);

float3 atmoMuTexel(float mu, float r, float n);

float3 atmoBsplineTaps(float c);

float deckPattern(float3 d, float3 local, float3 deck, float djk_flat);

float3 deckGlow(float3 d, float3 deck, float opacity, float3 sunDir, float3 moonDir, float3 tint, float4 shares, float4 form, float pattern);

float hazeMeanExtinction(float a0, float b0, float3 layer, float3 ground);

float3 bandToDisplay(float3 t, float s);

float atmoSkyRayleighPhase(float nu, float k);

float atmoPolariser(float nu, float p);

float atmoCornetteShanks(float nu, float g);

float atmoSkyShadow(float3 dir, float3 light, float depth, float softness);

float atmoChapman(float X, float h, float cosChi);

float3 ponlaiMoonNormal(float3 ray, float3 center, float angularRadius);

float ponlaiMoonOrenNayar(float3 light, float3 view, float3 normal);

float ponlaiEarthPhaseLaw(float elongation);

float3 ponlaiNightMoonGlow(float3 direction, float3 sunDir, float3 moonDir, float3 moonColor);


float ponlaiNightHash3(float3 p) {
return frac( ( sin( dot( p, float3( 127.1, 311.7, 74.7 ) ) ) * 43758.5453 ) );
}


float ponlaiNightNoise3(float3 p) {
float3 nodeVar0 = (float3)0;
	float3 nodeVar1 = (float3)0;
	float3 nodeVar2 = (float3)0;

	nodeVar0 = floor( p );
	nodeVar1 = frac( p );
	nodeVar2 = ( ( nodeVar1 * nodeVar1 ) * ( float3( 3.0 ) - ( nodeVar1 * float3( 2.0 ) ) ) );

	return lerp( lerp( lerp( ponlaiNightHash3( ( nodeVar0 + float3( 0.0, 0.0, 0.0 ) ) ), ponlaiNightHash3( ( nodeVar0 + float3( 1.0, 0.0, 0.0 ) ) ), nodeVar2.x ), lerp( ponlaiNightHash3( ( nodeVar0 + float3( 0.0, 1.0, 0.0 ) ) ), ponlaiNightHash3( ( nodeVar0 + float3( 1.0, 1.0, 0.0 ) ) ), nodeVar2.x ), nodeVar2.y ), lerp( lerp( ponlaiNightHash3( ( nodeVar0 + float3( 0.0, 0.0, 1.0 ) ) ), ponlaiNightHash3( ( nodeVar0 + float3( 1.0, 0.0, 1.0 ) ) ), nodeVar2.x ), lerp( ponlaiNightHash3( ( nodeVar0 + float3( 0.0, 1.0, 1.0 ) ) ), ponlaiNightHash3( ( nodeVar0 + float3( 1.0, 1.0, 1.0 ) ) ), nodeVar2.x ), nodeVar2.y ), nodeVar2.z );
}


float ponlaiNightHash(float2 p) {
return frac( ( sin( dot( p, float2( 153.71, 61.39 ) ) ) * 39241.173 ) );
}


float hazeExpShare(float x) {
float nodeVar0 = (float)0;


	if (( ( x < 0.001 ) )) {

		nodeVar0 = ( ( 1.0 - ( x * 0.5 ) ) + ( ( x * x ) / 6.0 ) );

	} else {

		nodeVar0 = ( ( 1.0 - exp( ( - x ) ) ) / max( x, 1e-30 ) );

	}


	return nodeVar0;
}


float2 dirToEquirect(float3 d) {
return float2( ( ( atan2( d.z, d.x ) * 0.15915494309189535 ) + 0.5 ), ( ( asin( clamp( d.y, -1.0, 1.0 ) ) / 3.141592653589793 ) + 0.5 ) );
}


float2 cloudDirectionToDome(float3 d) {
return float2( ( ( atan2( d.z, d.x ) * 0.15915494309189535 ) + 0.5 ), sqrt( max( ( asin( clamp( d.y, 0.0, 1.0 ) ) * 0.6366197723675814 ), 0.0 ) ) );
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


float ponlaiMilkyWay(float3 c, float mask, float fine) {
float nodeVar0 = (float)0;

	nodeVar0 = ( pow( ( max( ( ( mask * mask ) - 0.03 ), 0.0 ) / 0.97 ), 0.75 ) * 2.2 );

	if (( ( ( nodeVar0 > 0.01 ) && ( fine > 0.5 ) ) )) {

		nodeVar0 = ( nodeVar0 * ( ( ( ( ponlaiNightNoise3( ( ( c * float3( 61.0 ) ) + float3( 7.7 ) ) ) - 0.5 ) * 0.2 ) + 1.0 ) * ( ( ( ( ponlaiNightNoise3( ( ( c * float3( 170.0 ) ) + float3( 4.4 ) ) ) * 0.55 ) + ( ponlaiNightNoise3( ( ( c * float3( 390.0 ) ) + float3( 8.8 ) ) ) * 0.45 ) ) * 0.5 ) + 0.75 ) ) );
		

	}


	return nodeVar0;
}


float ponlaiNightNoise(float2 p) {
float2 nodeVar0 = (float2)0;
	float2 nodeVar1 = (float2)0;
	float2 nodeVar2 = (float2)0;

	nodeVar0 = floor( p );
	nodeVar1 = frac( p );
	nodeVar2 = ( ( nodeVar1 * nodeVar1 ) * ( float2( 3.0 ) - ( nodeVar1 * float2( 2.0 ) ) ) );

	return lerp( lerp( ponlaiNightHash( nodeVar0 ), ponlaiNightHash( ( nodeVar0 + float2( 1.0, 0.0 ) ) ), nodeVar2.x ), lerp( ponlaiNightHash( ( nodeVar0 + float2( 0.0, 1.0 ) ) ), ponlaiNightHash( ( nodeVar0 + float2( 1.0, 1.0 ) ) ), nodeVar2.x ), nodeVar2.y );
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


float deckPattern(float3 d, float3 local, float3 deck, float djk_flat) {
float nodeVar0 = (float)0;

	nodeVar0 = ( ( max( d.y, 0.0 ) * 0.8571428571428571 ) + 0.42857142857142855 );

	return clamp( ( dot( local, float3( 0.2126, 0.7152, 0.0722 ) ) / max( ( dot( deck, float3( 0.2126, 0.7152, 0.0722 ) ) * ( nodeVar0 + ( ( 1.0 - nodeVar0 ) * djk_flat ) ) ), 1e-20 ) ), 0.000001, 4.0 );
}


float3 deckGlow(float3 d, float3 deck, float opacity, float3 sunDir, float3 moonDir, float3 tint, float4 shares, float4 form, float pattern) {
let nodeConst0 = dot( d, moonDir );
	let nodeConst1 = dot( d, sunDir );

	return ( ( deck * lerp( float3( ( ( ( ( 1.0 - ( form.x * form.x ) ) / pow( max( ( ( 1.0 + ( form.x * form.x ) ) - ( ( nodeConst0 * form.x ) * 2.0 ) ), 0.0001 ), 1.5 ) ) * form.y ) + ( ( ( 1.0 - ( form.z * form.z ) ) / pow( max( ( ( 1.0 + ( form.z * form.z ) ) - ( ( nodeConst0 * form.z ) * 2.0 ) ), 0.0001 ), 1.5 ) ) * form.w ) ) ), ( tint * float3( ( ( ( ( 1.0 - ( form.x * form.x ) ) / pow( max( ( ( 1.0 + ( form.x * form.x ) ) - ( ( nodeConst1 * form.x ) * 2.0 ) ), 0.0001 ), 1.5 ) ) * form.y ) + ( ( ( 1.0 - ( form.z * form.z ) ) / pow( max( ( ( 1.0 + ( form.z * form.z ) ) - ( ( nodeConst1 * form.z ) * 2.0 ) ), 0.0001 ), 1.5 ) ) * form.w ) ) ) ), shares.y ) ) * float3( ( ( ( shares.x * shares.z ) * opacity ) * pow( pattern, shares.w ) ) ) );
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


float3 bandToDisplay(float3 t, float s) {
return clamp( ( ( t * float3( ( s + 1.0 ) ) ) - float3( ( dot( t, float3( 0.2126, 0.7152, 0.0722 ) ) * s ) ) ), float3( 0.0 ), float3( 1.0 ) );
}


float atmoSkyRayleighPhase(float nu, float k) {
return ( ( ( ( nu * nu ) + 1.0 ) * 0.029841551829730376 ) + ( ( ( k * nu ) + 1.0 ) * 0.039788735772973836 ) );
}


float atmoPolariser(float nu, float p) {
float nodeVar0 = (float)0;

	nodeVar0 = ( nu * nu );

	return ( 1.0 - ( ( p * ( 1.0 - nodeVar0 ) ) / ( nodeVar0 + 1.0 ) ) );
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


float atmoChapman(float X, float h, float cosChi) {
float nodeVar0 = (float)0;
	float nodeVar1 = (float)0;
	float nodeVar2 = (float)0;
	float nodeVar3 = (float)0;
	float nodeVar4 = (float)0;

	nodeVar0 = sqrt( ( X + h ) );
	nodeVar1 = ( ( nodeVar0 / ( ( nodeVar0 * cosChi ) + 1.0 ) ) * exp( ( - h ) ) );
	nodeVar2 = ( sqrt( max( ( 1.0 - ( cosChi * cosChi ) ), 0.0 ) ) * ( X + h ) );
	nodeVar3 = ( ( ( sqrt( nodeVar2 ) * 2.0 ) * exp( clamp( ( X - nodeVar2 ), -80.0, 80.0 ) ) ) - ( ( nodeVar0 / max( ( 1.0 - ( nodeVar0 * cosChi ) ), 0.0001 ) ) * exp( ( - h ) ) ) );

	if (( ( cosChi >= 0.0 ) )) {

		nodeVar4 = nodeVar1;

	} else {

		nodeVar4 = nodeVar3;

	}


	return max( nodeVar4, 0.0 );
}


float3 ponlaiMoonNormal(float3 ray, float3 center, float angularRadius) {
float3 nodeVar0 = (float3)0;

	nodeVar0 = ( ( ray * float3( dot( center, ray ) ) ) - center );

	return ( ( nodeVar0 - ( ray * float3( sqrt( max( ( ( angularRadius * angularRadius ) - dot( nodeVar0, nodeVar0 ) ), 0.0 ) ) ) ) ) / float3( angularRadius ) );
}


float ponlaiMoonOrenNayar(float3 light, float3 view, float3 normal) {
float nodeVar0 = (float)0;
	float nodeVar1 = (float)0;
	float nodeVar2 = (float)0;

	nodeVar0 = dot( normal, light );
	nodeVar1 = dot( normal, view );
	nodeVar2 = ( dot( light, view ) - ( nodeVar0 * nodeVar1 ) );

	return ( max( nodeVar0, 0.0 ) * ( ( ( nodeVar2 / lerp( 1.0, max( max( nodeVar0, nodeVar1 ), 0.1 ), smoothstep( 0.0, 0.1, nodeVar2 ) ) ) * 0.13141233833275762 ) + 0.24653184344795553 ) );
}


float ponlaiEarthPhaseLaw(float elongation) {
float nodeVar0 = (float)0;

	nodeVar0 = clamp( ( elongation * 0.5 ), 0.001, 1.5697963267948967 );

	return clamp( ( 1.0 - ( ( sin( nodeVar0 ) * tan( nodeVar0 ) ) * log( ( 1.0 / tan( ( nodeVar0 * 0.5 ) ) ) ) ) ), 0.0, 1.0 );
}


float3 ponlaiNightMoonGlow(float3 direction, float3 sunDir, float3 moonDir, float3 moonColor) {
float nodeVar0 = (float)0;

	nodeVar0 = acos( clamp( dot( direction, moonDir ), -1.0, 1.0 ) );

	return ( ( ( moonColor * float3( ( ( exp( ( nodeVar0 / (-0.035 * object.engineSkyControls.z) ) ) * 0.12 ) + ( exp( ( nodeVar0 / (-0.3 * object.engineSkyControls.z) ) ) * 0.015 ) ) ) ) * float3( ( ( 1.0 - dot( sunDir, moonDir ) ) * 0.5 ) ) ) * float3( smoothstep( -0.05, 0.05, moonDir.y ) ) );
}


[shader("fragment")]
OutputType main([[vk::location(0)]] float3 v_positionWorld : TEXCOORD0, [[vk::location(1)]] float4 vMotionPrevious : TEXCOORD1, float4 fragCoord : SV_Position) {
nodeVar0 = normalize( ( v_positionWorld - render.cameraPosition ) );
	nodeVar1 = dot( nodeVar0, object.nodeUniform2 );
	nodeVar2 = ( asin( clamp( ( length( ( nodeVar0 - object.nodeUniform2 ) ) * 0.5 ), 0.0, 1.0 ) ) * (104.17414456924057 / object.engineSkyControls.y) );
	nodeVar3 = ( 1.0 - sqrt( max( ( 1.0 - ( nodeVar2 * nodeVar2 ) ), 0.0 ) ) );
	nodeVar4 = ( object.nodeUniform3 - 6360.0 );
	let nodeConst0 = dirToEquirect( nodeVar0 );
	nodeVar5 = textureSampleLevel( nodeUniform4, nodeUniform4_sampler, nodeConst0, 0.0 );
	nodeVar6 = nodeVar5;
	nodeVar7 = textureSampleLevel( nodeUniform5, nodeUniform5_sampler, nodeConst0, 0.0 );
	nodeVar8 = nodeVar7;
	nodeVar9 = float4( lerp( ( nodeVar6.xyz * float3( object.nodeUniform6 ) ), ( nodeVar8.xyz * float3( object.nodeUniform7 ) ), object.nodeUniform8 ), lerp( nodeVar6.w, nodeVar8.w, object.nodeUniform8 ) );
	nodeVar10 = float4( 0.0, 0.0, 0.0, 0.0 );
	nodeVar11 = dot( nodeVar0, object.nodeUniform9 );
	let nodeConst1 = ( float2( dot( nodeVar0, object.nodeUniform10 ), dot( nodeVar0, object.nodeUniform11 ) ) / ( object.nodeUniform12 * float2( max( nodeVar11, 0.0001 ) ) ) );
	nodeVar12 = float2( ( ( nodeConst1.x * 0.5 ) + 0.5 ), ( 0.5 - ( nodeConst1.y * 0.5 ) ) );

	if (( ( ( ( ( ( ( object.nodeUniform13 > 0.5 ) && ( nodeVar11 > 0.01 ) ) && ( nodeVar12.x >= 0.0 ) ) && ( nodeVar12.x <= 1.0 ) ) && ( nodeVar12.y >= 0.0 ) ) && ( nodeVar12.y <= 1.0 ) ) )) {

		let nodeConst2 = ( nodeVar12 * object.nodeUniform14 );
		nodeVar13 = ( floor( ( nodeConst2 - float2( 0.5 ) ) ) + float2( 0.5 ) );
		nodeVar14 = ( nodeConst2 - nodeVar13 );
		nodeVar15 = ( nodeVar14 * ( ( nodeVar14 * ( ( nodeVar14 * float2( -1.5 ) ) + float2( 2.0 ) ) ) + float2( 0.5 ) ) );
		nodeVar16 = ( ( ( ( nodeVar14 * nodeVar14 ) * ( ( nodeVar14 * float2( 1.5 ) ) - float2( 2.5 ) ) ) + float2( 1.0 ) ) + nodeVar15 );
		nodeVar17 = ( ( nodeVar13 + ( nodeVar15 / nodeVar16 ) ) / object.nodeUniform14 );
		let nodeConst3 = ( ( nodeVar13 - float2( 1.0 ) ) / object.nodeUniform14 );
		nodeVar18 = textureSampleLevel( nodeUniform15, nodeUniform15_sampler, float2( nodeVar17.x, nodeConst3.y ), 0.0 );
		let nodeConst4 = ( nodeVar14 * ( ( nodeVar14 * ( ( nodeVar14 * float2( -0.5 ) ) + float2( 1.0 ) ) ) - float2( 0.5 ) ) );
		let nodeConst5 = ( nodeVar16.x * nodeConst4.y );
		nodeVar19 = textureSampleLevel( nodeUniform15, nodeUniform15_sampler, float2( nodeConst3.x, nodeVar17.y ), 0.0 );
		let nodeConst6 = ( nodeConst4.x * nodeVar16.y );
		nodeVar20 = textureSampleLevel( nodeUniform15, nodeUniform15_sampler, nodeVar17, 0.0 );
		let nodeConst7 = ( nodeVar16.x * nodeVar16.y );
		let nodeConst8 = ( ( nodeVar13 + float2( 2.0 ) ) / object.nodeUniform14 );
		nodeVar21 = textureSampleLevel( nodeUniform15, nodeUniform15_sampler, float2( nodeConst8.x, nodeVar17.y ), 0.0 );
		let nodeConst9 = ( ( nodeVar14 * nodeVar14 ) * ( ( nodeVar14 * float2( 0.5 ) ) - float2( 0.5 ) ) );
		let nodeConst10 = ( nodeConst9.x * nodeVar16.y );
		nodeVar22 = textureSampleLevel( nodeUniform15, nodeUniform15_sampler, float2( nodeVar17.x, nodeConst8.y ), 0.0 );
		let nodeConst11 = ( nodeVar16.x * nodeConst9.y );
		let nodeConst12 = max( ( ( ( ( ( ( nodeVar18 * float4( nodeConst5 ) ) + ( nodeVar19 * float4( nodeConst6 ) ) ) + ( nodeVar20 * float4( nodeConst7 ) ) ) + ( nodeVar21 * float4( nodeConst10 ) ) ) + ( nodeVar22 * float4( nodeConst11 ) ) ) / float4( ( ( ( ( nodeConst5 + nodeConst6 ) + nodeConst7 ) + nodeConst10 ) + nodeConst11 ) ) ), float4( 0.0, 0.0, 0.0, 0.0 ) );
		nodeVar23 = textureSampleLevel( nodeUniform17, nodeUniform17_sampler, ( ( ( ( ( ( ( nodeVar12 * object.nodeUniform14 ) - object.nodeUniform18 ) - object.nodeUniform19 ) - float2( 0.5 ) ) / float2( 4.0 ) ) + float2( 0.5 ) ) / object.nodeUniform20 ), 0.0 );
		let nodeConst13 = smoothstep( -0.05, -0.03, nodeVar0.y );
		nodeVar10 = float4( ( ( ( nodeConst12.xyz * float3( object.nodeUniform16 ) ) + ( nodeVar23.xyz * float3( object.nodeUniform21 ) ) ) * float3( nodeConst13 ) ), lerp( 1.0, min( nodeConst12.w, 1.0 ), nodeConst13 ) );
		

	} else {

		nodeVar24 = cloudDirectionToDome( nodeVar0 );
		nodeVar25 = textureSampleLevel( nodeUniform22, nodeUniform22_sampler, ( nodeVar24 + ( object.nodeUniform23 * float2( -1.0, -1.0 ) ) ), 0.0 );
		nodeVar26 = textureSampleLevel( nodeUniform22, nodeUniform22_sampler, ( nodeVar24 + ( object.nodeUniform23 * float2( 1.0, -1.0 ) ) ), 0.0 );
		nodeVar27 = textureSampleLevel( nodeUniform22, nodeUniform22_sampler, ( nodeVar24 + ( object.nodeUniform23 * float2( -1.0, 1.0 ) ) ), 0.0 );
		nodeVar28 = textureSampleLevel( nodeUniform22, nodeUniform22_sampler, ( nodeVar24 + ( object.nodeUniform23 * float2( 1.0, 1.0 ) ) ), 0.0 );
		nodeVar29 = ( ( ( ( nodeVar25 + nodeVar26 ) + nodeVar27 ) + nodeVar28 ) * float4( 0.25 ) );
		let nodeConst14 = smoothstep( -0.04, 0.0, nodeVar0.y );
		nodeVar30 = float4( ( ( ( nodeVar29.xyz * float3( object.nodeUniform24 ) ) * float3( object.nodeUniform25 ) ) * float3( nodeConst14 ) ), lerp( 1.0, nodeVar29.w, nodeConst14 ) );
		nodeVar31 = float3( 0.0, 0.0, 0.0 );

		if (( ( ( object.nodeUniform21 > 0.5 ) && ( nodeVar0.y > 0.0 ) ) )) {

			nodeVar32 = cloudLayerDistance( object.nodeUniform26, nodeVar0.y, ( object.nodeUniform27 + 150.0 ) );
			let nodeConst15 = float3( ( nodeVar0.x * nodeVar32 ), ( object.nodeUniform26 + ( nodeVar0.y * nodeVar32 ) ), ( nodeVar0.z * nodeVar32 ) );
			nodeVar33 = float3( ( nodeConst15.x + object.nodeUniform28.x ), nodeConst15.y, ( nodeConst15.z + object.nodeUniform28.y ) );
			let nodeConst16 = length( ( nodeVar33 - object.nodeUniform30.xyz ) );
			let nodeConst17 = ( object.nodeUniform30.w * 0.2 );
			let nodeConst18 = length( ( nodeVar33 - object.nodeUniform32.xyz ) );
			let nodeConst19 = ( object.nodeUniform32.w * 0.2 );
			let nodeConst20 = length( ( nodeVar33 - object.nodeUniform34.xyz ) );
			let nodeConst21 = ( object.nodeUniform34.w * 0.2 );
			let nodeConst22 = length( ( nodeVar33 - object.nodeUniform36.xyz ) );
			let nodeConst23 = ( object.nodeUniform36.w * 0.2 );
			nodeVar31 = ( ( ( ( ( ( float3( 0.0, 0.0, 0.0 ) + ( object.nodeUniform29 * float3( ( exp( ( - ( nodeConst16 / object.nodeUniform30.w ) ) ) / ( ( ( nodeConst16 * nodeConst16 ) / ( nodeConst17 * nodeConst17 ) ) + 1.0 ) ) ) ) ) + ( object.nodeUniform31 * float3( ( exp( ( - ( nodeConst18 / object.nodeUniform32.w ) ) ) / ( ( ( nodeConst18 * nodeConst18 ) / ( nodeConst19 * nodeConst19 ) ) + 1.0 ) ) ) ) ) + ( object.nodeUniform33 * float3( ( exp( ( - ( nodeConst20 / object.nodeUniform34.w ) ) ) / ( ( ( nodeConst20 * nodeConst20 ) / ( nodeConst21 * nodeConst21 ) ) + 1.0 ) ) ) ) ) + ( object.nodeUniform35 * float3( ( exp( ( - ( nodeConst22 / object.nodeUniform36.w ) ) ) / ( ( ( nodeConst22 * nodeConst22 ) / ( nodeConst23 * nodeConst23 ) ) + 1.0 ) ) ) ) ) * float3( ( 1.0 - nodeVar30.w ) ) ) * float3( smoothstep( 0.0, 0.04, nodeVar0.y ) ) );
			

		}

		nodeVar10 = float4( ( nodeVar30.xyz + nodeVar31 ), nodeVar30.w );
		

	}

	nodeVar34 = nodeVar10;
	nodeVar35 = ( nodeVar0.y >= 0.0 );
	nodeVar36 = max( length( fwidth( nodeVar0 ) ), 0.00001 );
	nodeVar37 = float3( 0.0, 0.0, 0.0 );
	nodeVar38 = clamp( object.nodeUniform37, 0.0, 1.0 );

	if (( ( nodeVar38 > 0.0 ) )) {

		nodeVar39 = normalize( ( mul(nodeVar0, object.nodeUniform38) ) );
		nodeVar40 = ( ( frac( ( 0.5 - ( atan2( nodeVar39.y, nodeVar39.x ) / 6.283185307179586 ) ) ) * 1024.0 ) - 0.5 );
		nodeVar41 = ( ( ( acos( clamp( nodeVar39.z, -1.0, 1.0 ) ) / 3.141592653589793 ) * 512.0 ) - 0.5 );
		nodeVar42 = floor( nodeVar40 );
		nodeVar43 = floor( nodeVar41 );
		nodeVar44 = ( int( nodeVar42 ) & 1023 );
		nodeVar45 = ( ( nodeVar44 + 1 ) & 1023 );
		nodeVar46 = int( clamp( nodeVar43, 0.0, 511.0 ) );
		nodeVar47 = int( clamp( ( nodeVar43 + 1.0 ), 0.0, 511.0 ) );
		nodeVar48 = ( ( nodeVar46 * 1024 ) + nodeVar44 );
		nodeVar49 = ( ( nodeVar46 * 1024 ) + nodeVar45 );
		nodeVar50 = ( ( nodeVar47 * 1024 ) + nodeVar44 );
		nodeVar51 = ( ( nodeVar47 * 1024 ) + nodeVar45 );
		let nodeConst24 = ( nodeVar40 - nodeVar42 );
		nodeVar52 = ponlaiMilkyWay( nodeVar39, lerp( lerp( ( float( ( ( nodeUniform39[ ( ( nodeVar48 >> 2u ) + 24576 ) ] >> uint( ( ( nodeVar48 & 3 ) * 8 ) ) ) & 255u ) ) / 255.0 ), ( float( ( ( nodeUniform39[ ( ( nodeVar49 >> 2u ) + 24576 ) ] >> uint( ( ( nodeVar49 & 3 ) * 8 ) ) ) & 255u ) ) / 255.0 ), nodeConst24 ), lerp( ( float( ( ( nodeUniform39[ ( ( nodeVar50 >> 2u ) + 24576 ) ] >> uint( ( ( nodeVar50 & 3 ) * 8 ) ) ) & 255u ) ) / 255.0 ), ( float( ( ( nodeUniform39[ ( ( nodeVar51 >> 2u ) + 24576 ) ] >> uint( ( ( nodeVar51 & 3 ) * 8 ) ) ) & 255u ) ) / 255.0 ), nodeConst24 ), ( nodeVar41 - nodeVar43 ) ), 1.0 );
		nodeVar53 = float3( 0.0, 0.0, 0.0 );
		nodeVar54 = abs( nodeVar39 );
		let nodeConst25 = ( ( nodeVar54.x >= nodeVar54.y ) && ( nodeVar54.x >= nodeVar54.z ) );

		if (( nodeConst25 )) {


			if (( ( nodeVar39.x > 0.0 ) )) {

				nodeVar56 = 0.0;

			} else {

				nodeVar56 = 1.0;

			}

			nodeVar55 = nodeVar56;

		} else {

			let nodeConst26 = ( nodeVar54.y >= nodeVar54.z );

			if (( nodeConst26 )) {


				if (( ( nodeVar39.y > 0.0 ) )) {

					nodeVar58 = 2.0;

				} else {

					nodeVar58 = 3.0;

				}

				nodeVar57 = nodeVar58;

			} else {


				if (( ( nodeVar39.z > 0.0 ) )) {

					nodeVar59 = 4.0;

				} else {

					nodeVar59 = 5.0;

				}

				nodeVar57 = nodeVar59;

			}

			nodeVar55 = nodeVar57;

		}

		nodeVar60 = nodeVar55;

		if (( nodeConst25 )) {

			nodeVar61 = nodeVar39.zy;

		} else {

			let nodeConst26 = ( nodeVar54.y >= nodeVar54.z );

			if (( nodeConst26 )) {

				nodeVar62 = nodeVar39.xz;

			} else {

				nodeVar62 = nodeVar39.xy;

			}

			nodeVar61 = nodeVar62;

		}


		if (( nodeConst25 )) {

			nodeVar63 = nodeVar54.x;

		} else {

			let nodeConst26 = ( nodeVar54.y >= nodeVar54.z );

			if (( nodeConst26 )) {

				nodeVar64 = nodeVar54.y;

			} else {

				nodeVar64 = nodeVar54.z;

			}

			nodeVar63 = nodeVar64;

		}

		nodeVar65 = ( nodeVar61 / float2( nodeVar63 ) );
		nodeVar66 = min( floor( ( ( ( nodeVar65 * float2( 0.5 ) ) + float2( 0.5 ) ) * float2( 64.0 ) ) ), float2( 63.0 ) );
		nodeVar67 = nodeUniform39[ ( ( ( ( int( nodeVar66.y ) * 6 ) + int( nodeVar60 ) ) * 64 ) + int( nodeVar66.x ) ) ];
		nodeVar68 = int( ( nodeVar67 >> 6u ) );
		nodeVar69 = int( ( nodeVar67 & 63u ) );

		for ( int i = 0; i < nodeVar69; i ++ ) {

			nodeVar70 = ( ( nodeVar68 + i ) * 2 );
			nodeVar71 = nodeUniform40[ nodeVar70 ];
			nodeVar72 = ( ( nodeVar36 * nodeVar36 ) * 0.25 );
			nodeVar73 = ( nodeVar39 - nodeVar71.xyz );
			nodeVar74 = exp( ( ( dot( nodeVar73, nodeVar73 ) / nodeVar72 ) * -0.5 ) );

			if (( ( nodeVar74 > 0.0001 ) )) {

				nodeVar75 = nodeUniform40[ ( nodeVar70 + 1 ) ];
				nodeVar53 = ( nodeVar53 + ( ( ( nodeVar75.xyz * float3( nodeVar71.w ) ) * float3( nodeVar74 ) ) * float3( ( ( ( ( ponlaiNightNoise( float2( ( ( object.nodeUniform41 * 2.3 ) + ( nodeVar75.w * 57.0 ) ), ( nodeVar71.w * 91.0 ) ) ) - 0.5 ) * ( 1.0 - smoothstep( 0.02, 0.2, nodeVar0.y ) ) ) * 0.4 ) + 1.0 ) ) ) );
				

			}


			if (( ( nodeVar71.w > 0.4 ) )) {

				nodeVar76 = nodeUniform40[ ( nodeVar70 + 1 ) ];
				let nodeConst27 = ( nodeVar36 * 4.0 );
				nodeVar77 = ( ( nodeConst27 * nodeConst27 ) * 0.25 );
				nodeVar78 = ( nodeVar39 - nodeVar71.xyz );
				nodeVar79 = exp( ( ( dot( nodeVar78, nodeVar78 ) / nodeVar77 ) * -0.5 ) );
				nodeVar53 = ( nodeVar53 + ( ( pow( ( nodeVar76.xyz / float3( max( nodeVar76.xyz.x, max( nodeVar76.xyz.y, nodeVar76.xyz.z ) ) ) ), float3( 2.5, 2.5, 2.5 ) ) * float3( nodeVar79 ) ) * float3( ( smoothstep( 0.4, 1.2000000000000002, nodeVar71.w ) * 0.05 ) ) ) );
				

			}


		}

		nodeVar80 = float3( 0.0, 0.0, 0.0 );
		nodeVar81 = abs( nodeVar39 );
		let nodeConst28 = ( ( nodeVar81.x >= nodeVar81.y ) && ( nodeVar81.x >= nodeVar81.z ) );

		if (( nodeConst28 )) {


			if (( ( nodeVar39.x > 0.0 ) )) {

				nodeVar83 = 0.0;

			} else {

				nodeVar83 = 1.0;

			}

			nodeVar82 = nodeVar83;

		} else {

			let nodeConst29 = ( nodeVar81.y >= nodeVar81.z );

			if (( nodeConst29 )) {


				if (( ( nodeVar39.y > 0.0 ) )) {

					nodeVar85 = 2.0;

				} else {

					nodeVar85 = 3.0;

				}

				nodeVar84 = nodeVar85;

			} else {


				if (( ( nodeVar39.z > 0.0 ) )) {

					nodeVar86 = 4.0;

				} else {

					nodeVar86 = 5.0;

				}

				nodeVar84 = nodeVar86;

			}

			nodeVar82 = nodeVar84;

		}

		nodeVar87 = nodeVar82;

		if (( nodeConst28 )) {

			nodeVar88 = nodeVar39.zy;

		} else {

			let nodeConst29 = ( nodeVar81.y >= nodeVar81.z );

			if (( nodeConst29 )) {

				nodeVar89 = nodeVar39.xz;

			} else {

				nodeVar89 = nodeVar39.xy;

			}

			nodeVar88 = nodeVar89;

		}


		if (( nodeConst28 )) {

			nodeVar90 = nodeVar81.x;

		} else {

			let nodeConst29 = ( nodeVar81.y >= nodeVar81.z );

			if (( nodeConst29 )) {

				nodeVar91 = nodeVar81.y;

			} else {

				nodeVar91 = nodeVar81.z;

			}

			nodeVar90 = nodeVar91;

		}

		nodeVar92 = ( nodeVar88 / float2( nodeVar90 ) );
		nodeVar93 = min( floor( ( ( ( nodeVar92 * float2( 0.5 ) ) + float2( 0.5 ) ) * float2( 180.0 ) ) ), float2( 179.0 ) );
		nodeVar94 = ( nodeVar93 + float2( ( ( nodeVar87 * 1031.0 ) + 17.0 ), ( ( nodeVar87 * 557.0 ) - 17.0 ) ) );

		if (( ( ponlaiNightHash( nodeVar94 ) < ( ( nodeVar52 * 0.4 ) + 0.05 ) ) )) {

			nodeVar95 = ( ( ( ( nodeVar93 + ( ( float2( ponlaiNightHash( ( nodeVar94 + float2( 29.3, 71.7 ) ) ), ponlaiNightHash( ( nodeVar94 + float2( 83.1, 17.6 ) ) ) ) * float2( 0.6 ) ) + float2( 0.2 ) ) ) / float2( 180.0 ) ) * float2( 2.0 ) ) - float2( 1.0 ) );
			nodeVar96 = max( ponlaiNightHash( ( nodeVar94 + float2( 41.7, 113.9 ) ) ), 0.0001 );
			nodeVar97 = ( ( nodeVar36 * nodeVar36 ) * 0.25 );

			if (( nodeConst28 )) {


				if (( ( nodeVar39.x > 0.0 ) )) {

					nodeVar99 = 1.0;

				} else {

					nodeVar99 = -1.0;

				}

				nodeVar98 = float3( nodeVar99, nodeVar95.y, nodeVar95.x );

			} else {

				let nodeConst29 = ( nodeVar81.y >= nodeVar81.z );

				if (( nodeConst29 )) {


					if (( ( nodeVar39.y > 0.0 ) )) {

						nodeVar101 = 1.0;

					} else {

						nodeVar101 = -1.0;

					}

					nodeVar100 = float3( nodeVar95.x, nodeVar101, nodeVar95.y );

				} else {


					if (( ( nodeVar39.z > 0.0 ) )) {

						nodeVar102 = 1.0;

					} else {

						nodeVar102 = -1.0;

					}

					nodeVar100 = float3( nodeVar95.x, nodeVar95.y, nodeVar102 );

				}

				nodeVar98 = nodeVar100;

			}

			nodeVar103 = ( nodeVar39 - normalize( nodeVar98 ) );
			nodeVar104 = exp( ( ( dot( nodeVar103, nodeVar103 ) / nodeVar97 ) * -0.5 ) );
			nodeVar105 = ponlaiNightHash( ( nodeVar94 + float2( 197.1, 7.3 ) ) );
			nodeVar80 = ( ( ( lerp( lerp( float3( 1.0, 0.72, 0.5 ), float3( 1.0, 0.95, 0.88 ), smoothstep( 0.0, 0.35, nodeVar105 ) ), float3( 0.7, 0.82, 1.0 ), smoothstep( 0.55, 1.0, nodeVar105 ) ) * float3( ( min( pow( nodeVar96, -0.9 ), 3.0 ) * 0.004 ) ) ) * float3( nodeVar104 ) ) * float3( ( ( ( ( ponlaiNightNoise( float2( ( ( object.nodeUniform41 * 2.3 ) + ( nodeVar105 * 57.0 ) ), ( nodeVar96 * 91.0 ) ) ) - 0.5 ) * ( 1.0 - smoothstep( 0.02, 0.2, nodeVar0.y ) ) ) * 0.4 ) + 1.0 ) ) );
			

		}

		nodeVar106 = float3( 0.0, 0.0, 0.0 );
		nodeVar107 = abs( nodeVar39 );
		let nodeConst30 = ( ( nodeVar107.x >= nodeVar107.y ) && ( nodeVar107.x >= nodeVar107.z ) );

		if (( nodeConst30 )) {


			if (( ( nodeVar39.x > 0.0 ) )) {

				nodeVar109 = 0.0;

			} else {

				nodeVar109 = 1.0;

			}

			nodeVar108 = nodeVar109;

		} else {

			let nodeConst31 = ( nodeVar107.y >= nodeVar107.z );

			if (( nodeConst31 )) {


				if (( ( nodeVar39.y > 0.0 ) )) {

					nodeVar111 = 2.0;

				} else {

					nodeVar111 = 3.0;

				}

				nodeVar110 = nodeVar111;

			} else {


				if (( ( nodeVar39.z > 0.0 ) )) {

					nodeVar112 = 4.0;

				} else {

					nodeVar112 = 5.0;

				}

				nodeVar110 = nodeVar112;

			}

			nodeVar108 = nodeVar110;

		}

		nodeVar113 = nodeVar108;

		if (( nodeConst30 )) {

			nodeVar114 = nodeVar39.zy;

		} else {

			let nodeConst31 = ( nodeVar107.y >= nodeVar107.z );

			if (( nodeConst31 )) {

				nodeVar115 = nodeVar39.xz;

			} else {

				nodeVar115 = nodeVar39.xy;

			}

			nodeVar114 = nodeVar115;

		}


		if (( nodeConst30 )) {

			nodeVar116 = nodeVar107.x;

		} else {

			let nodeConst31 = ( nodeVar107.y >= nodeVar107.z );

			if (( nodeConst31 )) {

				nodeVar117 = nodeVar107.y;

			} else {

				nodeVar117 = nodeVar107.z;

			}

			nodeVar116 = nodeVar117;

		}

		nodeVar118 = ( nodeVar114 / float2( nodeVar116 ) );
		nodeVar119 = min( floor( ( ( ( nodeVar118 * float2( 0.5 ) ) + float2( 0.5 ) ) * float2( 400.0 ) ) ), float2( 399.0 ) );
		nodeVar120 = ( nodeVar119 + float2( ( ( nodeVar113 * 1031.0 ) + 29.0 ), ( ( nodeVar113 * 557.0 ) - 29.0 ) ) );

		if (( ( ponlaiNightHash( nodeVar120 ) < ( nodeVar52 * 0.6 ) ) )) {

			nodeVar121 = ( ( ( ( nodeVar119 + ( ( float2( ponlaiNightHash( ( nodeVar120 + float2( 29.3, 71.7 ) ) ), ponlaiNightHash( ( nodeVar120 + float2( 83.1, 17.6 ) ) ) ) * float2( 0.6 ) ) + float2( 0.2 ) ) ) / float2( 400.0 ) ) * float2( 2.0 ) ) - float2( 1.0 ) );
			nodeVar122 = max( ponlaiNightHash( ( nodeVar120 + float2( 41.7, 113.9 ) ) ), 0.0001 );
			nodeVar123 = ( ( nodeVar36 * nodeVar36 ) * 0.25 );

			if (( nodeConst30 )) {


				if (( ( nodeVar39.x > 0.0 ) )) {

					nodeVar125 = 1.0;

				} else {

					nodeVar125 = -1.0;

				}

				nodeVar124 = float3( nodeVar125, nodeVar121.y, nodeVar121.x );

			} else {

				let nodeConst31 = ( nodeVar107.y >= nodeVar107.z );

				if (( nodeConst31 )) {


					if (( ( nodeVar39.y > 0.0 ) )) {

						nodeVar127 = 1.0;

					} else {

						nodeVar127 = -1.0;

					}

					nodeVar126 = float3( nodeVar121.x, nodeVar127, nodeVar121.y );

				} else {


					if (( ( nodeVar39.z > 0.0 ) )) {

						nodeVar128 = 1.0;

					} else {

						nodeVar128 = -1.0;

					}

					nodeVar126 = float3( nodeVar121.x, nodeVar121.y, nodeVar128 );

				}

				nodeVar124 = nodeVar126;

			}

			nodeVar129 = ( nodeVar39 - normalize( nodeVar124 ) );
			nodeVar130 = exp( ( ( dot( nodeVar129, nodeVar129 ) / nodeVar123 ) * -0.5 ) );
			nodeVar131 = ponlaiNightHash( ( nodeVar120 + float2( 197.1, 7.3 ) ) );
			nodeVar106 = ( ( ( lerp( lerp( float3( 1.0, 0.72, 0.5 ), float3( 1.0, 0.95, 0.88 ), smoothstep( 0.0, 0.35, nodeVar131 ) ), float3( 0.7, 0.82, 1.0 ), smoothstep( 0.55, 1.0, nodeVar131 ) ) * float3( ( min( pow( nodeVar122, -0.9 ), 3.0 ) * 0.004 ) ) ) * float3( nodeVar130 ) ) * float3( ( ( ( ( ponlaiNightNoise( float2( ( ( object.nodeUniform41 * 2.3 ) + ( nodeVar131 * 57.0 ) ), ( nodeVar122 * 91.0 ) ) ) - 0.5 ) * ( 1.0 - smoothstep( 0.02, 0.2, nodeVar0.y ) ) ) * 0.4 ) + 1.0 ) ) );
			

		}

		let nodeConst32 = clamp( object.nodeUniform42, 0.0, 1.0 );
		nodeVar37 = ( ( ( ( ( nodeVar53 + ( ( nodeVar80 + nodeVar106 ) * float3( ( 1.0 - ( nodeConst32 * 0.7 ) ) ) ) ) + ( ( ( lerp( float3( 0.66, 0.75, 1.0 ), float3( 1.0, 0.88, 0.74 ), smoothstep( 0.9, 2.0, nodeVar52 ) ) * float3( nodeVar52 ) ) * float3( 0.03 ) ) * float3( ( 1.0 - ( nodeConst32 * 0.88 ) ) ) ) ) * float3( nodeVar38 ) ) * float3( smoothstep( -0.01, 0.12, nodeVar0.y ) ) ) * float3( 0.0625 ) );
		

	}

	let nodeConst33 = float3( nodeVar0.x, max( nodeVar0.y, 0.0 ), nodeVar0.z );
	nodeVar132 = atmoMuTexel( nodeConst33.y, object.nodeUniform3, 512.0 );
	nodeVar133 = atmoBsplineTaps( nodeVar132.x );
	nodeVar134 = ( clamp( nodeVar133.x, nodeVar132.y, nodeVar132.z ) / 512.0 );
	nodeVar135 = ( clamp( nodeVar133.y, nodeVar132.y, nodeVar132.z ) / 512.0 );
	let nodeConst34 = float2( nodeVar135, 0.25 );
	nodeVar136 = textureSampleLevel( nodeUniform43, nodeUniform43_sampler, nodeConst34, 0.0 );
	let nodeConst35 = float2( nodeVar134, 0.25 );
	nodeVar137 = textureSampleLevel( nodeUniform43, nodeUniform43_sampler, nodeConst35, 0.0 );
	nodeVar138 = lerp( nodeVar136, nodeVar137, nodeVar133.z );
	let nodeConst36 = float2( nodeVar135, 0.25 );
	nodeVar139 = textureSampleLevel( nodeUniform44, nodeUniform44_sampler, nodeConst36, 0.0 ).xy;
	let nodeConst37 = float2( nodeVar134, 0.25 );
	nodeVar140 = textureSampleLevel( nodeUniform44, nodeUniform44_sampler, nodeConst37, 0.0 ).xy;
	nodeVar141 = lerp( nodeVar139, nodeVar140, nodeVar133.z );
	nodeVar142 = dot( nodeConst33, object.nodeUniform45 );
	nodeVar143 = atmoMuTexel( nodeConst33.y, object.nodeUniform3, 512.0 );
	nodeVar144 = atmoBsplineTaps( nodeVar143.x );
	nodeVar145 = ( clamp( nodeVar144.x, nodeVar143.y, nodeVar143.z ) / 512.0 );
	nodeVar146 = ( clamp( nodeVar144.y, nodeVar143.y, nodeVar143.z ) / 512.0 );
	let nodeConst38 = float2( nodeVar146, 0.75 );
	nodeVar147 = textureSampleLevel( nodeUniform43, nodeUniform43_sampler, nodeConst38, 0.0 );
	let nodeConst39 = float2( nodeVar145, 0.75 );
	nodeVar148 = textureSampleLevel( nodeUniform43, nodeUniform43_sampler, nodeConst39, 0.0 );
	nodeVar149 = lerp( nodeVar147, nodeVar148, nodeVar144.z );
	let nodeConst40 = float2( nodeVar146, 0.75 );
	nodeVar150 = textureSampleLevel( nodeUniform44, nodeUniform44_sampler, nodeConst40, 0.0 ).xy;
	let nodeConst41 = float2( nodeVar145, 0.75 );
	nodeVar151 = textureSampleLevel( nodeUniform44, nodeUniform44_sampler, nodeConst41, 0.0 ).xy;
	nodeVar152 = lerp( nodeVar150, nodeVar151, nodeVar144.z );
	nodeVar153 = dot( nodeConst33, object.nodeUniform46 );

	if (( nodeVar35 )) {

		nodeVar154 = nodeVar34.w;

	} else {

		nodeVar154 = 1.0;

	}

	nodeVar155 = nodeVar154;
	nodeVar156 = textureLoad( nodeUniform48, int2( ( mul(float3( float2( int2( 0, 0 ) ), 1.0 ), object.nodeUniform49) ).xy ), uint( 0u ) );
	nodeVar157 = deckPattern( nodeVar0, ( nodeVar34.xyz * float3( object.nodeUniform47 ) ), nodeVar156.xyz, object.nodeUniform50 );
	nodeVar158 = deckGlow( nodeVar0, nodeVar156.xyz, ( 1.0 - nodeVar34.w ), object.nodeUniform45, object.nodeUniform46, object.nodeUniform51, float4( cloudColumnTopRead[ 2u ].x, cloudColumnTopRead[ 2u ].y, object.nodeUniform53, lerp( object.nodeUniform54, lerp( object.nodeUniform54, object.nodeUniform55, smoothstep( object.nodeUniform56, object.nodeUniform57, ( acos( clamp( dot( nodeVar0, object.nodeUniform45 ), -1.0, 1.0 ) ) * 57.29577951308232 ) ) ), ( object.nodeUniform58 * object.nodeUniform59 ) ) ), ( ( float4( 0.85, 0.45, 0.3, 0.48 ) * float4( ( 1.0 - object.nodeUniform59 ) ) ) + ( float4( object.nodeUniform60, object.nodeUniform61, object.nodeUniform62, object.nodeUniform63 ) * float4( object.nodeUniform59 ) ) ), nodeVar157 );

	if (( nodeVar35 )) {

		nodeVar159 = ( ( nodeVar34.xyz * float3( object.nodeUniform64 ) ) * float3( object.nodeUniform47 ) );

	} else {

		nodeVar159 = float3( 0.0, 0.0, 0.0 );

	}

	nodeVar160 = ( nodeVar159 + ( nodeVar158 * float3( step( 0.0, nodeVar0.y ) ) ) );
	nodeVar161 = ( mul(float4( nodeVar0, 0.0 ), object.nodeUniform65) ).xyz;
	nodeVar162 = ( mul(float4( nodeVar161, 1.0 ), object.nodeUniform66) );
	nodeVar163 = max( ( - nodeVar161.z ), 0.0001 );
	nodeVar164 = ( object.nodeUniform67.y + 6360000.0 );
	nodeVar165 = ( nodeVar0.y < 0.0 );

	if (( nodeVar165 )) {

		nodeVar166 = ( object.nodeUniform67.y / max( ( - nodeVar0.y ), 0.000001 ) );

	} else {

		nodeVar166 = ( ( - ( nodeVar164 * nodeVar0.y ) ) + sqrt( ( ( ( nodeVar164 * nodeVar164 ) * ( nodeVar0.y * nodeVar0.y ) ) + ( ( 6460000.0 - nodeVar164 ) * ( nodeVar164 + 6460000.0 ) ) ) ) );

	}

	nodeVar167 = nodeVar166;
	nodeVar168 = nodeVar167;
	nodeVar169 = min( ( nodeVar168 * nodeVar163 ), object.nodeUniform68 );
	let nodeConst42 = float3( float2( ( ( ( nodeVar162.x / nodeVar162.w ) * 0.5 ) + 0.5 ), ( 0.5 - ( ( nodeVar162.y / nodeVar162.w ) * 0.5 ) ) ), ( ( ( log2( ( ( ( max( ( nodeVar169 - object.nodeUniform69.x ), 0.0 ) * ( object.nodeUniform69.z - 1.0 ) ) / object.nodeUniform69.y ) + 1.0 ) ) / object.nodeUniform69.w ) - 0.5 ) / 64.0 ) );
	nodeVar170 = ( ( nodeConst42 * object.nodeUniform70 ) - float3( 0.5 ) );
	nodeVar171 = floor( nodeVar170 );
	nodeVar172 = ( nodeVar170 - nodeVar171 );
	let nodeConst43 = ( nodeVar172 * nodeVar172 );
	let nodeConst44 = ( nodeConst43 * nodeVar172 );
	let nodeConst45 = ( ( ( ( nodeConst44 * float3( 3.0 ) ) - ( nodeConst43 * float3( 6.0 ) ) ) + float3( 4.0 ) ) / float3( 6.0 ) );
	nodeVar173 = ( ( ( ( ( ( - nodeConst44 ) + ( nodeConst43 * float3( 3.0 ) ) ) - ( nodeVar172 * float3( 3.0 ) ) ) + float3( 1.0 ) ) / float3( 6.0 ) ) + nodeConst45 );
	let nodeConst46 = ( nodeConst44 / float3( 6.0 ) );
	nodeVar174 = ( ( ( ( ( ( nodeConst44 * float3( -3.0 ) ) + ( nodeConst43 * float3( 3.0 ) ) ) + ( nodeVar172 * float3( 3.0 ) ) ) + float3( 1.0 ) ) / float3( 6.0 ) ) + nodeConst46 );
	nodeVar175 = ( ( ( nodeVar171 - float3( 0.5 ) ) + ( nodeConst45 / nodeVar173 ) ) / object.nodeUniform70 );
	nodeVar176 = ( ( ( nodeVar171 + float3( 1.5 ) ) + ( nodeConst46 / nodeVar174 ) ) / object.nodeUniform70 );

	if (( ( object.nodeUniform71.y > 0.5 ) )) {

		nodeVar178 = textureSampleLevel( nodeUniform72, nodeUniform72_sampler, float3( nodeVar176.x, nodeVar176.y, nodeVar176.z ), 0.0 );
		nodeVar179 = textureSampleLevel( nodeUniform72, nodeUniform72_sampler, float3( nodeVar175.x, nodeVar176.y, nodeVar176.z ), 0.0 );
		nodeVar180 = textureSampleLevel( nodeUniform72, nodeUniform72_sampler, float3( nodeVar176.x, nodeVar175.y, nodeVar176.z ), 0.0 );
		nodeVar181 = textureSampleLevel( nodeUniform72, nodeUniform72_sampler, float3( nodeVar175.x, nodeVar175.y, nodeVar176.z ), 0.0 );
		nodeVar182 = textureSampleLevel( nodeUniform72, nodeUniform72_sampler, float3( nodeVar176.x, nodeVar176.y, nodeVar175.z ), 0.0 );
		nodeVar183 = textureSampleLevel( nodeUniform72, nodeUniform72_sampler, float3( nodeVar175.x, nodeVar176.y, nodeVar175.z ), 0.0 );
		nodeVar184 = textureSampleLevel( nodeUniform72, nodeUniform72_sampler, float3( nodeVar176.x, nodeVar175.y, nodeVar175.z ), 0.0 );
		nodeVar185 = textureSampleLevel( nodeUniform72, nodeUniform72_sampler, float3( nodeVar175.x, nodeVar175.y, nodeVar175.z ), 0.0 );
		nodeVar177 = lerp( lerp( lerp( nodeVar178, nodeVar179, nodeVar173.x ), lerp( nodeVar180, nodeVar181, nodeVar173.x ), nodeVar173.y ), lerp( lerp( nodeVar182, nodeVar183, nodeVar173.x ), lerp( nodeVar184, nodeVar185, nodeVar173.x ), nodeVar173.y ), nodeVar173.z );

	} else {

		nodeVar186 = textureSampleLevel( nodeUniform72, nodeUniform72_sampler, nodeConst42, 0.0 );
		nodeVar177 = nodeVar186;

	}

	nodeVar187 = nodeVar177;
	nodeVar188 = ( ( nodeVar187.xyz * float3( object.nodeUniform73 ) ) * float3( object.nodeUniform25 ) );
	let nodeConst47 = ( nodeVar168 * hazeMeanExtinction( object.nodeUniform67.y, ( object.nodeUniform67.y + ( nodeVar0.y * nodeVar168 ) ), object.nodeUniform75, object.nodeUniform76 ) );
	nodeVar189 = ( object.nodeUniform74 * float3( nodeConst47 ) );
	nodeVar190 = bandToDisplay( ( nodeVar189 * float3( hazeExpShare( nodeVar189.x ), hazeExpShare( nodeVar189.y ), hazeExpShare( nodeVar189.z ) ) ), object.nodeUniform77 );
	nodeVar191 = ( object.nodeUniform74 * float3( ( nodeConst47 * ( ( object.nodeUniform69.x + ( ( object.nodeUniform69.y * ( exp2( ( ceil( ( log2( ( ( ( max( ( nodeVar169 - object.nodeUniform69.x ), 0.0 ) * ( object.nodeUniform69.z - 1.0 ) ) / object.nodeUniform69.y ) + 1.0 ) ) / object.nodeUniform69.w ) ) * object.nodeUniform69.w ) ) - 1.0 ) ) / ( object.nodeUniform69.z - 1.0 ) ) ) / max( nodeVar169, 0.000001 ) ) ) ) );
	nodeVar192 = bandToDisplay( ( nodeVar191 * float3( hazeExpShare( nodeVar191.x ), hazeExpShare( nodeVar191.y ), hazeExpShare( nodeVar191.z ) ) ), object.nodeUniform77 );

	nodeVar193 = djk_select( nodeVar192, nodeVar190, bool3( ( object.nodeUniform71.z > 0.5 ) ) );

	nodeVar194 = nodeVar193;
	nodeVar195 = ( object.nodeUniform27 + ( object.nodeUniform78 * 0.5 ) );
	nodeVar196 = ( object.nodeUniform26 + 6360000.0 );
	nodeVar197 = ( nodeVar196 * max( nodeVar0.y, 0.0 ) );
	nodeVar198 = ( ( nodeVar195 - object.nodeUniform26 ) * ( nodeVar196 + ( nodeVar195 + 6360000.0 ) ) );
	nodeVar199 = ( nodeVar198 / ( sqrt( ( ( nodeVar197 * nodeVar197 ) + nodeVar198 ) ) + nodeVar197 ) );
	nodeVar200 = nodeVar199;
	nodeVar201 = 0.0;
	nodeVar202 = dot( nodeVar0, object.nodeUniform9 );
	let nodeConst48 = ( float2( dot( nodeVar0, object.nodeUniform10 ), dot( nodeVar0, object.nodeUniform11 ) ) / ( object.nodeUniform12 * float2( max( nodeVar202, 0.0001 ) ) ) );
	nodeVar203 = float2( ( ( nodeConst48.x * 0.5 ) + 0.5 ), ( 0.5 - ( nodeConst48.y * 0.5 ) ) );

	if (( ( ( ( ( ( ( object.nodeUniform13 > 0.5 ) && ( nodeVar202 > 0.01 ) ) && ( nodeVar203.x >= 0.0 ) ) && ( nodeVar203.x <= 1.0 ) ) && ( nodeVar203.y >= 0.0 ) ) && ( nodeVar203.y <= 1.0 ) ) )) {

		nodeVar204 = textureSampleLevel( nodeUniform79, nodeUniform79_sampler, nodeVar203, 0.0 );
		nodeVar205 = nodeVar204;

		if (( ( nodeVar205.y > 0.001 ) )) {

			nodeVar200 = ( ( nodeVar205.x / nodeVar205.y ) * 1000.0 );
			

		}

		nodeVar201 = nodeVar205.z;
		

	}

	nodeVar206 = lerp( nodeVar199, nodeVar200, object.nodeUniform80 );
	nodeVar207 = max( ( ( object.nodeUniform81 - object.nodeUniform26 ) * ( nodeVar196 + ( object.nodeUniform81 + 6360000.0 ) ) ), 0.0 );
	nodeVar208 = ( mul(float4( nodeVar0, 0.0 ), object.nodeUniform65) ).xyz;
	nodeVar209 = ( mul(float4( nodeVar208, 1.0 ), object.nodeUniform66) );
	nodeVar210 = max( ( - nodeVar208.z ), 0.0001 );
	nodeVar211 = ( object.nodeUniform67.y + 6360000.0 );
	nodeVar212 = ( nodeVar0.y < 0.0 );

	if (( nodeVar212 )) {

		nodeVar213 = ( object.nodeUniform67.y / max( ( - nodeVar0.y ), 0.000001 ) );

	} else {

		nodeVar213 = ( ( - ( nodeVar211 * nodeVar0.y ) ) + sqrt( ( ( ( nodeVar211 * nodeVar211 ) * ( nodeVar0.y * nodeVar0.y ) ) + ( ( 6460000.0 - nodeVar211 ) * ( nodeVar211 + 6460000.0 ) ) ) ) );

	}

	nodeVar214 = nodeVar213;
	nodeVar215 = min( lerp( nodeVar206, ( nodeVar207 / ( sqrt( ( ( nodeVar197 * nodeVar197 ) + nodeVar207 ) ) + nodeVar197 ) ), clamp( ( nodeVar201 / max( ( 1.0 - nodeVar155 ), 0.0001 ) ), 0.0, 1.0 ) ), nodeVar214 );
	nodeVar216 = min( ( nodeVar215 * nodeVar210 ), object.nodeUniform68 );
	let nodeConst49 = float3( float2( ( ( ( nodeVar209.x / nodeVar209.w ) * 0.5 ) + 0.5 ), ( 0.5 - ( ( nodeVar209.y / nodeVar209.w ) * 0.5 ) ) ), ( ( ( log2( ( ( ( max( ( nodeVar216 - object.nodeUniform69.x ), 0.0 ) * ( object.nodeUniform69.z - 1.0 ) ) / object.nodeUniform69.y ) + 1.0 ) ) / object.nodeUniform69.w ) - 0.5 ) / 64.0 ) );
	nodeVar217 = ( ( nodeConst49 * object.nodeUniform70 ) - float3( 0.5 ) );
	nodeVar218 = floor( nodeVar217 );
	nodeVar219 = ( nodeVar217 - nodeVar218 );
	let nodeConst50 = ( nodeVar219 * nodeVar219 );
	let nodeConst51 = ( nodeConst50 * nodeVar219 );
	let nodeConst52 = ( ( ( ( nodeConst51 * float3( 3.0 ) ) - ( nodeConst50 * float3( 6.0 ) ) ) + float3( 4.0 ) ) / float3( 6.0 ) );
	nodeVar220 = ( ( ( ( ( ( - nodeConst51 ) + ( nodeConst50 * float3( 3.0 ) ) ) - ( nodeVar219 * float3( 3.0 ) ) ) + float3( 1.0 ) ) / float3( 6.0 ) ) + nodeConst52 );
	let nodeConst53 = ( nodeConst51 / float3( 6.0 ) );
	nodeVar221 = ( ( ( ( ( ( nodeConst51 * float3( -3.0 ) ) + ( nodeConst50 * float3( 3.0 ) ) ) + ( nodeVar219 * float3( 3.0 ) ) ) + float3( 1.0 ) ) / float3( 6.0 ) ) + nodeConst53 );
	nodeVar222 = ( ( ( nodeVar218 - float3( 0.5 ) ) + ( nodeConst52 / nodeVar220 ) ) / object.nodeUniform70 );
	nodeVar223 = ( ( ( nodeVar218 + float3( 1.5 ) ) + ( nodeConst53 / nodeVar221 ) ) / object.nodeUniform70 );

	if (( ( object.nodeUniform71.y > 0.5 ) )) {

		nodeVar225 = textureSampleLevel( nodeUniform72, nodeUniform72_sampler, float3( nodeVar223.x, nodeVar223.y, nodeVar223.z ), 0.0 );
		nodeVar226 = textureSampleLevel( nodeUniform72, nodeUniform72_sampler, float3( nodeVar222.x, nodeVar223.y, nodeVar223.z ), 0.0 );
		nodeVar227 = textureSampleLevel( nodeUniform72, nodeUniform72_sampler, float3( nodeVar223.x, nodeVar222.y, nodeVar223.z ), 0.0 );
		nodeVar228 = textureSampleLevel( nodeUniform72, nodeUniform72_sampler, float3( nodeVar222.x, nodeVar222.y, nodeVar223.z ), 0.0 );
		nodeVar229 = textureSampleLevel( nodeUniform72, nodeUniform72_sampler, float3( nodeVar223.x, nodeVar223.y, nodeVar222.z ), 0.0 );
		nodeVar230 = textureSampleLevel( nodeUniform72, nodeUniform72_sampler, float3( nodeVar222.x, nodeVar223.y, nodeVar222.z ), 0.0 );
		nodeVar231 = textureSampleLevel( nodeUniform72, nodeUniform72_sampler, float3( nodeVar223.x, nodeVar222.y, nodeVar222.z ), 0.0 );
		nodeVar232 = textureSampleLevel( nodeUniform72, nodeUniform72_sampler, float3( nodeVar222.x, nodeVar222.y, nodeVar222.z ), 0.0 );
		nodeVar224 = lerp( lerp( lerp( nodeVar225, nodeVar226, nodeVar220.x ), lerp( nodeVar227, nodeVar228, nodeVar220.x ), nodeVar220.y ), lerp( lerp( nodeVar229, nodeVar230, nodeVar220.x ), lerp( nodeVar231, nodeVar232, nodeVar220.x ), nodeVar220.y ), nodeVar220.z );

	} else {

		nodeVar233 = textureSampleLevel( nodeUniform72, nodeUniform72_sampler, nodeConst49, 0.0 );
		nodeVar224 = nodeVar233;

	}

	nodeVar234 = nodeVar224;
	nodeVar235 = ( ( nodeVar234.xyz * float3( object.nodeUniform73 ) ) * float3( object.nodeUniform25 ) );
	let nodeConst54 = ( nodeVar215 * hazeMeanExtinction( object.nodeUniform67.y, ( object.nodeUniform67.y + ( nodeVar0.y * nodeVar215 ) ), object.nodeUniform75, object.nodeUniform76 ) );
	nodeVar236 = ( object.nodeUniform74 * float3( nodeConst54 ) );
	nodeVar237 = bandToDisplay( ( nodeVar236 * float3( hazeExpShare( nodeVar236.x ), hazeExpShare( nodeVar236.y ), hazeExpShare( nodeVar236.z ) ) ), object.nodeUniform77 );
	nodeVar238 = ( object.nodeUniform74 * float3( ( nodeConst54 * ( ( object.nodeUniform69.x + ( ( object.nodeUniform69.y * ( exp2( ( ceil( ( log2( ( ( ( max( ( nodeVar216 - object.nodeUniform69.x ), 0.0 ) * ( object.nodeUniform69.z - 1.0 ) ) / object.nodeUniform69.y ) + 1.0 ) ) / object.nodeUniform69.w ) ) * object.nodeUniform69.w ) ) - 1.0 ) ) / ( object.nodeUniform69.z - 1.0 ) ) ) / max( nodeVar216, 0.000001 ) ) ) ) );
	nodeVar239 = bandToDisplay( ( nodeVar238 * float3( hazeExpShare( nodeVar238.x ), hazeExpShare( nodeVar238.y ), hazeExpShare( nodeVar238.z ) ) ), object.nodeUniform77 );

	nodeVar240 = djk_select( nodeVar239, nodeVar237, bool3( ( object.nodeUniform71.z > 0.5 ) ) );

	nodeVar241 = nodeVar240;
	let nodeConst55 = ( object.nodeUniform71.x > 0.5 );

	nodeVar244 = djk_select( float3( 0.0, 0.0, 0.0 ), float3( 0.0, 0.0, 0.0 ), bool3( ( object.nodeUniform71.w == 3.0 ) ) );


	nodeVar243 = djk_select( lerp( nodeVar244, nodeVar188, nodeVar194 ), nodeVar188, bool3( ( object.nodeUniform71.w == 1.0 ) ) );


	nodeVar242 = djk_select( float3( 0.0, 0.0, 0.0 ), nodeVar243, bool3( nodeConst55 ) );


	nodeVar245 = djk_select( float3( 1.0, 1.0, 1.0 ), ( float3( 1.0, 1.0, 1.0 ) - nodeVar194 ), bool3( nodeConst55 ) );


	if (( nodeVar35 )) {

		nodeVar246 = ( ( ( ( ( ( ( nodeVar138.xyz * float3( ( atmoSkyRayleighPhase( nodeVar142, object.nodeUniform82 ) * atmoPolariser( nodeVar142, object.nodeUniform83 ) ) ) ) + ( float3( nodeVar138.w, nodeVar141.x, nodeVar141.y ) * float3( atmoCornetteShanks( nodeVar142, object.nodeUniform84 ) ) ) ) * float3( atmoSkyShadow( nodeConst33, object.nodeUniform45, object.nodeUniform85, ( object.nodeUniform86 * 0.017453292519943295 ) ) ) ) * object.nodeUniform87 ) * float3( object.nodeUniform88 ) ) + ( ( ( ( ( ( nodeVar149.xyz * float3( object.nodeUniform89 ) ) * float3( ( atmoSkyRayleighPhase( nodeVar153, object.nodeUniform82 ) * atmoPolariser( nodeVar153, object.nodeUniform83 ) ) ) ) + ( ( float3( nodeVar149.w, nodeVar152.x, nodeVar152.y ) * float3( object.nodeUniform90 ) ) * float3( atmoCornetteShanks( nodeVar153, object.nodeUniform84 ) ) ) ) * float3( atmoSkyShadow( nodeConst33, object.nodeUniform46, object.nodeUniform85, ( object.nodeUniform86 * 0.017453292519943295 ) ) ) ) * object.nodeUniform91 ) * float3( object.nodeUniform92 ) ) ) * float3( object.nodeUniform47 ) );

	} else {

		nodeVar246 = nodeVar9.xyz;

	}

	nodeVar247 = ( nodeVar0 - object.nodeUniform97 );
	nodeVar248 = dot( nodeVar247, nodeVar247 );
	nodeVar249 = fwidth( nodeVar248 );

	if (( ( abs( object.nodeUniform97.y ) > 0.98 ) )) {

		nodeVar250 = float3( 0.0, 0.0, 1.0 );

	} else {

		nodeVar250 = float3( 0.0, 1.0, 0.0 );

	}

	nodeVar251 = normalize( cross( object.nodeUniform97, nodeVar250 ) );
	nodeVar252 = cross( nodeVar251, object.nodeUniform97 );
	nodeVar253 = ponlaiMoonNormal( nodeVar0, object.nodeUniform97, 0.0225 * object.engineSkyControls.z );
	nodeVar254 = float3( ( - dot( nodeVar253, object.nodeUniform97 ) ), dot( nodeVar253, nodeVar251 ), dot( nodeVar253, nodeVar252 ) );
	nodeVar255 = float2( ( ( atan2( nodeVar254.y, nodeVar254.x ) * 0.15915494309189535 ) + 0.5 ), ( ( asin( clamp( nodeVar254.z, -1.0, 1.0 ) ) * 0.3183098861837907 ) + 0.5 ) );
	nodeVar256 = ( length( fwidth( nodeVar0 ) ) * (42.44131815783876 / object.engineSkyControls.z) );
	let nodeConst56 = ddx( nodeVar255 );
	nodeVar257 = ( nodeConst56 * float2( min( 1.0, ( nodeVar256 / max( length( nodeConst56 ), 1e-9 ) ) ) ) );
	let nodeConst57 = - ddy( nodeVar255 );
	nodeVar258 = ( nodeConst57 * float2( min( 1.0, ( nodeVar256 / max( length( nodeConst57 ), 1e-9 ) ) ) ) );
	nodeVar259 = ddx( nodeVar254 );
	nodeVar260 = - ddy( nodeVar254 );
	nodeVar261 = float3( 0.0, 0.0, 0.0 );

	if (( ( nodeVar248 < (0.0005062286429384777 * object.engineSkyControls.z * object.engineSkyControls.z) ) )) {

		nodeVar262 = cross( nodeVar260, nodeVar254 );
		nodeVar263 = cross( nodeVar254, nodeVar259 );
		nodeVar264 = dot( nodeVar259, nodeVar262 );
		let nodeConst58 = ( nodeVar255 + nodeVar257 );
		nodeVar265 = textureSampleGrad( nodeUniform98, nodeUniform98_sampler, nodeConst58, nodeVar257, nodeVar258 );
		let nodeConst59 = ( nodeVar255 + ( - nodeVar257 ) );
		nodeVar266 = textureSampleGrad( nodeUniform98, nodeUniform98_sampler, nodeConst59, nodeVar257, nodeVar258 );
		let nodeConst60 = ( nodeVar255 + nodeVar258 );
		nodeVar267 = textureSampleGrad( nodeUniform98, nodeUniform98_sampler, nodeConst60, nodeVar257, nodeVar258 );
		let nodeConst61 = ( nodeVar255 + ( - nodeVar258 ) );
		nodeVar268 = textureSampleGrad( nodeUniform98, nodeUniform98_sampler, nodeConst61, nodeVar257, nodeVar258 );
		nodeVar269 = ( ( ( ( ( nodeVar262 * float3( ( ( ( ( ( nodeVar265.x * 65280.0 ) + ( nodeVar265.y * 255.0 ) ) * 2.877863474156786e-7 ) - ( ( ( nodeVar266.x * 65280.0 ) + ( nodeVar266.y * 255.0 ) ) * 2.877863474156786e-7 ) ) * 0.5 ) ) ) + ( nodeVar263 * float3( ( ( ( ( ( nodeVar267.x * 65280.0 ) + ( nodeVar267.y * 255.0 ) ) * 2.877863474156786e-7 ) - ( ( ( nodeVar268.x * 65280.0 ) + ( nodeVar268.y * 255.0 ) ) * 2.877863474156786e-7 ) ) * 0.5 ) ) ) ) * float3( sign( nodeVar264 ) ) ) * float3( object.nodeUniform99 ) ) / float3( max( abs( nodeVar264 ), 1e-20 ) ) );
		nodeVar270 = lerp( nodeVar254, normalize( ( nodeVar254 - ( nodeVar269 * float3( min( 1.0, ( 0.4 / max( length( nodeVar269 ), 1e-9 ) ) ) ) ) ) ), smoothstep( 0.0, 0.3, ( - dot( nodeVar253, nodeVar0 ) ) ) );
		nodeVar271 = ( ( ( object.nodeUniform97 * float3( ( - nodeVar270.x ) ) ) + ( nodeVar251 * float3( nodeVar270.y ) ) ) + ( nodeVar252 * float3( nodeVar270.z ) ) );
		nodeVar272 = textureSampleGrad( nodeUniform100, nodeUniform100_sampler, nodeVar255, nodeVar257, nodeVar258 );
		nodeVar273 = nodeVar272.xyz;
		nodeVar274 = ( lerp( float3( dot( nodeVar273, float3( 0.2126, 0.7152, 0.0722 ) ) ), nodeVar273, 0.4 ) * float3( 1.81360201511335 ) );
		nodeVar275 = ( - dot( object.nodeUniform101, object.nodeUniform97 ) );
		nodeVar276 = acos( clamp( ( - nodeVar275 ), -1.0, 1.0 ) );

		if (( ( nodeVar275 > 0.0 ) )) {

			nodeVar277 = 1.0;

		} else {

			nodeVar277 = ( sqrt( max( ( 1.0 - ( nodeVar275 * nodeVar275 ) ), 0.0 ) ) * ( ( nodeVar275 * 0.5330440745294618 ) + 1.0 ) );

		}

		nodeVar261 = ( ( ( ( ( object.nodeUniform102 * nodeVar274 ) * float3( lerp( 1.0, 0.65, smoothstep( 0.0, 0.9, nodeVar275 ) ) ) ) * ( float3( ( ( ponlaiMoonOrenNayar( object.nodeUniform101, ( - nodeVar0 ), nodeVar271 ) * ( ( 1.0 / lerp( 1.0, max( nodeVar277, 0.05 ), 0.7 ) ) * 4.056271133230326 ) ) * smoothstep( 0.0, 0.0002, ( ( 1.0 - dot( object.nodeUniform101, object.nodeUniform97 ) ) * 0.5 ) ) ) ) + ( float3( 0.18, 0.3, 0.55 ) * float3( ( ( ( ( ponlaiEarthPhaseLaw( nodeVar276 ) * ( 1.0 - smoothstep( 0.0, 0.1, dot( nodeVar271, object.nodeUniform101 ) ) ) ) * smoothstep( 0.1, 0.35, nodeVar276 ) ) * object.nodeUniform103 ) * 0.0475 ) ) ) ) ) * float3( ( 1.0 - smoothstep( ( (0.0005062286429384777 * object.engineSkyControls.z * object.engineSkyControls.z) - nodeVar249 ), (0.0005062286429384777 * object.engineSkyControls.z * object.engineSkyControls.z), nodeVar248 ) ) ) ) * float3( smoothstep( -0.0225 * object.engineSkyControls.z, 0.015 * object.engineSkyControls.z, nodeVar0.y ) ) );
		

	}

	let nodeConst62 = dot( nodeVar0, object.nodeUniform97 );

	if (( ( nodeConst62 > 0.0 ) )) {

		nodeVar278 = smoothstep( 0.98, 1.06, ( length( ( nodeVar0 - ( object.nodeUniform97 * float3( nodeConst62 ) ) ) ) / (0.0225 * object.engineSkyControls.z) ) );

	} else {

		nodeVar278 = 1.0;

	}


	if (( nodeVar35 )) {

		nodeVar279 = 1.0;

	} else {

		nodeVar279 = nodeVar9.w;

	}

	let nodeConst63 = ( object.nodeUniform71.x > 0.5 );

	nodeVar282 = djk_select( float3( 0.0, 0.0, 0.0 ), float3( 0.0, 0.0, 0.0 ), bool3( ( object.nodeUniform71.w == 3.0 ) ) );


	nodeVar281 = djk_select( lerp( nodeVar282, nodeVar235, nodeVar241 ), nodeVar235, bool3( ( object.nodeUniform71.w == 1.0 ) ) );


	nodeVar280 = djk_select( float3( 0.0, 0.0, 0.0 ), nodeVar281, bool3( nodeConst63 ) );


	nodeVar283 = djk_select( float3( 1.0, 1.0, 1.0 ), ( float3( 1.0, 1.0, 1.0 ) - nodeVar241 ), bool3( nodeConst63 ) );

	// Engine host always enables the approved limb/aureole adjustments.
	let sunMode = uint(object.engineSkyControls.w);
	float sunEdge = clamp( ( ( nodeVar1 - cos(acos(0.9998157121216442) * object.engineSkyControls.y) ) / max( fwidth( nodeVar1 ), 1e-7 ) ), 0.0, 1.0 );
	let sunEdgeWidth = clamp(max(0.055, fwidth(nodeVar2) * 0.8), 0.055, 0.4);
	if ((sunMode & 1u) != 0u) {
		sunEdge = 1.0 - smoothstep(1.0 - sunEdgeWidth, 1.0 + sunEdgeWidth, nodeVar2);
		sunEdge += 0.045 * exp(-max(nodeVar2 - 1.0, 0.0) / 0.22) * (1.0 - smoothstep(2.5, 3.0, nodeVar2));
	}
	// Reduce the washed-out low-sun aureole without touching the solar disc,
	// clouds or stars. Use the dome's own extinction, sampled at the sun.
	if ((sunMode & 2u) != 0u && object.nodeUniform2.y > -0.02 && object.nodeUniform2.y < 0.25 && nodeVar1 > 0.88) {
		let lowSun = (1.0 - smoothstep(0.015, 0.25, object.nodeUniform2.y)) * smoothstep(-0.02, 0.0, object.nodeUniform2.y);
		let aureole = lowSun * smoothstep(0.88, 0.995, nodeVar1);
		let solarAir = bandToDisplay(exp(-(float3(0.005802, 0.013558, 0.0331) * object.nodeUniform93 * 8.0 * atmoChapman(795.0, nodeVar4 / 8.0, object.nodeUniform2.y) + float3(object.nodeUniform94 * object.nodeUniform95 * 0.005328 * atmoChapman(5300.0, nodeVar4 / 1.2, object.nodeUniform2.y)))), object.nodeUniform77);
		let tint = max(solarAir / max(max(solarAir.r, max(solarAir.g, solarAir.b)), 0.000001), float3(0.22));
		nodeVar246 *= lerp(float3(1.0), lerp(float3(1.0), tint, 0.65) * 0.48, aureole);
	}
	float3 solarDiscRadiance = bandToDisplay( exp( ( - ( ( ( ( float3( 0.005802, 0.013558, 0.0331 ) * float3( object.nodeUniform93 ) ) * float3( 8.0 ) ) * float3( atmoChapman( 795.0, ( nodeVar4 / 8.0 ), nodeVar0.y ) ) ) + float3( ( ( ( object.nodeUniform94 * object.nodeUniform95 ) * 0.005328 ) * atmoChapman( 5300.0, ( nodeVar4 / 1.2 ), nodeVar0.y ) ) ) ) ) ), object.nodeUniform77 ) * object.nodeUniform96;
	// Experimental sunset balance in linear radiance, before tone mapping.
	// Grade the atmosphere/haze terms only: do not tint stars, the moon or
	// the cloud radiance. Keep the existing cloud transmission of the disc.
	if ((sunMode & 4u) != 0u) {
		let sunY = object.nodeUniform2.y;
		let low = (1.0 - smoothstep(0.035, 0.25, sunY)) * smoothstep(-0.045, 0.0, sunY);
		let horizon = (1.0 - smoothstep(0.08, 0.42, nodeVar0.y));
		let forward = smoothstep(0.35, 0.95, nodeVar1);
		let hazeWeight = low * horizon * forward;
		// A soft warm-white disc, still using the native extinction and limb.
		let peak = max(solarDiscRadiance.r, max(solarDiscRadiance.g, solarDiscRadiance.b));
		let discWarm = float3(1.0, 0.86, 0.64);
		solarDiscRadiance = lerp(solarDiscRadiance, discWarm * peak, low * 0.82) * lerp(1.0, 2.8, low);
		// Reduce the forward-scattered veil as well as tinting it. Tint alone
		// cannot recover color once all three channels are display-clipped.
		let air = max((nodeVar242 + nodeVar245 * nodeVar246) * nodeVar155 + nodeVar280 * (1.0 - nodeVar155), float3(0.0));
		let airPeak = max(air.r, max(air.g, air.b));
		// Bound the haze relative to the native solar source (in the same
		// radiance units as the original disc, before its angular coverage).
		let sourcePeak = max(object.nodeUniform96.r, max(object.nodeUniform96.g, object.nodeUniform96.b));
		let airLimit = max(0.025, sourcePeak * 0.32);
		let airScale = min(0.28, airLimit / max(airPeak, 0.000001));
		let airGrade = lerp(float3(1.0), float3(1.0, 0.42, 0.095) * airScale, hazeWeight);
		nodeVar246 *= airGrade;
		nodeVar242 *= airGrade;
		nodeVar280 *= airGrade;
	}
	// Engine capture ABI: stationary sky and premultiplied cloud radiance with
	// transmittance. This is the original final dome equation, factored at T.
	let skyPart = ( nodeVar242 + ( nodeVar245 * ( nodeVar246 + ( ( ( ( ( ( ( ( solarDiscRadiance ) * float3( sunEdge ) ) * float3( ( ( 1.0 - ( nodeVar3 * 0.47 ) ) - ( ( nodeVar3 * nodeVar3 ) * 0.23 ) ) ) ) / float3( 0.011135585329767198 ) ) * float3( smoothstep( 0.0, 0.001, nodeVar0.y ) ) ) + ( nodeVar261 + ( ponlaiNightMoonGlow( nodeVar0, object.nodeUniform101, object.nodeUniform97, object.nodeUniform102 ) * float3( object.nodeUniform104 ) ) ) ) + ( nodeVar37 * float3( nodeVar278 ) ) ) * float3( nodeVar279 ) ) ) ) );
	let nightFloor = float3(0.006, 0.0105, 0.02) * object.engineSkyControls.x;
	let cloudT = clamp(nodeVar155, 0.0, 1.0);
	let cloudPart = nodeVar280 * (1.0 - cloudT) + nodeVar283 * nodeVar160 + nightFloor * (1.0 - cloudT);
	output.m0 = float4(clamp((skyPart + nightFloor) * object.nodeUniform106, float3(-65504.0), float3(65504.0)), 1.0);
	output.m1 = float4(clamp(cloudPart * object.nodeUniform106, float3(-65504.0), float3(65504.0)), cloudT);

	nodeVar286 = textureLoad( nodeUniform111, int2( ( mul(float3( float2( int2( 0, 0 ) ), 1.0 ), object.nodeUniform112) ).xy ), uint( 0u ) );
	let nodeConst67 = min( ( ( exp2( nodeVar286.w ) * 1.0 ) * object.nodeUniform106 ), 65504.0 );
	output.m2 = float4( nodeConst67 );

	

	return output;
}
