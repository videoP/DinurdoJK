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
    float nodeUniform72;
    float nodeUniform73;
    float4 nodeUniform74;
    float nodeUniform75;
    float4 nodeUniform76;
    float nodeUniform77;
    float3 nodeUniform78;
    float nodeUniform79;
    float nodeUniform80;
    float3 nodeUniform81;
    float nodeUniform82;
    float nodeUniform83;
    float4x4 nodeUniform86;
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

static float3 nodeVar60 = (float3)0;

static float3 nodeVar61 = (float3)0;

static float3 nodeVar62 = (float3)0;

static float nodeVar63 = (float)0;

static float nodeVar64 = (float)0;

static float nodeVar65 = (float)0;

static float2 nodeVar66 = (float2)0;

static float2 nodeVar67 = (float2)0;

static float2 nodeVar68 = (float2)0;

static float2 nodeVar69 = (float2)0;

static float2 nodeVar70 = (float2)0;

static float2 nodeVar71 = (float2)0;

static float2 nodeVar72 = (float2)0;

static float3 nodeVar73 = (float3)0;

static float4 nodeVar74 = (float4)0;

static float4 nodeVar75 = (float4)0;

static float4 nodeVar76 = (float4)0;

static float4 nodeVar77 = (float4)0;

static float4 nodeVar78 = (float4)0;

static float2 nodeVar79 = (float2)0;

static float nodeVar80 = (float)0;

static float nodeVar81 = (float)0;

static float3 nodeVar82 = (float3)0;

static float nodeVar83 = (float)0;

static float3 nodeVar84 = (float3)0;

static float3 nodeVar85 = (float3)0;

static float nodeVar86 = (float)0;

static float nodeVar87 = (float)0;

static float3 nodeVar88 = (float3)0;

static float nodeVar89 = (float)0;

static float nodeVar90 = (float)0;

static float4 nodeVar91 = (float4)0;

static float4 nodeVar92 = (float4)0;

static float4 nodeVar93 = (float4)0;

static float4 nodeVar94 = (float4)0;

static float4 nodeVar95 = (float4)0;

static float2 nodeVar96 = (float2)0;

static float2 nodeVar97 = (float2)0;

static float2 nodeVar98 = (float2)0;

static float2 nodeVar99 = (float2)0;

static float2 nodeVar100 = (float2)0;

static float3 nodeVar101 = (float3)0;

static float nodeVar102 = (float)0;

static float3 nodeVar103 = (float3)0;

static float3 nodeVar104 = (float3)0;

static float nodeVar105 = (float)0;

static float nodeVar106 = (float)0;

static float3 nodeVar107 = (float3)0;

static float nodeVar108 = (float)0;

static float nodeVar109 = (float)0;

static float4 nodeVar110 = (float4)0;

static float4 nodeVar111 = (float4)0;

static float4 nodeVar112 = (float4)0;

static float4 nodeVar113 = (float4)0;

static float4 nodeVar114 = (float4)0;

static float2 nodeVar115 = (float2)0;

static float2 nodeVar116 = (float2)0;

static float2 nodeVar117 = (float2)0;

static float2 nodeVar118 = (float2)0;

static float2 nodeVar119 = (float2)0;

static float3 nodeVar120 = (float3)0;

static float3 nodeVar121 = (float3)0;

static float nodeVar122 = (float)0;

static float nodeVar123 = (float)0;

static float3 nodeVar124 = (float3)0;

static float3 nodeVar125 = (float3)0;

static float3 nodeVar126 = (float3)0;

static float2 nodeVar127 = (float2)0;

static float2 nodeVar128 = (float2)0;

static float2 nodeVar129 = (float2)0;

static float2 nodeVar130 = (float2)0;

static float2 nodeVar131 = (float2)0;

static float2 nodeVar132 = (float2)0;

static float2 nodeVar133 = (float2)0;

static float3 nodeVar134 = (float3)0;

static float4 nodeVar135 = (float4)0;

static float4 nodeVar136 = (float4)0;

static float4 nodeVar137 = (float4)0;

static float4 nodeVar138 = (float4)0;

static float4 nodeVar139 = (float4)0;

static float2 nodeVar140 = (float2)0;

static float nodeVar141 = (float)0;

static float nodeVar142 = (float)0;

static float3 nodeVar143 = (float3)0;

static float nodeVar144 = (float)0;

static float3 nodeVar145 = (float3)0;

static float3 nodeVar146 = (float3)0;

static float nodeVar147 = (float)0;

static float nodeVar148 = (float)0;

static float3 nodeVar149 = (float3)0;

static float nodeVar150 = (float)0;

static float nodeVar151 = (float)0;

static float4 nodeVar152 = (float4)0;

static float4 nodeVar153 = (float4)0;

static float4 nodeVar154 = (float4)0;

static float4 nodeVar155 = (float4)0;

static float4 nodeVar156 = (float4)0;

static float2 nodeVar157 = (float2)0;

static float2 nodeVar158 = (float2)0;

static float2 nodeVar159 = (float2)0;

static float2 nodeVar160 = (float2)0;

static float2 nodeVar161 = (float2)0;

static float3 nodeVar162 = (float3)0;

static float nodeVar163 = (float)0;

static float3 nodeVar164 = (float3)0;

static float3 nodeVar165 = (float3)0;

static float nodeVar166 = (float)0;

static float nodeVar167 = (float)0;

static float3 nodeVar168 = (float3)0;

static float nodeVar169 = (float)0;

static float nodeVar170 = (float)0;

static float4 nodeVar171 = (float4)0;

static float4 nodeVar172 = (float4)0;

static float4 nodeVar173 = (float4)0;

static float4 nodeVar174 = (float4)0;

static float4 nodeVar175 = (float4)0;

static float2 nodeVar176 = (float2)0;

static float2 nodeVar177 = (float2)0;

static float2 nodeVar178 = (float2)0;

static float2 nodeVar179 = (float2)0;

static float2 nodeVar180 = (float2)0;

static float3 nodeVar181 = (float3)0;

static float3 nodeVar182 = (float3)0;

static float3 nodeVar183 = (float3)0;

static float nodeVar184 = (float)0;

static float nodeVar185 = (float)0;

static float nodeVar186 = (float)0;

static float nodeVar187 = (float)0;

static float nodeVar188 = (float)0;

static float nodeVar189 = (float)0;

static float nodeVar190 = (float)0;

static float nodeVar191 = (float)0;

static float nodeVar192 = (float)0;

static float nodeVar193 = (float)0;

static float2 nodeVar194 = (float2)0;

static float2 nodeVar195 = (float2)0;

static float3 nodeVar196 = (float3)0;

static float3 nodeVar197 = (float3)0;

static float nodeVar198 = (float)0;

static float nodeVar199 = (float)0;

static float nodeVar200 = (float)0;

static float nodeVar201 = (float)0;

static float nodeVar202 = (float)0;

static float nodeVar203 = (float)0;

static float2 nodeVar204 = (float2)0;

static float2 nodeVar205 = (float2)0;

static float3 nodeVar206 = (float3)0;

static float3 nodeVar207 = (float3)0;

static float nodeVar208 = (float)0;

static float nodeVar209 = (float)0;

static float nodeVar210 = (float)0;

static float nodeVar211 = (float)0;

static float3 nodeVar212 = (float3)0;

static float3 nodeVar213 = (float3)0;

static float3 nodeVar214 = (float3)0;

static float3 nodeVar215 = (float3)0;

static float nodeVar216 = (float)0;

static float nodeVar217 = (float)0;

static float nodeVar218 = (float)0;

static float2 nodeVar219 = (float2)0;

static float2 nodeVar220 = (float2)0;

static float2 nodeVar221 = (float2)0;

static float2 nodeVar222 = (float2)0;

static float2 nodeVar223 = (float2)0;

static float2 nodeVar224 = (float2)0;

static float2 nodeVar225 = (float2)0;

static float3 nodeVar226 = (float3)0;

static float4 nodeVar227 = (float4)0;

static float4 nodeVar228 = (float4)0;

static float4 nodeVar229 = (float4)0;

static float4 nodeVar230 = (float4)0;

static float4 nodeVar231 = (float4)0;

static float2 nodeVar232 = (float2)0;

static float nodeVar233 = (float)0;

static float nodeVar234 = (float)0;

static float3 nodeVar235 = (float3)0;

static float nodeVar236 = (float)0;

static float3 nodeVar237 = (float3)0;

static float3 nodeVar238 = (float3)0;

static float nodeVar239 = (float)0;

static float nodeVar240 = (float)0;

static float3 nodeVar241 = (float3)0;

static float nodeVar242 = (float)0;

static float nodeVar243 = (float)0;

static float4 nodeVar244 = (float4)0;

static float4 nodeVar245 = (float4)0;

static float4 nodeVar246 = (float4)0;

static float4 nodeVar247 = (float4)0;

static float4 nodeVar248 = (float4)0;

static float2 nodeVar249 = (float2)0;

static float2 nodeVar250 = (float2)0;

static float2 nodeVar251 = (float2)0;

static float2 nodeVar252 = (float2)0;

static float2 nodeVar253 = (float2)0;

static float3 nodeVar254 = (float3)0;

static float nodeVar255 = (float)0;

static float3 nodeVar256 = (float3)0;

static float3 nodeVar257 = (float3)0;

static float nodeVar258 = (float)0;

static float nodeVar259 = (float)0;

static float3 nodeVar260 = (float3)0;

static float nodeVar261 = (float)0;

static float nodeVar262 = (float)0;

static float4 nodeVar263 = (float4)0;

static float4 nodeVar264 = (float4)0;

static float4 nodeVar265 = (float4)0;

static float4 nodeVar266 = (float4)0;

static float4 nodeVar267 = (float4)0;

static float2 nodeVar268 = (float2)0;

static float2 nodeVar269 = (float2)0;

static float2 nodeVar270 = (float2)0;

static float2 nodeVar271 = (float2)0;

static float2 nodeVar272 = (float2)0;

static float3 nodeVar273 = (float3)0;

static float3 nodeVar274 = (float3)0;

static float nodeVar275 = (float)0;

static float nodeVar276 = (float)0;

static float3 nodeVar277 = (float3)0;

static float3 nodeVar278 = (float3)0;

static float3 nodeVar279 = (float3)0;

static float2 nodeVar280 = (float2)0;

static float2 nodeVar281 = (float2)0;

static float2 nodeVar282 = (float2)0;

static float2 nodeVar283 = (float2)0;

static float2 nodeVar284 = (float2)0;

static float2 nodeVar285 = (float2)0;

static float2 nodeVar286 = (float2)0;

static float3 nodeVar287 = (float3)0;

static float4 nodeVar288 = (float4)0;

static float4 nodeVar289 = (float4)0;

static float4 nodeVar290 = (float4)0;

static float4 nodeVar291 = (float4)0;

static float4 nodeVar292 = (float4)0;

static float2 nodeVar293 = (float2)0;

static float nodeVar294 = (float)0;

static float nodeVar295 = (float)0;

static float3 nodeVar296 = (float3)0;

static float nodeVar297 = (float)0;

static float3 nodeVar298 = (float3)0;

static float3 nodeVar299 = (float3)0;

static float nodeVar300 = (float)0;

static float nodeVar301 = (float)0;

static float3 nodeVar302 = (float3)0;

static float nodeVar303 = (float)0;

static float nodeVar304 = (float)0;

static float4 nodeVar305 = (float4)0;

static float4 nodeVar306 = (float4)0;

static float4 nodeVar307 = (float4)0;

static float4 nodeVar308 = (float4)0;

static float4 nodeVar309 = (float4)0;

static float2 nodeVar310 = (float2)0;

static float2 nodeVar311 = (float2)0;

static float2 nodeVar312 = (float2)0;

static float2 nodeVar313 = (float2)0;

static float2 nodeVar314 = (float2)0;

static float3 nodeVar315 = (float3)0;

static float nodeVar316 = (float)0;

static float3 nodeVar317 = (float3)0;

static float3 nodeVar318 = (float3)0;

static float nodeVar319 = (float)0;

static float nodeVar320 = (float)0;

static float3 nodeVar321 = (float3)0;

static float nodeVar322 = (float)0;

static float nodeVar323 = (float)0;

static float4 nodeVar324 = (float4)0;

static float4 nodeVar325 = (float4)0;

static float4 nodeVar326 = (float4)0;

static float4 nodeVar327 = (float4)0;

static float4 nodeVar328 = (float4)0;

static float2 nodeVar329 = (float2)0;

static float2 nodeVar330 = (float2)0;

static float2 nodeVar331 = (float2)0;

static float2 nodeVar332 = (float2)0;

static float2 nodeVar333 = (float2)0;

static float3 nodeVar334 = (float3)0;

static float3 nodeVar335 = (float3)0;

static float3 nodeVar336 = (float3)0;

static float3 nodeVar337 = (float3)0;

static float3 nodeVar338 = (float3)0;

static float3 nodeVar339 = (float3)0;

static float3 nodeVar340 = (float3)0;

static float3 nodeVar341 = (float3)0;

static float3 nodeVar342 = (float3)0;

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
	nodeVar60 = float3( 0.0, 0.0, 0.0 );
	nodeVar61 = float3( 0.0, 0.0, 0.0 );
	nodeVar62 = float3( 0.0, 0.0, 0.0 );
	nodeVar63 = min( object.nodeUniform48.x, nodeVar35 );
	nodeVar64 = ( 0.0 + ( nodeConst0.y * nodeVar63 ) );
	nodeVar65 = ( object.nodeUniform49 * object.nodeUniform50 );
	let nodeConst11 = ( float3( 0.0, 0.0, 0.0 ) + ( nodeConst0 * float3( ( nodeVar63 * 0.5 ) ) ) );
	nodeVar66 = ( ( ( nodeConst11.xz - ( object.nodeUniform39.xz * float2( ( nodeConst11.y / max( object.nodeUniform39.y, 0.08 ) ) ) ) ) / float2( 12000.0 ) ) + float2( 0.5 ) );
	nodeVar67 = ( ( nodeVar66 * float2( 256.0 ) ) - float2( 0.5 ) );
	nodeVar68 = floor( nodeVar67 );
	nodeVar69 = ( nodeVar67 - nodeVar68 );
	let nodeConst12 = ( nodeVar69 * nodeVar69 );
	let nodeConst13 = ( nodeConst12 * nodeVar69 );
	let nodeConst14 = ( ( ( ( nodeConst13 * float2( 3.0 ) ) - ( nodeConst12 * float2( 6.0 ) ) ) + float2( 4.0 ) ) / float2( 6.0 ) );
	nodeVar70 = ( ( ( ( ( ( - nodeConst13 ) + ( nodeConst12 * float2( 3.0 ) ) ) - ( nodeVar69 * float2( 3.0 ) ) ) + float2( 1.0 ) ) / float2( 6.0 ) ) + nodeConst14 );
	nodeVar71 = ( ( ( nodeVar68 - float2( 0.5 ) ) + ( nodeConst14 / nodeVar70 ) ) / float2( 256.0 ) );
	let nodeConst15 = ( nodeConst13 / float2( 6.0 ) );
	nodeVar72 = ( ( ( nodeVar68 + float2( 1.5 ) ) + ( nodeConst15 / ( ( ( ( ( ( nodeConst13 * float2( -3.0 ) ) + ( nodeConst12 * float2( 3.0 ) ) ) + ( nodeVar69 * float2( 3.0 ) ) ) + float2( 1.0 ) ) / float2( 6.0 ) ) + nodeConst15 ) ) ) / float2( 256.0 ) );
	nodeVar73 = ( nodeConst11 - object.nodeUniform51 );
	nodeVar74 = textureSampleLevel( nodeUniform52, nodeUniform52_sampler, nodeVar66, 0.0 );
	let nodeConst16 = float2( nodeVar72.x, nodeVar72.y );
	nodeVar75 = textureSampleLevel( nodeUniform52, nodeUniform52_sampler, nodeConst16, 0.0 );
	let nodeConst17 = float2( nodeVar71.x, nodeVar72.y );
	nodeVar76 = textureSampleLevel( nodeUniform52, nodeUniform52_sampler, nodeConst17, 0.0 );
	let nodeConst18 = float2( nodeVar72.x, nodeVar71.y );
	nodeVar77 = textureSampleLevel( nodeUniform52, nodeUniform52_sampler, nodeConst18, 0.0 );
	let nodeConst19 = float2( nodeVar71.x, nodeVar71.y );
	nodeVar78 = textureSampleLevel( nodeUniform52, nodeUniform52_sampler, nodeConst19, 0.0 );
	let nodeConst20 = abs( ( nodeVar66 - float2( 0.5 ) ) );
	let nodeConst21 = ( nodeConst11.xz - object.nodeUniform53 );
	let nodeConst22 = ( ( nodeVar73 / float3( max( length( nodeVar73 ), 0.000001 ) ) ) - object.nodeUniform55 );
	nodeVar79 = lerp( float2( nodeVar74.y, lerp( lerp( nodeVar75.y, nodeVar76.y, nodeVar70.x ), lerp( nodeVar77.y, nodeVar78.y, nodeVar70.x ), nodeVar70.y ) ), float2( 1.0, 1.0 ), max( smoothstep( 0.42, 0.5, max( nodeConst20.x, nodeConst20.y ) ), max( clamp( ( ( dot( nodeConst21, nodeConst21 ) * object.nodeUniform54.x ) + object.nodeUniform54.y ), 0.0, 1.0 ), clamp( ( ( dot( nodeConst22, nodeConst22 ) * object.nodeUniform54.z ) + object.nodeUniform54.w ), 0.0, 1.0 ) ) ) );
	nodeVar80 = ( ( 0.0 + nodeVar64 ) * 0.5 );
	nodeVar81 = ( max( nodeVar80, 0.0 ) / 1000.0 );
	nodeVar82 = float3( 0.0, 0.0, 0.0 );
	nodeVar83 = ( max( nodeVar81, 0.002 ) + 6360.0 );
	nodeVar84 = atmoMuTexel( max( lerp( nodeConst0.y, 0.5, object.nodeUniform42 ), ( ( - sqrt( max( ( 1.0 - ( 40449600.0 / ( nodeVar83 * nodeVar83 ) ) ), 0.0 ) ) ) + 0.000001 ) ), nodeVar83, 128.0 );
	nodeVar85 = atmoBsplineTaps( nodeVar84.x );
	nodeVar86 = ( clamp( nodeVar85.x, nodeVar84.y, nodeVar84.z ) / 128.0 );
	nodeVar87 = ( clamp( nodeVar85.y, nodeVar84.y, nodeVar84.z ) / 128.0 );
	nodeVar88 = atmoBsplineTaps( ( ( sqrt( clamp( ( ( nodeVar81 - 0.002 ) / ( object.nodeUniform56 - 0.002 ) ), 0.0, 1.0 ) ) * 15.0 ) + 0.5 ) );
	nodeVar89 = ( ( clamp( nodeVar88.x, 0.5, 15.5 ) + 0.0 ) / 32.0 );
	nodeVar90 = ( ( clamp( nodeVar88.y, 0.5, 15.5 ) + 0.0 ) / 32.0 );
	let nodeConst23 = float2( nodeVar87, nodeVar90 );
	nodeVar91 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst23, 0.0 );
	let nodeConst24 = float2( nodeVar86, nodeVar90 );
	nodeVar92 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst24, 0.0 );
	let nodeConst25 = float2( nodeVar87, nodeVar89 );
	nodeVar93 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst25, 0.0 );
	let nodeConst26 = float2( nodeVar86, nodeVar89 );
	nodeVar94 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst26, 0.0 );
	nodeVar95 = lerp( lerp( nodeVar91, nodeVar92, nodeVar85.z ), lerp( nodeVar93, nodeVar94, nodeVar85.z ), nodeVar88.z );
	let nodeConst27 = float2( nodeVar87, nodeVar90 );
	nodeVar96 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst27, 0.0 ).xy;
	let nodeConst28 = float2( nodeVar86, nodeVar90 );
	nodeVar97 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst28, 0.0 ).xy;
	let nodeConst29 = float2( nodeVar87, nodeVar89 );
	nodeVar98 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst29, 0.0 ).xy;
	let nodeConst30 = float2( nodeVar86, nodeVar89 );
	nodeVar99 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst30, 0.0 ).xy;
	nodeVar100 = lerp( lerp( nodeVar96, nodeVar97, nodeVar85.z ), lerp( nodeVar98, nodeVar99, nodeVar85.z ), nodeVar88.z );
	nodeVar101 = ( nodeVar95.xyz * float3( nodeVar49 ) );
	let nodeConst31 = clamp( ( nodeVar79.x + ( object.nodeUniform62.x * ( nodeVar79.x - nodeVar79.y ) ) ), 0.0, 1.0 );
	let nodeConst32 = ( nodeConst11.xz - object.nodeUniform53 );
	let nodeConst33 = ( clamp( ( ( ( nodeConst11.y + ( dot( nodeConst32, nodeConst32 ) / 12720000.0 ) ) - object.nodeUniform63 ) / object.nodeUniform64 ), 0.0, 1.0 ) * ( 1.0 - nodeConst31 ) );
	let nodeConst34 = max( max( object.nodeUniform62.y, ( ( nodeConst31 + nodeConst33 ) - ( ( nodeConst33 * object.nodeUniform62.z ) * clamp( dot( nodeConst0, object.nodeUniform65 ), 0.0, 1.0 ) ) ) ), nodeVar65 );
	let nodeConst35 = ( float3( nodeVar95.w, nodeVar100.x, nodeVar100.y ) * float3( nodeVar48 ) );
	nodeVar82 = ( nodeVar82 + ( ( ( ( lerp( nodeVar101, float3( dot( nodeVar101, float3( 0.2126, 0.7152, 0.0722 ) ) ), object.nodeUniform59 ) * ( ( ( ( object.nodeUniform60 * float3( 1.0 ) ) * float3( nodeVar46 ) ) * float3( nodeVar47 ) ) + ( object.nodeUniform61 * float3( nodeConst34 ) ) ) ) * float3( nodeVar45 ) ) * float3( object.nodeUniform66.x ) ) + ( ( ( lerp( nodeConst35, float3( dot( nodeConst35, float3( 0.2126, 0.7152, 0.0722 ) ) ), object.nodeUniform59 ) * object.nodeUniform67 ) * float3( nodeConst34 ) ) * float3( object.nodeUniform66.y ) ) ) );
	nodeVar102 = ( max( nodeVar81, 0.002 ) + 6360.0 );
	nodeVar103 = atmoMuTexel( max( object.nodeUniform6.y, ( ( - sqrt( max( ( 1.0 - ( 40449600.0 / ( nodeVar102 * nodeVar102 ) ) ), 0.0 ) ) ) + 0.000001 ) ), nodeVar102, 128.0 );
	nodeVar104 = atmoBsplineTaps( nodeVar103.x );
	nodeVar105 = ( clamp( nodeVar104.x, nodeVar103.y, nodeVar103.z ) / 128.0 );
	nodeVar106 = ( clamp( nodeVar104.y, nodeVar103.y, nodeVar103.z ) / 128.0 );
	nodeVar107 = atmoBsplineTaps( ( ( sqrt( clamp( ( ( nodeVar81 - 0.002 ) / ( object.nodeUniform56 - 0.002 ) ), 0.0, 1.0 ) ) * 15.0 ) + 0.5 ) );
	nodeVar108 = ( ( clamp( nodeVar107.x, 0.5, 15.5 ) + 16.0 ) / 32.0 );
	nodeVar109 = ( ( clamp( nodeVar107.y, 0.5, 15.5 ) + 16.0 ) / 32.0 );
	let nodeConst36 = float2( nodeVar106, nodeVar109 );
	nodeVar110 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst36, 0.0 );
	let nodeConst37 = float2( nodeVar105, nodeVar109 );
	nodeVar111 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst37, 0.0 );
	let nodeConst38 = float2( nodeVar106, nodeVar108 );
	nodeVar112 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst38, 0.0 );
	let nodeConst39 = float2( nodeVar105, nodeVar108 );
	nodeVar113 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst39, 0.0 );
	nodeVar114 = lerp( lerp( nodeVar110, nodeVar111, nodeVar104.z ), lerp( nodeVar112, nodeVar113, nodeVar104.z ), nodeVar107.z );
	let nodeConst40 = float2( nodeVar106, nodeVar109 );
	nodeVar115 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst40, 0.0 ).xy;
	let nodeConst41 = float2( nodeVar105, nodeVar109 );
	nodeVar116 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst41, 0.0 ).xy;
	let nodeConst42 = float2( nodeVar106, nodeVar108 );
	nodeVar117 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst42, 0.0 ).xy;
	let nodeConst43 = float2( nodeVar105, nodeVar108 );
	nodeVar118 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst43, 0.0 ).xy;
	nodeVar119 = lerp( lerp( nodeVar115, nodeVar116, nodeVar104.z ), lerp( nodeVar117, nodeVar118, nodeVar104.z ), nodeVar107.z );
	nodeVar120 = ( ( nodeVar114.xyz * float3( object.nodeUniform14 ) ) * float3( nodeVar58 ) );
	let nodeConst44 = ( ( float3( nodeVar114.w, nodeVar119.x, nodeVar119.y ) * float3( object.nodeUniform15 ) ) * float3( nodeVar57 ) );
	nodeVar82 = ( nodeVar82 + ( ( ( ( lerp( nodeVar120, float3( dot( nodeVar120, float3( 0.2126, 0.7152, 0.0722 ) ) ), object.nodeUniform59 ) * ( ( ( ( object.nodeUniform68 * float3( 1.0 ) ) * float3( 1.0 ) ) * float3( nodeVar56 ) ) + ( object.nodeUniform69 * float3( nodeConst34 ) ) ) ) * float3( nodeVar55 ) ) * float3( object.nodeUniform66.x ) ) + ( ( ( lerp( nodeConst44, float3( dot( nodeConst44, float3( 0.2126, 0.7152, 0.0722 ) ) ), object.nodeUniform59 ) * object.nodeUniform70 ) * float3( nodeConst34 ) ) * float3( object.nodeUniform66.y ) ) ) );
	let nodeConst45 = ( nodeVar101 * object.nodeUniform60 );
	nodeVar121 = ( ( nodeVar82 * float3( ( object.nodeUniform40.z * object.nodeUniform40.x ) ) ) + ( ( lerp( nodeVar59, ( lerp( ( nodeConst45 / float3( max( dot( nodeConst45, float3( 0.2126, 0.7152, 0.0722 ) ), 1e-12 ) ) ), float3( 1.0, 1.0, 1.0 ), object.nodeUniform71 ) * float3( dot( nodeVar59, float3( 0.2126, 0.7152, 0.0722 ) ) ) ), object.nodeUniform46 ) * float3( 1.0 ) ) * float3( object.nodeUniform40.x ) ) );

	for ( int i = 0; i < 64; i ++ ) {

		nodeVar122 = min( ( object.nodeUniform48.x + ( ( object.nodeUniform48.y * ( exp2( ( ( ( float( i ) + 1.0 ) * 1.0 ) * object.nodeUniform48.w ) ) - 1.0 ) ) / ( object.nodeUniform48.z - 1.0 ) ) ), nodeVar35 );
		nodeVar123 = ( 0.0 + ( nodeConst0.y * nodeVar122 ) );
		nodeVar124 = ( object.nodeUniform43 * float3( ( ( nodeVar122 - nodeVar63 ) * hazeMeanExtinction( nodeVar64, nodeVar123, object.nodeUniform44, object.nodeUniform45 ) ) ) );
		nodeVar125 = ( ( float3( 1.0, 1.0, 1.0 ) - nodeVar61 ) * ( nodeVar124 * float3( hazeExpShare( nodeVar124.x ), hazeExpShare( nodeVar124.y ), hazeExpShare( nodeVar124.z ) ) ) );
		nodeVar61 = ( nodeVar61 + nodeVar125 );
		nodeVar126 = bandToDisplay( nodeVar61, object.nodeUniform72 );
		let nodeConst46 = ( float3( 0.0, 0.0, 0.0 ) + ( nodeConst0 * float3( ( ( nodeVar63 + nodeVar122 ) * 0.5 ) ) ) );
		nodeVar127 = ( ( ( nodeConst46.xz - ( object.nodeUniform39.xz * float2( ( nodeConst46.y / max( object.nodeUniform39.y, 0.08 ) ) ) ) ) / float2( 12000.0 ) ) + float2( 0.5 ) );
		nodeVar128 = ( ( nodeVar127 * float2( 256.0 ) ) - float2( 0.5 ) );
		nodeVar129 = floor( nodeVar128 );
		nodeVar130 = ( nodeVar128 - nodeVar129 );
		let nodeConst47 = ( nodeVar130 * nodeVar130 );
		let nodeConst48 = ( nodeConst47 * nodeVar130 );
		let nodeConst49 = ( ( ( ( nodeConst48 * float2( 3.0 ) ) - ( nodeConst47 * float2( 6.0 ) ) ) + float2( 4.0 ) ) / float2( 6.0 ) );
		nodeVar131 = ( ( ( ( ( ( - nodeConst48 ) + ( nodeConst47 * float2( 3.0 ) ) ) - ( nodeVar130 * float2( 3.0 ) ) ) + float2( 1.0 ) ) / float2( 6.0 ) ) + nodeConst49 );
		nodeVar132 = ( ( ( nodeVar129 - float2( 0.5 ) ) + ( nodeConst49 / nodeVar131 ) ) / float2( 256.0 ) );
		let nodeConst50 = ( nodeConst48 / float2( 6.0 ) );
		nodeVar133 = ( ( ( nodeVar129 + float2( 1.5 ) ) + ( nodeConst50 / ( ( ( ( ( ( nodeConst48 * float2( -3.0 ) ) + ( nodeConst47 * float2( 3.0 ) ) ) + ( nodeVar130 * float2( 3.0 ) ) ) + float2( 1.0 ) ) / float2( 6.0 ) ) + nodeConst50 ) ) ) / float2( 256.0 ) );
		nodeVar134 = ( nodeConst46 - object.nodeUniform51 );
		nodeVar135 = textureSampleLevel( nodeUniform52, nodeUniform52_sampler, nodeVar127, 0.0 );
		let nodeConst51 = float2( nodeVar133.x, nodeVar133.y );
		nodeVar136 = textureSampleLevel( nodeUniform52, nodeUniform52_sampler, nodeConst51, 0.0 );
		let nodeConst52 = float2( nodeVar132.x, nodeVar133.y );
		nodeVar137 = textureSampleLevel( nodeUniform52, nodeUniform52_sampler, nodeConst52, 0.0 );
		let nodeConst53 = float2( nodeVar133.x, nodeVar132.y );
		nodeVar138 = textureSampleLevel( nodeUniform52, nodeUniform52_sampler, nodeConst53, 0.0 );
		let nodeConst54 = float2( nodeVar132.x, nodeVar132.y );
		nodeVar139 = textureSampleLevel( nodeUniform52, nodeUniform52_sampler, nodeConst54, 0.0 );
		let nodeConst55 = abs( ( nodeVar127 - float2( 0.5 ) ) );
		let nodeConst56 = ( nodeConst46.xz - object.nodeUniform53 );
		let nodeConst57 = ( ( nodeVar134 / float3( max( length( nodeVar134 ), 0.000001 ) ) ) - object.nodeUniform55 );
		nodeVar140 = lerp( float2( nodeVar135.y, lerp( lerp( nodeVar136.y, nodeVar137.y, nodeVar131.x ), lerp( nodeVar138.y, nodeVar139.y, nodeVar131.x ), nodeVar131.y ) ), float2( 1.0, 1.0 ), max( smoothstep( 0.42, 0.5, max( nodeConst55.x, nodeConst55.y ) ), max( clamp( ( ( dot( nodeConst56, nodeConst56 ) * object.nodeUniform54.x ) + object.nodeUniform54.y ), 0.0, 1.0 ), clamp( ( ( dot( nodeConst57, nodeConst57 ) * object.nodeUniform54.z ) + object.nodeUniform54.w ), 0.0, 1.0 ) ) ) );
		nodeVar141 = ( ( nodeVar64 + nodeVar123 ) * 0.5 );
		nodeVar142 = ( max( nodeVar141, 0.0 ) / 1000.0 );
		nodeVar143 = float3( 0.0, 0.0, 0.0 );
		nodeVar144 = ( max( nodeVar142, 0.002 ) + 6360.0 );
		nodeVar145 = atmoMuTexel( max( lerp( nodeConst0.y, 0.5, object.nodeUniform42 ), ( ( - sqrt( max( ( 1.0 - ( 40449600.0 / ( nodeVar144 * nodeVar144 ) ) ), 0.0 ) ) ) + 0.000001 ) ), nodeVar144, 128.0 );
		nodeVar146 = atmoBsplineTaps( nodeVar145.x );
		nodeVar147 = ( clamp( nodeVar146.x, nodeVar145.y, nodeVar145.z ) / 128.0 );
		nodeVar148 = ( clamp( nodeVar146.y, nodeVar145.y, nodeVar145.z ) / 128.0 );
		nodeVar149 = atmoBsplineTaps( ( ( sqrt( clamp( ( ( nodeVar142 - 0.002 ) / ( object.nodeUniform56 - 0.002 ) ), 0.0, 1.0 ) ) * 15.0 ) + 0.5 ) );
		nodeVar150 = ( ( clamp( nodeVar149.x, 0.5, 15.5 ) + 0.0 ) / 32.0 );
		nodeVar151 = ( ( clamp( nodeVar149.y, 0.5, 15.5 ) + 0.0 ) / 32.0 );
		let nodeConst58 = float2( nodeVar148, nodeVar151 );
		nodeVar152 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst58, 0.0 );
		let nodeConst59 = float2( nodeVar147, nodeVar151 );
		nodeVar153 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst59, 0.0 );
		let nodeConst60 = float2( nodeVar148, nodeVar150 );
		nodeVar154 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst60, 0.0 );
		let nodeConst61 = float2( nodeVar147, nodeVar150 );
		nodeVar155 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst61, 0.0 );
		nodeVar156 = lerp( lerp( nodeVar152, nodeVar153, nodeVar146.z ), lerp( nodeVar154, nodeVar155, nodeVar146.z ), nodeVar149.z );
		let nodeConst62 = float2( nodeVar148, nodeVar151 );
		nodeVar157 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst62, 0.0 ).xy;
		let nodeConst63 = float2( nodeVar147, nodeVar151 );
		nodeVar158 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst63, 0.0 ).xy;
		let nodeConst64 = float2( nodeVar148, nodeVar150 );
		nodeVar159 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst64, 0.0 ).xy;
		let nodeConst65 = float2( nodeVar147, nodeVar150 );
		nodeVar160 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst65, 0.0 ).xy;
		nodeVar161 = lerp( lerp( nodeVar157, nodeVar158, nodeVar146.z ), lerp( nodeVar159, nodeVar160, nodeVar146.z ), nodeVar149.z );
		nodeVar162 = ( nodeVar156.xyz * float3( nodeVar49 ) );
		let nodeConst66 = clamp( ( nodeVar140.x + ( object.nodeUniform62.x * ( nodeVar140.x - nodeVar140.y ) ) ), 0.0, 1.0 );
		let nodeConst67 = ( nodeConst46.xz - object.nodeUniform53 );
		let nodeConst68 = ( clamp( ( ( ( nodeConst46.y + ( dot( nodeConst67, nodeConst67 ) / 12720000.0 ) ) - object.nodeUniform63 ) / object.nodeUniform64 ), 0.0, 1.0 ) * ( 1.0 - nodeConst66 ) );
		let nodeConst69 = max( max( object.nodeUniform62.y, ( ( nodeConst66 + nodeConst68 ) - ( ( nodeConst68 * object.nodeUniform62.z ) * clamp( dot( nodeConst0, object.nodeUniform65 ), 0.0, 1.0 ) ) ) ), nodeVar65 );
		let nodeConst70 = ( float3( nodeVar156.w, nodeVar161.x, nodeVar161.y ) * float3( nodeVar48 ) );
		nodeVar143 = ( nodeVar143 + ( ( ( ( lerp( nodeVar162, float3( dot( nodeVar162, float3( 0.2126, 0.7152, 0.0722 ) ) ), object.nodeUniform59 ) * ( ( ( ( object.nodeUniform60 * float3( 1.0 ) ) * float3( nodeVar46 ) ) * float3( nodeVar47 ) ) + ( object.nodeUniform61 * float3( nodeConst69 ) ) ) ) * float3( nodeVar45 ) ) * float3( object.nodeUniform66.x ) ) + ( ( ( lerp( nodeConst70, float3( dot( nodeConst70, float3( 0.2126, 0.7152, 0.0722 ) ) ), object.nodeUniform59 ) * object.nodeUniform67 ) * float3( nodeConst69 ) ) * float3( object.nodeUniform66.y ) ) ) );
		nodeVar163 = ( max( nodeVar142, 0.002 ) + 6360.0 );
		nodeVar164 = atmoMuTexel( max( object.nodeUniform6.y, ( ( - sqrt( max( ( 1.0 - ( 40449600.0 / ( nodeVar163 * nodeVar163 ) ) ), 0.0 ) ) ) + 0.000001 ) ), nodeVar163, 128.0 );
		nodeVar165 = atmoBsplineTaps( nodeVar164.x );
		nodeVar166 = ( clamp( nodeVar165.x, nodeVar164.y, nodeVar164.z ) / 128.0 );
		nodeVar167 = ( clamp( nodeVar165.y, nodeVar164.y, nodeVar164.z ) / 128.0 );
		nodeVar168 = atmoBsplineTaps( ( ( sqrt( clamp( ( ( nodeVar142 - 0.002 ) / ( object.nodeUniform56 - 0.002 ) ), 0.0, 1.0 ) ) * 15.0 ) + 0.5 ) );
		nodeVar169 = ( ( clamp( nodeVar168.x, 0.5, 15.5 ) + 16.0 ) / 32.0 );
		nodeVar170 = ( ( clamp( nodeVar168.y, 0.5, 15.5 ) + 16.0 ) / 32.0 );
		let nodeConst71 = float2( nodeVar167, nodeVar170 );
		nodeVar171 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst71, 0.0 );
		let nodeConst72 = float2( nodeVar166, nodeVar170 );
		nodeVar172 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst72, 0.0 );
		let nodeConst73 = float2( nodeVar167, nodeVar169 );
		nodeVar173 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst73, 0.0 );
		let nodeConst74 = float2( nodeVar166, nodeVar169 );
		nodeVar174 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst74, 0.0 );
		nodeVar175 = lerp( lerp( nodeVar171, nodeVar172, nodeVar165.z ), lerp( nodeVar173, nodeVar174, nodeVar165.z ), nodeVar168.z );
		let nodeConst75 = float2( nodeVar167, nodeVar170 );
		nodeVar176 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst75, 0.0 ).xy;
		let nodeConst76 = float2( nodeVar166, nodeVar170 );
		nodeVar177 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst76, 0.0 ).xy;
		let nodeConst77 = float2( nodeVar167, nodeVar169 );
		nodeVar178 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst77, 0.0 ).xy;
		let nodeConst78 = float2( nodeVar166, nodeVar169 );
		nodeVar179 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst78, 0.0 ).xy;
		nodeVar180 = lerp( lerp( nodeVar176, nodeVar177, nodeVar165.z ), lerp( nodeVar178, nodeVar179, nodeVar165.z ), nodeVar168.z );
		nodeVar181 = ( ( nodeVar175.xyz * float3( object.nodeUniform14 ) ) * float3( nodeVar58 ) );
		let nodeConst79 = ( ( float3( nodeVar175.w, nodeVar180.x, nodeVar180.y ) * float3( object.nodeUniform15 ) ) * float3( nodeVar57 ) );
		nodeVar143 = ( nodeVar143 + ( ( ( ( lerp( nodeVar181, float3( dot( nodeVar181, float3( 0.2126, 0.7152, 0.0722 ) ) ), object.nodeUniform59 ) * ( ( ( ( object.nodeUniform68 * float3( 1.0 ) ) * float3( 1.0 ) ) * float3( nodeVar56 ) ) + ( object.nodeUniform69 * float3( nodeConst69 ) ) ) ) * float3( nodeVar55 ) ) * float3( object.nodeUniform66.x ) ) + ( ( ( lerp( nodeConst79, float3( dot( nodeConst79, float3( 0.2126, 0.7152, 0.0722 ) ) ), object.nodeUniform59 ) * object.nodeUniform70 ) * float3( nodeConst69 ) ) * float3( object.nodeUniform66.y ) ) ) );
		let nodeConst80 = ( nodeVar162 * object.nodeUniform60 );
		nodeVar60 = ( nodeVar60 + ( ( ( nodeVar143 * float3( ( object.nodeUniform40.z * object.nodeUniform40.x ) ) ) + ( ( lerp( nodeVar59, ( lerp( ( nodeConst80 / float3( max( dot( nodeConst80, float3( 0.2126, 0.7152, 0.0722 ) ), 1e-12 ) ) ), float3( 1.0, 1.0, 1.0 ), object.nodeUniform71 ) * float3( dot( nodeVar59, float3( 0.2126, 0.7152, 0.0722 ) ) ) ), object.nodeUniform46 ) * float3( 1.0 ) ) * float3( object.nodeUniform40.x ) ) ) * ( nodeVar126 - nodeVar62 ) ) );
		nodeVar62 = nodeVar126;
		nodeVar63 = nodeVar122;
		nodeVar64 = nodeVar123;

	}

	nodeVar182 = ( object.nodeUniform43 * float3( ( nodeVar34 * hazeMeanExtinction( 0.0, ( 0.0 + ( nodeConst0.y * nodeVar34 ) ), object.nodeUniform44, object.nodeUniform45 ) ) ) );
	nodeVar183 = bandToDisplay( ( nodeVar182 * float3( hazeExpShare( nodeVar182.x ), hazeExpShare( nodeVar182.y ), hazeExpShare( nodeVar182.z ) ) ), object.nodeUniform72 );
	nodeVar184 = lerp( ( object.nodeUniform63 + ( object.nodeUniform64 * 0.5 ) ), ( object.nodeUniform63 + 150.0 ), object.nodeUniform73 );
	nodeVar185 = ( 0.0 + 6360000.0 );
	let nodeConst81 = ( nodeVar184 * ( nodeVar184 + 12720000.0 ) );
	let nodeConst82 = ( nodeConst0.y * 6360000.0 );

	if (( ( nodeConst0.y < 0.0 ) )) {

		nodeVar186 = ( 0.0 / max( ( - nodeConst0.y ), 0.000001 ) );

	} else {

		nodeVar186 = ( ( - ( nodeVar185 * nodeConst0.y ) ) + sqrt( ( ( ( nodeVar185 * nodeVar185 ) * ( nodeConst0.y * nodeConst0.y ) ) + ( ( 6460000.0 - nodeVar185 ) * ( nodeVar185 + 6460000.0 ) ) ) ) );

	}

	nodeVar187 = min( ( nodeConst81 / ( sqrt( ( ( nodeConst82 * nodeConst82 ) + nodeConst81 ) ) + nodeConst82 ) ), nodeVar186 );
	nodeVar188 = min( nodeVar187, object.nodeUniform38 );
	nodeVar189 = dot( nodeConst0, object.nodeUniform39 );
	nodeVar190 = cloudColumnTopRead[ 0u ].w;
	nodeVar191 = cloudColumnTopRead[ 1u ].w;
	let nodeConst83 = clamp( nodeConst0.y, -1.0, 1.0 );
	let nodeConst84 = ( ( 1.0 - ( object.nodeUniform41 * object.nodeUniform41 ) ) / pow( max( ( ( 1.0 + ( object.nodeUniform41 * object.nodeUniform41 ) ) - ( ( nodeVar189 * object.nodeUniform41 ) * 2.0 ) ), 0.0001 ), 1.5 ) );
	nodeVar192 = lerp( 1.0, ( ( ( ( ( ( ( ( ( ( ( ( ( ( object.nodeUniform40.y * -1.5456 ) + 1.3378 ) * object.nodeUniform40.y ) + -0.3245 ) * nodeConst83 ) + ( ( ( ( object.nodeUniform40.y * 0.327 ) + -0.2387 ) * object.nodeUniform40.y ) + 0.0476 ) ) * nodeConst83 ) + ( ( ( ( object.nodeUniform40.y * 1.7246 ) + -1.0249 ) * object.nodeUniform40.y ) + 0.3233 ) ) * nodeConst83 ) + ( ( ( ( object.nodeUniform40.y * -0.2483 ) + 0.3896 ) * object.nodeUniform40.y ) + -0.0331 ) ) * nodeConst83 ) + ( ( ( ( object.nodeUniform40.y * -0.2595 ) + -0.0508 ) * object.nodeUniform40.y ) + 0.8457 ) ) * nodeVar191 ) + ( nodeConst84 * nodeVar190 ) ), lerp( ( object.nodeUniform42 * hazeFormKeep( ( object.nodeUniform43.y * ( nodeVar188 * hazeMeanExtinction( 0.0, ( 0.0 + ( nodeConst0.y * nodeVar188 ) ), object.nodeUniform44, object.nodeUniform45 ) ) ), object.nodeUniform40.y ) ), object.nodeUniform42, object.nodeUniform46 ) );
	nodeVar193 = dot( nodeConst0, object.nodeUniform5 );
	nodeVar194 = float2( nodeConst0.x, nodeConst0.z );
	nodeVar195 = ( ( nodeVar194 / float2( max( length( nodeVar194 ), 0.000001 ) ) ) * float2( 0.9563047559630354 ) );
	nodeVar196 = float3( nodeVar195.x, 0.29237170472273677, nodeVar195.y );

	if (( ( nodeConst0.y < 0.29237170472273677 ) )) {

		nodeVar197 = nodeVar196;

	} else {

		nodeVar197 = nodeConst0;

	}

	nodeVar198 = atmoSkyShadow( nodeVar197, object.nodeUniform5, object.nodeUniform10, ( object.nodeUniform11 * 0.017453292519943295 ) );
	nodeVar199 = lerp( 1.0, ( ( ( ( ( max( nodeConst0.y, 0.0 ) * 6.0 ) + 3.0 ) / 7.0 ) * nodeVar191 ) + ( nodeConst84 * nodeVar190 ) ), object.nodeUniform46 );
	nodeVar200 = ( 1.0 - object.nodeUniform42 );
	nodeVar201 = atmoCornetteShanks( nodeVar193, object.nodeUniform40.y );
	nodeVar202 = atmoSkyRayleighPhase( nodeVar193, object.nodeUniform7 );
	nodeVar203 = dot( nodeConst0, object.nodeUniform6 );
	nodeVar204 = float2( nodeConst0.x, nodeConst0.z );
	nodeVar205 = ( ( nodeVar204 / float2( max( length( nodeVar204 ), 0.000001 ) ) ) * float2( 0.9563047559630354 ) );
	nodeVar206 = float3( nodeVar205.x, 0.29237170472273677, nodeVar205.y );

	if (( ( nodeConst0.y < 0.29237170472273677 ) )) {

		nodeVar207 = nodeVar206;

	} else {

		nodeVar207 = nodeConst0;

	}

	nodeVar208 = atmoSkyShadow( nodeVar207, object.nodeUniform6, object.nodeUniform10, ( object.nodeUniform11 * 0.017453292519943295 ) );
	nodeVar209 = ( 1.0 - object.nodeUniform42 );
	nodeVar210 = atmoCornetteShanks( nodeVar203, object.nodeUniform47 );
	nodeVar211 = atmoSkyRayleighPhase( nodeVar203, object.nodeUniform7 );
	nodeVar212 = ( ( nodeVar27.xyz * float3( ( ( nodeVar192 + 0.066 ) * 0.5 ) ) ) * float3( object.nodeUniform42 ) );
	nodeVar213 = float3( 0.0, 0.0, 0.0 );
	nodeVar214 = float3( 0.0, 0.0, 0.0 );
	nodeVar215 = float3( 0.0, 0.0, 0.0 );
	nodeVar216 = min( object.nodeUniform48.x, nodeVar188 );
	nodeVar217 = ( 0.0 + ( nodeConst0.y * nodeVar216 ) );
	nodeVar218 = ( object.nodeUniform49 * object.nodeUniform50 );
	let nodeConst85 = ( float3( 0.0, 0.0, 0.0 ) + ( nodeConst0 * float3( ( nodeVar216 * 0.5 ) ) ) );
	nodeVar219 = ( ( ( nodeConst85.xz - ( object.nodeUniform39.xz * float2( ( nodeConst85.y / max( object.nodeUniform39.y, 0.08 ) ) ) ) ) / float2( 12000.0 ) ) + float2( 0.5 ) );
	nodeVar220 = ( ( nodeVar219 * float2( 256.0 ) ) - float2( 0.5 ) );
	nodeVar221 = floor( nodeVar220 );
	nodeVar222 = ( nodeVar220 - nodeVar221 );
	let nodeConst86 = ( nodeVar222 * nodeVar222 );
	let nodeConst87 = ( nodeConst86 * nodeVar222 );
	let nodeConst88 = ( ( ( ( nodeConst87 * float2( 3.0 ) ) - ( nodeConst86 * float2( 6.0 ) ) ) + float2( 4.0 ) ) / float2( 6.0 ) );
	nodeVar223 = ( ( ( ( ( ( - nodeConst87 ) + ( nodeConst86 * float2( 3.0 ) ) ) - ( nodeVar222 * float2( 3.0 ) ) ) + float2( 1.0 ) ) / float2( 6.0 ) ) + nodeConst88 );
	nodeVar224 = ( ( ( nodeVar221 - float2( 0.5 ) ) + ( nodeConst88 / nodeVar223 ) ) / float2( 256.0 ) );
	let nodeConst89 = ( nodeConst87 / float2( 6.0 ) );
	nodeVar225 = ( ( ( nodeVar221 + float2( 1.5 ) ) + ( nodeConst89 / ( ( ( ( ( ( nodeConst87 * float2( -3.0 ) ) + ( nodeConst86 * float2( 3.0 ) ) ) + ( nodeVar222 * float2( 3.0 ) ) ) + float2( 1.0 ) ) / float2( 6.0 ) ) + nodeConst89 ) ) ) / float2( 256.0 ) );
	nodeVar226 = ( nodeConst85 - object.nodeUniform51 );
	nodeVar227 = textureSampleLevel( nodeUniform52, nodeUniform52_sampler, nodeVar219, 0.0 );
	let nodeConst90 = float2( nodeVar225.x, nodeVar225.y );
	nodeVar228 = textureSampleLevel( nodeUniform52, nodeUniform52_sampler, nodeConst90, 0.0 );
	let nodeConst91 = float2( nodeVar224.x, nodeVar225.y );
	nodeVar229 = textureSampleLevel( nodeUniform52, nodeUniform52_sampler, nodeConst91, 0.0 );
	let nodeConst92 = float2( nodeVar225.x, nodeVar224.y );
	nodeVar230 = textureSampleLevel( nodeUniform52, nodeUniform52_sampler, nodeConst92, 0.0 );
	let nodeConst93 = float2( nodeVar224.x, nodeVar224.y );
	nodeVar231 = textureSampleLevel( nodeUniform52, nodeUniform52_sampler, nodeConst93, 0.0 );
	let nodeConst94 = abs( ( nodeVar219 - float2( 0.5 ) ) );
	let nodeConst95 = ( nodeConst85.xz - object.nodeUniform53 );
	let nodeConst96 = ( ( nodeVar226 / float3( max( length( nodeVar226 ), 0.000001 ) ) ) - object.nodeUniform55 );
	nodeVar232 = lerp( float2( nodeVar227.y, lerp( lerp( nodeVar228.y, nodeVar229.y, nodeVar223.x ), lerp( nodeVar230.y, nodeVar231.y, nodeVar223.x ), nodeVar223.y ) ), float2( 1.0, 1.0 ), max( smoothstep( 0.42, 0.5, max( nodeConst94.x, nodeConst94.y ) ), max( clamp( ( ( dot( nodeConst95, nodeConst95 ) * object.nodeUniform54.x ) + object.nodeUniform54.y ), 0.0, 1.0 ), clamp( ( ( dot( nodeConst96, nodeConst96 ) * object.nodeUniform54.z ) + object.nodeUniform54.w ), 0.0, 1.0 ) ) ) );
	nodeVar233 = ( ( 0.0 + nodeVar217 ) * 0.5 );
	nodeVar234 = ( max( nodeVar233, 0.0 ) / 1000.0 );
	nodeVar235 = float3( 0.0, 0.0, 0.0 );
	nodeVar236 = ( max( nodeVar234, 0.002 ) + 6360.0 );
	nodeVar237 = atmoMuTexel( max( lerp( nodeConst0.y, 0.5, object.nodeUniform42 ), ( ( - sqrt( max( ( 1.0 - ( 40449600.0 / ( nodeVar236 * nodeVar236 ) ) ), 0.0 ) ) ) + 0.000001 ) ), nodeVar236, 128.0 );
	nodeVar238 = atmoBsplineTaps( nodeVar237.x );
	nodeVar239 = ( clamp( nodeVar238.x, nodeVar237.y, nodeVar237.z ) / 128.0 );
	nodeVar240 = ( clamp( nodeVar238.y, nodeVar237.y, nodeVar237.z ) / 128.0 );
	nodeVar241 = atmoBsplineTaps( ( ( sqrt( clamp( ( ( nodeVar234 - 0.002 ) / ( object.nodeUniform56 - 0.002 ) ), 0.0, 1.0 ) ) * 15.0 ) + 0.5 ) );
	nodeVar242 = ( ( clamp( nodeVar241.x, 0.5, 15.5 ) + 0.0 ) / 32.0 );
	nodeVar243 = ( ( clamp( nodeVar241.y, 0.5, 15.5 ) + 0.0 ) / 32.0 );
	let nodeConst97 = float2( nodeVar240, nodeVar243 );
	nodeVar244 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst97, 0.0 );
	let nodeConst98 = float2( nodeVar239, nodeVar243 );
	nodeVar245 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst98, 0.0 );
	let nodeConst99 = float2( nodeVar240, nodeVar242 );
	nodeVar246 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst99, 0.0 );
	let nodeConst100 = float2( nodeVar239, nodeVar242 );
	nodeVar247 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst100, 0.0 );
	nodeVar248 = lerp( lerp( nodeVar244, nodeVar245, nodeVar238.z ), lerp( nodeVar246, nodeVar247, nodeVar238.z ), nodeVar241.z );
	let nodeConst101 = float2( nodeVar240, nodeVar243 );
	nodeVar249 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst101, 0.0 ).xy;
	let nodeConst102 = float2( nodeVar239, nodeVar243 );
	nodeVar250 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst102, 0.0 ).xy;
	let nodeConst103 = float2( nodeVar240, nodeVar242 );
	nodeVar251 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst103, 0.0 ).xy;
	let nodeConst104 = float2( nodeVar239, nodeVar242 );
	nodeVar252 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst104, 0.0 ).xy;
	nodeVar253 = lerp( lerp( nodeVar249, nodeVar250, nodeVar238.z ), lerp( nodeVar251, nodeVar252, nodeVar238.z ), nodeVar241.z );
	nodeVar254 = ( nodeVar248.xyz * float3( nodeVar202 ) );
	let nodeConst105 = clamp( ( nodeVar232.x + ( object.nodeUniform62.x * ( nodeVar232.x - nodeVar232.y ) ) ), 0.0, 1.0 );
	let nodeConst106 = ( nodeConst85.xz - object.nodeUniform53 );
	let nodeConst107 = ( clamp( ( ( ( nodeConst85.y + ( dot( nodeConst106, nodeConst106 ) / 12720000.0 ) ) - object.nodeUniform63 ) / object.nodeUniform64 ), 0.0, 1.0 ) * ( 1.0 - nodeConst105 ) );
	let nodeConst108 = max( max( object.nodeUniform62.y, ( ( nodeConst105 + nodeConst107 ) - ( ( nodeConst107 * object.nodeUniform62.z ) * clamp( dot( nodeConst0, object.nodeUniform65 ), 0.0, 1.0 ) ) ) ), nodeVar218 );
	let nodeConst109 = ( float3( nodeVar248.w, nodeVar253.x, nodeVar253.y ) * float3( nodeVar201 ) );
	nodeVar235 = ( nodeVar235 + ( ( ( ( lerp( nodeVar254, float3( dot( nodeVar254, float3( 0.2126, 0.7152, 0.0722 ) ) ), object.nodeUniform59 ) * ( ( ( ( object.nodeUniform60 * float3( 1.0 ) ) * float3( nodeVar199 ) ) * float3( nodeVar200 ) ) + ( object.nodeUniform61 * float3( nodeConst108 ) ) ) ) * float3( nodeVar198 ) ) * float3( object.nodeUniform66.x ) ) + ( ( ( lerp( nodeConst109, float3( dot( nodeConst109, float3( 0.2126, 0.7152, 0.0722 ) ) ), object.nodeUniform59 ) * object.nodeUniform67 ) * float3( nodeConst108 ) ) * float3( object.nodeUniform66.y ) ) ) );
	nodeVar255 = ( max( nodeVar234, 0.002 ) + 6360.0 );
	nodeVar256 = atmoMuTexel( max( object.nodeUniform6.y, ( ( - sqrt( max( ( 1.0 - ( 40449600.0 / ( nodeVar255 * nodeVar255 ) ) ), 0.0 ) ) ) + 0.000001 ) ), nodeVar255, 128.0 );
	nodeVar257 = atmoBsplineTaps( nodeVar256.x );
	nodeVar258 = ( clamp( nodeVar257.x, nodeVar256.y, nodeVar256.z ) / 128.0 );
	nodeVar259 = ( clamp( nodeVar257.y, nodeVar256.y, nodeVar256.z ) / 128.0 );
	nodeVar260 = atmoBsplineTaps( ( ( sqrt( clamp( ( ( nodeVar234 - 0.002 ) / ( object.nodeUniform56 - 0.002 ) ), 0.0, 1.0 ) ) * 15.0 ) + 0.5 ) );
	nodeVar261 = ( ( clamp( nodeVar260.x, 0.5, 15.5 ) + 16.0 ) / 32.0 );
	nodeVar262 = ( ( clamp( nodeVar260.y, 0.5, 15.5 ) + 16.0 ) / 32.0 );
	let nodeConst110 = float2( nodeVar259, nodeVar262 );
	nodeVar263 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst110, 0.0 );
	let nodeConst111 = float2( nodeVar258, nodeVar262 );
	nodeVar264 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst111, 0.0 );
	let nodeConst112 = float2( nodeVar259, nodeVar261 );
	nodeVar265 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst112, 0.0 );
	let nodeConst113 = float2( nodeVar258, nodeVar261 );
	nodeVar266 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst113, 0.0 );
	nodeVar267 = lerp( lerp( nodeVar263, nodeVar264, nodeVar257.z ), lerp( nodeVar265, nodeVar266, nodeVar257.z ), nodeVar260.z );
	let nodeConst114 = float2( nodeVar259, nodeVar262 );
	nodeVar268 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst114, 0.0 ).xy;
	let nodeConst115 = float2( nodeVar258, nodeVar262 );
	nodeVar269 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst115, 0.0 ).xy;
	let nodeConst116 = float2( nodeVar259, nodeVar261 );
	nodeVar270 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst116, 0.0 ).xy;
	let nodeConst117 = float2( nodeVar258, nodeVar261 );
	nodeVar271 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst117, 0.0 ).xy;
	nodeVar272 = lerp( lerp( nodeVar268, nodeVar269, nodeVar257.z ), lerp( nodeVar270, nodeVar271, nodeVar257.z ), nodeVar260.z );
	nodeVar273 = ( ( nodeVar267.xyz * float3( object.nodeUniform14 ) ) * float3( nodeVar211 ) );
	let nodeConst118 = ( ( float3( nodeVar267.w, nodeVar272.x, nodeVar272.y ) * float3( object.nodeUniform15 ) ) * float3( nodeVar210 ) );
	nodeVar235 = ( nodeVar235 + ( ( ( ( lerp( nodeVar273, float3( dot( nodeVar273, float3( 0.2126, 0.7152, 0.0722 ) ) ), object.nodeUniform59 ) * ( ( ( ( object.nodeUniform68 * float3( 1.0 ) ) * float3( 1.0 ) ) * float3( nodeVar209 ) ) + ( object.nodeUniform69 * float3( nodeConst108 ) ) ) ) * float3( nodeVar208 ) ) * float3( object.nodeUniform66.x ) ) + ( ( ( lerp( nodeConst118, float3( dot( nodeConst118, float3( 0.2126, 0.7152, 0.0722 ) ) ), object.nodeUniform59 ) * object.nodeUniform70 ) * float3( nodeConst108 ) ) * float3( object.nodeUniform66.y ) ) ) );
	let nodeConst119 = ( nodeVar254 * object.nodeUniform60 );
	nodeVar274 = ( ( nodeVar235 * float3( ( object.nodeUniform40.z * object.nodeUniform40.x ) ) ) + ( ( lerp( nodeVar212, ( lerp( ( nodeConst119 / float3( max( dot( nodeConst119, float3( 0.2126, 0.7152, 0.0722 ) ), 1e-12 ) ) ), float3( 1.0, 1.0, 1.0 ), object.nodeUniform71 ) * float3( dot( nodeVar212, float3( 0.2126, 0.7152, 0.0722 ) ) ) ), object.nodeUniform46 ) * float3( 1.0 ) ) * float3( object.nodeUniform40.x ) ) );

	for ( int i = 0; i < 64; i ++ ) {

		nodeVar275 = min( ( object.nodeUniform48.x + ( ( object.nodeUniform48.y * ( exp2( ( ( ( float( i ) + 1.0 ) * 1.0 ) * object.nodeUniform48.w ) ) - 1.0 ) ) / ( object.nodeUniform48.z - 1.0 ) ) ), nodeVar188 );
		nodeVar276 = ( 0.0 + ( nodeConst0.y * nodeVar275 ) );
		nodeVar277 = ( object.nodeUniform43 * float3( ( ( nodeVar275 - nodeVar216 ) * hazeMeanExtinction( nodeVar217, nodeVar276, object.nodeUniform44, object.nodeUniform45 ) ) ) );
		nodeVar278 = ( ( float3( 1.0, 1.0, 1.0 ) - nodeVar214 ) * ( nodeVar277 * float3( hazeExpShare( nodeVar277.x ), hazeExpShare( nodeVar277.y ), hazeExpShare( nodeVar277.z ) ) ) );
		nodeVar214 = ( nodeVar214 + nodeVar278 );
		nodeVar279 = bandToDisplay( nodeVar214, object.nodeUniform72 );
		let nodeConst120 = ( float3( 0.0, 0.0, 0.0 ) + ( nodeConst0 * float3( ( ( nodeVar216 + nodeVar275 ) * 0.5 ) ) ) );
		nodeVar280 = ( ( ( nodeConst120.xz - ( object.nodeUniform39.xz * float2( ( nodeConst120.y / max( object.nodeUniform39.y, 0.08 ) ) ) ) ) / float2( 12000.0 ) ) + float2( 0.5 ) );
		nodeVar281 = ( ( nodeVar280 * float2( 256.0 ) ) - float2( 0.5 ) );
		nodeVar282 = floor( nodeVar281 );
		nodeVar283 = ( nodeVar281 - nodeVar282 );
		let nodeConst121 = ( nodeVar283 * nodeVar283 );
		let nodeConst122 = ( nodeConst121 * nodeVar283 );
		let nodeConst123 = ( ( ( ( nodeConst122 * float2( 3.0 ) ) - ( nodeConst121 * float2( 6.0 ) ) ) + float2( 4.0 ) ) / float2( 6.0 ) );
		nodeVar284 = ( ( ( ( ( ( - nodeConst122 ) + ( nodeConst121 * float2( 3.0 ) ) ) - ( nodeVar283 * float2( 3.0 ) ) ) + float2( 1.0 ) ) / float2( 6.0 ) ) + nodeConst123 );
		nodeVar285 = ( ( ( nodeVar282 - float2( 0.5 ) ) + ( nodeConst123 / nodeVar284 ) ) / float2( 256.0 ) );
		let nodeConst124 = ( nodeConst122 / float2( 6.0 ) );
		nodeVar286 = ( ( ( nodeVar282 + float2( 1.5 ) ) + ( nodeConst124 / ( ( ( ( ( ( nodeConst122 * float2( -3.0 ) ) + ( nodeConst121 * float2( 3.0 ) ) ) + ( nodeVar283 * float2( 3.0 ) ) ) + float2( 1.0 ) ) / float2( 6.0 ) ) + nodeConst124 ) ) ) / float2( 256.0 ) );
		nodeVar287 = ( nodeConst120 - object.nodeUniform51 );
		nodeVar288 = textureSampleLevel( nodeUniform52, nodeUniform52_sampler, nodeVar280, 0.0 );
		let nodeConst125 = float2( nodeVar286.x, nodeVar286.y );
		nodeVar289 = textureSampleLevel( nodeUniform52, nodeUniform52_sampler, nodeConst125, 0.0 );
		let nodeConst126 = float2( nodeVar285.x, nodeVar286.y );
		nodeVar290 = textureSampleLevel( nodeUniform52, nodeUniform52_sampler, nodeConst126, 0.0 );
		let nodeConst127 = float2( nodeVar286.x, nodeVar285.y );
		nodeVar291 = textureSampleLevel( nodeUniform52, nodeUniform52_sampler, nodeConst127, 0.0 );
		let nodeConst128 = float2( nodeVar285.x, nodeVar285.y );
		nodeVar292 = textureSampleLevel( nodeUniform52, nodeUniform52_sampler, nodeConst128, 0.0 );
		let nodeConst129 = abs( ( nodeVar280 - float2( 0.5 ) ) );
		let nodeConst130 = ( nodeConst120.xz - object.nodeUniform53 );
		let nodeConst131 = ( ( nodeVar287 / float3( max( length( nodeVar287 ), 0.000001 ) ) ) - object.nodeUniform55 );
		nodeVar293 = lerp( float2( nodeVar288.y, lerp( lerp( nodeVar289.y, nodeVar290.y, nodeVar284.x ), lerp( nodeVar291.y, nodeVar292.y, nodeVar284.x ), nodeVar284.y ) ), float2( 1.0, 1.0 ), max( smoothstep( 0.42, 0.5, max( nodeConst129.x, nodeConst129.y ) ), max( clamp( ( ( dot( nodeConst130, nodeConst130 ) * object.nodeUniform54.x ) + object.nodeUniform54.y ), 0.0, 1.0 ), clamp( ( ( dot( nodeConst131, nodeConst131 ) * object.nodeUniform54.z ) + object.nodeUniform54.w ), 0.0, 1.0 ) ) ) );
		nodeVar294 = ( ( nodeVar217 + nodeVar276 ) * 0.5 );
		nodeVar295 = ( max( nodeVar294, 0.0 ) / 1000.0 );
		nodeVar296 = float3( 0.0, 0.0, 0.0 );
		nodeVar297 = ( max( nodeVar295, 0.002 ) + 6360.0 );
		nodeVar298 = atmoMuTexel( max( lerp( nodeConst0.y, 0.5, object.nodeUniform42 ), ( ( - sqrt( max( ( 1.0 - ( 40449600.0 / ( nodeVar297 * nodeVar297 ) ) ), 0.0 ) ) ) + 0.000001 ) ), nodeVar297, 128.0 );
		nodeVar299 = atmoBsplineTaps( nodeVar298.x );
		nodeVar300 = ( clamp( nodeVar299.x, nodeVar298.y, nodeVar298.z ) / 128.0 );
		nodeVar301 = ( clamp( nodeVar299.y, nodeVar298.y, nodeVar298.z ) / 128.0 );
		nodeVar302 = atmoBsplineTaps( ( ( sqrt( clamp( ( ( nodeVar295 - 0.002 ) / ( object.nodeUniform56 - 0.002 ) ), 0.0, 1.0 ) ) * 15.0 ) + 0.5 ) );
		nodeVar303 = ( ( clamp( nodeVar302.x, 0.5, 15.5 ) + 0.0 ) / 32.0 );
		nodeVar304 = ( ( clamp( nodeVar302.y, 0.5, 15.5 ) + 0.0 ) / 32.0 );
		let nodeConst132 = float2( nodeVar301, nodeVar304 );
		nodeVar305 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst132, 0.0 );
		let nodeConst133 = float2( nodeVar300, nodeVar304 );
		nodeVar306 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst133, 0.0 );
		let nodeConst134 = float2( nodeVar301, nodeVar303 );
		nodeVar307 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst134, 0.0 );
		let nodeConst135 = float2( nodeVar300, nodeVar303 );
		nodeVar308 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst135, 0.0 );
		nodeVar309 = lerp( lerp( nodeVar305, nodeVar306, nodeVar299.z ), lerp( nodeVar307, nodeVar308, nodeVar299.z ), nodeVar302.z );
		let nodeConst136 = float2( nodeVar301, nodeVar304 );
		nodeVar310 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst136, 0.0 ).xy;
		let nodeConst137 = float2( nodeVar300, nodeVar304 );
		nodeVar311 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst137, 0.0 ).xy;
		let nodeConst138 = float2( nodeVar301, nodeVar303 );
		nodeVar312 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst138, 0.0 ).xy;
		let nodeConst139 = float2( nodeVar300, nodeVar303 );
		nodeVar313 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst139, 0.0 ).xy;
		nodeVar314 = lerp( lerp( nodeVar310, nodeVar311, nodeVar299.z ), lerp( nodeVar312, nodeVar313, nodeVar299.z ), nodeVar302.z );
		nodeVar315 = ( nodeVar309.xyz * float3( nodeVar202 ) );
		let nodeConst140 = clamp( ( nodeVar293.x + ( object.nodeUniform62.x * ( nodeVar293.x - nodeVar293.y ) ) ), 0.0, 1.0 );
		let nodeConst141 = ( nodeConst120.xz - object.nodeUniform53 );
		let nodeConst142 = ( clamp( ( ( ( nodeConst120.y + ( dot( nodeConst141, nodeConst141 ) / 12720000.0 ) ) - object.nodeUniform63 ) / object.nodeUniform64 ), 0.0, 1.0 ) * ( 1.0 - nodeConst140 ) );
		let nodeConst143 = max( max( object.nodeUniform62.y, ( ( nodeConst140 + nodeConst142 ) - ( ( nodeConst142 * object.nodeUniform62.z ) * clamp( dot( nodeConst0, object.nodeUniform65 ), 0.0, 1.0 ) ) ) ), nodeVar218 );
		let nodeConst144 = ( float3( nodeVar309.w, nodeVar314.x, nodeVar314.y ) * float3( nodeVar201 ) );
		nodeVar296 = ( nodeVar296 + ( ( ( ( lerp( nodeVar315, float3( dot( nodeVar315, float3( 0.2126, 0.7152, 0.0722 ) ) ), object.nodeUniform59 ) * ( ( ( ( object.nodeUniform60 * float3( 1.0 ) ) * float3( nodeVar199 ) ) * float3( nodeVar200 ) ) + ( object.nodeUniform61 * float3( nodeConst143 ) ) ) ) * float3( nodeVar198 ) ) * float3( object.nodeUniform66.x ) ) + ( ( ( lerp( nodeConst144, float3( dot( nodeConst144, float3( 0.2126, 0.7152, 0.0722 ) ) ), object.nodeUniform59 ) * object.nodeUniform67 ) * float3( nodeConst143 ) ) * float3( object.nodeUniform66.y ) ) ) );
		nodeVar316 = ( max( nodeVar295, 0.002 ) + 6360.0 );
		nodeVar317 = atmoMuTexel( max( object.nodeUniform6.y, ( ( - sqrt( max( ( 1.0 - ( 40449600.0 / ( nodeVar316 * nodeVar316 ) ) ), 0.0 ) ) ) + 0.000001 ) ), nodeVar316, 128.0 );
		nodeVar318 = atmoBsplineTaps( nodeVar317.x );
		nodeVar319 = ( clamp( nodeVar318.x, nodeVar317.y, nodeVar317.z ) / 128.0 );
		nodeVar320 = ( clamp( nodeVar318.y, nodeVar317.y, nodeVar317.z ) / 128.0 );
		nodeVar321 = atmoBsplineTaps( ( ( sqrt( clamp( ( ( nodeVar295 - 0.002 ) / ( object.nodeUniform56 - 0.002 ) ), 0.0, 1.0 ) ) * 15.0 ) + 0.5 ) );
		nodeVar322 = ( ( clamp( nodeVar321.x, 0.5, 15.5 ) + 16.0 ) / 32.0 );
		nodeVar323 = ( ( clamp( nodeVar321.y, 0.5, 15.5 ) + 16.0 ) / 32.0 );
		let nodeConst145 = float2( nodeVar320, nodeVar323 );
		nodeVar324 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst145, 0.0 );
		let nodeConst146 = float2( nodeVar319, nodeVar323 );
		nodeVar325 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst146, 0.0 );
		let nodeConst147 = float2( nodeVar320, nodeVar322 );
		nodeVar326 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst147, 0.0 );
		let nodeConst148 = float2( nodeVar319, nodeVar322 );
		nodeVar327 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst148, 0.0 );
		nodeVar328 = lerp( lerp( nodeVar324, nodeVar325, nodeVar318.z ), lerp( nodeVar326, nodeVar327, nodeVar318.z ), nodeVar321.z );
		let nodeConst149 = float2( nodeVar320, nodeVar323 );
		nodeVar329 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst149, 0.0 ).xy;
		let nodeConst150 = float2( nodeVar319, nodeVar323 );
		nodeVar330 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst150, 0.0 ).xy;
		let nodeConst151 = float2( nodeVar320, nodeVar322 );
		nodeVar331 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst151, 0.0 ).xy;
		let nodeConst152 = float2( nodeVar319, nodeVar322 );
		nodeVar332 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst152, 0.0 ).xy;
		nodeVar333 = lerp( lerp( nodeVar329, nodeVar330, nodeVar318.z ), lerp( nodeVar331, nodeVar332, nodeVar318.z ), nodeVar321.z );
		nodeVar334 = ( ( nodeVar328.xyz * float3( object.nodeUniform14 ) ) * float3( nodeVar211 ) );
		let nodeConst153 = ( ( float3( nodeVar328.w, nodeVar333.x, nodeVar333.y ) * float3( object.nodeUniform15 ) ) * float3( nodeVar210 ) );
		nodeVar296 = ( nodeVar296 + ( ( ( ( lerp( nodeVar334, float3( dot( nodeVar334, float3( 0.2126, 0.7152, 0.0722 ) ) ), object.nodeUniform59 ) * ( ( ( ( object.nodeUniform68 * float3( 1.0 ) ) * float3( 1.0 ) ) * float3( nodeVar209 ) ) + ( object.nodeUniform69 * float3( nodeConst143 ) ) ) ) * float3( nodeVar208 ) ) * float3( object.nodeUniform66.x ) ) + ( ( ( lerp( nodeConst153, float3( dot( nodeConst153, float3( 0.2126, 0.7152, 0.0722 ) ) ), object.nodeUniform59 ) * object.nodeUniform70 ) * float3( nodeConst143 ) ) * float3( object.nodeUniform66.y ) ) ) );
		let nodeConst154 = ( nodeVar315 * object.nodeUniform60 );
		nodeVar213 = ( nodeVar213 + ( ( ( nodeVar296 * float3( ( object.nodeUniform40.z * object.nodeUniform40.x ) ) ) + ( ( lerp( nodeVar212, ( lerp( ( nodeConst154 / float3( max( dot( nodeConst154, float3( 0.2126, 0.7152, 0.0722 ) ), 1e-12 ) ) ), float3( 1.0, 1.0, 1.0 ), object.nodeUniform71 ) * float3( dot( nodeVar212, float3( 0.2126, 0.7152, 0.0722 ) ) ) ), object.nodeUniform46 ) * float3( 1.0 ) ) * float3( object.nodeUniform40.x ) ) ) * ( nodeVar279 - nodeVar215 ) ) );
		nodeVar215 = nodeVar279;
		nodeVar216 = nodeVar275;
		nodeVar217 = nodeVar276;

	}

	nodeVar335 = ( object.nodeUniform43 * float3( ( nodeVar187 * hazeMeanExtinction( 0.0, ( 0.0 + ( nodeConst0.y * nodeVar187 ) ), object.nodeUniform44, object.nodeUniform45 ) ) ) );
	nodeVar336 = bandToDisplay( ( nodeVar335 * float3( hazeExpShare( nodeVar335.x ), hazeExpShare( nodeVar335.y ), hazeExpShare( nodeVar335.z ) ) ), object.nodeUniform72 );
	let nodeConst155 = ( object.nodeUniform74.x > 0.5 );

	if (( ( nodeVar62.y > 1e-20 ) )) {

		nodeVar338 = ( nodeVar60 / max( nodeVar62, float3( 1e-20, 1e-20, 1e-20 ) ) );

	} else {

		nodeVar338 = nodeVar121;

	}


	nodeVar337 = djk_select( float3( 0.0, 0.0, 0.0 ), ( nodeVar338 * nodeVar183 ), bool3( nodeConst155 ) );


	nodeVar339 = djk_select( float3( 1.0, 1.0, 1.0 ), ( float3( 1.0, 1.0, 1.0 ) - nodeVar183 ), bool3( nodeConst155 ) );

	let nodeConst156 = ( object.nodeUniform74.x > 0.5 );

	if (( ( nodeVar215.y > 1e-20 ) )) {

		nodeVar341 = ( nodeVar213 / max( nodeVar215, float3( 1e-20, 1e-20, 1e-20 ) ) );

	} else {

		nodeVar341 = nodeVar274;

	}


	nodeVar340 = djk_select( float3( 0.0, 0.0, 0.0 ), ( nodeVar341 * nodeVar336 ), bool3( nodeConst156 ) );


	nodeVar342 = djk_select( float3( 1.0, 1.0, 1.0 ), ( float3( 1.0, 1.0, 1.0 ) - nodeVar336 ), bool3( nodeConst156 ) );


	

	output.color = float4( min( ( skySeaPanorama( nodeVar0, lendLand( ( lerp( nodeVar31, ( ( ( ( nodeVar337 + ( nodeVar339 * nodeVar26 ) ) * float3( nodeVar3.w ) ) + ( nodeVar340 * float3( ( 1.0 - nodeVar3.w ) ) ) ) + ( nodeVar342 * nodeVar30 ) ), max( object.nodeUniform75, step( 0.0, nodeVar0.y ) ) ) * float3( object.nodeUniform20 ) ), object.nodeUniform76, object.nodeUniform77 ), ( ( object.nodeUniform78 * float3( min( ( ( dot( nodeVar27.xyz, float3( 0.2126, 0.7152, 0.0722 ) ) + object.nodeUniform79 ) / object.nodeUniform80 ), 1.0 ) ) ) + object.nodeUniform81 ) ) * float3( object.nodeUniform82 ) ), float3( 32768.0, 32768.0, 32768.0 ) ), lerp( nodeVar3.w, nodeVar0.y, object.nodeUniform83 ) );

	return output;
}
