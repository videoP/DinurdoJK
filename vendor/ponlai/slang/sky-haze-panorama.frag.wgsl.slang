// Ponlai original haze graph translation candidate.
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


struct OutputStruct {
    [[vk::location(0)]] float4 color : SV_Target0;
};

struct objectStruct {
    float nodeUniform1;
    float nodeUniform2;
    float3 nodeUniform5;
    float3 nodeUniform6;
    float nodeUniform7;
    float nodeUniform8;
    float nodeUniform9;
    float nodeUniform10;
    float nodeUniform11;
    float3 nodeUniform12;
    float nodeUniform13;
    float nodeUniform14;
    float nodeUniform15;
    float3 nodeUniform16;
    float nodeUniform17;
    float3x3 nodeUniform19;
    float nodeUniform20;
    float nodeUniform21;
    float3 nodeUniform22;
    float nodeUniform24;
    float nodeUniform25;
    float nodeUniform26;
    float nodeUniform27;
    float nodeUniform28;
    float nodeUniform29;
    float nodeUniform30;
    float nodeUniform31;
    float nodeUniform32;
    float nodeUniform33;
    float nodeUniform34;
    float nodeUniform35;
    float nodeUniform36;
    float nodeUniform37;
    float nodeUniform38;
    float3 nodeUniform39;
    float3 nodeUniform40;
    float nodeUniform41;
    float nodeUniform42;
    float3 nodeUniform43;
    float3 nodeUniform44;
    float3 nodeUniform45;
    float nodeUniform46;
    float nodeUniform47;
    float4 nodeUniform48;
    float nodeUniform49;
    float nodeUniform50;
    float3 nodeUniform51;
    float2 nodeUniform53;
    float4 nodeUniform54;
    float3 nodeUniform55;
    float nodeUniform56;
    float nodeUniform59;
    float3 nodeUniform60;
    float3 nodeUniform61;
    float3 nodeUniform62;
    float nodeUniform63;
    float nodeUniform64;
    float3 nodeUniform65;
    float2 nodeUniform66;
    float3 nodeUniform67;
    float3 nodeUniform68;
    float3 nodeUniform69;
    float3 nodeUniform70;
    float nodeUniform71;
    float3 nodeUniform72;
    float3 nodeUniform73;
    float nodeUniform74;
    float nodeUniform75;
    float nodeUniform76;
    float4 nodeUniform77;
    float nodeUniform78;
    float4 nodeUniform79;
    float nodeUniform80;
    float3 nodeUniform81;
    float nodeUniform82;
    float nodeUniform83;
    float3 nodeUniform84;
    float nodeUniform85;
    float nodeUniform86;
    float4x4 nodeUniform89;
    float3 engineFogSun;
};

static OutputStruct output = (OutputStruct)0;

[[vk::binding(0, 1)]] SamplerState nodeUniform0_sampler : register(s0, space1);

[[vk::binding(1, 1)]] Texture2D<float4> nodeUniform0 : register(t1, space1);

[[vk::binding(3, 1)]] SamplerState nodeUniform3_sampler : register(s3, space1);

[[vk::binding(4, 1)]] Texture2D<float4> nodeUniform3 : register(t4, space1);

[[vk::binding(5, 1)]] SamplerState nodeUniform4_sampler : register(s5, space1);

[[vk::binding(6, 1)]] Texture2D<float4> nodeUniform4 : register(t6, space1);

[[vk::binding(7, 1)]] Texture2D<float4> nodeUniform18 : register(t7, space1);

[[vk::binding(9, 1)]] SamplerState nodeUniform52_sampler : register(s9, space1);

[[vk::binding(10, 1)]] Texture2D<float4> nodeUniform52 : register(t10, space1);

[[vk::binding(11, 1)]] SamplerState nodeUniform57_sampler : register(s11, space1);

[[vk::binding(12, 1)]] Texture2D<float4> nodeUniform57 : register(t12, space1);

[[vk::binding(13, 1)]] SamplerState nodeUniform58_sampler : register(s13, space1);

[[vk::binding(14, 1)]] Texture2D<float4> nodeUniform58 : register(t14, space1);

[[vk::binding(8, 1)]] StructuredBuffer<float4> cloudColumnTopRead : register(t8, space1);

uint djk_length_cloudColumnTopRead() { uint n, stride; cloudColumnTopRead.GetDimensions(n,stride); return n; }

[[vk::binding(2, 1)]] ConstantBuffer<objectStruct> object : register(b2, space1);

static float3 nodeVar0 = (float3)0;

static float4 nodeVar1 = (float4)0;

static float4 nodeVar2 = (float4)0;

static float4 nodeVar3 = (float4)0;

static float3 nodeVar4 = (float3)0;

static float3 nodeVar5 = (float3)0;

static float nodeVar6 = (float)0;

static float nodeVar7 = (float)0;

static float4 nodeVar8 = (float4)0;

static float4 nodeVar9 = (float4)0;

static float4 nodeVar10 = (float4)0;

static float2 nodeVar11 = (float2)0;

static float2 nodeVar12 = (float2)0;

static float2 nodeVar13 = (float2)0;

static float nodeVar14 = (float)0;

static float3 nodeVar15 = (float3)0;

static float3 nodeVar16 = (float3)0;

static float nodeVar17 = (float)0;

static float nodeVar18 = (float)0;

static float4 nodeVar19 = (float4)0;

static float4 nodeVar20 = (float4)0;

static float4 nodeVar21 = (float4)0;

static float2 nodeVar22 = (float2)0;

static float2 nodeVar23 = (float2)0;

static float2 nodeVar24 = (float2)0;

static float nodeVar25 = (float)0;

static float3 nodeVar26 = (float3)0;

static float4 nodeVar27 = (float4)0;

static float3 nodeVar28 = (float3)0;

static float nodeVar29 = (float)0;

static float3 nodeVar30 = (float3)0;

static float3 nodeVar31 = (float3)0;

static float nodeVar32 = (float)0;

static float nodeVar33 = (float)0;

static float nodeVar34 = (float)0;

static float nodeVar35 = (float)0;

static float nodeVar36 = (float)0;

static float nodeVar37 = (float)0;

static float nodeVar38 = (float)0;

static float nodeVar39 = (float)0;

static float nodeVar40 = (float)0;

static float2 nodeVar41 = (float2)0;

static float2 nodeVar42 = (float2)0;

static float3 nodeVar43 = (float3)0;

static float3 nodeVar44 = (float3)0;

static float nodeVar45 = (float)0;

static float nodeVar46 = (float)0;

static float nodeVar47 = (float)0;

static float nodeVar48 = (float)0;

static float nodeVar49 = (float)0;

static float nodeVar50 = (float)0;

static float2 nodeVar51 = (float2)0;

static float2 nodeVar52 = (float2)0;

static float3 nodeVar53 = (float3)0;

static float3 nodeVar54 = (float3)0;

static float nodeVar55 = (float)0;

static float nodeVar56 = (float)0;

static float nodeVar57 = (float)0;

static float nodeVar58 = (float)0;

static float3 nodeVar59 = (float3)0;

static float nodeVar60 = (float)0;

static float nodeVar61 = (float)0;

static float nodeVar62 = (float)0;

static float3 nodeVar63 = (float3)0;

static float3 nodeVar64 = (float3)0;

static float3 nodeVar65 = (float3)0;

static float3 nodeVar66 = (float3)0;

static float nodeVar67 = (float)0;

static float nodeVar68 = (float)0;

static float nodeVar69 = (float)0;

static float2 nodeVar70 = (float2)0;

static float2 nodeVar71 = (float2)0;

static float2 nodeVar72 = (float2)0;

static float2 nodeVar73 = (float2)0;

static float2 nodeVar74 = (float2)0;

static float2 nodeVar75 = (float2)0;

static float2 nodeVar76 = (float2)0;

static float3 nodeVar77 = (float3)0;

static float4 nodeVar78 = (float4)0;

static float4 nodeVar79 = (float4)0;

static float4 nodeVar80 = (float4)0;

static float4 nodeVar81 = (float4)0;

static float4 nodeVar82 = (float4)0;

static float2 nodeVar83 = (float2)0;

static float nodeVar84 = (float)0;

static float nodeVar85 = (float)0;

static float3 nodeVar86 = (float3)0;

static float nodeVar87 = (float)0;

static float3 nodeVar88 = (float3)0;

static float3 nodeVar89 = (float3)0;

static float nodeVar90 = (float)0;

static float nodeVar91 = (float)0;

static float3 nodeVar92 = (float3)0;

static float nodeVar93 = (float)0;

static float nodeVar94 = (float)0;

static float4 nodeVar95 = (float4)0;

static float4 nodeVar96 = (float4)0;

static float4 nodeVar97 = (float4)0;

static float4 nodeVar98 = (float4)0;

static float4 nodeVar99 = (float4)0;

static float2 nodeVar100 = (float2)0;

static float2 nodeVar101 = (float2)0;

static float2 nodeVar102 = (float2)0;

static float2 nodeVar103 = (float2)0;

static float2 nodeVar104 = (float2)0;

static float3 nodeVar105 = (float3)0;

static float nodeVar106 = (float)0;

static float3 nodeVar107 = (float3)0;

static float3 nodeVar108 = (float3)0;

static float nodeVar109 = (float)0;

static float nodeVar110 = (float)0;

static float3 nodeVar111 = (float3)0;

static float nodeVar112 = (float)0;

static float nodeVar113 = (float)0;

static float4 nodeVar114 = (float4)0;

static float4 nodeVar115 = (float4)0;

static float4 nodeVar116 = (float4)0;

static float4 nodeVar117 = (float4)0;

static float4 nodeVar118 = (float4)0;

static float2 nodeVar119 = (float2)0;

static float2 nodeVar120 = (float2)0;

static float2 nodeVar121 = (float2)0;

static float2 nodeVar122 = (float2)0;

static float2 nodeVar123 = (float2)0;

static float3 nodeVar124 = (float3)0;

static float nodeVar125 = (float)0;

static float3 nodeVar126 = (float3)0;

static float nodeVar127 = (float)0;

static float nodeVar128 = (float)0;

static float3 nodeVar129 = (float3)0;

static float3 nodeVar130 = (float3)0;

static float3 nodeVar131 = (float3)0;

static float2 nodeVar132 = (float2)0;

static float2 nodeVar133 = (float2)0;

static float2 nodeVar134 = (float2)0;

static float2 nodeVar135 = (float2)0;

static float2 nodeVar136 = (float2)0;

static float2 nodeVar137 = (float2)0;

static float2 nodeVar138 = (float2)0;

static float3 nodeVar139 = (float3)0;

static float4 nodeVar140 = (float4)0;

static float4 nodeVar141 = (float4)0;

static float4 nodeVar142 = (float4)0;

static float4 nodeVar143 = (float4)0;

static float4 nodeVar144 = (float4)0;

static float2 nodeVar145 = (float2)0;

static float nodeVar146 = (float)0;

static float nodeVar147 = (float)0;

static float3 nodeVar148 = (float3)0;

static float nodeVar149 = (float)0;

static float3 nodeVar150 = (float3)0;

static float3 nodeVar151 = (float3)0;

static float nodeVar152 = (float)0;

static float nodeVar153 = (float)0;

static float3 nodeVar154 = (float3)0;

static float nodeVar155 = (float)0;

static float nodeVar156 = (float)0;

static float4 nodeVar157 = (float4)0;

static float4 nodeVar158 = (float4)0;

static float4 nodeVar159 = (float4)0;

static float4 nodeVar160 = (float4)0;

static float4 nodeVar161 = (float4)0;

static float2 nodeVar162 = (float2)0;

static float2 nodeVar163 = (float2)0;

static float2 nodeVar164 = (float2)0;

static float2 nodeVar165 = (float2)0;

static float2 nodeVar166 = (float2)0;

static float3 nodeVar167 = (float3)0;

static float nodeVar168 = (float)0;

static float3 nodeVar169 = (float3)0;

static float3 nodeVar170 = (float3)0;

static float nodeVar171 = (float)0;

static float nodeVar172 = (float)0;

static float3 nodeVar173 = (float3)0;

static float nodeVar174 = (float)0;

static float nodeVar175 = (float)0;

static float4 nodeVar176 = (float4)0;

static float4 nodeVar177 = (float4)0;

static float4 nodeVar178 = (float4)0;

static float4 nodeVar179 = (float4)0;

static float4 nodeVar180 = (float4)0;

static float2 nodeVar181 = (float2)0;

static float2 nodeVar182 = (float2)0;

static float2 nodeVar183 = (float2)0;

static float2 nodeVar184 = (float2)0;

static float2 nodeVar185 = (float2)0;

static float3 nodeVar186 = (float3)0;

static float nodeVar187 = (float)0;

static float3 nodeVar188 = (float3)0;

static float3 nodeVar189 = (float3)0;

static float nodeVar190 = (float)0;

static float nodeVar191 = (float)0;

static float nodeVar192 = (float)0;

static float nodeVar193 = (float)0;

static float nodeVar194 = (float)0;

static float nodeVar195 = (float)0;

static float nodeVar196 = (float)0;

static float nodeVar197 = (float)0;

static float nodeVar198 = (float)0;

static float nodeVar199 = (float)0;

static float2 nodeVar200 = (float2)0;

static float2 nodeVar201 = (float2)0;

static float3 nodeVar202 = (float3)0;

static float3 nodeVar203 = (float3)0;

static float nodeVar204 = (float)0;

static float nodeVar205 = (float)0;

static float nodeVar206 = (float)0;

static float nodeVar207 = (float)0;

static float nodeVar208 = (float)0;

static float nodeVar209 = (float)0;

static float2 nodeVar210 = (float2)0;

static float2 nodeVar211 = (float2)0;

static float3 nodeVar212 = (float3)0;

static float3 nodeVar213 = (float3)0;

static float nodeVar214 = (float)0;

static float nodeVar215 = (float)0;

static float nodeVar216 = (float)0;

static float nodeVar217 = (float)0;

static float3 nodeVar218 = (float3)0;

static float nodeVar219 = (float)0;

static float nodeVar220 = (float)0;

static float nodeVar221 = (float)0;

static float3 nodeVar222 = (float3)0;

static float3 nodeVar223 = (float3)0;

static float3 nodeVar224 = (float3)0;

static float3 nodeVar225 = (float3)0;

static float nodeVar226 = (float)0;

static float nodeVar227 = (float)0;

static float nodeVar228 = (float)0;

static float2 nodeVar229 = (float2)0;

static float2 nodeVar230 = (float2)0;

static float2 nodeVar231 = (float2)0;

static float2 nodeVar232 = (float2)0;

static float2 nodeVar233 = (float2)0;

static float2 nodeVar234 = (float2)0;

static float2 nodeVar235 = (float2)0;

static float3 nodeVar236 = (float3)0;

static float4 nodeVar237 = (float4)0;

static float4 nodeVar238 = (float4)0;

static float4 nodeVar239 = (float4)0;

static float4 nodeVar240 = (float4)0;

static float4 nodeVar241 = (float4)0;

static float2 nodeVar242 = (float2)0;

static float nodeVar243 = (float)0;

static float nodeVar244 = (float)0;

static float3 nodeVar245 = (float3)0;

static float nodeVar246 = (float)0;

static float3 nodeVar247 = (float3)0;

static float3 nodeVar248 = (float3)0;

static float nodeVar249 = (float)0;

static float nodeVar250 = (float)0;

static float3 nodeVar251 = (float3)0;

static float nodeVar252 = (float)0;

static float nodeVar253 = (float)0;

static float4 nodeVar254 = (float4)0;

static float4 nodeVar255 = (float4)0;

static float4 nodeVar256 = (float4)0;

static float4 nodeVar257 = (float4)0;

static float4 nodeVar258 = (float4)0;

static float2 nodeVar259 = (float2)0;

static float2 nodeVar260 = (float2)0;

static float2 nodeVar261 = (float2)0;

static float2 nodeVar262 = (float2)0;

static float2 nodeVar263 = (float2)0;

static float3 nodeVar264 = (float3)0;

static float nodeVar265 = (float)0;

static float3 nodeVar266 = (float3)0;

static float3 nodeVar267 = (float3)0;

static float nodeVar268 = (float)0;

static float nodeVar269 = (float)0;

static float3 nodeVar270 = (float3)0;

static float nodeVar271 = (float)0;

static float nodeVar272 = (float)0;

static float4 nodeVar273 = (float4)0;

static float4 nodeVar274 = (float4)0;

static float4 nodeVar275 = (float4)0;

static float4 nodeVar276 = (float4)0;

static float4 nodeVar277 = (float4)0;

static float2 nodeVar278 = (float2)0;

static float2 nodeVar279 = (float2)0;

static float2 nodeVar280 = (float2)0;

static float2 nodeVar281 = (float2)0;

static float2 nodeVar282 = (float2)0;

static float3 nodeVar283 = (float3)0;

static float nodeVar284 = (float)0;

static float3 nodeVar285 = (float3)0;

static float nodeVar286 = (float)0;

static float nodeVar287 = (float)0;

static float3 nodeVar288 = (float3)0;

static float3 nodeVar289 = (float3)0;

static float3 nodeVar290 = (float3)0;

static float2 nodeVar291 = (float2)0;

static float2 nodeVar292 = (float2)0;

static float2 nodeVar293 = (float2)0;

static float2 nodeVar294 = (float2)0;

static float2 nodeVar295 = (float2)0;

static float2 nodeVar296 = (float2)0;

static float2 nodeVar297 = (float2)0;

static float3 nodeVar298 = (float3)0;

static float4 nodeVar299 = (float4)0;

static float4 nodeVar300 = (float4)0;

static float4 nodeVar301 = (float4)0;

static float4 nodeVar302 = (float4)0;

static float4 nodeVar303 = (float4)0;

static float2 nodeVar304 = (float2)0;

static float nodeVar305 = (float)0;

static float nodeVar306 = (float)0;

static float3 nodeVar307 = (float3)0;

static float nodeVar308 = (float)0;

static float3 nodeVar309 = (float3)0;

static float3 nodeVar310 = (float3)0;

static float nodeVar311 = (float)0;

static float nodeVar312 = (float)0;

static float3 nodeVar313 = (float3)0;

static float nodeVar314 = (float)0;

static float nodeVar315 = (float)0;

static float4 nodeVar316 = (float4)0;

static float4 nodeVar317 = (float4)0;

static float4 nodeVar318 = (float4)0;

static float4 nodeVar319 = (float4)0;

static float4 nodeVar320 = (float4)0;

static float2 nodeVar321 = (float2)0;

static float2 nodeVar322 = (float2)0;

static float2 nodeVar323 = (float2)0;

static float2 nodeVar324 = (float2)0;

static float2 nodeVar325 = (float2)0;

static float3 nodeVar326 = (float3)0;

static float nodeVar327 = (float)0;

static float3 nodeVar328 = (float3)0;

static float3 nodeVar329 = (float3)0;

static float nodeVar330 = (float)0;

static float nodeVar331 = (float)0;

static float3 nodeVar332 = (float3)0;

static float nodeVar333 = (float)0;

static float nodeVar334 = (float)0;

static float4 nodeVar335 = (float4)0;

static float4 nodeVar336 = (float4)0;

static float4 nodeVar337 = (float4)0;

static float4 nodeVar338 = (float4)0;

static float4 nodeVar339 = (float4)0;

static float2 nodeVar340 = (float2)0;

static float2 nodeVar341 = (float2)0;

static float2 nodeVar342 = (float2)0;

static float2 nodeVar343 = (float2)0;

static float2 nodeVar344 = (float2)0;

static float3 nodeVar345 = (float3)0;

static float nodeVar346 = (float)0;

static float3 nodeVar347 = (float3)0;

static float3 nodeVar348 = (float3)0;

static float3 nodeVar349 = (float3)0;

static float3 nodeVar350 = (float3)0;

static float3 nodeVar351 = (float3)0;

static float3 nodeVar352 = (float3)0;

static float3 nodeVar353 = (float3)0;

static float3 nodeVar354 = (float3)0;

float3 equirectToDir(float2 q);

float3 atmoMuTexel(float mu, float r, float n);

float3 atmoBsplineTaps(float c);

float atmoSkyRayleighPhase(float nu, float k);

float atmoPolariser(float nu, float p);

float atmoCornetteShanks(float nu, float g);

float atmoSkyShadow(float3 dir, float3 light, float depth, float softness);

float deckPattern(float3 d, float3 local, float3 deck, float djk_flat);

float3 deckGlow(float3 d, float3 deck, float opacity, float3 sunDir, float3 moonDir, float3 tint, float4 shares, float4 form, float pattern);

float hazeExpShare(float x);

float hazeMeanExtinction(float a0, float b0, float3 layer, float3 ground);

float hazeFormKeep(float depth, float g);

float hazeDropletPhase(float nu, float tau, float3 lobes, float3 octaves);

float3 bandToDisplay(float3 t, float s);

float3 lendLand(float3 light, float4 tint, float gain);

float3 skySeaPanorama(float3 d, float3 clearSky, float3 sea);


float3 equirectToDir(float2 q) {
float nodeVar0 = (float)0;
	float nodeVar1 = (float)0;

	nodeVar0 = ( ( q.x - 0.5 ) * 6.283185307179586 );
	nodeVar1 = ( ( q.y - 0.5 ) * 3.141592653589793 );

	return float3( ( cos( nodeVar1 ) * cos( nodeVar0 ) ), sin( nodeVar1 ), ( cos( nodeVar1 ) * sin( nodeVar0 ) ) );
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


float hazeFormKeep(float depth, float g) {
return ( hazeExpShare( ( ( 2.0 - g ) * depth ) ) / max( hazeExpShare( depth ), 1e-30 ) );
}


float hazeDropletPhase(float nu, float tau, float3 lobes, float3 octaves) {
let nodeConst0 = ( lobes.x * 1.0 );
	let nodeConst1 = ( nodeConst0 * nodeConst0 );
	let nodeConst2 = ( lobes.y * 1.0 );
	let nodeConst3 = ( nodeConst2 * nodeConst2 );
	let nodeConst4 = ( 1.0 * octaves.x );
	let nodeConst5 = ( 1.0 * octaves.z );
	let nodeConst6 = ( lobes.x * nodeConst5 );
	let nodeConst7 = ( nodeConst6 * nodeConst6 );
	let nodeConst8 = ( lobes.y * nodeConst5 );
	let nodeConst9 = ( nodeConst8 * nodeConst8 );
	let nodeConst10 = ( 1.0 * octaves.y );
	let nodeConst11 = ( nodeConst4 * octaves.x );
	let nodeConst12 = ( nodeConst5 * octaves.z );
	let nodeConst13 = ( lobes.x * nodeConst12 );
	let nodeConst14 = ( nodeConst13 * nodeConst13 );
	let nodeConst15 = ( lobes.y * nodeConst12 );
	let nodeConst16 = ( nodeConst15 * nodeConst15 );
	let nodeConst17 = ( nodeConst10 * octaves.y );
	let nodeConst18 = ( nodeConst12 * octaves.z );
	let nodeConst19 = ( lobes.x * nodeConst18 );
	let nodeConst20 = ( nodeConst19 * nodeConst19 );
	let nodeConst21 = ( lobes.y * nodeConst18 );
	let nodeConst22 = ( nodeConst21 * nodeConst21 );

	return ( ( ( ( 0.0 + ( ( 1.0 * lerp( ( ( 1.0 - nodeConst1 ) / ( pow( max( ( ( 1.0 + nodeConst1 ) - ( ( nodeConst0 * nu ) * 2.0 ) ), 0.0001 ), 1.5 ) * 12.566370614359172 ) ), ( ( 1.0 - nodeConst3 ) / ( pow( max( ( ( 1.0 + nodeConst3 ) - ( ( nodeConst2 * nu ) * 2.0 ) ), 0.0001 ), 1.5 ) * 12.566370614359172 ) ), lobes.z ) ) * exp( ( - ( tau * 1.0 ) ) ) ) ) + ( ( nodeConst4 * lerp( ( ( 1.0 - nodeConst7 ) / ( pow( max( ( ( 1.0 + nodeConst7 ) - ( ( nodeConst6 * nu ) * 2.0 ) ), 0.0001 ), 1.5 ) * 12.566370614359172 ) ), ( ( 1.0 - nodeConst9 ) / ( pow( max( ( ( 1.0 + nodeConst9 ) - ( ( nodeConst8 * nu ) * 2.0 ) ), 0.0001 ), 1.5 ) * 12.566370614359172 ) ), lobes.z ) ) * exp( ( - ( tau * nodeConst10 ) ) ) ) ) + ( ( nodeConst11 * lerp( ( ( 1.0 - nodeConst14 ) / ( pow( max( ( ( 1.0 + nodeConst14 ) - ( ( nodeConst13 * nu ) * 2.0 ) ), 0.0001 ), 1.5 ) * 12.566370614359172 ) ), ( ( 1.0 - nodeConst16 ) / ( pow( max( ( ( 1.0 + nodeConst16 ) - ( ( nodeConst15 * nu ) * 2.0 ) ), 0.0001 ), 1.5 ) * 12.566370614359172 ) ), lobes.z ) ) * exp( ( - ( tau * nodeConst17 ) ) ) ) ) + ( ( ( nodeConst11 * octaves.x ) * lerp( ( ( 1.0 - nodeConst20 ) / ( pow( max( ( ( 1.0 + nodeConst20 ) - ( ( nodeConst19 * nu ) * 2.0 ) ), 0.0001 ), 1.5 ) * 12.566370614359172 ) ), ( ( 1.0 - nodeConst22 ) / ( pow( max( ( ( 1.0 + nodeConst22 ) - ( ( nodeConst21 * nu ) * 2.0 ) ), 0.0001 ), 1.5 ) * 12.566370614359172 ) ), lobes.z ) ) * exp( ( - ( tau * ( nodeConst17 * octaves.y ) ) ) ) ) );
}


float3 bandToDisplay(float3 t, float s) {
return clamp( ( ( t * float3( ( s + 1.0 ) ) ) - float3( ( dot( t, float3( 0.2126, 0.7152, 0.0722 ) ) * s ) ) ), float3( 0.0 ), float3( 1.0 ) );
}


float3 lendLand(float3 light, float4 tint, float gain) {
return ( lerp( light, ( tint.xyz * float3( dot( light, float3( 0.2126, 0.7152, 0.0722 ) ) ) ), tint.w ) * float3( gain ) );
}


float3 skySeaPanorama(float3 d, float3 clearSky, float3 sea) {
float nodeVar0 = (float)0;
	float nodeVar1 = (float)0;
	float nodeVar2 = (float)0;

	nodeVar0 = clamp( abs( d.y ), 0.0, 1.0 );
	nodeVar1 = sqrt( ( ( nodeVar0 * nodeVar0 ) + 0.7768889999999999 ) );

	if (( ( d.y >= 0.0 ) )) {

		nodeVar2 = 1.0;

	} else {

		let nodeConst0 = ( ( nodeVar1 - nodeVar0 ) / ( nodeVar1 + nodeVar0 ) );
		let nodeConst1 = ( ( ( nodeVar0 * ( nodeVar1 + nodeVar0 ) ) - 1.0 ) / ( ( nodeVar0 * ( nodeVar1 - nodeVar0 ) ) + 1.0 ) );
		nodeVar2 = ( ( ( nodeConst0 * nodeConst0 ) * ( ( nodeConst1 * nodeConst1 ) + 1.0 ) ) * 0.5 );

	}


	return lerp( sea, clearSky, nodeVar2 );
}


[shader("fragment")]
OutputStruct main([[vk::location(0)]] float2 nodeVarying4 : TEXCOORD0) {
nodeVar0 = equirectToDir( nodeVarying4 );
	nodeVar1 = textureSampleLevel( nodeUniform0, nodeUniform0_sampler, float2( nodeVarying4.x, ( abs( ( nodeVarying4.y - 0.5 ) ) * 2.0 ) ), 0.0 );
	nodeVar2 = nodeVar1;
	nodeVar3 = float4( ( nodeVar2.xyz * float3( object.nodeUniform1 ) ), nodeVar2.w );
	let nodeConst0 = float3( nodeVar0.x, abs( nodeVar0.y ), nodeVar0.z );
	nodeVar4 = atmoMuTexel( nodeConst0.y, object.nodeUniform2, 512.0 );
	nodeVar5 = atmoBsplineTaps( nodeVar4.x );
	nodeVar6 = ( clamp( nodeVar5.x, nodeVar4.y, nodeVar4.z ) / 512.0 );
	nodeVar7 = ( clamp( nodeVar5.y, nodeVar4.y, nodeVar4.z ) / 512.0 );
	let nodeConst1 = float2( nodeVar7, 0.25 );
	nodeVar8 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst1, 0.0 );
	let nodeConst2 = float2( nodeVar6, 0.25 );
	nodeVar9 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst2, 0.0 );
	nodeVar10 = lerp( nodeVar8, nodeVar9, nodeVar5.z );
	let nodeConst3 = float2( nodeVar7, 0.25 );
	nodeVar11 = textureSampleLevel( nodeUniform4, nodeUniform4_sampler, nodeConst3, 0.0 ).xy;
	let nodeConst4 = float2( nodeVar6, 0.25 );
	nodeVar12 = textureSampleLevel( nodeUniform4, nodeUniform4_sampler, nodeConst4, 0.0 ).xy;
	nodeVar13 = lerp( nodeVar11, nodeVar12, nodeVar5.z );
	nodeVar14 = dot( nodeConst0, object.nodeUniform5 );
	nodeVar15 = atmoMuTexel( nodeConst0.y, object.nodeUniform2, 512.0 );
	nodeVar16 = atmoBsplineTaps( nodeVar15.x );
	nodeVar17 = ( clamp( nodeVar16.x, nodeVar15.y, nodeVar15.z ) / 512.0 );
	nodeVar18 = ( clamp( nodeVar16.y, nodeVar15.y, nodeVar15.z ) / 512.0 );
	let nodeConst5 = float2( nodeVar18, 0.75 );
	nodeVar19 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst5, 0.0 );
	let nodeConst6 = float2( nodeVar17, 0.75 );
	nodeVar20 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst6, 0.0 );
	nodeVar21 = lerp( nodeVar19, nodeVar20, nodeVar16.z );
	let nodeConst7 = float2( nodeVar18, 0.75 );
	nodeVar22 = textureSampleLevel( nodeUniform4, nodeUniform4_sampler, nodeConst7, 0.0 ).xy;
	let nodeConst8 = float2( nodeVar17, 0.75 );
	nodeVar23 = textureSampleLevel( nodeUniform4, nodeUniform4_sampler, nodeConst8, 0.0 ).xy;
	nodeVar24 = lerp( nodeVar22, nodeVar23, nodeVar16.z );
	nodeVar25 = dot( nodeConst0, object.nodeUniform6 );
	nodeVar26 = ( ( ( ( ( ( nodeVar10.xyz * float3( ( atmoSkyRayleighPhase( nodeVar14, object.nodeUniform7 ) * atmoPolariser( nodeVar14, object.nodeUniform8 ) ) ) ) + ( float3( nodeVar10.w, nodeVar13.x, nodeVar13.y ) * float3( atmoCornetteShanks( nodeVar14, object.nodeUniform9 ) ) ) ) * float3( atmoSkyShadow( nodeConst0, object.nodeUniform5, object.nodeUniform10, ( object.nodeUniform11 * 0.017453292519943295 ) ) ) ) * object.nodeUniform12 ) * float3( object.nodeUniform13 ) ) + ( ( ( ( ( ( nodeVar21.xyz * float3( object.nodeUniform14 ) ) * float3( ( atmoSkyRayleighPhase( nodeVar25, object.nodeUniform7 ) * atmoPolariser( nodeVar25, object.nodeUniform8 ) ) ) ) + ( ( float3( nodeVar21.w, nodeVar24.x, nodeVar24.y ) * float3( object.nodeUniform15 ) ) * float3( atmoCornetteShanks( nodeVar25, object.nodeUniform9 ) ) ) ) * float3( atmoSkyShadow( nodeConst0, object.nodeUniform6, object.nodeUniform10, ( object.nodeUniform11 * 0.017453292519943295 ) ) ) ) * object.nodeUniform16 ) * float3( object.nodeUniform17 ) ) );
	nodeVar27 = textureLoad( nodeUniform18, int2( ( mul(float3( float2( int2( 0, 0 ) ), 1.0 ), object.nodeUniform19) ).xy ), uint( 0u ) );
	nodeVar28 = ( nodeVar27.xyz / float3( max( object.nodeUniform20, 0.000001 ) ) );
	nodeVar29 = deckPattern( nodeConst0, nodeVar3.xyz, nodeVar28, object.nodeUniform21 );
	nodeVar30 = ( nodeVar3.xyz + ( ( ( deckGlow( nodeConst0, nodeVar28, ( 1.0 - nodeVar3.w ), object.nodeUniform5, object.nodeUniform6, object.nodeUniform22, float4( cloudColumnTopRead[ 2u ].x, 1.0, object.nodeUniform24, 0.0 ), float4( object.nodeUniform25, object.nodeUniform26, 0.0, 0.0 ), nodeVar29 ) * float3( object.nodeUniform27 ) ) * float3( ( 1.0 - object.nodeUniform28 ) ) ) + ( deckGlow( nodeConst0, nodeVar28, ( 1.0 - nodeVar3.w ), object.nodeUniform5, object.nodeUniform6, object.nodeUniform22, float4( cloudColumnTopRead[ 2u ].x, cloudColumnTopRead[ 2u ].y, object.nodeUniform24, lerp( object.nodeUniform29, lerp( object.nodeUniform29, object.nodeUniform30, smoothstep( object.nodeUniform31, object.nodeUniform32, ( acos( clamp( dot( nodeConst0, object.nodeUniform5 ), -1.0, 1.0 ) ) * 57.29577951308232 ) ) ), ( object.nodeUniform33 * object.nodeUniform27 ) ) ), ( ( float4( 0.85, 0.45, 0.3, 0.48 ) * float4( ( 1.0 - object.nodeUniform27 ) ) ) + ( float4( object.nodeUniform34, object.nodeUniform35, object.nodeUniform36, object.nodeUniform37 ) * float4( object.nodeUniform27 ) ) ), nodeVar29 ) * float3( object.nodeUniform28 ) ) ) );
	nodeVar31 = ( ( nodeVar26 * float3( nodeVar3.w ) ) + nodeVar30 );
	nodeVar32 = ( 0.0 + 6360000.0 );

	if (( ( nodeConst0.y < 0.0 ) )) {

		nodeVar33 = ( 0.0 / max( ( - nodeConst0.y ), 0.000001 ) );

	} else {

		nodeVar33 = ( ( - ( nodeVar32 * nodeConst0.y ) ) + sqrt( ( ( ( nodeVar32 * nodeVar32 ) * ( nodeConst0.y * nodeConst0.y ) ) + ( ( 6460000.0 - nodeVar32 ) * ( nodeVar32 + 6460000.0 ) ) ) ) );

	}

	nodeVar34 = nodeVar33;
	nodeVar35 = min( nodeVar34, object.nodeUniform38 );
	nodeVar36 = dot( nodeConst0, object.nodeUniform39 );
	nodeVar37 = cloudColumnTopRead[ 0u ].w;
	nodeVar38 = cloudColumnTopRead[ 1u ].w;
	let nodeConst9 = clamp( nodeConst0.y, -1.0, 1.0 );
	let nodeConst10 = ( ( 1.0 - ( object.nodeUniform41 * object.nodeUniform41 ) ) / pow( max( ( ( 1.0 + ( object.nodeUniform41 * object.nodeUniform41 ) ) - ( ( nodeVar36 * object.nodeUniform41 ) * 2.0 ) ), 0.0001 ), 1.5 ) );
	nodeVar39 = lerp( 1.0, ( ( ( ( ( ( ( ( ( ( ( ( ( ( object.nodeUniform40.y * -1.5456 ) + 1.3378 ) * object.nodeUniform40.y ) + -0.3245 ) * nodeConst9 ) + ( ( ( ( object.nodeUniform40.y * 0.327 ) + -0.2387 ) * object.nodeUniform40.y ) + 0.0476 ) ) * nodeConst9 ) + ( ( ( ( object.nodeUniform40.y * 1.7246 ) + -1.0249 ) * object.nodeUniform40.y ) + 0.3233 ) ) * nodeConst9 ) + ( ( ( ( object.nodeUniform40.y * -0.2483 ) + 0.3896 ) * object.nodeUniform40.y ) + -0.0331 ) ) * nodeConst9 ) + ( ( ( ( object.nodeUniform40.y * -0.2595 ) + -0.0508 ) * object.nodeUniform40.y ) + 0.8457 ) ) * nodeVar38 ) + ( nodeConst10 * nodeVar37 ) ), lerp( ( object.nodeUniform42 * hazeFormKeep( ( object.nodeUniform43.y * ( nodeVar35 * hazeMeanExtinction( 0.0, ( 0.0 + ( nodeConst0.y * nodeVar35 ) ), object.nodeUniform44, object.nodeUniform45 ) ) ), object.nodeUniform40.y ) ), object.nodeUniform42, object.nodeUniform46 ) );
	nodeVar40 = dot( nodeConst0, object.nodeUniform5 );
	nodeVar41 = float2( nodeConst0.x, nodeConst0.z );
	nodeVar42 = ( ( nodeVar41 / float2( max( length( nodeVar41 ), 0.000001 ) ) ) * float2( 0.9563047559630354 ) );
	nodeVar43 = float3( nodeVar42.x, 0.29237170472273677, nodeVar42.y );

	if (( ( nodeConst0.y < 0.29237170472273677 ) )) {

		nodeVar44 = nodeVar43;

	} else {

		nodeVar44 = nodeConst0;

	}

	nodeVar45 = atmoSkyShadow( nodeVar44, object.nodeUniform5, object.nodeUniform10, ( object.nodeUniform11 * 0.017453292519943295 ) );
	nodeVar46 = lerp( 1.0, ( ( ( ( ( max( nodeConst0.y, 0.0 ) * 6.0 ) + 3.0 ) / 7.0 ) * nodeVar38 ) + ( nodeConst10 * nodeVar37 ) ), object.nodeUniform46 );
	nodeVar47 = ( 1.0 - object.nodeUniform42 );
	nodeVar48 = atmoCornetteShanks( nodeVar40, object.nodeUniform40.y );
	nodeVar49 = atmoSkyRayleighPhase( nodeVar40, object.nodeUniform7 );
	nodeVar50 = dot( nodeConst0, object.nodeUniform6 );
	nodeVar51 = float2( nodeConst0.x, nodeConst0.z );
	nodeVar52 = ( ( nodeVar51 / float2( max( length( nodeVar51 ), 0.000001 ) ) ) * float2( 0.9563047559630354 ) );
	nodeVar53 = float3( nodeVar52.x, 0.29237170472273677, nodeVar52.y );

	if (( ( nodeConst0.y < 0.29237170472273677 ) )) {

		nodeVar54 = nodeVar53;

	} else {

		nodeVar54 = nodeConst0;

	}

	nodeVar55 = atmoSkyShadow( nodeVar54, object.nodeUniform6, object.nodeUniform10, ( object.nodeUniform11 * 0.017453292519943295 ) );
	nodeVar56 = ( 1.0 - object.nodeUniform42 );
	nodeVar57 = atmoCornetteShanks( nodeVar50, object.nodeUniform47 );
	nodeVar58 = atmoSkyRayleighPhase( nodeVar50, object.nodeUniform7 );
	nodeVar59 = ( ( nodeVar27.xyz * float3( ( ( nodeVar39 + 0.066 ) * 0.5 ) ) ) * float3( object.nodeUniform42 ) );
	nodeVar60 = dot( nodeConst0, object.nodeUniform5 );
	nodeVar61 = max( object.nodeUniform5.y, 0.05 );
	nodeVar62 = ( object.nodeUniform45.y + ( object.nodeUniform45.z * 20.0 ) );
	nodeVar63 = ( nodeVar27.xyz * float3( 0.533 ) );
	nodeVar64 = float3( 0.0, 0.0, 0.0 );
	nodeVar65 = float3( 0.0, 0.0, 0.0 );
	nodeVar66 = float3( 0.0, 0.0, 0.0 );
	nodeVar67 = min( object.nodeUniform48.x, nodeVar35 );
	nodeVar68 = ( 0.0 + ( nodeConst0.y * nodeVar67 ) );
	nodeVar69 = ( object.nodeUniform49 * object.nodeUniform50 );
	let nodeConst11 = ( float3( 0.0, 0.0, 0.0 ) + ( nodeConst0 * float3( ( nodeVar67 * 0.5 ) ) ) );
	nodeVar70 = ( ( ( nodeConst11.xz - ( object.nodeUniform39.xz * float2( ( nodeConst11.y / max( object.nodeUniform39.y, 0.08 ) ) ) ) ) / float2( 12000.0 ) ) + float2( 0.5 ) );
	nodeVar71 = ( ( nodeVar70 * float2( 256.0 ) ) - float2( 0.5 ) );
	nodeVar72 = floor( nodeVar71 );
	nodeVar73 = ( nodeVar71 - nodeVar72 );
	let nodeConst12 = ( nodeVar73 * nodeVar73 );
	let nodeConst13 = ( nodeConst12 * nodeVar73 );
	let nodeConst14 = ( ( ( ( nodeConst13 * float2( 3.0 ) ) - ( nodeConst12 * float2( 6.0 ) ) ) + float2( 4.0 ) ) / float2( 6.0 ) );
	nodeVar74 = ( ( ( ( ( ( - nodeConst13 ) + ( nodeConst12 * float2( 3.0 ) ) ) - ( nodeVar73 * float2( 3.0 ) ) ) + float2( 1.0 ) ) / float2( 6.0 ) ) + nodeConst14 );
	nodeVar75 = ( ( ( nodeVar72 - float2( 0.5 ) ) + ( nodeConst14 / nodeVar74 ) ) / float2( 256.0 ) );
	let nodeConst15 = ( nodeConst13 / float2( 6.0 ) );
	nodeVar76 = ( ( ( nodeVar72 + float2( 1.5 ) ) + ( nodeConst15 / ( ( ( ( ( ( nodeConst13 * float2( -3.0 ) ) + ( nodeConst12 * float2( 3.0 ) ) ) + ( nodeVar73 * float2( 3.0 ) ) ) + float2( 1.0 ) ) / float2( 6.0 ) ) + nodeConst15 ) ) ) / float2( 256.0 ) );
	nodeVar77 = ( nodeConst11 - object.nodeUniform51 );
	nodeVar78 = textureSampleLevel( nodeUniform52, nodeUniform52_sampler, nodeVar70, 0.0 );
	let nodeConst16 = float2( nodeVar76.x, nodeVar76.y );
	nodeVar79 = textureSampleLevel( nodeUniform52, nodeUniform52_sampler, nodeConst16, 0.0 );
	let nodeConst17 = float2( nodeVar75.x, nodeVar76.y );
	nodeVar80 = textureSampleLevel( nodeUniform52, nodeUniform52_sampler, nodeConst17, 0.0 );
	let nodeConst18 = float2( nodeVar76.x, nodeVar75.y );
	nodeVar81 = textureSampleLevel( nodeUniform52, nodeUniform52_sampler, nodeConst18, 0.0 );
	let nodeConst19 = float2( nodeVar75.x, nodeVar75.y );
	nodeVar82 = textureSampleLevel( nodeUniform52, nodeUniform52_sampler, nodeConst19, 0.0 );
	let nodeConst20 = abs( ( nodeVar70 - float2( 0.5 ) ) );
	let nodeConst21 = ( nodeConst11.xz - object.nodeUniform53 );
	let nodeConst22 = ( ( nodeVar77 / float3( max( length( nodeVar77 ), 0.000001 ) ) ) - object.nodeUniform55 );
	nodeVar83 = lerp( float2( nodeVar78.y, lerp( lerp( nodeVar79.y, nodeVar80.y, nodeVar74.x ), lerp( nodeVar81.y, nodeVar82.y, nodeVar74.x ), nodeVar74.y ) ), float2( 1.0, 1.0 ), max( smoothstep( 0.42, 0.5, max( nodeConst20.x, nodeConst20.y ) ), max( clamp( ( ( dot( nodeConst21, nodeConst21 ) * object.nodeUniform54.x ) + object.nodeUniform54.y ), 0.0, 1.0 ), clamp( ( ( dot( nodeConst22, nodeConst22 ) * object.nodeUniform54.z ) + object.nodeUniform54.w ), 0.0, 1.0 ) ) ) );
	nodeVar84 = ( ( 0.0 + nodeVar68 ) * 0.5 );
	nodeVar85 = ( max( nodeVar84, 0.0 ) / 1000.0 );
	nodeVar86 = float3( 0.0, 0.0, 0.0 );
	nodeVar87 = ( max( nodeVar85, 0.002 ) + 6360.0 );
	nodeVar88 = atmoMuTexel( max( lerp( nodeConst0.y, 0.5, object.nodeUniform42 ), ( ( - sqrt( max( ( 1.0 - ( 40449600.0 / ( nodeVar87 * nodeVar87 ) ) ), 0.0 ) ) ) + 0.000001 ) ), nodeVar87, 128.0 );
	nodeVar89 = atmoBsplineTaps( nodeVar88.x );
	nodeVar90 = ( clamp( nodeVar89.x, nodeVar88.y, nodeVar88.z ) / 128.0 );
	nodeVar91 = ( clamp( nodeVar89.y, nodeVar88.y, nodeVar88.z ) / 128.0 );
	nodeVar92 = atmoBsplineTaps( ( ( sqrt( clamp( ( ( nodeVar85 - 0.002 ) / ( object.nodeUniform56 - 0.002 ) ), 0.0, 1.0 ) ) * 15.0 ) + 0.5 ) );
	nodeVar93 = ( ( clamp( nodeVar92.x, 0.5, 15.5 ) + 0.0 ) / 32.0 );
	nodeVar94 = ( ( clamp( nodeVar92.y, 0.5, 15.5 ) + 0.0 ) / 32.0 );
	let nodeConst23 = float2( nodeVar91, nodeVar94 );
	nodeVar95 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst23, 0.0 );
	let nodeConst24 = float2( nodeVar90, nodeVar94 );
	nodeVar96 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst24, 0.0 );
	let nodeConst25 = float2( nodeVar91, nodeVar93 );
	nodeVar97 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst25, 0.0 );
	let nodeConst26 = float2( nodeVar90, nodeVar93 );
	nodeVar98 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst26, 0.0 );
	nodeVar99 = lerp( lerp( nodeVar95, nodeVar96, nodeVar89.z ), lerp( nodeVar97, nodeVar98, nodeVar89.z ), nodeVar92.z );
	let nodeConst27 = float2( nodeVar91, nodeVar94 );
	nodeVar100 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst27, 0.0 ).xy;
	let nodeConst28 = float2( nodeVar90, nodeVar94 );
	nodeVar101 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst28, 0.0 ).xy;
	let nodeConst29 = float2( nodeVar91, nodeVar93 );
	nodeVar102 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst29, 0.0 ).xy;
	let nodeConst30 = float2( nodeVar90, nodeVar93 );
	nodeVar103 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst30, 0.0 ).xy;
	nodeVar104 = lerp( lerp( nodeVar100, nodeVar101, nodeVar89.z ), lerp( nodeVar102, nodeVar103, nodeVar89.z ), nodeVar92.z );
	nodeVar105 = ( nodeVar99.xyz * float3( nodeVar49 ) );
	let nodeConst31 = clamp( ( nodeVar83.x + ( object.nodeUniform62.x * ( nodeVar83.x - nodeVar83.y ) ) ), 0.0, 1.0 );
	let nodeConst32 = ( nodeConst11.xz - object.nodeUniform53 );
	let nodeConst33 = ( clamp( ( ( ( nodeConst11.y + ( dot( nodeConst32, nodeConst32 ) / 12720000.0 ) ) - object.nodeUniform63 ) / object.nodeUniform64 ), 0.0, 1.0 ) * ( 1.0 - nodeConst31 ) );
	let nodeConst34 = max( max( object.nodeUniform62.y, ( ( nodeConst31 + nodeConst33 ) - ( ( nodeConst33 * object.nodeUniform62.z ) * clamp( dot( nodeConst0, object.nodeUniform65 ), 0.0, 1.0 ) ) ) ), nodeVar69 );
	let nodeConst35 = ( float3( nodeVar99.w, nodeVar104.x, nodeVar104.y ) * float3( nodeVar48 ) );
	nodeVar86 = ( nodeVar86 + ( ( ( ( lerp( nodeVar105, float3( dot( nodeVar105, float3( 0.2126, 0.7152, 0.0722 ) ) ), object.nodeUniform59 ) * ( ( ( ( object.nodeUniform60 * float3( 1.0 ) ) * float3( nodeVar46 ) ) * float3( nodeVar47 ) ) + ( object.nodeUniform61 * float3( nodeConst34 ) ) ) ) * float3( nodeVar45 ) ) * float3( object.nodeUniform66.x ) ) + ( ( ( lerp( nodeConst35, float3( dot( nodeConst35, float3( 0.2126, 0.7152, 0.0722 ) ) ), object.nodeUniform59 ) * object.nodeUniform67 ) * float3( nodeConst34 ) ) * float3( object.nodeUniform66.y ) ) ) );
	nodeVar106 = ( max( nodeVar85, 0.002 ) + 6360.0 );
	nodeVar107 = atmoMuTexel( max( object.nodeUniform6.y, ( ( - sqrt( max( ( 1.0 - ( 40449600.0 / ( nodeVar106 * nodeVar106 ) ) ), 0.0 ) ) ) + 0.000001 ) ), nodeVar106, 128.0 );
	nodeVar108 = atmoBsplineTaps( nodeVar107.x );
	nodeVar109 = ( clamp( nodeVar108.x, nodeVar107.y, nodeVar107.z ) / 128.0 );
	nodeVar110 = ( clamp( nodeVar108.y, nodeVar107.y, nodeVar107.z ) / 128.0 );
	nodeVar111 = atmoBsplineTaps( ( ( sqrt( clamp( ( ( nodeVar85 - 0.002 ) / ( object.nodeUniform56 - 0.002 ) ), 0.0, 1.0 ) ) * 15.0 ) + 0.5 ) );
	nodeVar112 = ( ( clamp( nodeVar111.x, 0.5, 15.5 ) + 16.0 ) / 32.0 );
	nodeVar113 = ( ( clamp( nodeVar111.y, 0.5, 15.5 ) + 16.0 ) / 32.0 );
	let nodeConst36 = float2( nodeVar110, nodeVar113 );
	nodeVar114 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst36, 0.0 );
	let nodeConst37 = float2( nodeVar109, nodeVar113 );
	nodeVar115 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst37, 0.0 );
	let nodeConst38 = float2( nodeVar110, nodeVar112 );
	nodeVar116 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst38, 0.0 );
	let nodeConst39 = float2( nodeVar109, nodeVar112 );
	nodeVar117 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst39, 0.0 );
	nodeVar118 = lerp( lerp( nodeVar114, nodeVar115, nodeVar108.z ), lerp( nodeVar116, nodeVar117, nodeVar108.z ), nodeVar111.z );
	let nodeConst40 = float2( nodeVar110, nodeVar113 );
	nodeVar119 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst40, 0.0 ).xy;
	let nodeConst41 = float2( nodeVar109, nodeVar113 );
	nodeVar120 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst41, 0.0 ).xy;
	let nodeConst42 = float2( nodeVar110, nodeVar112 );
	nodeVar121 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst42, 0.0 ).xy;
	let nodeConst43 = float2( nodeVar109, nodeVar112 );
	nodeVar122 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst43, 0.0 ).xy;
	nodeVar123 = lerp( lerp( nodeVar119, nodeVar120, nodeVar108.z ), lerp( nodeVar121, nodeVar122, nodeVar108.z ), nodeVar111.z );
	nodeVar124 = ( ( nodeVar118.xyz * float3( object.nodeUniform14 ) ) * float3( nodeVar58 ) );
	let nodeConst44 = ( ( float3( nodeVar118.w, nodeVar123.x, nodeVar123.y ) * float3( object.nodeUniform15 ) ) * float3( nodeVar57 ) );
	nodeVar86 = ( nodeVar86 + ( ( ( ( lerp( nodeVar124, float3( dot( nodeVar124, float3( 0.2126, 0.7152, 0.0722 ) ) ), object.nodeUniform59 ) * ( ( ( ( object.nodeUniform68 * float3( 1.0 ) ) * float3( 1.0 ) ) * float3( nodeVar56 ) ) + ( object.nodeUniform69 * float3( nodeConst34 ) ) ) ) * float3( nodeVar55 ) ) * float3( object.nodeUniform66.x ) ) + ( ( ( lerp( nodeConst44, float3( dot( nodeConst44, float3( 0.2126, 0.7152, 0.0722 ) ) ), object.nodeUniform59 ) * object.nodeUniform70 ) * float3( nodeConst34 ) ) * float3( object.nodeUniform66.y ) ) ) );
	nodeVar125 = 0.0;
	let nodeConst45 = ( nodeVar105 * object.nodeUniform60 );
	nodeVar126 = lerp( ( ( nodeVar86 * float3( ( object.nodeUniform40.z * object.nodeUniform40.x ) ) ) + ( ( lerp( nodeVar59, ( lerp( ( nodeConst45 / float3( max( dot( nodeConst45, float3( 0.2126, 0.7152, 0.0722 ) ), 1e-12 ) ) ), float3( 1.0, 1.0, 1.0 ), object.nodeUniform71 ) * float3( dot( nodeVar59, float3( 0.2126, 0.7152, 0.0722 ) ) ) ), object.nodeUniform46 ) * float3( 1.0 ) ) * float3( object.nodeUniform40.x ) ) ), ( ( ( object.nodeUniform67 * object.engineFogSun * float3( ( nodeConst34 * hazeDropletPhase( nodeVar60, max( ( ( ( ( object.nodeUniform43.y * max( ( nodeVar62 - float3( 0.0, nodeVar84, 0.0 ).y ), 1.0 ) ) * hazeMeanExtinction( float3( 0.0, nodeVar84, 0.0 ).y, nodeVar62, float3( 0.0, 1000.0, 1000000000.0 ), object.nodeUniform45 ) ) / nodeVar61 ) + ( object.nodeUniform43.y * nodeVar125 ) ), 0.0 ), object.nodeUniform72, object.nodeUniform73 ) ) ) ) + ( nodeVar63 * float3( 1.0 ) ) ) * float3( object.nodeUniform40.x ) ), ( object.nodeUniform74 * clamp( ( hazeMeanExtinction( 0.0, nodeVar68, float3( 0.0, 1000.0, 1000000000.0 ), object.nodeUniform45 ) / max( hazeMeanExtinction( 0.0, nodeVar68, object.nodeUniform44, object.nodeUniform45 ), 1e-30 ) ), 0.0, 1.0 ) ) );

	for ( int i = 0; i < 64; i ++ ) {

		nodeVar127 = min( ( object.nodeUniform48.x + ( ( object.nodeUniform48.y * ( exp2( ( ( ( float( i ) + 1.0 ) * 1.0 ) * object.nodeUniform48.w ) ) - 1.0 ) ) / ( object.nodeUniform48.z - 1.0 ) ) ), nodeVar35 );
		nodeVar128 = ( 0.0 + ( nodeConst0.y * nodeVar127 ) );
		nodeVar129 = ( object.nodeUniform43 * float3( ( ( nodeVar127 - nodeVar67 ) * hazeMeanExtinction( nodeVar68, nodeVar128, object.nodeUniform44, object.nodeUniform45 ) ) ) );
		nodeVar130 = ( ( float3( 1.0, 1.0, 1.0 ) - nodeVar65 ) * ( nodeVar129 * float3( hazeExpShare( nodeVar129.x ), hazeExpShare( nodeVar129.y ), hazeExpShare( nodeVar129.z ) ) ) );
		nodeVar65 = ( nodeVar65 + nodeVar130 );
		nodeVar131 = bandToDisplay( nodeVar65, object.nodeUniform75 );
		let nodeConst46 = ( float3( 0.0, 0.0, 0.0 ) + ( nodeConst0 * float3( ( ( nodeVar67 + nodeVar127 ) * 0.5 ) ) ) );
		nodeVar132 = ( ( ( nodeConst46.xz - ( object.nodeUniform39.xz * float2( ( nodeConst46.y / max( object.nodeUniform39.y, 0.08 ) ) ) ) ) / float2( 12000.0 ) ) + float2( 0.5 ) );
		nodeVar133 = ( ( nodeVar132 * float2( 256.0 ) ) - float2( 0.5 ) );
		nodeVar134 = floor( nodeVar133 );
		nodeVar135 = ( nodeVar133 - nodeVar134 );
		let nodeConst47 = ( nodeVar135 * nodeVar135 );
		let nodeConst48 = ( nodeConst47 * nodeVar135 );
		let nodeConst49 = ( ( ( ( nodeConst48 * float2( 3.0 ) ) - ( nodeConst47 * float2( 6.0 ) ) ) + float2( 4.0 ) ) / float2( 6.0 ) );
		nodeVar136 = ( ( ( ( ( ( - nodeConst48 ) + ( nodeConst47 * float2( 3.0 ) ) ) - ( nodeVar135 * float2( 3.0 ) ) ) + float2( 1.0 ) ) / float2( 6.0 ) ) + nodeConst49 );
		nodeVar137 = ( ( ( nodeVar134 - float2( 0.5 ) ) + ( nodeConst49 / nodeVar136 ) ) / float2( 256.0 ) );
		let nodeConst50 = ( nodeConst48 / float2( 6.0 ) );
		nodeVar138 = ( ( ( nodeVar134 + float2( 1.5 ) ) + ( nodeConst50 / ( ( ( ( ( ( nodeConst48 * float2( -3.0 ) ) + ( nodeConst47 * float2( 3.0 ) ) ) + ( nodeVar135 * float2( 3.0 ) ) ) + float2( 1.0 ) ) / float2( 6.0 ) ) + nodeConst50 ) ) ) / float2( 256.0 ) );
		nodeVar139 = ( nodeConst46 - object.nodeUniform51 );
		nodeVar140 = textureSampleLevel( nodeUniform52, nodeUniform52_sampler, nodeVar132, 0.0 );
		let nodeConst51 = float2( nodeVar138.x, nodeVar138.y );
		nodeVar141 = textureSampleLevel( nodeUniform52, nodeUniform52_sampler, nodeConst51, 0.0 );
		let nodeConst52 = float2( nodeVar137.x, nodeVar138.y );
		nodeVar142 = textureSampleLevel( nodeUniform52, nodeUniform52_sampler, nodeConst52, 0.0 );
		let nodeConst53 = float2( nodeVar138.x, nodeVar137.y );
		nodeVar143 = textureSampleLevel( nodeUniform52, nodeUniform52_sampler, nodeConst53, 0.0 );
		let nodeConst54 = float2( nodeVar137.x, nodeVar137.y );
		nodeVar144 = textureSampleLevel( nodeUniform52, nodeUniform52_sampler, nodeConst54, 0.0 );
		let nodeConst55 = abs( ( nodeVar132 - float2( 0.5 ) ) );
		let nodeConst56 = ( nodeConst46.xz - object.nodeUniform53 );
		let nodeConst57 = ( ( nodeVar139 / float3( max( length( nodeVar139 ), 0.000001 ) ) ) - object.nodeUniform55 );
		nodeVar145 = lerp( float2( nodeVar140.y, lerp( lerp( nodeVar141.y, nodeVar142.y, nodeVar136.x ), lerp( nodeVar143.y, nodeVar144.y, nodeVar136.x ), nodeVar136.y ) ), float2( 1.0, 1.0 ), max( smoothstep( 0.42, 0.5, max( nodeConst55.x, nodeConst55.y ) ), max( clamp( ( ( dot( nodeConst56, nodeConst56 ) * object.nodeUniform54.x ) + object.nodeUniform54.y ), 0.0, 1.0 ), clamp( ( ( dot( nodeConst57, nodeConst57 ) * object.nodeUniform54.z ) + object.nodeUniform54.w ), 0.0, 1.0 ) ) ) );
		nodeVar146 = ( ( nodeVar68 + nodeVar128 ) * 0.5 );
		nodeVar147 = ( max( nodeVar146, 0.0 ) / 1000.0 );
		nodeVar148 = float3( 0.0, 0.0, 0.0 );
		nodeVar149 = ( max( nodeVar147, 0.002 ) + 6360.0 );
		nodeVar150 = atmoMuTexel( max( lerp( nodeConst0.y, 0.5, object.nodeUniform42 ), ( ( - sqrt( max( ( 1.0 - ( 40449600.0 / ( nodeVar149 * nodeVar149 ) ) ), 0.0 ) ) ) + 0.000001 ) ), nodeVar149, 128.0 );
		nodeVar151 = atmoBsplineTaps( nodeVar150.x );
		nodeVar152 = ( clamp( nodeVar151.x, nodeVar150.y, nodeVar150.z ) / 128.0 );
		nodeVar153 = ( clamp( nodeVar151.y, nodeVar150.y, nodeVar150.z ) / 128.0 );
		nodeVar154 = atmoBsplineTaps( ( ( sqrt( clamp( ( ( nodeVar147 - 0.002 ) / ( object.nodeUniform56 - 0.002 ) ), 0.0, 1.0 ) ) * 15.0 ) + 0.5 ) );
		nodeVar155 = ( ( clamp( nodeVar154.x, 0.5, 15.5 ) + 0.0 ) / 32.0 );
		nodeVar156 = ( ( clamp( nodeVar154.y, 0.5, 15.5 ) + 0.0 ) / 32.0 );
		let nodeConst58 = float2( nodeVar153, nodeVar156 );
		nodeVar157 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst58, 0.0 );
		let nodeConst59 = float2( nodeVar152, nodeVar156 );
		nodeVar158 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst59, 0.0 );
		let nodeConst60 = float2( nodeVar153, nodeVar155 );
		nodeVar159 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst60, 0.0 );
		let nodeConst61 = float2( nodeVar152, nodeVar155 );
		nodeVar160 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst61, 0.0 );
		nodeVar161 = lerp( lerp( nodeVar157, nodeVar158, nodeVar151.z ), lerp( nodeVar159, nodeVar160, nodeVar151.z ), nodeVar154.z );
		let nodeConst62 = float2( nodeVar153, nodeVar156 );
		nodeVar162 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst62, 0.0 ).xy;
		let nodeConst63 = float2( nodeVar152, nodeVar156 );
		nodeVar163 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst63, 0.0 ).xy;
		let nodeConst64 = float2( nodeVar153, nodeVar155 );
		nodeVar164 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst64, 0.0 ).xy;
		let nodeConst65 = float2( nodeVar152, nodeVar155 );
		nodeVar165 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst65, 0.0 ).xy;
		nodeVar166 = lerp( lerp( nodeVar162, nodeVar163, nodeVar151.z ), lerp( nodeVar164, nodeVar165, nodeVar151.z ), nodeVar154.z );
		nodeVar167 = ( nodeVar161.xyz * float3( nodeVar49 ) );
		let nodeConst66 = clamp( ( nodeVar145.x + ( object.nodeUniform62.x * ( nodeVar145.x - nodeVar145.y ) ) ), 0.0, 1.0 );
		let nodeConst67 = ( nodeConst46.xz - object.nodeUniform53 );
		let nodeConst68 = ( clamp( ( ( ( nodeConst46.y + ( dot( nodeConst67, nodeConst67 ) / 12720000.0 ) ) - object.nodeUniform63 ) / object.nodeUniform64 ), 0.0, 1.0 ) * ( 1.0 - nodeConst66 ) );
		let nodeConst69 = max( max( object.nodeUniform62.y, ( ( nodeConst66 + nodeConst68 ) - ( ( nodeConst68 * object.nodeUniform62.z ) * clamp( dot( nodeConst0, object.nodeUniform65 ), 0.0, 1.0 ) ) ) ), nodeVar69 );
		let nodeConst70 = ( float3( nodeVar161.w, nodeVar166.x, nodeVar166.y ) * float3( nodeVar48 ) );
		nodeVar148 = ( nodeVar148 + ( ( ( ( lerp( nodeVar167, float3( dot( nodeVar167, float3( 0.2126, 0.7152, 0.0722 ) ) ), object.nodeUniform59 ) * ( ( ( ( object.nodeUniform60 * float3( 1.0 ) ) * float3( nodeVar46 ) ) * float3( nodeVar47 ) ) + ( object.nodeUniform61 * float3( nodeConst69 ) ) ) ) * float3( nodeVar45 ) ) * float3( object.nodeUniform66.x ) ) + ( ( ( lerp( nodeConst70, float3( dot( nodeConst70, float3( 0.2126, 0.7152, 0.0722 ) ) ), object.nodeUniform59 ) * object.nodeUniform67 ) * float3( nodeConst69 ) ) * float3( object.nodeUniform66.y ) ) ) );
		nodeVar168 = ( max( nodeVar147, 0.002 ) + 6360.0 );
		nodeVar169 = atmoMuTexel( max( object.nodeUniform6.y, ( ( - sqrt( max( ( 1.0 - ( 40449600.0 / ( nodeVar168 * nodeVar168 ) ) ), 0.0 ) ) ) + 0.000001 ) ), nodeVar168, 128.0 );
		nodeVar170 = atmoBsplineTaps( nodeVar169.x );
		nodeVar171 = ( clamp( nodeVar170.x, nodeVar169.y, nodeVar169.z ) / 128.0 );
		nodeVar172 = ( clamp( nodeVar170.y, nodeVar169.y, nodeVar169.z ) / 128.0 );
		nodeVar173 = atmoBsplineTaps( ( ( sqrt( clamp( ( ( nodeVar147 - 0.002 ) / ( object.nodeUniform56 - 0.002 ) ), 0.0, 1.0 ) ) * 15.0 ) + 0.5 ) );
		nodeVar174 = ( ( clamp( nodeVar173.x, 0.5, 15.5 ) + 16.0 ) / 32.0 );
		nodeVar175 = ( ( clamp( nodeVar173.y, 0.5, 15.5 ) + 16.0 ) / 32.0 );
		let nodeConst71 = float2( nodeVar172, nodeVar175 );
		nodeVar176 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst71, 0.0 );
		let nodeConst72 = float2( nodeVar171, nodeVar175 );
		nodeVar177 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst72, 0.0 );
		let nodeConst73 = float2( nodeVar172, nodeVar174 );
		nodeVar178 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst73, 0.0 );
		let nodeConst74 = float2( nodeVar171, nodeVar174 );
		nodeVar179 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst74, 0.0 );
		nodeVar180 = lerp( lerp( nodeVar176, nodeVar177, nodeVar170.z ), lerp( nodeVar178, nodeVar179, nodeVar170.z ), nodeVar173.z );
		let nodeConst75 = float2( nodeVar172, nodeVar175 );
		nodeVar181 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst75, 0.0 ).xy;
		let nodeConst76 = float2( nodeVar171, nodeVar175 );
		nodeVar182 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst76, 0.0 ).xy;
		let nodeConst77 = float2( nodeVar172, nodeVar174 );
		nodeVar183 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst77, 0.0 ).xy;
		let nodeConst78 = float2( nodeVar171, nodeVar174 );
		nodeVar184 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst78, 0.0 ).xy;
		nodeVar185 = lerp( lerp( nodeVar181, nodeVar182, nodeVar170.z ), lerp( nodeVar183, nodeVar184, nodeVar170.z ), nodeVar173.z );
		nodeVar186 = ( ( nodeVar180.xyz * float3( object.nodeUniform14 ) ) * float3( nodeVar58 ) );
		let nodeConst79 = ( ( float3( nodeVar180.w, nodeVar185.x, nodeVar185.y ) * float3( object.nodeUniform15 ) ) * float3( nodeVar57 ) );
		nodeVar148 = ( nodeVar148 + ( ( ( ( lerp( nodeVar186, float3( dot( nodeVar186, float3( 0.2126, 0.7152, 0.0722 ) ) ), object.nodeUniform59 ) * ( ( ( ( object.nodeUniform68 * float3( 1.0 ) ) * float3( 1.0 ) ) * float3( nodeVar56 ) ) + ( object.nodeUniform69 * float3( nodeConst69 ) ) ) ) * float3( nodeVar55 ) ) * float3( object.nodeUniform66.x ) ) + ( ( ( lerp( nodeConst79, float3( dot( nodeConst79, float3( 0.2126, 0.7152, 0.0722 ) ) ), object.nodeUniform59 ) * object.nodeUniform70 ) * float3( nodeConst69 ) ) * float3( object.nodeUniform66.y ) ) ) );
		nodeVar187 = 0.0;
		let nodeConst80 = ( nodeVar167 * object.nodeUniform60 );
		nodeVar64 = ( nodeVar64 + ( lerp( ( ( nodeVar148 * float3( ( object.nodeUniform40.z * object.nodeUniform40.x ) ) ) + ( ( lerp( nodeVar59, ( lerp( ( nodeConst80 / float3( max( dot( nodeConst80, float3( 0.2126, 0.7152, 0.0722 ) ), 1e-12 ) ) ), float3( 1.0, 1.0, 1.0 ), object.nodeUniform71 ) * float3( dot( nodeVar59, float3( 0.2126, 0.7152, 0.0722 ) ) ) ), object.nodeUniform46 ) * float3( 1.0 ) ) * float3( object.nodeUniform40.x ) ) ), ( ( ( object.nodeUniform67 * object.engineFogSun * float3( ( nodeConst69 * hazeDropletPhase( nodeVar60, max( ( ( ( ( object.nodeUniform43.y * max( ( nodeVar62 - float3( 0.0, nodeVar146, 0.0 ).y ), 1.0 ) ) * hazeMeanExtinction( float3( 0.0, nodeVar146, 0.0 ).y, nodeVar62, float3( 0.0, 1000.0, 1000000000.0 ), object.nodeUniform45 ) ) / nodeVar61 ) + ( object.nodeUniform43.y * nodeVar187 ) ), 0.0 ), object.nodeUniform72, object.nodeUniform73 ) ) ) ) + ( nodeVar63 * float3( 1.0 ) ) ) * float3( object.nodeUniform40.x ) ), ( object.nodeUniform74 * clamp( ( hazeMeanExtinction( nodeVar68, nodeVar128, float3( 0.0, 1000.0, 1000000000.0 ), object.nodeUniform45 ) / max( hazeMeanExtinction( nodeVar68, nodeVar128, object.nodeUniform44, object.nodeUniform45 ), 1e-30 ) ), 0.0, 1.0 ) ) ) * ( nodeVar131 - nodeVar66 ) ) );
		nodeVar66 = nodeVar131;
		nodeVar67 = nodeVar127;
		nodeVar68 = nodeVar128;

	}

	nodeVar188 = ( object.nodeUniform43 * float3( ( nodeVar34 * hazeMeanExtinction( 0.0, ( 0.0 + ( nodeConst0.y * nodeVar34 ) ), object.nodeUniform44, object.nodeUniform45 ) ) ) );
	nodeVar189 = bandToDisplay( ( nodeVar188 * float3( hazeExpShare( nodeVar188.x ), hazeExpShare( nodeVar188.y ), hazeExpShare( nodeVar188.z ) ) ), object.nodeUniform75 );
	nodeVar190 = lerp( ( object.nodeUniform63 + ( object.nodeUniform64 * 0.5 ) ), ( object.nodeUniform63 + 150.0 ), object.nodeUniform76 );
	nodeVar191 = ( 0.0 + 6360000.0 );
	let nodeConst81 = ( nodeVar190 * ( nodeVar190 + 12720000.0 ) );
	let nodeConst82 = ( nodeConst0.y * 6360000.0 );

	if (( ( nodeConst0.y < 0.0 ) )) {

		nodeVar192 = ( 0.0 / max( ( - nodeConst0.y ), 0.000001 ) );

	} else {

		nodeVar192 = ( ( - ( nodeVar191 * nodeConst0.y ) ) + sqrt( ( ( ( nodeVar191 * nodeVar191 ) * ( nodeConst0.y * nodeConst0.y ) ) + ( ( 6460000.0 - nodeVar191 ) * ( nodeVar191 + 6460000.0 ) ) ) ) );

	}

	nodeVar193 = min( ( nodeConst81 / ( sqrt( ( ( nodeConst82 * nodeConst82 ) + nodeConst81 ) ) + nodeConst82 ) ), nodeVar192 );
	nodeVar194 = min( nodeVar193, object.nodeUniform38 );
	nodeVar195 = dot( nodeConst0, object.nodeUniform39 );
	nodeVar196 = cloudColumnTopRead[ 0u ].w;
	nodeVar197 = cloudColumnTopRead[ 1u ].w;
	let nodeConst83 = clamp( nodeConst0.y, -1.0, 1.0 );
	let nodeConst84 = ( ( 1.0 - ( object.nodeUniform41 * object.nodeUniform41 ) ) / pow( max( ( ( 1.0 + ( object.nodeUniform41 * object.nodeUniform41 ) ) - ( ( nodeVar195 * object.nodeUniform41 ) * 2.0 ) ), 0.0001 ), 1.5 ) );
	nodeVar198 = lerp( 1.0, ( ( ( ( ( ( ( ( ( ( ( ( ( ( object.nodeUniform40.y * -1.5456 ) + 1.3378 ) * object.nodeUniform40.y ) + -0.3245 ) * nodeConst83 ) + ( ( ( ( object.nodeUniform40.y * 0.327 ) + -0.2387 ) * object.nodeUniform40.y ) + 0.0476 ) ) * nodeConst83 ) + ( ( ( ( object.nodeUniform40.y * 1.7246 ) + -1.0249 ) * object.nodeUniform40.y ) + 0.3233 ) ) * nodeConst83 ) + ( ( ( ( object.nodeUniform40.y * -0.2483 ) + 0.3896 ) * object.nodeUniform40.y ) + -0.0331 ) ) * nodeConst83 ) + ( ( ( ( object.nodeUniform40.y * -0.2595 ) + -0.0508 ) * object.nodeUniform40.y ) + 0.8457 ) ) * nodeVar197 ) + ( nodeConst84 * nodeVar196 ) ), lerp( ( object.nodeUniform42 * hazeFormKeep( ( object.nodeUniform43.y * ( nodeVar194 * hazeMeanExtinction( 0.0, ( 0.0 + ( nodeConst0.y * nodeVar194 ) ), object.nodeUniform44, object.nodeUniform45 ) ) ), object.nodeUniform40.y ) ), object.nodeUniform42, object.nodeUniform46 ) );
	nodeVar199 = dot( nodeConst0, object.nodeUniform5 );
	nodeVar200 = float2( nodeConst0.x, nodeConst0.z );
	nodeVar201 = ( ( nodeVar200 / float2( max( length( nodeVar200 ), 0.000001 ) ) ) * float2( 0.9563047559630354 ) );
	nodeVar202 = float3( nodeVar201.x, 0.29237170472273677, nodeVar201.y );

	if (( ( nodeConst0.y < 0.29237170472273677 ) )) {

		nodeVar203 = nodeVar202;

	} else {

		nodeVar203 = nodeConst0;

	}

	nodeVar204 = atmoSkyShadow( nodeVar203, object.nodeUniform5, object.nodeUniform10, ( object.nodeUniform11 * 0.017453292519943295 ) );
	nodeVar205 = lerp( 1.0, ( ( ( ( ( max( nodeConst0.y, 0.0 ) * 6.0 ) + 3.0 ) / 7.0 ) * nodeVar197 ) + ( nodeConst84 * nodeVar196 ) ), object.nodeUniform46 );
	nodeVar206 = ( 1.0 - object.nodeUniform42 );
	nodeVar207 = atmoCornetteShanks( nodeVar199, object.nodeUniform40.y );
	nodeVar208 = atmoSkyRayleighPhase( nodeVar199, object.nodeUniform7 );
	nodeVar209 = dot( nodeConst0, object.nodeUniform6 );
	nodeVar210 = float2( nodeConst0.x, nodeConst0.z );
	nodeVar211 = ( ( nodeVar210 / float2( max( length( nodeVar210 ), 0.000001 ) ) ) * float2( 0.9563047559630354 ) );
	nodeVar212 = float3( nodeVar211.x, 0.29237170472273677, nodeVar211.y );

	if (( ( nodeConst0.y < 0.29237170472273677 ) )) {

		nodeVar213 = nodeVar212;

	} else {

		nodeVar213 = nodeConst0;

	}

	nodeVar214 = atmoSkyShadow( nodeVar213, object.nodeUniform6, object.nodeUniform10, ( object.nodeUniform11 * 0.017453292519943295 ) );
	nodeVar215 = ( 1.0 - object.nodeUniform42 );
	nodeVar216 = atmoCornetteShanks( nodeVar209, object.nodeUniform47 );
	nodeVar217 = atmoSkyRayleighPhase( nodeVar209, object.nodeUniform7 );
	nodeVar218 = ( ( nodeVar27.xyz * float3( ( ( nodeVar198 + 0.066 ) * 0.5 ) ) ) * float3( object.nodeUniform42 ) );
	nodeVar219 = dot( nodeConst0, object.nodeUniform5 );
	nodeVar220 = max( object.nodeUniform5.y, 0.05 );
	nodeVar221 = ( object.nodeUniform45.y + ( object.nodeUniform45.z * 20.0 ) );
	nodeVar222 = ( nodeVar27.xyz * float3( 0.533 ) );
	nodeVar223 = float3( 0.0, 0.0, 0.0 );
	nodeVar224 = float3( 0.0, 0.0, 0.0 );
	nodeVar225 = float3( 0.0, 0.0, 0.0 );
	nodeVar226 = min( object.nodeUniform48.x, nodeVar194 );
	nodeVar227 = ( 0.0 + ( nodeConst0.y * nodeVar226 ) );
	nodeVar228 = ( object.nodeUniform49 * object.nodeUniform50 );
	let nodeConst85 = ( float3( 0.0, 0.0, 0.0 ) + ( nodeConst0 * float3( ( nodeVar226 * 0.5 ) ) ) );
	nodeVar229 = ( ( ( nodeConst85.xz - ( object.nodeUniform39.xz * float2( ( nodeConst85.y / max( object.nodeUniform39.y, 0.08 ) ) ) ) ) / float2( 12000.0 ) ) + float2( 0.5 ) );
	nodeVar230 = ( ( nodeVar229 * float2( 256.0 ) ) - float2( 0.5 ) );
	nodeVar231 = floor( nodeVar230 );
	nodeVar232 = ( nodeVar230 - nodeVar231 );
	let nodeConst86 = ( nodeVar232 * nodeVar232 );
	let nodeConst87 = ( nodeConst86 * nodeVar232 );
	let nodeConst88 = ( ( ( ( nodeConst87 * float2( 3.0 ) ) - ( nodeConst86 * float2( 6.0 ) ) ) + float2( 4.0 ) ) / float2( 6.0 ) );
	nodeVar233 = ( ( ( ( ( ( - nodeConst87 ) + ( nodeConst86 * float2( 3.0 ) ) ) - ( nodeVar232 * float2( 3.0 ) ) ) + float2( 1.0 ) ) / float2( 6.0 ) ) + nodeConst88 );
	nodeVar234 = ( ( ( nodeVar231 - float2( 0.5 ) ) + ( nodeConst88 / nodeVar233 ) ) / float2( 256.0 ) );
	let nodeConst89 = ( nodeConst87 / float2( 6.0 ) );
	nodeVar235 = ( ( ( nodeVar231 + float2( 1.5 ) ) + ( nodeConst89 / ( ( ( ( ( ( nodeConst87 * float2( -3.0 ) ) + ( nodeConst86 * float2( 3.0 ) ) ) + ( nodeVar232 * float2( 3.0 ) ) ) + float2( 1.0 ) ) / float2( 6.0 ) ) + nodeConst89 ) ) ) / float2( 256.0 ) );
	nodeVar236 = ( nodeConst85 - object.nodeUniform51 );
	nodeVar237 = textureSampleLevel( nodeUniform52, nodeUniform52_sampler, nodeVar229, 0.0 );
	let nodeConst90 = float2( nodeVar235.x, nodeVar235.y );
	nodeVar238 = textureSampleLevel( nodeUniform52, nodeUniform52_sampler, nodeConst90, 0.0 );
	let nodeConst91 = float2( nodeVar234.x, nodeVar235.y );
	nodeVar239 = textureSampleLevel( nodeUniform52, nodeUniform52_sampler, nodeConst91, 0.0 );
	let nodeConst92 = float2( nodeVar235.x, nodeVar234.y );
	nodeVar240 = textureSampleLevel( nodeUniform52, nodeUniform52_sampler, nodeConst92, 0.0 );
	let nodeConst93 = float2( nodeVar234.x, nodeVar234.y );
	nodeVar241 = textureSampleLevel( nodeUniform52, nodeUniform52_sampler, nodeConst93, 0.0 );
	let nodeConst94 = abs( ( nodeVar229 - float2( 0.5 ) ) );
	let nodeConst95 = ( nodeConst85.xz - object.nodeUniform53 );
	let nodeConst96 = ( ( nodeVar236 / float3( max( length( nodeVar236 ), 0.000001 ) ) ) - object.nodeUniform55 );
	nodeVar242 = lerp( float2( nodeVar237.y, lerp( lerp( nodeVar238.y, nodeVar239.y, nodeVar233.x ), lerp( nodeVar240.y, nodeVar241.y, nodeVar233.x ), nodeVar233.y ) ), float2( 1.0, 1.0 ), max( smoothstep( 0.42, 0.5, max( nodeConst94.x, nodeConst94.y ) ), max( clamp( ( ( dot( nodeConst95, nodeConst95 ) * object.nodeUniform54.x ) + object.nodeUniform54.y ), 0.0, 1.0 ), clamp( ( ( dot( nodeConst96, nodeConst96 ) * object.nodeUniform54.z ) + object.nodeUniform54.w ), 0.0, 1.0 ) ) ) );
	nodeVar243 = ( ( 0.0 + nodeVar227 ) * 0.5 );
	nodeVar244 = ( max( nodeVar243, 0.0 ) / 1000.0 );
	nodeVar245 = float3( 0.0, 0.0, 0.0 );
	nodeVar246 = ( max( nodeVar244, 0.002 ) + 6360.0 );
	nodeVar247 = atmoMuTexel( max( lerp( nodeConst0.y, 0.5, object.nodeUniform42 ), ( ( - sqrt( max( ( 1.0 - ( 40449600.0 / ( nodeVar246 * nodeVar246 ) ) ), 0.0 ) ) ) + 0.000001 ) ), nodeVar246, 128.0 );
	nodeVar248 = atmoBsplineTaps( nodeVar247.x );
	nodeVar249 = ( clamp( nodeVar248.x, nodeVar247.y, nodeVar247.z ) / 128.0 );
	nodeVar250 = ( clamp( nodeVar248.y, nodeVar247.y, nodeVar247.z ) / 128.0 );
	nodeVar251 = atmoBsplineTaps( ( ( sqrt( clamp( ( ( nodeVar244 - 0.002 ) / ( object.nodeUniform56 - 0.002 ) ), 0.0, 1.0 ) ) * 15.0 ) + 0.5 ) );
	nodeVar252 = ( ( clamp( nodeVar251.x, 0.5, 15.5 ) + 0.0 ) / 32.0 );
	nodeVar253 = ( ( clamp( nodeVar251.y, 0.5, 15.5 ) + 0.0 ) / 32.0 );
	let nodeConst97 = float2( nodeVar250, nodeVar253 );
	nodeVar254 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst97, 0.0 );
	let nodeConst98 = float2( nodeVar249, nodeVar253 );
	nodeVar255 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst98, 0.0 );
	let nodeConst99 = float2( nodeVar250, nodeVar252 );
	nodeVar256 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst99, 0.0 );
	let nodeConst100 = float2( nodeVar249, nodeVar252 );
	nodeVar257 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst100, 0.0 );
	nodeVar258 = lerp( lerp( nodeVar254, nodeVar255, nodeVar248.z ), lerp( nodeVar256, nodeVar257, nodeVar248.z ), nodeVar251.z );
	let nodeConst101 = float2( nodeVar250, nodeVar253 );
	nodeVar259 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst101, 0.0 ).xy;
	let nodeConst102 = float2( nodeVar249, nodeVar253 );
	nodeVar260 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst102, 0.0 ).xy;
	let nodeConst103 = float2( nodeVar250, nodeVar252 );
	nodeVar261 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst103, 0.0 ).xy;
	let nodeConst104 = float2( nodeVar249, nodeVar252 );
	nodeVar262 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst104, 0.0 ).xy;
	nodeVar263 = lerp( lerp( nodeVar259, nodeVar260, nodeVar248.z ), lerp( nodeVar261, nodeVar262, nodeVar248.z ), nodeVar251.z );
	nodeVar264 = ( nodeVar258.xyz * float3( nodeVar208 ) );
	let nodeConst105 = clamp( ( nodeVar242.x + ( object.nodeUniform62.x * ( nodeVar242.x - nodeVar242.y ) ) ), 0.0, 1.0 );
	let nodeConst106 = ( nodeConst85.xz - object.nodeUniform53 );
	let nodeConst107 = ( clamp( ( ( ( nodeConst85.y + ( dot( nodeConst106, nodeConst106 ) / 12720000.0 ) ) - object.nodeUniform63 ) / object.nodeUniform64 ), 0.0, 1.0 ) * ( 1.0 - nodeConst105 ) );
	let nodeConst108 = max( max( object.nodeUniform62.y, ( ( nodeConst105 + nodeConst107 ) - ( ( nodeConst107 * object.nodeUniform62.z ) * clamp( dot( nodeConst0, object.nodeUniform65 ), 0.0, 1.0 ) ) ) ), nodeVar228 );
	let nodeConst109 = ( float3( nodeVar258.w, nodeVar263.x, nodeVar263.y ) * float3( nodeVar207 ) );
	nodeVar245 = ( nodeVar245 + ( ( ( ( lerp( nodeVar264, float3( dot( nodeVar264, float3( 0.2126, 0.7152, 0.0722 ) ) ), object.nodeUniform59 ) * ( ( ( ( object.nodeUniform60 * float3( 1.0 ) ) * float3( nodeVar205 ) ) * float3( nodeVar206 ) ) + ( object.nodeUniform61 * float3( nodeConst108 ) ) ) ) * float3( nodeVar204 ) ) * float3( object.nodeUniform66.x ) ) + ( ( ( lerp( nodeConst109, float3( dot( nodeConst109, float3( 0.2126, 0.7152, 0.0722 ) ) ), object.nodeUniform59 ) * object.nodeUniform67 ) * float3( nodeConst108 ) ) * float3( object.nodeUniform66.y ) ) ) );
	nodeVar265 = ( max( nodeVar244, 0.002 ) + 6360.0 );
	nodeVar266 = atmoMuTexel( max( object.nodeUniform6.y, ( ( - sqrt( max( ( 1.0 - ( 40449600.0 / ( nodeVar265 * nodeVar265 ) ) ), 0.0 ) ) ) + 0.000001 ) ), nodeVar265, 128.0 );
	nodeVar267 = atmoBsplineTaps( nodeVar266.x );
	nodeVar268 = ( clamp( nodeVar267.x, nodeVar266.y, nodeVar266.z ) / 128.0 );
	nodeVar269 = ( clamp( nodeVar267.y, nodeVar266.y, nodeVar266.z ) / 128.0 );
	nodeVar270 = atmoBsplineTaps( ( ( sqrt( clamp( ( ( nodeVar244 - 0.002 ) / ( object.nodeUniform56 - 0.002 ) ), 0.0, 1.0 ) ) * 15.0 ) + 0.5 ) );
	nodeVar271 = ( ( clamp( nodeVar270.x, 0.5, 15.5 ) + 16.0 ) / 32.0 );
	nodeVar272 = ( ( clamp( nodeVar270.y, 0.5, 15.5 ) + 16.0 ) / 32.0 );
	let nodeConst110 = float2( nodeVar269, nodeVar272 );
	nodeVar273 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst110, 0.0 );
	let nodeConst111 = float2( nodeVar268, nodeVar272 );
	nodeVar274 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst111, 0.0 );
	let nodeConst112 = float2( nodeVar269, nodeVar271 );
	nodeVar275 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst112, 0.0 );
	let nodeConst113 = float2( nodeVar268, nodeVar271 );
	nodeVar276 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst113, 0.0 );
	nodeVar277 = lerp( lerp( nodeVar273, nodeVar274, nodeVar267.z ), lerp( nodeVar275, nodeVar276, nodeVar267.z ), nodeVar270.z );
	let nodeConst114 = float2( nodeVar269, nodeVar272 );
	nodeVar278 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst114, 0.0 ).xy;
	let nodeConst115 = float2( nodeVar268, nodeVar272 );
	nodeVar279 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst115, 0.0 ).xy;
	let nodeConst116 = float2( nodeVar269, nodeVar271 );
	nodeVar280 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst116, 0.0 ).xy;
	let nodeConst117 = float2( nodeVar268, nodeVar271 );
	nodeVar281 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst117, 0.0 ).xy;
	nodeVar282 = lerp( lerp( nodeVar278, nodeVar279, nodeVar267.z ), lerp( nodeVar280, nodeVar281, nodeVar267.z ), nodeVar270.z );
	nodeVar283 = ( ( nodeVar277.xyz * float3( object.nodeUniform14 ) ) * float3( nodeVar217 ) );
	let nodeConst118 = ( ( float3( nodeVar277.w, nodeVar282.x, nodeVar282.y ) * float3( object.nodeUniform15 ) ) * float3( nodeVar216 ) );
	nodeVar245 = ( nodeVar245 + ( ( ( ( lerp( nodeVar283, float3( dot( nodeVar283, float3( 0.2126, 0.7152, 0.0722 ) ) ), object.nodeUniform59 ) * ( ( ( ( object.nodeUniform68 * float3( 1.0 ) ) * float3( 1.0 ) ) * float3( nodeVar215 ) ) + ( object.nodeUniform69 * float3( nodeConst108 ) ) ) ) * float3( nodeVar214 ) ) * float3( object.nodeUniform66.x ) ) + ( ( ( lerp( nodeConst118, float3( dot( nodeConst118, float3( 0.2126, 0.7152, 0.0722 ) ) ), object.nodeUniform59 ) * object.nodeUniform70 ) * float3( nodeConst108 ) ) * float3( object.nodeUniform66.y ) ) ) );
	nodeVar284 = 0.0;
	let nodeConst119 = ( nodeVar264 * object.nodeUniform60 );
	nodeVar285 = lerp( ( ( nodeVar245 * float3( ( object.nodeUniform40.z * object.nodeUniform40.x ) ) ) + ( ( lerp( nodeVar218, ( lerp( ( nodeConst119 / float3( max( dot( nodeConst119, float3( 0.2126, 0.7152, 0.0722 ) ), 1e-12 ) ) ), float3( 1.0, 1.0, 1.0 ), object.nodeUniform71 ) * float3( dot( nodeVar218, float3( 0.2126, 0.7152, 0.0722 ) ) ) ), object.nodeUniform46 ) * float3( 1.0 ) ) * float3( object.nodeUniform40.x ) ) ), ( ( ( object.nodeUniform67 * object.engineFogSun * float3( ( nodeConst108 * hazeDropletPhase( nodeVar219, max( ( ( ( ( object.nodeUniform43.y * max( ( nodeVar221 - float3( 0.0, nodeVar243, 0.0 ).y ), 1.0 ) ) * hazeMeanExtinction( float3( 0.0, nodeVar243, 0.0 ).y, nodeVar221, float3( 0.0, 1000.0, 1000000000.0 ), object.nodeUniform45 ) ) / nodeVar220 ) + ( object.nodeUniform43.y * nodeVar284 ) ), 0.0 ), object.nodeUniform72, object.nodeUniform73 ) ) ) ) + ( nodeVar222 * float3( 1.0 ) ) ) * float3( object.nodeUniform40.x ) ), ( object.nodeUniform74 * clamp( ( hazeMeanExtinction( 0.0, nodeVar227, float3( 0.0, 1000.0, 1000000000.0 ), object.nodeUniform45 ) / max( hazeMeanExtinction( 0.0, nodeVar227, object.nodeUniform44, object.nodeUniform45 ), 1e-30 ) ), 0.0, 1.0 ) ) );

	for ( int i = 0; i < 64; i ++ ) {

		nodeVar286 = min( ( object.nodeUniform48.x + ( ( object.nodeUniform48.y * ( exp2( ( ( ( float( i ) + 1.0 ) * 1.0 ) * object.nodeUniform48.w ) ) - 1.0 ) ) / ( object.nodeUniform48.z - 1.0 ) ) ), nodeVar194 );
		nodeVar287 = ( 0.0 + ( nodeConst0.y * nodeVar286 ) );
		nodeVar288 = ( object.nodeUniform43 * float3( ( ( nodeVar286 - nodeVar226 ) * hazeMeanExtinction( nodeVar227, nodeVar287, object.nodeUniform44, object.nodeUniform45 ) ) ) );
		nodeVar289 = ( ( float3( 1.0, 1.0, 1.0 ) - nodeVar224 ) * ( nodeVar288 * float3( hazeExpShare( nodeVar288.x ), hazeExpShare( nodeVar288.y ), hazeExpShare( nodeVar288.z ) ) ) );
		nodeVar224 = ( nodeVar224 + nodeVar289 );
		nodeVar290 = bandToDisplay( nodeVar224, object.nodeUniform75 );
		let nodeConst120 = ( float3( 0.0, 0.0, 0.0 ) + ( nodeConst0 * float3( ( ( nodeVar226 + nodeVar286 ) * 0.5 ) ) ) );
		nodeVar291 = ( ( ( nodeConst120.xz - ( object.nodeUniform39.xz * float2( ( nodeConst120.y / max( object.nodeUniform39.y, 0.08 ) ) ) ) ) / float2( 12000.0 ) ) + float2( 0.5 ) );
		nodeVar292 = ( ( nodeVar291 * float2( 256.0 ) ) - float2( 0.5 ) );
		nodeVar293 = floor( nodeVar292 );
		nodeVar294 = ( nodeVar292 - nodeVar293 );
		let nodeConst121 = ( nodeVar294 * nodeVar294 );
		let nodeConst122 = ( nodeConst121 * nodeVar294 );
		let nodeConst123 = ( ( ( ( nodeConst122 * float2( 3.0 ) ) - ( nodeConst121 * float2( 6.0 ) ) ) + float2( 4.0 ) ) / float2( 6.0 ) );
		nodeVar295 = ( ( ( ( ( ( - nodeConst122 ) + ( nodeConst121 * float2( 3.0 ) ) ) - ( nodeVar294 * float2( 3.0 ) ) ) + float2( 1.0 ) ) / float2( 6.0 ) ) + nodeConst123 );
		nodeVar296 = ( ( ( nodeVar293 - float2( 0.5 ) ) + ( nodeConst123 / nodeVar295 ) ) / float2( 256.0 ) );
		let nodeConst124 = ( nodeConst122 / float2( 6.0 ) );
		nodeVar297 = ( ( ( nodeVar293 + float2( 1.5 ) ) + ( nodeConst124 / ( ( ( ( ( ( nodeConst122 * float2( -3.0 ) ) + ( nodeConst121 * float2( 3.0 ) ) ) + ( nodeVar294 * float2( 3.0 ) ) ) + float2( 1.0 ) ) / float2( 6.0 ) ) + nodeConst124 ) ) ) / float2( 256.0 ) );
		nodeVar298 = ( nodeConst120 - object.nodeUniform51 );
		nodeVar299 = textureSampleLevel( nodeUniform52, nodeUniform52_sampler, nodeVar291, 0.0 );
		let nodeConst125 = float2( nodeVar297.x, nodeVar297.y );
		nodeVar300 = textureSampleLevel( nodeUniform52, nodeUniform52_sampler, nodeConst125, 0.0 );
		let nodeConst126 = float2( nodeVar296.x, nodeVar297.y );
		nodeVar301 = textureSampleLevel( nodeUniform52, nodeUniform52_sampler, nodeConst126, 0.0 );
		let nodeConst127 = float2( nodeVar297.x, nodeVar296.y );
		nodeVar302 = textureSampleLevel( nodeUniform52, nodeUniform52_sampler, nodeConst127, 0.0 );
		let nodeConst128 = float2( nodeVar296.x, nodeVar296.y );
		nodeVar303 = textureSampleLevel( nodeUniform52, nodeUniform52_sampler, nodeConst128, 0.0 );
		let nodeConst129 = abs( ( nodeVar291 - float2( 0.5 ) ) );
		let nodeConst130 = ( nodeConst120.xz - object.nodeUniform53 );
		let nodeConst131 = ( ( nodeVar298 / float3( max( length( nodeVar298 ), 0.000001 ) ) ) - object.nodeUniform55 );
		nodeVar304 = lerp( float2( nodeVar299.y, lerp( lerp( nodeVar300.y, nodeVar301.y, nodeVar295.x ), lerp( nodeVar302.y, nodeVar303.y, nodeVar295.x ), nodeVar295.y ) ), float2( 1.0, 1.0 ), max( smoothstep( 0.42, 0.5, max( nodeConst129.x, nodeConst129.y ) ), max( clamp( ( ( dot( nodeConst130, nodeConst130 ) * object.nodeUniform54.x ) + object.nodeUniform54.y ), 0.0, 1.0 ), clamp( ( ( dot( nodeConst131, nodeConst131 ) * object.nodeUniform54.z ) + object.nodeUniform54.w ), 0.0, 1.0 ) ) ) );
		nodeVar305 = ( ( nodeVar227 + nodeVar287 ) * 0.5 );
		nodeVar306 = ( max( nodeVar305, 0.0 ) / 1000.0 );
		nodeVar307 = float3( 0.0, 0.0, 0.0 );
		nodeVar308 = ( max( nodeVar306, 0.002 ) + 6360.0 );
		nodeVar309 = atmoMuTexel( max( lerp( nodeConst0.y, 0.5, object.nodeUniform42 ), ( ( - sqrt( max( ( 1.0 - ( 40449600.0 / ( nodeVar308 * nodeVar308 ) ) ), 0.0 ) ) ) + 0.000001 ) ), nodeVar308, 128.0 );
		nodeVar310 = atmoBsplineTaps( nodeVar309.x );
		nodeVar311 = ( clamp( nodeVar310.x, nodeVar309.y, nodeVar309.z ) / 128.0 );
		nodeVar312 = ( clamp( nodeVar310.y, nodeVar309.y, nodeVar309.z ) / 128.0 );
		nodeVar313 = atmoBsplineTaps( ( ( sqrt( clamp( ( ( nodeVar306 - 0.002 ) / ( object.nodeUniform56 - 0.002 ) ), 0.0, 1.0 ) ) * 15.0 ) + 0.5 ) );
		nodeVar314 = ( ( clamp( nodeVar313.x, 0.5, 15.5 ) + 0.0 ) / 32.0 );
		nodeVar315 = ( ( clamp( nodeVar313.y, 0.5, 15.5 ) + 0.0 ) / 32.0 );
		let nodeConst132 = float2( nodeVar312, nodeVar315 );
		nodeVar316 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst132, 0.0 );
		let nodeConst133 = float2( nodeVar311, nodeVar315 );
		nodeVar317 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst133, 0.0 );
		let nodeConst134 = float2( nodeVar312, nodeVar314 );
		nodeVar318 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst134, 0.0 );
		let nodeConst135 = float2( nodeVar311, nodeVar314 );
		nodeVar319 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst135, 0.0 );
		nodeVar320 = lerp( lerp( nodeVar316, nodeVar317, nodeVar310.z ), lerp( nodeVar318, nodeVar319, nodeVar310.z ), nodeVar313.z );
		let nodeConst136 = float2( nodeVar312, nodeVar315 );
		nodeVar321 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst136, 0.0 ).xy;
		let nodeConst137 = float2( nodeVar311, nodeVar315 );
		nodeVar322 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst137, 0.0 ).xy;
		let nodeConst138 = float2( nodeVar312, nodeVar314 );
		nodeVar323 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst138, 0.0 ).xy;
		let nodeConst139 = float2( nodeVar311, nodeVar314 );
		nodeVar324 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst139, 0.0 ).xy;
		nodeVar325 = lerp( lerp( nodeVar321, nodeVar322, nodeVar310.z ), lerp( nodeVar323, nodeVar324, nodeVar310.z ), nodeVar313.z );
		nodeVar326 = ( nodeVar320.xyz * float3( nodeVar208 ) );
		let nodeConst140 = clamp( ( nodeVar304.x + ( object.nodeUniform62.x * ( nodeVar304.x - nodeVar304.y ) ) ), 0.0, 1.0 );
		let nodeConst141 = ( nodeConst120.xz - object.nodeUniform53 );
		let nodeConst142 = ( clamp( ( ( ( nodeConst120.y + ( dot( nodeConst141, nodeConst141 ) / 12720000.0 ) ) - object.nodeUniform63 ) / object.nodeUniform64 ), 0.0, 1.0 ) * ( 1.0 - nodeConst140 ) );
		let nodeConst143 = max( max( object.nodeUniform62.y, ( ( nodeConst140 + nodeConst142 ) - ( ( nodeConst142 * object.nodeUniform62.z ) * clamp( dot( nodeConst0, object.nodeUniform65 ), 0.0, 1.0 ) ) ) ), nodeVar228 );
		let nodeConst144 = ( float3( nodeVar320.w, nodeVar325.x, nodeVar325.y ) * float3( nodeVar207 ) );
		nodeVar307 = ( nodeVar307 + ( ( ( ( lerp( nodeVar326, float3( dot( nodeVar326, float3( 0.2126, 0.7152, 0.0722 ) ) ), object.nodeUniform59 ) * ( ( ( ( object.nodeUniform60 * float3( 1.0 ) ) * float3( nodeVar205 ) ) * float3( nodeVar206 ) ) + ( object.nodeUniform61 * float3( nodeConst143 ) ) ) ) * float3( nodeVar204 ) ) * float3( object.nodeUniform66.x ) ) + ( ( ( lerp( nodeConst144, float3( dot( nodeConst144, float3( 0.2126, 0.7152, 0.0722 ) ) ), object.nodeUniform59 ) * object.nodeUniform67 ) * float3( nodeConst143 ) ) * float3( object.nodeUniform66.y ) ) ) );
		nodeVar327 = ( max( nodeVar306, 0.002 ) + 6360.0 );
		nodeVar328 = atmoMuTexel( max( object.nodeUniform6.y, ( ( - sqrt( max( ( 1.0 - ( 40449600.0 / ( nodeVar327 * nodeVar327 ) ) ), 0.0 ) ) ) + 0.000001 ) ), nodeVar327, 128.0 );
		nodeVar329 = atmoBsplineTaps( nodeVar328.x );
		nodeVar330 = ( clamp( nodeVar329.x, nodeVar328.y, nodeVar328.z ) / 128.0 );
		nodeVar331 = ( clamp( nodeVar329.y, nodeVar328.y, nodeVar328.z ) / 128.0 );
		nodeVar332 = atmoBsplineTaps( ( ( sqrt( clamp( ( ( nodeVar306 - 0.002 ) / ( object.nodeUniform56 - 0.002 ) ), 0.0, 1.0 ) ) * 15.0 ) + 0.5 ) );
		nodeVar333 = ( ( clamp( nodeVar332.x, 0.5, 15.5 ) + 16.0 ) / 32.0 );
		nodeVar334 = ( ( clamp( nodeVar332.y, 0.5, 15.5 ) + 16.0 ) / 32.0 );
		let nodeConst145 = float2( nodeVar331, nodeVar334 );
		nodeVar335 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst145, 0.0 );
		let nodeConst146 = float2( nodeVar330, nodeVar334 );
		nodeVar336 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst146, 0.0 );
		let nodeConst147 = float2( nodeVar331, nodeVar333 );
		nodeVar337 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst147, 0.0 );
		let nodeConst148 = float2( nodeVar330, nodeVar333 );
		nodeVar338 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst148, 0.0 );
		nodeVar339 = lerp( lerp( nodeVar335, nodeVar336, nodeVar329.z ), lerp( nodeVar337, nodeVar338, nodeVar329.z ), nodeVar332.z );
		let nodeConst149 = float2( nodeVar331, nodeVar334 );
		nodeVar340 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst149, 0.0 ).xy;
		let nodeConst150 = float2( nodeVar330, nodeVar334 );
		nodeVar341 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst150, 0.0 ).xy;
		let nodeConst151 = float2( nodeVar331, nodeVar333 );
		nodeVar342 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst151, 0.0 ).xy;
		let nodeConst152 = float2( nodeVar330, nodeVar333 );
		nodeVar343 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst152, 0.0 ).xy;
		nodeVar344 = lerp( lerp( nodeVar340, nodeVar341, nodeVar329.z ), lerp( nodeVar342, nodeVar343, nodeVar329.z ), nodeVar332.z );
		nodeVar345 = ( ( nodeVar339.xyz * float3( object.nodeUniform14 ) ) * float3( nodeVar217 ) );
		let nodeConst153 = ( ( float3( nodeVar339.w, nodeVar344.x, nodeVar344.y ) * float3( object.nodeUniform15 ) ) * float3( nodeVar216 ) );
		nodeVar307 = ( nodeVar307 + ( ( ( ( lerp( nodeVar345, float3( dot( nodeVar345, float3( 0.2126, 0.7152, 0.0722 ) ) ), object.nodeUniform59 ) * ( ( ( ( object.nodeUniform68 * float3( 1.0 ) ) * float3( 1.0 ) ) * float3( nodeVar215 ) ) + ( object.nodeUniform69 * float3( nodeConst143 ) ) ) ) * float3( nodeVar214 ) ) * float3( object.nodeUniform66.x ) ) + ( ( ( lerp( nodeConst153, float3( dot( nodeConst153, float3( 0.2126, 0.7152, 0.0722 ) ) ), object.nodeUniform59 ) * object.nodeUniform70 ) * float3( nodeConst143 ) ) * float3( object.nodeUniform66.y ) ) ) );
		nodeVar346 = 0.0;
		let nodeConst154 = ( nodeVar326 * object.nodeUniform60 );
		nodeVar223 = ( nodeVar223 + ( lerp( ( ( nodeVar307 * float3( ( object.nodeUniform40.z * object.nodeUniform40.x ) ) ) + ( ( lerp( nodeVar218, ( lerp( ( nodeConst154 / float3( max( dot( nodeConst154, float3( 0.2126, 0.7152, 0.0722 ) ), 1e-12 ) ) ), float3( 1.0, 1.0, 1.0 ), object.nodeUniform71 ) * float3( dot( nodeVar218, float3( 0.2126, 0.7152, 0.0722 ) ) ) ), object.nodeUniform46 ) * float3( 1.0 ) ) * float3( object.nodeUniform40.x ) ) ), ( ( ( object.nodeUniform67 * object.engineFogSun * float3( ( nodeConst143 * hazeDropletPhase( nodeVar219, max( ( ( ( ( object.nodeUniform43.y * max( ( nodeVar221 - float3( 0.0, nodeVar305, 0.0 ).y ), 1.0 ) ) * hazeMeanExtinction( float3( 0.0, nodeVar305, 0.0 ).y, nodeVar221, float3( 0.0, 1000.0, 1000000000.0 ), object.nodeUniform45 ) ) / nodeVar220 ) + ( object.nodeUniform43.y * nodeVar346 ) ), 0.0 ), object.nodeUniform72, object.nodeUniform73 ) ) ) ) + ( nodeVar222 * float3( 1.0 ) ) ) * float3( object.nodeUniform40.x ) ), ( object.nodeUniform74 * clamp( ( hazeMeanExtinction( nodeVar227, nodeVar287, float3( 0.0, 1000.0, 1000000000.0 ), object.nodeUniform45 ) / max( hazeMeanExtinction( nodeVar227, nodeVar287, object.nodeUniform44, object.nodeUniform45 ), 1e-30 ) ), 0.0, 1.0 ) ) ) * ( nodeVar290 - nodeVar225 ) ) );
		nodeVar225 = nodeVar290;
		nodeVar226 = nodeVar286;
		nodeVar227 = nodeVar287;

	}

	nodeVar347 = ( object.nodeUniform43 * float3( ( nodeVar193 * hazeMeanExtinction( 0.0, ( 0.0 + ( nodeConst0.y * nodeVar193 ) ), object.nodeUniform44, object.nodeUniform45 ) ) ) );
	nodeVar348 = bandToDisplay( ( nodeVar347 * float3( hazeExpShare( nodeVar347.x ), hazeExpShare( nodeVar347.y ), hazeExpShare( nodeVar347.z ) ) ), object.nodeUniform75 );
	let nodeConst155 = ( object.nodeUniform77.x > 0.5 );

	if (( ( nodeVar66.y > 1e-20 ) )) {

		nodeVar350 = ( nodeVar64 / max( nodeVar66, float3( 1e-20, 1e-20, 1e-20 ) ) );

	} else {

		nodeVar350 = nodeVar126;

	}


	nodeVar349 = djk_select( float3( 0.0, 0.0, 0.0 ), ( nodeVar350 * nodeVar189 ), bool3( nodeConst155 ) );


	nodeVar351 = djk_select( float3( 1.0, 1.0, 1.0 ), ( float3( 1.0, 1.0, 1.0 ) - nodeVar189 ), bool3( nodeConst155 ) );

	let nodeConst156 = ( object.nodeUniform77.x > 0.5 );

	if (( ( nodeVar225.y > 1e-20 ) )) {

		nodeVar353 = ( nodeVar223 / max( nodeVar225, float3( 1e-20, 1e-20, 1e-20 ) ) );

	} else {

		nodeVar353 = nodeVar285;

	}


	nodeVar352 = djk_select( float3( 0.0, 0.0, 0.0 ), ( nodeVar353 * nodeVar348 ), bool3( nodeConst156 ) );


	nodeVar354 = djk_select( float3( 1.0, 1.0, 1.0 ), ( float3( 1.0, 1.0, 1.0 ) - nodeVar348 ), bool3( nodeConst156 ) );


	

	output.color = float4( min( ( skySeaPanorama( nodeVar0, lendLand( ( lerp( nodeVar31, ( ( ( ( nodeVar349 + ( nodeVar351 * nodeVar26 ) ) * float3( nodeVar3.w ) ) + ( nodeVar352 * float3( ( 1.0 - nodeVar3.w ) ) ) ) + ( nodeVar354 * nodeVar30 ) ), max( object.nodeUniform78, step( 0.0, nodeVar0.y ) ) ) * float3( object.nodeUniform20 ) ), object.nodeUniform79, object.nodeUniform80 ), ( ( object.nodeUniform81 * float3( min( ( ( dot( nodeVar27.xyz, float3( 0.2126, 0.7152, 0.0722 ) ) + object.nodeUniform82 ) / object.nodeUniform83 ), 1.0 ) ) ) + object.nodeUniform84 ) ) * float3( object.nodeUniform85 ) ), float3( 32768.0, 32768.0, 32768.0 ) ), lerp( nodeVar3.w, nodeVar0.y, object.nodeUniform86 ) );

	return output;
}
