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


struct objectStruct {
    float3 nodeUniform0;
    float nodeUniform1;
    float3 nodeUniform4;
    float nodeUniform5;
    float nodeUniform6;
    float nodeUniform7;
    float nodeUniform8;
    float3 nodeUniform9;
    float nodeUniform10;
    float nodeUniform11;
    float nodeUniform12;
    float3 nodeUniform13;
    float nodeUniform14;
    float3 nodeUniform15;
    float3 nodeUniform16;
    float nodeUniform17;
    float nodeUniform18;
    float nodeUniform19;
    float nodeUniform20;
    float nodeUniform24;
    uint nodeUniform25;
};

static uint instanceIndex = (uint)0;

[[vk::binding(1, 0)]] SamplerState nodeUniform2_sampler : register(s1, space0);

[[vk::binding(2, 0)]] Texture2D<float4> nodeUniform2 : register(t2, space0);

[[vk::binding(3, 0)]] SamplerState nodeUniform3_sampler : register(s3, space0);

[[vk::binding(4, 0)]] Texture2D<float4> nodeUniform3 : register(t4, space0);

[[vk::binding(5, 0)]] SamplerState nodeUniform21_sampler : register(s5, space0);

[[vk::binding(6, 0)]] Texture2D<float4> nodeUniform21 : register(t6, space0);

[[vk::binding(7, 0)]] SamplerState nodeUniform22_sampler : register(s7, space0);

[[vk::binding(8, 0)]] Texture2D<float4> nodeUniform22 : register(t8, space0);

[[vk::binding(9, 0)]] RWStructuredBuffer<float4> cloudColumnTop : register(u9, space0);

uint djk_length_cloudColumnTop() { uint n, stride; cloudColumnTop.GetDimensions(n,stride); return n; }

[[vk::binding(0, 0)]] ConstantBuffer<objectStruct> object : register(b0, space0);

static float2 nodeVar0 = (float2)0;

static float3 nodeVar1 = (float3)0;

static float3 nodeVar2 = (float3)0;

static float3 nodeVar3 = (float3)0;

static float nodeVar4 = (float)0;

static float nodeVar5 = (float)0;

static float4 nodeVar6 = (float4)0;

static float4 nodeVar7 = (float4)0;

static float4 nodeVar8 = (float4)0;

static float2 nodeVar9 = (float2)0;

static float2 nodeVar10 = (float2)0;

static float2 nodeVar11 = (float2)0;

static float nodeVar12 = (float)0;

static float3 nodeVar13 = (float3)0;

static float3 nodeVar14 = (float3)0;

static float nodeVar15 = (float)0;

static float nodeVar16 = (float)0;

static float4 nodeVar17 = (float4)0;

static float4 nodeVar18 = (float4)0;

static float4 nodeVar19 = (float4)0;

static float2 nodeVar20 = (float2)0;

static float2 nodeVar21 = (float2)0;

static float2 nodeVar22 = (float2)0;

static float nodeVar23 = (float)0;

static float3 nodeVar24 = (float3)0;

static float3 nodeVar25 = (float3)0;

static float nodeVar26 = (float)0;

static float nodeVar27 = (float)0;

static float4 nodeVar28 = (float4)0;

static float4 nodeVar29 = (float4)0;

static float4 nodeVar30 = (float4)0;

static float2 nodeVar31 = (float2)0;

static float2 nodeVar32 = (float2)0;

static float2 nodeVar33 = (float2)0;

static float nodeVar34 = (float)0;

static float3 nodeVar35 = (float3)0;

static float3 nodeVar36 = (float3)0;

static float nodeVar37 = (float)0;

static float nodeVar38 = (float)0;

static float4 nodeVar39 = (float4)0;

static float4 nodeVar40 = (float4)0;

static float4 nodeVar41 = (float4)0;

static float2 nodeVar42 = (float2)0;

static float2 nodeVar43 = (float2)0;

static float2 nodeVar44 = (float2)0;

static float nodeVar45 = (float)0;

static float3 nodeVar46 = (float3)0;

static float3 nodeVar47 = (float3)0;

static float nodeVar48 = (float)0;

static float nodeVar49 = (float)0;

static float4 nodeVar50 = (float4)0;

static float4 nodeVar51 = (float4)0;

static float4 nodeVar52 = (float4)0;

static float2 nodeVar53 = (float2)0;

static float2 nodeVar54 = (float2)0;

static float2 nodeVar55 = (float2)0;

static float nodeVar56 = (float)0;

static float3 nodeVar57 = (float3)0;

static float3 nodeVar58 = (float3)0;

static float nodeVar59 = (float)0;

static float nodeVar60 = (float)0;

static float4 nodeVar61 = (float4)0;

static float4 nodeVar62 = (float4)0;

static float4 nodeVar63 = (float4)0;

static float2 nodeVar64 = (float2)0;

static float2 nodeVar65 = (float2)0;

static float2 nodeVar66 = (float2)0;

static float nodeVar67 = (float)0;

static float3 nodeVar68 = (float3)0;

static float3 nodeVar69 = (float3)0;

static float nodeVar70 = (float)0;

static float nodeVar71 = (float)0;

static float4 nodeVar72 = (float4)0;

static float4 nodeVar73 = (float4)0;

static float4 nodeVar74 = (float4)0;

static float2 nodeVar75 = (float2)0;

static float2 nodeVar76 = (float2)0;

static float2 nodeVar77 = (float2)0;

static float nodeVar78 = (float)0;

static float3 nodeVar79 = (float3)0;

static float3 nodeVar80 = (float3)0;

static float nodeVar81 = (float)0;

static float nodeVar82 = (float)0;

static float4 nodeVar83 = (float4)0;

static float4 nodeVar84 = (float4)0;

static float4 nodeVar85 = (float4)0;

static float2 nodeVar86 = (float2)0;

static float2 nodeVar87 = (float2)0;

static float2 nodeVar88 = (float2)0;

static float nodeVar89 = (float)0;

static float3 nodeVar90 = (float3)0;

static float3 nodeVar91 = (float3)0;

static float nodeVar92 = (float)0;

static float nodeVar93 = (float)0;

static float4 nodeVar94 = (float4)0;

static float4 nodeVar95 = (float4)0;

static float4 nodeVar96 = (float4)0;

static float2 nodeVar97 = (float2)0;

static float2 nodeVar98 = (float2)0;

static float2 nodeVar99 = (float2)0;

static float nodeVar100 = (float)0;

static float3 nodeVar101 = (float3)0;

static float3 nodeVar102 = (float3)0;

static float nodeVar103 = (float)0;

static float nodeVar104 = (float)0;

static float4 nodeVar105 = (float4)0;

static float4 nodeVar106 = (float4)0;

static float4 nodeVar107 = (float4)0;

static float2 nodeVar108 = (float2)0;

static float2 nodeVar109 = (float2)0;

static float2 nodeVar110 = (float2)0;

static float nodeVar111 = (float)0;

static float3 nodeVar112 = (float3)0;

static float3 nodeVar113 = (float3)0;

static float nodeVar114 = (float)0;

static float nodeVar115 = (float)0;

static float4 nodeVar116 = (float4)0;

static float4 nodeVar117 = (float4)0;

static float4 nodeVar118 = (float4)0;

static float2 nodeVar119 = (float2)0;

static float2 nodeVar120 = (float2)0;

static float2 nodeVar121 = (float2)0;

static float nodeVar122 = (float)0;

static float3 nodeVar123 = (float3)0;

static float3 nodeVar124 = (float3)0;

static float nodeVar125 = (float)0;

static float nodeVar126 = (float)0;

static float4 nodeVar127 = (float4)0;

static float4 nodeVar128 = (float4)0;

static float4 nodeVar129 = (float4)0;

static float2 nodeVar130 = (float2)0;

static float2 nodeVar131 = (float2)0;

static float2 nodeVar132 = (float2)0;

static float nodeVar133 = (float)0;

static float3 nodeVar134 = (float3)0;

static float3 nodeVar135 = (float3)0;

static float nodeVar136 = (float)0;

static float nodeVar137 = (float)0;

static float4 nodeVar138 = (float4)0;

static float4 nodeVar139 = (float4)0;

static float4 nodeVar140 = (float4)0;

static float2 nodeVar141 = (float2)0;

static float2 nodeVar142 = (float2)0;

static float2 nodeVar143 = (float2)0;

static float nodeVar144 = (float)0;

static float3 nodeVar145 = (float3)0;

static float3 nodeVar146 = (float3)0;

static float nodeVar147 = (float)0;

static float nodeVar148 = (float)0;

static float4 nodeVar149 = (float4)0;

static float4 nodeVar150 = (float4)0;

static float4 nodeVar151 = (float4)0;

static float2 nodeVar152 = (float2)0;

static float2 nodeVar153 = (float2)0;

static float2 nodeVar154 = (float2)0;

static float nodeVar155 = (float)0;

static float3 nodeVar156 = (float3)0;

static float3 nodeVar157 = (float3)0;

static float nodeVar158 = (float)0;

static float nodeVar159 = (float)0;

static float4 nodeVar160 = (float4)0;

static float4 nodeVar161 = (float4)0;

static float4 nodeVar162 = (float4)0;

static float2 nodeVar163 = (float2)0;

static float2 nodeVar164 = (float2)0;

static float2 nodeVar165 = (float2)0;

static float nodeVar166 = (float)0;

static float3 nodeVar167 = (float3)0;

static float3 nodeVar168 = (float3)0;

static float nodeVar169 = (float)0;

static float nodeVar170 = (float)0;

static float4 nodeVar171 = (float4)0;

static float4 nodeVar172 = (float4)0;

static float4 nodeVar173 = (float4)0;

static float2 nodeVar174 = (float2)0;

static float2 nodeVar175 = (float2)0;

static float2 nodeVar176 = (float2)0;

static float nodeVar177 = (float)0;

static float nodeVar178 = (float)0;

static float nodeVar179 = (float)0;

static float nodeVar180 = (float)0;

static float3 nodeVar181 = (float3)0;

static float3 nodeVar182 = (float3)0;

static float3 nodeVar183 = (float3)0;

static float nodeVar184 = (float)0;

static float nodeVar185 = (float)0;

static float nodeVar186 = (float)0;

static float nodeVar187 = (float)0;

static float nodeVar188 = (float)0;

static float nodeVar189 = (float)0;

static float4 nodeVar190 = (float4)0;

static float4 nodeVar191 = (float4)0;

static float nodeVar192 = (float)0;

static float4 nodeVar193 = (float4)0;

static float4 nodeVar194 = (float4)0;

static float4 nodeVar195 = (float4)0;

static float4 nodeVar196 = (float4)0;

static float nodeVar197 = (float)0;

static float4 nodeVar198 = (float4)0;

static float4 nodeVar199 = (float4)0;

static float4 nodeVar200 = (float4)0;

static float4 nodeVar201 = (float4)0;

static float nodeVar202 = (float)0;

static float4 nodeVar203 = (float4)0;

static float4 nodeVar204 = (float4)0;

static float4 nodeVar205 = (float4)0;

static float4 nodeVar206 = (float4)0;

static float nodeVar207 = (float)0;

static float4 nodeVar208 = (float4)0;

static float4 nodeVar209 = (float4)0;

static float4 nodeVar210 = (float4)0;

static float4 nodeVar211 = (float4)0;

static float4 nodeVar212 = (float4)0;

static float3 nodeVar213 = (float3)0;

static float3 nodeVar214 = (float3)0;

static float3 nodeVar215 = (float3)0;

static float nodeVar216 = (float)0;

static float nodeVar217 = (float)0;

static float nodeVar218 = (float)0;

static float nodeVar219 = (float)0;

static float nodeVar220 = (float)0;

static float nodeVar221 = (float)0;

static float4 nodeVar222 = (float4)0;

static float4 nodeVar223 = (float4)0;

static float nodeVar224 = (float)0;

static float2 nodeVar225 = (float2)0;

static float2 nodeVar226 = (float2)0;

static float2 nodeVar227 = (float2)0;

static float2 nodeVar228 = (float2)0;

static float nodeVar229 = (float)0;

static float2 nodeVar230 = (float2)0;

static float2 nodeVar231 = (float2)0;

static float2 nodeVar232 = (float2)0;

static float2 nodeVar233 = (float2)0;

static float nodeVar234 = (float)0;

static float2 nodeVar235 = (float2)0;

static float2 nodeVar236 = (float2)0;

static float2 nodeVar237 = (float2)0;

static float2 nodeVar238 = (float2)0;

static float nodeVar239 = (float)0;

static float2 nodeVar240 = (float2)0;

static float2 nodeVar241 = (float2)0;

static float2 nodeVar242 = (float2)0;

static float2 nodeVar243 = (float2)0;

static float4 nodeVar244 = (float4)0;

static float3 nodeVar245 = (float3)0;

static float3 nodeVar246 = (float3)0;

static float3 nodeVar247 = (float3)0;

static float nodeVar248 = (float)0;

static float nodeVar249 = (float)0;

static float nodeVar250 = (float)0;

static float nodeVar251 = (float)0;

static float nodeVar252 = (float)0;

static float nodeVar253 = (float)0;

static float4 nodeVar254 = (float4)0;

static float4 nodeVar255 = (float4)0;

static float nodeVar256 = (float)0;

static float4 nodeVar257 = (float4)0;

static float4 nodeVar258 = (float4)0;

static float4 nodeVar259 = (float4)0;

static float4 nodeVar260 = (float4)0;

static float nodeVar261 = (float)0;

static float4 nodeVar262 = (float4)0;

static float4 nodeVar263 = (float4)0;

static float4 nodeVar264 = (float4)0;

static float4 nodeVar265 = (float4)0;

static float nodeVar266 = (float)0;

static float4 nodeVar267 = (float4)0;

static float4 nodeVar268 = (float4)0;

static float4 nodeVar269 = (float4)0;

static float4 nodeVar270 = (float4)0;

static float nodeVar271 = (float)0;

static float4 nodeVar272 = (float4)0;

static float4 nodeVar273 = (float4)0;

static float4 nodeVar274 = (float4)0;

static float4 nodeVar275 = (float4)0;

static float4 nodeVar276 = (float4)0;

static float3 nodeVar277 = (float3)0;

static float3 nodeVar278 = (float3)0;

static float3 nodeVar279 = (float3)0;

static float nodeVar280 = (float)0;

static float nodeVar281 = (float)0;

static float nodeVar282 = (float)0;

static float nodeVar283 = (float)0;

static float nodeVar284 = (float)0;

static float nodeVar285 = (float)0;

static float4 nodeVar286 = (float4)0;

static float4 nodeVar287 = (float4)0;

static float nodeVar288 = (float)0;

static float2 nodeVar289 = (float2)0;

static float2 nodeVar290 = (float2)0;

static float2 nodeVar291 = (float2)0;

static float2 nodeVar292 = (float2)0;

static float nodeVar293 = (float)0;

static float2 nodeVar294 = (float2)0;

static float2 nodeVar295 = (float2)0;

static float2 nodeVar296 = (float2)0;

static float2 nodeVar297 = (float2)0;

static float nodeVar298 = (float)0;

static float2 nodeVar299 = (float2)0;

static float2 nodeVar300 = (float2)0;

static float2 nodeVar301 = (float2)0;

static float2 nodeVar302 = (float2)0;

static float nodeVar303 = (float)0;

static float2 nodeVar304 = (float2)0;

static float2 nodeVar305 = (float2)0;

static float2 nodeVar306 = (float2)0;

static float2 nodeVar307 = (float2)0;

static float4 nodeVar308 = (float4)0;

static float2 nodeVar309 = (float2)0;

static float3 nodeVar310 = (float3)0;

static float nodeVar311 = (float)0;

static float3 nodeVar312 = (float3)0;

static float3 nodeVar313 = (float3)0;

static float nodeVar314 = (float)0;

static float nodeVar315 = (float)0;

static float4 nodeVar316 = (float4)0;

static float4 nodeVar317 = (float4)0;

static float4 nodeVar318 = (float4)0;

static float2 nodeVar319 = (float2)0;

static float2 nodeVar320 = (float2)0;

static float2 nodeVar321 = (float2)0;

static float nodeVar322 = (float)0;

static float3 nodeVar323 = (float3)0;

static float3 nodeVar324 = (float3)0;

static float nodeVar325 = (float)0;

static float nodeVar326 = (float)0;

static float4 nodeVar327 = (float4)0;

static float4 nodeVar328 = (float4)0;

static float4 nodeVar329 = (float4)0;

static float2 nodeVar330 = (float2)0;

static float2 nodeVar331 = (float2)0;

static float2 nodeVar332 = (float2)0;

static float nodeVar333 = (float)0;

static float3 nodeVar334 = (float3)0;

static float3 nodeVar335 = (float3)0;

static float nodeVar336 = (float)0;

static float nodeVar337 = (float)0;

static float4 nodeVar338 = (float4)0;

static float4 nodeVar339 = (float4)0;

static float4 nodeVar340 = (float4)0;

static float2 nodeVar341 = (float2)0;

static float2 nodeVar342 = (float2)0;

static float2 nodeVar343 = (float2)0;

static float nodeVar344 = (float)0;

static float3 nodeVar345 = (float3)0;

static float3 nodeVar346 = (float3)0;

static float nodeVar347 = (float)0;

static float nodeVar348 = (float)0;

static float4 nodeVar349 = (float4)0;

static float4 nodeVar350 = (float4)0;

static float4 nodeVar351 = (float4)0;

static float2 nodeVar352 = (float2)0;

static float2 nodeVar353 = (float2)0;

static float2 nodeVar354 = (float2)0;

static float nodeVar355 = (float)0;

static float3 nodeVar356 = (float3)0;

static float3 nodeVar357 = (float3)0;

static float nodeVar358 = (float)0;

static float nodeVar359 = (float)0;

static float4 nodeVar360 = (float4)0;

static float4 nodeVar361 = (float4)0;

static float4 nodeVar362 = (float4)0;

static float2 nodeVar363 = (float2)0;

static float2 nodeVar364 = (float2)0;

static float2 nodeVar365 = (float2)0;

static float nodeVar366 = (float)0;

static float3 nodeVar367 = (float3)0;

static float3 nodeVar368 = (float3)0;

static float nodeVar369 = (float)0;

static float nodeVar370 = (float)0;

static float4 nodeVar371 = (float4)0;

static float4 nodeVar372 = (float4)0;

static float4 nodeVar373 = (float4)0;

static float2 nodeVar374 = (float2)0;

static float2 nodeVar375 = (float2)0;

static float2 nodeVar376 = (float2)0;

static float nodeVar377 = (float)0;

float3 atmoMuTexel(float mu, float r, float n);

float3 atmoBsplineTaps(float c);

float atmoSkyRayleighPhase(float nu, float k);

float atmoCornetteShanks(float nu, float g);

float atmoSkyShadow(float3 dir, float3 light, float depth, float softness);

float atmoMuSUnit(float muS);

float4 atmoBsplineWeights(float f);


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


[shader("compute")]
[numthreads(1, 1, 1)]
void main(uint3 globalId : SV_DispatchThreadID, uint3 workgroupId : SV_GroupID, uint3 localId : SV_GroupThreadID) {
let numWorkgroups = WorkgroupCount();

	
	

	
	instanceIndex = globalId.x
		+ globalId.y * ( 1 * numWorkgroups.x )
		+ globalId.z * ( 1 * numWorkgroups.x ) * ( 1 * numWorkgroups.y );

	
	


	
	if (( instanceIndex >= object.nodeUniform25 )) { return; }

	nodeVar0 = normalize( float2( ( object.nodeUniform0.x + 0.00001 ), object.nodeUniform0.z ) );
	nodeVar1 = float3( 0.0, 0.0, 0.0 );
	let nodeConst0 = float3( ( ( ( nodeVar0.x * 1.0 ) - ( nodeVar0.y * 0.0 ) ) * 0.49999999999999994 ), 0.8660254037844387, ( ( ( nodeVar0.x * 0.0 ) + ( nodeVar0.y * 1.0 ) ) * 0.49999999999999994 ) );
	nodeVar2 = atmoMuTexel( nodeConst0.y, object.nodeUniform1, 512.0 );
	nodeVar3 = atmoBsplineTaps( nodeVar2.x );
	nodeVar4 = ( clamp( nodeVar3.x, nodeVar2.y, nodeVar2.z ) / 512.0 );
	nodeVar5 = ( clamp( nodeVar3.y, nodeVar2.y, nodeVar2.z ) / 512.0 );
	let nodeConst1 = float2( nodeVar5, 0.25 );
	nodeVar6 = textureSampleLevel( nodeUniform2, nodeUniform2_sampler, nodeConst1, 0.0 );
	let nodeConst2 = float2( nodeVar4, 0.25 );
	nodeVar7 = textureSampleLevel( nodeUniform2, nodeUniform2_sampler, nodeConst2, 0.0 );
	nodeVar8 = lerp( nodeVar6, nodeVar7, nodeVar3.z );
	let nodeConst3 = float2( nodeVar5, 0.25 );
	nodeVar9 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst3, 0.0 ).xy;
	let nodeConst4 = float2( nodeVar4, 0.25 );
	nodeVar10 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst4, 0.0 ).xy;
	nodeVar11 = lerp( nodeVar9, nodeVar10, nodeVar3.z );
	nodeVar12 = dot( nodeConst0, object.nodeUniform0 );
	nodeVar13 = atmoMuTexel( nodeConst0.y, object.nodeUniform1, 512.0 );
	nodeVar14 = atmoBsplineTaps( nodeVar13.x );
	nodeVar15 = ( clamp( nodeVar14.x, nodeVar13.y, nodeVar13.z ) / 512.0 );
	nodeVar16 = ( clamp( nodeVar14.y, nodeVar13.y, nodeVar13.z ) / 512.0 );
	let nodeConst5 = float2( nodeVar16, 0.75 );
	nodeVar17 = textureSampleLevel( nodeUniform2, nodeUniform2_sampler, nodeConst5, 0.0 );
	let nodeConst6 = float2( nodeVar15, 0.75 );
	nodeVar18 = textureSampleLevel( nodeUniform2, nodeUniform2_sampler, nodeConst6, 0.0 );
	nodeVar19 = lerp( nodeVar17, nodeVar18, nodeVar14.z );
	let nodeConst7 = float2( nodeVar16, 0.75 );
	nodeVar20 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst7, 0.0 ).xy;
	let nodeConst8 = float2( nodeVar15, 0.75 );
	nodeVar21 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst8, 0.0 ).xy;
	nodeVar22 = lerp( nodeVar20, nodeVar21, nodeVar14.z );
	nodeVar23 = dot( nodeConst0, object.nodeUniform4 );
	nodeVar1 = ( nodeVar1 + ( ( ( ( ( ( nodeVar8.xyz * float3( atmoSkyRayleighPhase( nodeVar12, object.nodeUniform5 ) ) ) + ( float3( nodeVar8.w, nodeVar11.x, nodeVar11.y ) * float3( atmoCornetteShanks( nodeVar12, object.nodeUniform6 ) ) ) ) * float3( atmoSkyShadow( nodeConst0, object.nodeUniform0, object.nodeUniform7, ( object.nodeUniform8 * 0.017453292519943295 ) ) ) ) * object.nodeUniform9 ) * float3( object.nodeUniform10 ) ) + ( ( ( ( ( ( nodeVar19.xyz * float3( object.nodeUniform11 ) ) * float3( atmoSkyRayleighPhase( nodeVar23, object.nodeUniform5 ) ) ) + ( ( float3( nodeVar19.w, nodeVar22.x, nodeVar22.y ) * float3( object.nodeUniform12 ) ) * float3( atmoCornetteShanks( nodeVar23, object.nodeUniform6 ) ) ) ) * float3( atmoSkyShadow( nodeConst0, object.nodeUniform4, object.nodeUniform7, ( object.nodeUniform8 * 0.017453292519943295 ) ) ) ) * object.nodeUniform13 ) * float3( object.nodeUniform14 ) ) ) );
	let nodeConst9 = float3( ( ( ( nodeVar0.x * 0.0 ) - ( nodeVar0.y * 1.0 ) ) * 0.49999999999999994 ), 0.8660254037844387, ( ( ( nodeVar0.x * 1.0 ) + ( nodeVar0.y * 0.0 ) ) * 0.49999999999999994 ) );
	nodeVar24 = atmoMuTexel( nodeConst9.y, object.nodeUniform1, 512.0 );
	nodeVar25 = atmoBsplineTaps( nodeVar24.x );
	nodeVar26 = ( clamp( nodeVar25.x, nodeVar24.y, nodeVar24.z ) / 512.0 );
	nodeVar27 = ( clamp( nodeVar25.y, nodeVar24.y, nodeVar24.z ) / 512.0 );
	let nodeConst10 = float2( nodeVar27, 0.25 );
	nodeVar28 = textureSampleLevel( nodeUniform2, nodeUniform2_sampler, nodeConst10, 0.0 );
	let nodeConst11 = float2( nodeVar26, 0.25 );
	nodeVar29 = textureSampleLevel( nodeUniform2, nodeUniform2_sampler, nodeConst11, 0.0 );
	nodeVar30 = lerp( nodeVar28, nodeVar29, nodeVar25.z );
	let nodeConst12 = float2( nodeVar27, 0.25 );
	nodeVar31 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst12, 0.0 ).xy;
	let nodeConst13 = float2( nodeVar26, 0.25 );
	nodeVar32 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst13, 0.0 ).xy;
	nodeVar33 = lerp( nodeVar31, nodeVar32, nodeVar25.z );
	nodeVar34 = dot( nodeConst9, object.nodeUniform0 );
	nodeVar35 = atmoMuTexel( nodeConst9.y, object.nodeUniform1, 512.0 );
	nodeVar36 = atmoBsplineTaps( nodeVar35.x );
	nodeVar37 = ( clamp( nodeVar36.x, nodeVar35.y, nodeVar35.z ) / 512.0 );
	nodeVar38 = ( clamp( nodeVar36.y, nodeVar35.y, nodeVar35.z ) / 512.0 );
	let nodeConst14 = float2( nodeVar38, 0.75 );
	nodeVar39 = textureSampleLevel( nodeUniform2, nodeUniform2_sampler, nodeConst14, 0.0 );
	let nodeConst15 = float2( nodeVar37, 0.75 );
	nodeVar40 = textureSampleLevel( nodeUniform2, nodeUniform2_sampler, nodeConst15, 0.0 );
	nodeVar41 = lerp( nodeVar39, nodeVar40, nodeVar36.z );
	let nodeConst16 = float2( nodeVar38, 0.75 );
	nodeVar42 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst16, 0.0 ).xy;
	let nodeConst17 = float2( nodeVar37, 0.75 );
	nodeVar43 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst17, 0.0 ).xy;
	nodeVar44 = lerp( nodeVar42, nodeVar43, nodeVar36.z );
	nodeVar45 = dot( nodeConst9, object.nodeUniform4 );
	nodeVar1 = ( nodeVar1 + ( ( ( ( ( ( nodeVar30.xyz * float3( atmoSkyRayleighPhase( nodeVar34, object.nodeUniform5 ) ) ) + ( float3( nodeVar30.w, nodeVar33.x, nodeVar33.y ) * float3( atmoCornetteShanks( nodeVar34, object.nodeUniform6 ) ) ) ) * float3( atmoSkyShadow( nodeConst9, object.nodeUniform0, object.nodeUniform7, ( object.nodeUniform8 * 0.017453292519943295 ) ) ) ) * object.nodeUniform9 ) * float3( object.nodeUniform10 ) ) + ( ( ( ( ( ( nodeVar41.xyz * float3( object.nodeUniform11 ) ) * float3( atmoSkyRayleighPhase( nodeVar45, object.nodeUniform5 ) ) ) + ( ( float3( nodeVar41.w, nodeVar44.x, nodeVar44.y ) * float3( object.nodeUniform12 ) ) * float3( atmoCornetteShanks( nodeVar45, object.nodeUniform6 ) ) ) ) * float3( atmoSkyShadow( nodeConst9, object.nodeUniform4, object.nodeUniform7, ( object.nodeUniform8 * 0.017453292519943295 ) ) ) ) * object.nodeUniform13 ) * float3( object.nodeUniform14 ) ) ) );
	let nodeConst18 = float3( ( ( ( nodeVar0.x * -1.0 ) - ( nodeVar0.y * 0.0 ) ) * 0.49999999999999994 ), 0.8660254037844387, ( ( ( nodeVar0.x * 0.0 ) + ( nodeVar0.y * -1.0 ) ) * 0.49999999999999994 ) );
	nodeVar46 = atmoMuTexel( nodeConst18.y, object.nodeUniform1, 512.0 );
	nodeVar47 = atmoBsplineTaps( nodeVar46.x );
	nodeVar48 = ( clamp( nodeVar47.x, nodeVar46.y, nodeVar46.z ) / 512.0 );
	nodeVar49 = ( clamp( nodeVar47.y, nodeVar46.y, nodeVar46.z ) / 512.0 );
	let nodeConst19 = float2( nodeVar49, 0.25 );
	nodeVar50 = textureSampleLevel( nodeUniform2, nodeUniform2_sampler, nodeConst19, 0.0 );
	let nodeConst20 = float2( nodeVar48, 0.25 );
	nodeVar51 = textureSampleLevel( nodeUniform2, nodeUniform2_sampler, nodeConst20, 0.0 );
	nodeVar52 = lerp( nodeVar50, nodeVar51, nodeVar47.z );
	let nodeConst21 = float2( nodeVar49, 0.25 );
	nodeVar53 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst21, 0.0 ).xy;
	let nodeConst22 = float2( nodeVar48, 0.25 );
	nodeVar54 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst22, 0.0 ).xy;
	nodeVar55 = lerp( nodeVar53, nodeVar54, nodeVar47.z );
	nodeVar56 = dot( nodeConst18, object.nodeUniform0 );
	nodeVar57 = atmoMuTexel( nodeConst18.y, object.nodeUniform1, 512.0 );
	nodeVar58 = atmoBsplineTaps( nodeVar57.x );
	nodeVar59 = ( clamp( nodeVar58.x, nodeVar57.y, nodeVar57.z ) / 512.0 );
	nodeVar60 = ( clamp( nodeVar58.y, nodeVar57.y, nodeVar57.z ) / 512.0 );
	let nodeConst23 = float2( nodeVar60, 0.75 );
	nodeVar61 = textureSampleLevel( nodeUniform2, nodeUniform2_sampler, nodeConst23, 0.0 );
	let nodeConst24 = float2( nodeVar59, 0.75 );
	nodeVar62 = textureSampleLevel( nodeUniform2, nodeUniform2_sampler, nodeConst24, 0.0 );
	nodeVar63 = lerp( nodeVar61, nodeVar62, nodeVar58.z );
	let nodeConst25 = float2( nodeVar60, 0.75 );
	nodeVar64 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst25, 0.0 ).xy;
	let nodeConst26 = float2( nodeVar59, 0.75 );
	nodeVar65 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst26, 0.0 ).xy;
	nodeVar66 = lerp( nodeVar64, nodeVar65, nodeVar58.z );
	nodeVar67 = dot( nodeConst18, object.nodeUniform4 );
	nodeVar1 = ( nodeVar1 + ( ( ( ( ( ( nodeVar52.xyz * float3( atmoSkyRayleighPhase( nodeVar56, object.nodeUniform5 ) ) ) + ( float3( nodeVar52.w, nodeVar55.x, nodeVar55.y ) * float3( atmoCornetteShanks( nodeVar56, object.nodeUniform6 ) ) ) ) * float3( atmoSkyShadow( nodeConst18, object.nodeUniform0, object.nodeUniform7, ( object.nodeUniform8 * 0.017453292519943295 ) ) ) ) * object.nodeUniform9 ) * float3( object.nodeUniform10 ) ) + ( ( ( ( ( ( nodeVar63.xyz * float3( object.nodeUniform11 ) ) * float3( atmoSkyRayleighPhase( nodeVar67, object.nodeUniform5 ) ) ) + ( ( float3( nodeVar63.w, nodeVar66.x, nodeVar66.y ) * float3( object.nodeUniform12 ) ) * float3( atmoCornetteShanks( nodeVar67, object.nodeUniform6 ) ) ) ) * float3( atmoSkyShadow( nodeConst18, object.nodeUniform4, object.nodeUniform7, ( object.nodeUniform8 * 0.017453292519943295 ) ) ) ) * object.nodeUniform13 ) * float3( object.nodeUniform14 ) ) ) );
	let nodeConst27 = float3( ( ( ( nodeVar0.x * 0.0 ) - ( nodeVar0.y * -1.0 ) ) * 0.49999999999999994 ), 0.8660254037844387, ( ( ( nodeVar0.x * -1.0 ) + ( nodeVar0.y * 0.0 ) ) * 0.49999999999999994 ) );
	nodeVar68 = atmoMuTexel( nodeConst27.y, object.nodeUniform1, 512.0 );
	nodeVar69 = atmoBsplineTaps( nodeVar68.x );
	nodeVar70 = ( clamp( nodeVar69.x, nodeVar68.y, nodeVar68.z ) / 512.0 );
	nodeVar71 = ( clamp( nodeVar69.y, nodeVar68.y, nodeVar68.z ) / 512.0 );
	let nodeConst28 = float2( nodeVar71, 0.25 );
	nodeVar72 = textureSampleLevel( nodeUniform2, nodeUniform2_sampler, nodeConst28, 0.0 );
	let nodeConst29 = float2( nodeVar70, 0.25 );
	nodeVar73 = textureSampleLevel( nodeUniform2, nodeUniform2_sampler, nodeConst29, 0.0 );
	nodeVar74 = lerp( nodeVar72, nodeVar73, nodeVar69.z );
	let nodeConst30 = float2( nodeVar71, 0.25 );
	nodeVar75 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst30, 0.0 ).xy;
	let nodeConst31 = float2( nodeVar70, 0.25 );
	nodeVar76 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst31, 0.0 ).xy;
	nodeVar77 = lerp( nodeVar75, nodeVar76, nodeVar69.z );
	nodeVar78 = dot( nodeConst27, object.nodeUniform0 );
	nodeVar79 = atmoMuTexel( nodeConst27.y, object.nodeUniform1, 512.0 );
	nodeVar80 = atmoBsplineTaps( nodeVar79.x );
	nodeVar81 = ( clamp( nodeVar80.x, nodeVar79.y, nodeVar79.z ) / 512.0 );
	nodeVar82 = ( clamp( nodeVar80.y, nodeVar79.y, nodeVar79.z ) / 512.0 );
	let nodeConst32 = float2( nodeVar82, 0.75 );
	nodeVar83 = textureSampleLevel( nodeUniform2, nodeUniform2_sampler, nodeConst32, 0.0 );
	let nodeConst33 = float2( nodeVar81, 0.75 );
	nodeVar84 = textureSampleLevel( nodeUniform2, nodeUniform2_sampler, nodeConst33, 0.0 );
	nodeVar85 = lerp( nodeVar83, nodeVar84, nodeVar80.z );
	let nodeConst34 = float2( nodeVar82, 0.75 );
	nodeVar86 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst34, 0.0 ).xy;
	let nodeConst35 = float2( nodeVar81, 0.75 );
	nodeVar87 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst35, 0.0 ).xy;
	nodeVar88 = lerp( nodeVar86, nodeVar87, nodeVar80.z );
	nodeVar89 = dot( nodeConst27, object.nodeUniform4 );
	nodeVar1 = ( nodeVar1 + ( ( ( ( ( ( nodeVar74.xyz * float3( atmoSkyRayleighPhase( nodeVar78, object.nodeUniform5 ) ) ) + ( float3( nodeVar74.w, nodeVar77.x, nodeVar77.y ) * float3( atmoCornetteShanks( nodeVar78, object.nodeUniform6 ) ) ) ) * float3( atmoSkyShadow( nodeConst27, object.nodeUniform0, object.nodeUniform7, ( object.nodeUniform8 * 0.017453292519943295 ) ) ) ) * object.nodeUniform9 ) * float3( object.nodeUniform10 ) ) + ( ( ( ( ( ( nodeVar85.xyz * float3( object.nodeUniform11 ) ) * float3( atmoSkyRayleighPhase( nodeVar89, object.nodeUniform5 ) ) ) + ( ( float3( nodeVar85.w, nodeVar88.x, nodeVar88.y ) * float3( object.nodeUniform12 ) ) * float3( atmoCornetteShanks( nodeVar89, object.nodeUniform6 ) ) ) ) * float3( atmoSkyShadow( nodeConst27, object.nodeUniform4, object.nodeUniform7, ( object.nodeUniform8 * 0.017453292519943295 ) ) ) ) * object.nodeUniform13 ) * float3( object.nodeUniform14 ) ) ) );
	let nodeConst36 = float3( ( ( ( nodeVar0.x * 1.0 ) - ( nodeVar0.y * 0.0 ) ) * 0.8660254037844386 ), 0.5000000000000001, ( ( ( nodeVar0.x * 0.0 ) + ( nodeVar0.y * 1.0 ) ) * 0.8660254037844386 ) );
	nodeVar90 = atmoMuTexel( nodeConst36.y, object.nodeUniform1, 512.0 );
	nodeVar91 = atmoBsplineTaps( nodeVar90.x );
	nodeVar92 = ( clamp( nodeVar91.x, nodeVar90.y, nodeVar90.z ) / 512.0 );
	nodeVar93 = ( clamp( nodeVar91.y, nodeVar90.y, nodeVar90.z ) / 512.0 );
	let nodeConst37 = float2( nodeVar93, 0.25 );
	nodeVar94 = textureSampleLevel( nodeUniform2, nodeUniform2_sampler, nodeConst37, 0.0 );
	let nodeConst38 = float2( nodeVar92, 0.25 );
	nodeVar95 = textureSampleLevel( nodeUniform2, nodeUniform2_sampler, nodeConst38, 0.0 );
	nodeVar96 = lerp( nodeVar94, nodeVar95, nodeVar91.z );
	let nodeConst39 = float2( nodeVar93, 0.25 );
	nodeVar97 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst39, 0.0 ).xy;
	let nodeConst40 = float2( nodeVar92, 0.25 );
	nodeVar98 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst40, 0.0 ).xy;
	nodeVar99 = lerp( nodeVar97, nodeVar98, nodeVar91.z );
	nodeVar100 = dot( nodeConst36, object.nodeUniform0 );
	nodeVar101 = atmoMuTexel( nodeConst36.y, object.nodeUniform1, 512.0 );
	nodeVar102 = atmoBsplineTaps( nodeVar101.x );
	nodeVar103 = ( clamp( nodeVar102.x, nodeVar101.y, nodeVar101.z ) / 512.0 );
	nodeVar104 = ( clamp( nodeVar102.y, nodeVar101.y, nodeVar101.z ) / 512.0 );
	let nodeConst41 = float2( nodeVar104, 0.75 );
	nodeVar105 = textureSampleLevel( nodeUniform2, nodeUniform2_sampler, nodeConst41, 0.0 );
	let nodeConst42 = float2( nodeVar103, 0.75 );
	nodeVar106 = textureSampleLevel( nodeUniform2, nodeUniform2_sampler, nodeConst42, 0.0 );
	nodeVar107 = lerp( nodeVar105, nodeVar106, nodeVar102.z );
	let nodeConst43 = float2( nodeVar104, 0.75 );
	nodeVar108 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst43, 0.0 ).xy;
	let nodeConst44 = float2( nodeVar103, 0.75 );
	nodeVar109 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst44, 0.0 ).xy;
	nodeVar110 = lerp( nodeVar108, nodeVar109, nodeVar102.z );
	nodeVar111 = dot( nodeConst36, object.nodeUniform4 );
	nodeVar1 = ( nodeVar1 + ( ( ( ( ( ( nodeVar96.xyz * float3( atmoSkyRayleighPhase( nodeVar100, object.nodeUniform5 ) ) ) + ( float3( nodeVar96.w, nodeVar99.x, nodeVar99.y ) * float3( atmoCornetteShanks( nodeVar100, object.nodeUniform6 ) ) ) ) * float3( atmoSkyShadow( nodeConst36, object.nodeUniform0, object.nodeUniform7, ( object.nodeUniform8 * 0.017453292519943295 ) ) ) ) * object.nodeUniform9 ) * float3( object.nodeUniform10 ) ) + ( ( ( ( ( ( nodeVar107.xyz * float3( object.nodeUniform11 ) ) * float3( atmoSkyRayleighPhase( nodeVar111, object.nodeUniform5 ) ) ) + ( ( float3( nodeVar107.w, nodeVar110.x, nodeVar110.y ) * float3( object.nodeUniform12 ) ) * float3( atmoCornetteShanks( nodeVar111, object.nodeUniform6 ) ) ) ) * float3( atmoSkyShadow( nodeConst36, object.nodeUniform4, object.nodeUniform7, ( object.nodeUniform8 * 0.017453292519943295 ) ) ) ) * object.nodeUniform13 ) * float3( object.nodeUniform14 ) ) ) );
	let nodeConst45 = float3( ( ( ( nodeVar0.x * 0.0 ) - ( nodeVar0.y * 1.0 ) ) * 0.8660254037844386 ), 0.5000000000000001, ( ( ( nodeVar0.x * 1.0 ) + ( nodeVar0.y * 0.0 ) ) * 0.8660254037844386 ) );
	nodeVar112 = atmoMuTexel( nodeConst45.y, object.nodeUniform1, 512.0 );
	nodeVar113 = atmoBsplineTaps( nodeVar112.x );
	nodeVar114 = ( clamp( nodeVar113.x, nodeVar112.y, nodeVar112.z ) / 512.0 );
	nodeVar115 = ( clamp( nodeVar113.y, nodeVar112.y, nodeVar112.z ) / 512.0 );
	let nodeConst46 = float2( nodeVar115, 0.25 );
	nodeVar116 = textureSampleLevel( nodeUniform2, nodeUniform2_sampler, nodeConst46, 0.0 );
	let nodeConst47 = float2( nodeVar114, 0.25 );
	nodeVar117 = textureSampleLevel( nodeUniform2, nodeUniform2_sampler, nodeConst47, 0.0 );
	nodeVar118 = lerp( nodeVar116, nodeVar117, nodeVar113.z );
	let nodeConst48 = float2( nodeVar115, 0.25 );
	nodeVar119 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst48, 0.0 ).xy;
	let nodeConst49 = float2( nodeVar114, 0.25 );
	nodeVar120 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst49, 0.0 ).xy;
	nodeVar121 = lerp( nodeVar119, nodeVar120, nodeVar113.z );
	nodeVar122 = dot( nodeConst45, object.nodeUniform0 );
	nodeVar123 = atmoMuTexel( nodeConst45.y, object.nodeUniform1, 512.0 );
	nodeVar124 = atmoBsplineTaps( nodeVar123.x );
	nodeVar125 = ( clamp( nodeVar124.x, nodeVar123.y, nodeVar123.z ) / 512.0 );
	nodeVar126 = ( clamp( nodeVar124.y, nodeVar123.y, nodeVar123.z ) / 512.0 );
	let nodeConst50 = float2( nodeVar126, 0.75 );
	nodeVar127 = textureSampleLevel( nodeUniform2, nodeUniform2_sampler, nodeConst50, 0.0 );
	let nodeConst51 = float2( nodeVar125, 0.75 );
	nodeVar128 = textureSampleLevel( nodeUniform2, nodeUniform2_sampler, nodeConst51, 0.0 );
	nodeVar129 = lerp( nodeVar127, nodeVar128, nodeVar124.z );
	let nodeConst52 = float2( nodeVar126, 0.75 );
	nodeVar130 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst52, 0.0 ).xy;
	let nodeConst53 = float2( nodeVar125, 0.75 );
	nodeVar131 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst53, 0.0 ).xy;
	nodeVar132 = lerp( nodeVar130, nodeVar131, nodeVar124.z );
	nodeVar133 = dot( nodeConst45, object.nodeUniform4 );
	nodeVar1 = ( nodeVar1 + ( ( ( ( ( ( nodeVar118.xyz * float3( atmoSkyRayleighPhase( nodeVar122, object.nodeUniform5 ) ) ) + ( float3( nodeVar118.w, nodeVar121.x, nodeVar121.y ) * float3( atmoCornetteShanks( nodeVar122, object.nodeUniform6 ) ) ) ) * float3( atmoSkyShadow( nodeConst45, object.nodeUniform0, object.nodeUniform7, ( object.nodeUniform8 * 0.017453292519943295 ) ) ) ) * object.nodeUniform9 ) * float3( object.nodeUniform10 ) ) + ( ( ( ( ( ( nodeVar129.xyz * float3( object.nodeUniform11 ) ) * float3( atmoSkyRayleighPhase( nodeVar133, object.nodeUniform5 ) ) ) + ( ( float3( nodeVar129.w, nodeVar132.x, nodeVar132.y ) * float3( object.nodeUniform12 ) ) * float3( atmoCornetteShanks( nodeVar133, object.nodeUniform6 ) ) ) ) * float3( atmoSkyShadow( nodeConst45, object.nodeUniform4, object.nodeUniform7, ( object.nodeUniform8 * 0.017453292519943295 ) ) ) ) * object.nodeUniform13 ) * float3( object.nodeUniform14 ) ) ) );
	let nodeConst54 = float3( ( ( ( nodeVar0.x * -1.0 ) - ( nodeVar0.y * 0.0 ) ) * 0.8660254037844386 ), 0.5000000000000001, ( ( ( nodeVar0.x * 0.0 ) + ( nodeVar0.y * -1.0 ) ) * 0.8660254037844386 ) );
	nodeVar134 = atmoMuTexel( nodeConst54.y, object.nodeUniform1, 512.0 );
	nodeVar135 = atmoBsplineTaps( nodeVar134.x );
	nodeVar136 = ( clamp( nodeVar135.x, nodeVar134.y, nodeVar134.z ) / 512.0 );
	nodeVar137 = ( clamp( nodeVar135.y, nodeVar134.y, nodeVar134.z ) / 512.0 );
	let nodeConst55 = float2( nodeVar137, 0.25 );
	nodeVar138 = textureSampleLevel( nodeUniform2, nodeUniform2_sampler, nodeConst55, 0.0 );
	let nodeConst56 = float2( nodeVar136, 0.25 );
	nodeVar139 = textureSampleLevel( nodeUniform2, nodeUniform2_sampler, nodeConst56, 0.0 );
	nodeVar140 = lerp( nodeVar138, nodeVar139, nodeVar135.z );
	let nodeConst57 = float2( nodeVar137, 0.25 );
	nodeVar141 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst57, 0.0 ).xy;
	let nodeConst58 = float2( nodeVar136, 0.25 );
	nodeVar142 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst58, 0.0 ).xy;
	nodeVar143 = lerp( nodeVar141, nodeVar142, nodeVar135.z );
	nodeVar144 = dot( nodeConst54, object.nodeUniform0 );
	nodeVar145 = atmoMuTexel( nodeConst54.y, object.nodeUniform1, 512.0 );
	nodeVar146 = atmoBsplineTaps( nodeVar145.x );
	nodeVar147 = ( clamp( nodeVar146.x, nodeVar145.y, nodeVar145.z ) / 512.0 );
	nodeVar148 = ( clamp( nodeVar146.y, nodeVar145.y, nodeVar145.z ) / 512.0 );
	let nodeConst59 = float2( nodeVar148, 0.75 );
	nodeVar149 = textureSampleLevel( nodeUniform2, nodeUniform2_sampler, nodeConst59, 0.0 );
	let nodeConst60 = float2( nodeVar147, 0.75 );
	nodeVar150 = textureSampleLevel( nodeUniform2, nodeUniform2_sampler, nodeConst60, 0.0 );
	nodeVar151 = lerp( nodeVar149, nodeVar150, nodeVar146.z );
	let nodeConst61 = float2( nodeVar148, 0.75 );
	nodeVar152 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst61, 0.0 ).xy;
	let nodeConst62 = float2( nodeVar147, 0.75 );
	nodeVar153 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst62, 0.0 ).xy;
	nodeVar154 = lerp( nodeVar152, nodeVar153, nodeVar146.z );
	nodeVar155 = dot( nodeConst54, object.nodeUniform4 );
	nodeVar1 = ( nodeVar1 + ( ( ( ( ( ( nodeVar140.xyz * float3( atmoSkyRayleighPhase( nodeVar144, object.nodeUniform5 ) ) ) + ( float3( nodeVar140.w, nodeVar143.x, nodeVar143.y ) * float3( atmoCornetteShanks( nodeVar144, object.nodeUniform6 ) ) ) ) * float3( atmoSkyShadow( nodeConst54, object.nodeUniform0, object.nodeUniform7, ( object.nodeUniform8 * 0.017453292519943295 ) ) ) ) * object.nodeUniform9 ) * float3( object.nodeUniform10 ) ) + ( ( ( ( ( ( nodeVar151.xyz * float3( object.nodeUniform11 ) ) * float3( atmoSkyRayleighPhase( nodeVar155, object.nodeUniform5 ) ) ) + ( ( float3( nodeVar151.w, nodeVar154.x, nodeVar154.y ) * float3( object.nodeUniform12 ) ) * float3( atmoCornetteShanks( nodeVar155, object.nodeUniform6 ) ) ) ) * float3( atmoSkyShadow( nodeConst54, object.nodeUniform4, object.nodeUniform7, ( object.nodeUniform8 * 0.017453292519943295 ) ) ) ) * object.nodeUniform13 ) * float3( object.nodeUniform14 ) ) ) );
	let nodeConst63 = float3( ( ( ( nodeVar0.x * 0.0 ) - ( nodeVar0.y * -1.0 ) ) * 0.8660254037844386 ), 0.5000000000000001, ( ( ( nodeVar0.x * -1.0 ) + ( nodeVar0.y * 0.0 ) ) * 0.8660254037844386 ) );
	nodeVar156 = atmoMuTexel( nodeConst63.y, object.nodeUniform1, 512.0 );
	nodeVar157 = atmoBsplineTaps( nodeVar156.x );
	nodeVar158 = ( clamp( nodeVar157.x, nodeVar156.y, nodeVar156.z ) / 512.0 );
	nodeVar159 = ( clamp( nodeVar157.y, nodeVar156.y, nodeVar156.z ) / 512.0 );
	let nodeConst64 = float2( nodeVar159, 0.25 );
	nodeVar160 = textureSampleLevel( nodeUniform2, nodeUniform2_sampler, nodeConst64, 0.0 );
	let nodeConst65 = float2( nodeVar158, 0.25 );
	nodeVar161 = textureSampleLevel( nodeUniform2, nodeUniform2_sampler, nodeConst65, 0.0 );
	nodeVar162 = lerp( nodeVar160, nodeVar161, nodeVar157.z );
	let nodeConst66 = float2( nodeVar159, 0.25 );
	nodeVar163 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst66, 0.0 ).xy;
	let nodeConst67 = float2( nodeVar158, 0.25 );
	nodeVar164 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst67, 0.0 ).xy;
	nodeVar165 = lerp( nodeVar163, nodeVar164, nodeVar157.z );
	nodeVar166 = dot( nodeConst63, object.nodeUniform0 );
	nodeVar167 = atmoMuTexel( nodeConst63.y, object.nodeUniform1, 512.0 );
	nodeVar168 = atmoBsplineTaps( nodeVar167.x );
	nodeVar169 = ( clamp( nodeVar168.x, nodeVar167.y, nodeVar167.z ) / 512.0 );
	nodeVar170 = ( clamp( nodeVar168.y, nodeVar167.y, nodeVar167.z ) / 512.0 );
	let nodeConst68 = float2( nodeVar170, 0.75 );
	nodeVar171 = textureSampleLevel( nodeUniform2, nodeUniform2_sampler, nodeConst68, 0.0 );
	let nodeConst69 = float2( nodeVar169, 0.75 );
	nodeVar172 = textureSampleLevel( nodeUniform2, nodeUniform2_sampler, nodeConst69, 0.0 );
	nodeVar173 = lerp( nodeVar171, nodeVar172, nodeVar168.z );
	let nodeConst70 = float2( nodeVar170, 0.75 );
	nodeVar174 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst70, 0.0 ).xy;
	let nodeConst71 = float2( nodeVar169, 0.75 );
	nodeVar175 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst71, 0.0 ).xy;
	nodeVar176 = lerp( nodeVar174, nodeVar175, nodeVar168.z );
	nodeVar177 = dot( nodeConst63, object.nodeUniform4 );
	nodeVar1 = ( nodeVar1 + ( ( ( ( ( ( nodeVar162.xyz * float3( atmoSkyRayleighPhase( nodeVar166, object.nodeUniform5 ) ) ) + ( float3( nodeVar162.w, nodeVar165.x, nodeVar165.y ) * float3( atmoCornetteShanks( nodeVar166, object.nodeUniform6 ) ) ) ) * float3( atmoSkyShadow( nodeConst63, object.nodeUniform0, object.nodeUniform7, ( object.nodeUniform8 * 0.017453292519943295 ) ) ) ) * object.nodeUniform9 ) * float3( object.nodeUniform10 ) ) + ( ( ( ( ( ( nodeVar173.xyz * float3( object.nodeUniform11 ) ) * float3( atmoSkyRayleighPhase( nodeVar177, object.nodeUniform5 ) ) ) + ( ( float3( nodeVar173.w, nodeVar176.x, nodeVar176.y ) * float3( object.nodeUniform12 ) ) * float3( atmoCornetteShanks( nodeVar177, object.nodeUniform6 ) ) ) ) * float3( atmoSkyShadow( nodeConst63, object.nodeUniform4, object.nodeUniform7, ( object.nodeUniform8 * 0.017453292519943295 ) ) ) ) * object.nodeUniform13 ) * float3( object.nodeUniform14 ) ) ) );
	let nodeConst72 = ( ( object.nodeUniform15 * float3( max( object.nodeUniform16.y, 0.0 ) ) ) * float3( 0.3183098861837907 ) );
	nodeVar178 = dot( nodeConst72, float3( 0.2126, 0.7152, 0.0722 ) );
	let nodeConst73 = ( nodeVar1 * float3( 0.125 ) );
	nodeVar179 = ( ( ( ( nodeVar178 * object.nodeUniform17 ) * 2.0 ) / max( ( ( nodeVar178 * ( ( object.nodeUniform17 * object.nodeUniform18 ) + 1.0 ) ) + dot( nodeConst73, float3( 0.2126, 0.7152, 0.0722 ) ) ), 1e-20 ) ) * ( 1.0 - object.nodeUniform19 ) );
	nodeVar180 = ( dot( object.nodeUniform15, float3( 0.2126, 0.7152, 0.0722 ) ) * 0.3183098861837907 );
	nodeVar181 = atmoBsplineTaps( ( ( atmoMuSUnit( object.nodeUniform0.y ) * 88.0 ) + 0.5 ) );
	let nodeConst74 = ( 6360.0 + object.nodeUniform20 );
	nodeVar182 = atmoMuTexel( 1.0, nodeConst74, 96.0 );
	nodeVar183 = atmoBsplineTaps( nodeVar182.x );
	nodeVar184 = clamp( nodeVar181.x, 0.5, 88.5 );
	nodeVar185 = clamp( nodeVar181.y, 0.5, 88.5 );
	nodeVar186 = ( clamp( nodeVar183.x, nodeVar182.y, nodeVar182.z ) / 96.0 );
	nodeVar187 = ( clamp( nodeVar183.y, nodeVar182.y, nodeVar182.z ) / 96.0 );
	nodeVar188 = ( sqrt( clamp( ( ( nodeConst74 - 6360.0 ) / 100.0 ), 0.0, 1.0 ) ) * 20.0 );
	nodeVar189 = floor( nodeVar188 );
	nodeVar190 = atmoBsplineWeights( ( nodeVar188 - nodeVar189 ) );
	nodeVar191 = float4( 0.0, 0.0, 0.0, 0.0 );
	nodeVar192 = ( clamp( ( nodeVar189 + -1.0 ), 0.0, 20.0 ) * 89.0 );
	let nodeConst75 = float2( ( ( nodeVar192 + nodeVar185 ) / 1869.0 ), nodeVar187 );
	nodeVar193 = textureSampleLevel( nodeUniform21, nodeUniform21_sampler, nodeConst75, 0.0 );
	let nodeConst76 = float2( ( ( nodeVar192 + nodeVar184 ) / 1869.0 ), nodeVar187 );
	nodeVar194 = textureSampleLevel( nodeUniform21, nodeUniform21_sampler, nodeConst76, 0.0 );
	let nodeConst77 = float2( ( ( nodeVar192 + nodeVar185 ) / 1869.0 ), nodeVar186 );
	nodeVar195 = textureSampleLevel( nodeUniform21, nodeUniform21_sampler, nodeConst77, 0.0 );
	let nodeConst78 = float2( ( ( nodeVar192 + nodeVar184 ) / 1869.0 ), nodeVar186 );
	nodeVar196 = textureSampleLevel( nodeUniform21, nodeUniform21_sampler, nodeConst78, 0.0 );
	nodeVar191 = ( nodeVar191 + ( lerp( lerp( nodeVar193, nodeVar194, nodeVar181.z ), lerp( nodeVar195, nodeVar196, nodeVar181.z ), nodeVar183.z ) * float4( nodeVar190.x ) ) );
	nodeVar197 = ( clamp( ( nodeVar189 + 0.0 ), 0.0, 20.0 ) * 89.0 );
	let nodeConst79 = float2( ( ( nodeVar197 + nodeVar185 ) / 1869.0 ), nodeVar187 );
	nodeVar198 = textureSampleLevel( nodeUniform21, nodeUniform21_sampler, nodeConst79, 0.0 );
	let nodeConst80 = float2( ( ( nodeVar197 + nodeVar184 ) / 1869.0 ), nodeVar187 );
	nodeVar199 = textureSampleLevel( nodeUniform21, nodeUniform21_sampler, nodeConst80, 0.0 );
	let nodeConst81 = float2( ( ( nodeVar197 + nodeVar185 ) / 1869.0 ), nodeVar186 );
	nodeVar200 = textureSampleLevel( nodeUniform21, nodeUniform21_sampler, nodeConst81, 0.0 );
	let nodeConst82 = float2( ( ( nodeVar197 + nodeVar184 ) / 1869.0 ), nodeVar186 );
	nodeVar201 = textureSampleLevel( nodeUniform21, nodeUniform21_sampler, nodeConst82, 0.0 );
	nodeVar191 = ( nodeVar191 + ( lerp( lerp( nodeVar198, nodeVar199, nodeVar181.z ), lerp( nodeVar200, nodeVar201, nodeVar181.z ), nodeVar183.z ) * float4( nodeVar190.y ) ) );
	nodeVar202 = ( clamp( ( nodeVar189 + 1.0 ), 0.0, 20.0 ) * 89.0 );
	let nodeConst83 = float2( ( ( nodeVar202 + nodeVar185 ) / 1869.0 ), nodeVar187 );
	nodeVar203 = textureSampleLevel( nodeUniform21, nodeUniform21_sampler, nodeConst83, 0.0 );
	let nodeConst84 = float2( ( ( nodeVar202 + nodeVar184 ) / 1869.0 ), nodeVar187 );
	nodeVar204 = textureSampleLevel( nodeUniform21, nodeUniform21_sampler, nodeConst84, 0.0 );
	let nodeConst85 = float2( ( ( nodeVar202 + nodeVar185 ) / 1869.0 ), nodeVar186 );
	nodeVar205 = textureSampleLevel( nodeUniform21, nodeUniform21_sampler, nodeConst85, 0.0 );
	let nodeConst86 = float2( ( ( nodeVar202 + nodeVar184 ) / 1869.0 ), nodeVar186 );
	nodeVar206 = textureSampleLevel( nodeUniform21, nodeUniform21_sampler, nodeConst86, 0.0 );
	nodeVar191 = ( nodeVar191 + ( lerp( lerp( nodeVar203, nodeVar204, nodeVar181.z ), lerp( nodeVar205, nodeVar206, nodeVar181.z ), nodeVar183.z ) * float4( nodeVar190.z ) ) );
	nodeVar207 = ( clamp( ( nodeVar189 + 2.0 ), 0.0, 20.0 ) * 89.0 );
	let nodeConst87 = float2( ( ( nodeVar207 + nodeVar185 ) / 1869.0 ), nodeVar187 );
	nodeVar208 = textureSampleLevel( nodeUniform21, nodeUniform21_sampler, nodeConst87, 0.0 );
	let nodeConst88 = float2( ( ( nodeVar207 + nodeVar184 ) / 1869.0 ), nodeVar187 );
	nodeVar209 = textureSampleLevel( nodeUniform21, nodeUniform21_sampler, nodeConst88, 0.0 );
	let nodeConst89 = float2( ( ( nodeVar207 + nodeVar185 ) / 1869.0 ), nodeVar186 );
	nodeVar210 = textureSampleLevel( nodeUniform21, nodeUniform21_sampler, nodeConst89, 0.0 );
	let nodeConst90 = float2( ( ( nodeVar207 + nodeVar184 ) / 1869.0 ), nodeVar186 );
	nodeVar211 = textureSampleLevel( nodeUniform21, nodeUniform21_sampler, nodeConst90, 0.0 );
	nodeVar191 = ( nodeVar191 + ( lerp( lerp( nodeVar208, nodeVar209, nodeVar181.z ), lerp( nodeVar210, nodeVar211, nodeVar181.z ), nodeVar183.z ) * float4( nodeVar190.w ) ) );
	nodeVar212 = nodeVar191;
	nodeVar213 = atmoBsplineTaps( ( ( atmoMuSUnit( object.nodeUniform0.y ) * 88.0 ) + 0.5 ) );
	nodeVar214 = atmoMuTexel( 1.0, nodeConst74, 96.0 );
	nodeVar215 = atmoBsplineTaps( nodeVar214.x );
	nodeVar216 = clamp( nodeVar213.x, 0.5, 88.5 );
	nodeVar217 = clamp( nodeVar213.y, 0.5, 88.5 );
	nodeVar218 = ( clamp( nodeVar215.x, nodeVar214.y, nodeVar214.z ) / 96.0 );
	nodeVar219 = ( clamp( nodeVar215.y, nodeVar214.y, nodeVar214.z ) / 96.0 );
	nodeVar220 = ( sqrt( clamp( ( ( nodeConst74 - 6360.0 ) / 100.0 ), 0.0, 1.0 ) ) * 20.0 );
	nodeVar221 = floor( nodeVar220 );
	nodeVar222 = atmoBsplineWeights( ( nodeVar220 - nodeVar221 ) );
	nodeVar223 = float4( 0.0, 0.0, 0.0, 0.0 );
	nodeVar224 = ( clamp( ( nodeVar221 + -1.0 ), 0.0, 20.0 ) * 89.0 );
	let nodeConst91 = float2( ( ( nodeVar224 + nodeVar217 ) / 1869.0 ), nodeVar219 );
	nodeVar225 = textureSampleLevel( nodeUniform22, nodeUniform22_sampler, nodeConst91, 0.0 ).xy;
	let nodeConst92 = float2( ( ( nodeVar224 + nodeVar216 ) / 1869.0 ), nodeVar219 );
	nodeVar226 = textureSampleLevel( nodeUniform22, nodeUniform22_sampler, nodeConst92, 0.0 ).xy;
	let nodeConst93 = float2( ( ( nodeVar224 + nodeVar217 ) / 1869.0 ), nodeVar218 );
	nodeVar227 = textureSampleLevel( nodeUniform22, nodeUniform22_sampler, nodeConst93, 0.0 ).xy;
	let nodeConst94 = float2( ( ( nodeVar224 + nodeVar216 ) / 1869.0 ), nodeVar218 );
	nodeVar228 = textureSampleLevel( nodeUniform22, nodeUniform22_sampler, nodeConst94, 0.0 ).xy;
	nodeVar223 = ( nodeVar223 + float4( float3( ( lerp( lerp( nodeVar225, nodeVar226, nodeVar213.z ), lerp( nodeVar227, nodeVar228, nodeVar213.z ), nodeVar215.z ) * float2( nodeVar222.x ) ), 0.0 ), 1.0 ) );
	nodeVar229 = ( clamp( ( nodeVar221 + 0.0 ), 0.0, 20.0 ) * 89.0 );
	let nodeConst95 = float2( ( ( nodeVar229 + nodeVar217 ) / 1869.0 ), nodeVar219 );
	nodeVar230 = textureSampleLevel( nodeUniform22, nodeUniform22_sampler, nodeConst95, 0.0 ).xy;
	let nodeConst96 = float2( ( ( nodeVar229 + nodeVar216 ) / 1869.0 ), nodeVar219 );
	nodeVar231 = textureSampleLevel( nodeUniform22, nodeUniform22_sampler, nodeConst96, 0.0 ).xy;
	let nodeConst97 = float2( ( ( nodeVar229 + nodeVar217 ) / 1869.0 ), nodeVar218 );
	nodeVar232 = textureSampleLevel( nodeUniform22, nodeUniform22_sampler, nodeConst97, 0.0 ).xy;
	let nodeConst98 = float2( ( ( nodeVar229 + nodeVar216 ) / 1869.0 ), nodeVar218 );
	nodeVar233 = textureSampleLevel( nodeUniform22, nodeUniform22_sampler, nodeConst98, 0.0 ).xy;
	nodeVar223 = ( nodeVar223 + float4( float3( ( lerp( lerp( nodeVar230, nodeVar231, nodeVar213.z ), lerp( nodeVar232, nodeVar233, nodeVar213.z ), nodeVar215.z ) * float2( nodeVar222.y ) ), 0.0 ), 1.0 ) );
	nodeVar234 = ( clamp( ( nodeVar221 + 1.0 ), 0.0, 20.0 ) * 89.0 );
	let nodeConst99 = float2( ( ( nodeVar234 + nodeVar217 ) / 1869.0 ), nodeVar219 );
	nodeVar235 = textureSampleLevel( nodeUniform22, nodeUniform22_sampler, nodeConst99, 0.0 ).xy;
	let nodeConst100 = float2( ( ( nodeVar234 + nodeVar216 ) / 1869.0 ), nodeVar219 );
	nodeVar236 = textureSampleLevel( nodeUniform22, nodeUniform22_sampler, nodeConst100, 0.0 ).xy;
	let nodeConst101 = float2( ( ( nodeVar234 + nodeVar217 ) / 1869.0 ), nodeVar218 );
	nodeVar237 = textureSampleLevel( nodeUniform22, nodeUniform22_sampler, nodeConst101, 0.0 ).xy;
	let nodeConst102 = float2( ( ( nodeVar234 + nodeVar216 ) / 1869.0 ), nodeVar218 );
	nodeVar238 = textureSampleLevel( nodeUniform22, nodeUniform22_sampler, nodeConst102, 0.0 ).xy;
	nodeVar223 = ( nodeVar223 + float4( float3( ( lerp( lerp( nodeVar235, nodeVar236, nodeVar213.z ), lerp( nodeVar237, nodeVar238, nodeVar213.z ), nodeVar215.z ) * float2( nodeVar222.z ) ), 0.0 ), 1.0 ) );
	nodeVar239 = ( clamp( ( nodeVar221 + 2.0 ), 0.0, 20.0 ) * 89.0 );
	let nodeConst103 = float2( ( ( nodeVar239 + nodeVar217 ) / 1869.0 ), nodeVar219 );
	nodeVar240 = textureSampleLevel( nodeUniform22, nodeUniform22_sampler, nodeConst103, 0.0 ).xy;
	let nodeConst104 = float2( ( ( nodeVar239 + nodeVar216 ) / 1869.0 ), nodeVar219 );
	nodeVar241 = textureSampleLevel( nodeUniform22, nodeUniform22_sampler, nodeConst104, 0.0 ).xy;
	let nodeConst105 = float2( ( ( nodeVar239 + nodeVar217 ) / 1869.0 ), nodeVar218 );
	nodeVar242 = textureSampleLevel( nodeUniform22, nodeUniform22_sampler, nodeConst105, 0.0 ).xy;
	let nodeConst106 = float2( ( ( nodeVar239 + nodeVar216 ) / 1869.0 ), nodeVar218 );
	nodeVar243 = textureSampleLevel( nodeUniform22, nodeUniform22_sampler, nodeConst106, 0.0 ).xy;
	nodeVar223 = ( nodeVar223 + float4( float3( ( lerp( lerp( nodeVar240, nodeVar241, nodeVar213.z ), lerp( nodeVar242, nodeVar243, nodeVar213.z ), nodeVar215.z ) * float2( nodeVar222.w ) ), 0.0 ), 1.0 ) );
	nodeVar244 = nodeVar223;
	nodeVar245 = atmoBsplineTaps( ( ( atmoMuSUnit( object.nodeUniform4.y ) * 88.0 ) + 0.5 ) );
	let nodeConst107 = ( 6360.0 + object.nodeUniform20 );
	nodeVar246 = atmoMuTexel( 1.0, nodeConst107, 96.0 );
	nodeVar247 = atmoBsplineTaps( nodeVar246.x );
	nodeVar248 = clamp( nodeVar245.x, 0.5, 88.5 );
	nodeVar249 = clamp( nodeVar245.y, 0.5, 88.5 );
	nodeVar250 = ( clamp( nodeVar247.x, nodeVar246.y, nodeVar246.z ) / 96.0 );
	nodeVar251 = ( clamp( nodeVar247.y, nodeVar246.y, nodeVar246.z ) / 96.0 );
	nodeVar252 = ( sqrt( clamp( ( ( nodeConst107 - 6360.0 ) / 100.0 ), 0.0, 1.0 ) ) * 20.0 );
	nodeVar253 = floor( nodeVar252 );
	nodeVar254 = atmoBsplineWeights( ( nodeVar252 - nodeVar253 ) );
	nodeVar255 = float4( 0.0, 0.0, 0.0, 0.0 );
	nodeVar256 = ( clamp( ( nodeVar253 + -1.0 ), 0.0, 20.0 ) * 89.0 );
	let nodeConst108 = float2( ( ( nodeVar256 + nodeVar249 ) / 1869.0 ), nodeVar251 );
	nodeVar257 = textureSampleLevel( nodeUniform21, nodeUniform21_sampler, nodeConst108, 0.0 );
	let nodeConst109 = float2( ( ( nodeVar256 + nodeVar248 ) / 1869.0 ), nodeVar251 );
	nodeVar258 = textureSampleLevel( nodeUniform21, nodeUniform21_sampler, nodeConst109, 0.0 );
	let nodeConst110 = float2( ( ( nodeVar256 + nodeVar249 ) / 1869.0 ), nodeVar250 );
	nodeVar259 = textureSampleLevel( nodeUniform21, nodeUniform21_sampler, nodeConst110, 0.0 );
	let nodeConst111 = float2( ( ( nodeVar256 + nodeVar248 ) / 1869.0 ), nodeVar250 );
	nodeVar260 = textureSampleLevel( nodeUniform21, nodeUniform21_sampler, nodeConst111, 0.0 );
	nodeVar255 = ( nodeVar255 + ( lerp( lerp( nodeVar257, nodeVar258, nodeVar245.z ), lerp( nodeVar259, nodeVar260, nodeVar245.z ), nodeVar247.z ) * float4( nodeVar254.x ) ) );
	nodeVar261 = ( clamp( ( nodeVar253 + 0.0 ), 0.0, 20.0 ) * 89.0 );
	let nodeConst112 = float2( ( ( nodeVar261 + nodeVar249 ) / 1869.0 ), nodeVar251 );
	nodeVar262 = textureSampleLevel( nodeUniform21, nodeUniform21_sampler, nodeConst112, 0.0 );
	let nodeConst113 = float2( ( ( nodeVar261 + nodeVar248 ) / 1869.0 ), nodeVar251 );
	nodeVar263 = textureSampleLevel( nodeUniform21, nodeUniform21_sampler, nodeConst113, 0.0 );
	let nodeConst114 = float2( ( ( nodeVar261 + nodeVar249 ) / 1869.0 ), nodeVar250 );
	nodeVar264 = textureSampleLevel( nodeUniform21, nodeUniform21_sampler, nodeConst114, 0.0 );
	let nodeConst115 = float2( ( ( nodeVar261 + nodeVar248 ) / 1869.0 ), nodeVar250 );
	nodeVar265 = textureSampleLevel( nodeUniform21, nodeUniform21_sampler, nodeConst115, 0.0 );
	nodeVar255 = ( nodeVar255 + ( lerp( lerp( nodeVar262, nodeVar263, nodeVar245.z ), lerp( nodeVar264, nodeVar265, nodeVar245.z ), nodeVar247.z ) * float4( nodeVar254.y ) ) );
	nodeVar266 = ( clamp( ( nodeVar253 + 1.0 ), 0.0, 20.0 ) * 89.0 );
	let nodeConst116 = float2( ( ( nodeVar266 + nodeVar249 ) / 1869.0 ), nodeVar251 );
	nodeVar267 = textureSampleLevel( nodeUniform21, nodeUniform21_sampler, nodeConst116, 0.0 );
	let nodeConst117 = float2( ( ( nodeVar266 + nodeVar248 ) / 1869.0 ), nodeVar251 );
	nodeVar268 = textureSampleLevel( nodeUniform21, nodeUniform21_sampler, nodeConst117, 0.0 );
	let nodeConst118 = float2( ( ( nodeVar266 + nodeVar249 ) / 1869.0 ), nodeVar250 );
	nodeVar269 = textureSampleLevel( nodeUniform21, nodeUniform21_sampler, nodeConst118, 0.0 );
	let nodeConst119 = float2( ( ( nodeVar266 + nodeVar248 ) / 1869.0 ), nodeVar250 );
	nodeVar270 = textureSampleLevel( nodeUniform21, nodeUniform21_sampler, nodeConst119, 0.0 );
	nodeVar255 = ( nodeVar255 + ( lerp( lerp( nodeVar267, nodeVar268, nodeVar245.z ), lerp( nodeVar269, nodeVar270, nodeVar245.z ), nodeVar247.z ) * float4( nodeVar254.z ) ) );
	nodeVar271 = ( clamp( ( nodeVar253 + 2.0 ), 0.0, 20.0 ) * 89.0 );
	let nodeConst120 = float2( ( ( nodeVar271 + nodeVar249 ) / 1869.0 ), nodeVar251 );
	nodeVar272 = textureSampleLevel( nodeUniform21, nodeUniform21_sampler, nodeConst120, 0.0 );
	let nodeConst121 = float2( ( ( nodeVar271 + nodeVar248 ) / 1869.0 ), nodeVar251 );
	nodeVar273 = textureSampleLevel( nodeUniform21, nodeUniform21_sampler, nodeConst121, 0.0 );
	let nodeConst122 = float2( ( ( nodeVar271 + nodeVar249 ) / 1869.0 ), nodeVar250 );
	nodeVar274 = textureSampleLevel( nodeUniform21, nodeUniform21_sampler, nodeConst122, 0.0 );
	let nodeConst123 = float2( ( ( nodeVar271 + nodeVar248 ) / 1869.0 ), nodeVar250 );
	nodeVar275 = textureSampleLevel( nodeUniform21, nodeUniform21_sampler, nodeConst123, 0.0 );
	nodeVar255 = ( nodeVar255 + ( lerp( lerp( nodeVar272, nodeVar273, nodeVar245.z ), lerp( nodeVar274, nodeVar275, nodeVar245.z ), nodeVar247.z ) * float4( nodeVar254.w ) ) );
	nodeVar276 = nodeVar255;
	nodeVar277 = atmoBsplineTaps( ( ( atmoMuSUnit( object.nodeUniform4.y ) * 88.0 ) + 0.5 ) );
	nodeVar278 = atmoMuTexel( 1.0, nodeConst107, 96.0 );
	nodeVar279 = atmoBsplineTaps( nodeVar278.x );
	nodeVar280 = clamp( nodeVar277.x, 0.5, 88.5 );
	nodeVar281 = clamp( nodeVar277.y, 0.5, 88.5 );
	nodeVar282 = ( clamp( nodeVar279.x, nodeVar278.y, nodeVar278.z ) / 96.0 );
	nodeVar283 = ( clamp( nodeVar279.y, nodeVar278.y, nodeVar278.z ) / 96.0 );
	nodeVar284 = ( sqrt( clamp( ( ( nodeConst107 - 6360.0 ) / 100.0 ), 0.0, 1.0 ) ) * 20.0 );
	nodeVar285 = floor( nodeVar284 );
	nodeVar286 = atmoBsplineWeights( ( nodeVar284 - nodeVar285 ) );
	nodeVar287 = float4( 0.0, 0.0, 0.0, 0.0 );
	nodeVar288 = ( clamp( ( nodeVar285 + -1.0 ), 0.0, 20.0 ) * 89.0 );
	let nodeConst124 = float2( ( ( nodeVar288 + nodeVar281 ) / 1869.0 ), nodeVar283 );
	nodeVar289 = textureSampleLevel( nodeUniform22, nodeUniform22_sampler, nodeConst124, 0.0 ).xy;
	let nodeConst125 = float2( ( ( nodeVar288 + nodeVar280 ) / 1869.0 ), nodeVar283 );
	nodeVar290 = textureSampleLevel( nodeUniform22, nodeUniform22_sampler, nodeConst125, 0.0 ).xy;
	let nodeConst126 = float2( ( ( nodeVar288 + nodeVar281 ) / 1869.0 ), nodeVar282 );
	nodeVar291 = textureSampleLevel( nodeUniform22, nodeUniform22_sampler, nodeConst126, 0.0 ).xy;
	let nodeConst127 = float2( ( ( nodeVar288 + nodeVar280 ) / 1869.0 ), nodeVar282 );
	nodeVar292 = textureSampleLevel( nodeUniform22, nodeUniform22_sampler, nodeConst127, 0.0 ).xy;
	nodeVar287 = ( nodeVar287 + float4( float3( ( lerp( lerp( nodeVar289, nodeVar290, nodeVar277.z ), lerp( nodeVar291, nodeVar292, nodeVar277.z ), nodeVar279.z ) * float2( nodeVar286.x ) ), 0.0 ), 1.0 ) );
	nodeVar293 = ( clamp( ( nodeVar285 + 0.0 ), 0.0, 20.0 ) * 89.0 );
	let nodeConst128 = float2( ( ( nodeVar293 + nodeVar281 ) / 1869.0 ), nodeVar283 );
	nodeVar294 = textureSampleLevel( nodeUniform22, nodeUniform22_sampler, nodeConst128, 0.0 ).xy;
	let nodeConst129 = float2( ( ( nodeVar293 + nodeVar280 ) / 1869.0 ), nodeVar283 );
	nodeVar295 = textureSampleLevel( nodeUniform22, nodeUniform22_sampler, nodeConst129, 0.0 ).xy;
	let nodeConst130 = float2( ( ( nodeVar293 + nodeVar281 ) / 1869.0 ), nodeVar282 );
	nodeVar296 = textureSampleLevel( nodeUniform22, nodeUniform22_sampler, nodeConst130, 0.0 ).xy;
	let nodeConst131 = float2( ( ( nodeVar293 + nodeVar280 ) / 1869.0 ), nodeVar282 );
	nodeVar297 = textureSampleLevel( nodeUniform22, nodeUniform22_sampler, nodeConst131, 0.0 ).xy;
	nodeVar287 = ( nodeVar287 + float4( float3( ( lerp( lerp( nodeVar294, nodeVar295, nodeVar277.z ), lerp( nodeVar296, nodeVar297, nodeVar277.z ), nodeVar279.z ) * float2( nodeVar286.y ) ), 0.0 ), 1.0 ) );
	nodeVar298 = ( clamp( ( nodeVar285 + 1.0 ), 0.0, 20.0 ) * 89.0 );
	let nodeConst132 = float2( ( ( nodeVar298 + nodeVar281 ) / 1869.0 ), nodeVar283 );
	nodeVar299 = textureSampleLevel( nodeUniform22, nodeUniform22_sampler, nodeConst132, 0.0 ).xy;
	let nodeConst133 = float2( ( ( nodeVar298 + nodeVar280 ) / 1869.0 ), nodeVar283 );
	nodeVar300 = textureSampleLevel( nodeUniform22, nodeUniform22_sampler, nodeConst133, 0.0 ).xy;
	let nodeConst134 = float2( ( ( nodeVar298 + nodeVar281 ) / 1869.0 ), nodeVar282 );
	nodeVar301 = textureSampleLevel( nodeUniform22, nodeUniform22_sampler, nodeConst134, 0.0 ).xy;
	let nodeConst135 = float2( ( ( nodeVar298 + nodeVar280 ) / 1869.0 ), nodeVar282 );
	nodeVar302 = textureSampleLevel( nodeUniform22, nodeUniform22_sampler, nodeConst135, 0.0 ).xy;
	nodeVar287 = ( nodeVar287 + float4( float3( ( lerp( lerp( nodeVar299, nodeVar300, nodeVar277.z ), lerp( nodeVar301, nodeVar302, nodeVar277.z ), nodeVar279.z ) * float2( nodeVar286.z ) ), 0.0 ), 1.0 ) );
	nodeVar303 = ( clamp( ( nodeVar285 + 2.0 ), 0.0, 20.0 ) * 89.0 );
	let nodeConst136 = float2( ( ( nodeVar303 + nodeVar281 ) / 1869.0 ), nodeVar283 );
	nodeVar304 = textureSampleLevel( nodeUniform22, nodeUniform22_sampler, nodeConst136, 0.0 ).xy;
	let nodeConst137 = float2( ( ( nodeVar303 + nodeVar280 ) / 1869.0 ), nodeVar283 );
	nodeVar305 = textureSampleLevel( nodeUniform22, nodeUniform22_sampler, nodeConst137, 0.0 ).xy;
	let nodeConst138 = float2( ( ( nodeVar303 + nodeVar281 ) / 1869.0 ), nodeVar282 );
	nodeVar306 = textureSampleLevel( nodeUniform22, nodeUniform22_sampler, nodeConst138, 0.0 ).xy;
	let nodeConst139 = float2( ( ( nodeVar303 + nodeVar280 ) / 1869.0 ), nodeVar282 );
	nodeVar307 = textureSampleLevel( nodeUniform22, nodeUniform22_sampler, nodeConst139, 0.0 ).xy;
	nodeVar287 = ( nodeVar287 + float4( float3( ( lerp( lerp( nodeVar304, nodeVar305, nodeVar277.z ), lerp( nodeVar306, nodeVar307, nodeVar277.z ), nodeVar279.z ) * float2( nodeVar286.w ) ), 0.0 ), 1.0 ) );
	nodeVar308 = nodeVar287;
	cloudColumnTop[ 0u ] = float4( nodeConst72, nodeVar179 );
	cloudColumnTop[ 1u ] = float4( nodeConst73, ( 1.0 - ( ( nodeVar179 * object.nodeUniform24 ) * 0.5 ) ) );
	let nodeConst140 = ( dot( float3( nodeVar212.w, nodeVar244.x, nodeVar244.y ), float3( 0.2126, 0.7152, 0.0722 ) ) * dot( object.nodeUniform9, float3( 0.2126, 0.7152, 0.0722 ) ) );
	cloudColumnTop[ 2u ] = float4( ( nodeVar180 / max( ( nodeVar180 + dot( nodeConst73, float3( 0.2126, 0.7152, 0.0722 ) ) ), 1e-20 ) ), smoothstep( 0.0, 1.0, ( nodeConst140 / max( ( nodeConst140 + ( dot( ( float3( nodeVar276.w, nodeVar308.x, nodeVar308.y ) * float3( object.nodeUniform12 ) ), float3( 0.2126, 0.7152, 0.0722 ) ) * dot( object.nodeUniform13, float3( 0.2126, 0.7152, 0.0722 ) ) ) ), 1e-20 ) ) ), 0.0, 0.0 );
	nodeVar309 = normalize( float2( ( object.nodeUniform0.x + 0.00001 ), object.nodeUniform0.z ) );
	nodeVar310 = float3( 0.0, 0.0, 0.0 );

	for ( int i = 0; i < 16; i ++ ) {

		nodeVar311 = ( ( float( i ) + 0.5 ) * 0.19634954084936207 );
		let nodeConst141 = cos( nodeVar311 );
		let nodeConst142 = sin( nodeVar311 );
		let nodeConst143 = float3( ( ( ( nodeVar309.x * nodeConst141 ) - ( nodeVar309.y * nodeConst142 ) ) * 0.998749217771909 ), 0.05, ( ( ( nodeVar309.x * nodeConst142 ) + ( nodeVar309.y * nodeConst141 ) ) * 0.998749217771909 ) );
		nodeVar312 = atmoMuTexel( nodeConst143.y, object.nodeUniform1, 512.0 );
		nodeVar313 = atmoBsplineTaps( nodeVar312.x );
		nodeVar314 = ( clamp( nodeVar313.x, nodeVar312.y, nodeVar312.z ) / 512.0 );
		nodeVar315 = ( clamp( nodeVar313.y, nodeVar312.y, nodeVar312.z ) / 512.0 );
		let nodeConst144 = float2( nodeVar315, 0.25 );
		nodeVar316 = textureSampleLevel( nodeUniform2, nodeUniform2_sampler, nodeConst144, 0.0 );
		let nodeConst145 = float2( nodeVar314, 0.25 );
		nodeVar317 = textureSampleLevel( nodeUniform2, nodeUniform2_sampler, nodeConst145, 0.0 );
		nodeVar318 = lerp( nodeVar316, nodeVar317, nodeVar313.z );
		let nodeConst146 = float2( nodeVar315, 0.25 );
		nodeVar319 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst146, 0.0 ).xy;
		let nodeConst147 = float2( nodeVar314, 0.25 );
		nodeVar320 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst147, 0.0 ).xy;
		nodeVar321 = lerp( nodeVar319, nodeVar320, nodeVar313.z );
		nodeVar322 = dot( nodeConst143, object.nodeUniform0 );
		nodeVar323 = atmoMuTexel( nodeConst143.y, object.nodeUniform1, 512.0 );
		nodeVar324 = atmoBsplineTaps( nodeVar323.x );
		nodeVar325 = ( clamp( nodeVar324.x, nodeVar323.y, nodeVar323.z ) / 512.0 );
		nodeVar326 = ( clamp( nodeVar324.y, nodeVar323.y, nodeVar323.z ) / 512.0 );
		let nodeConst148 = float2( nodeVar326, 0.75 );
		nodeVar327 = textureSampleLevel( nodeUniform2, nodeUniform2_sampler, nodeConst148, 0.0 );
		let nodeConst149 = float2( nodeVar325, 0.75 );
		nodeVar328 = textureSampleLevel( nodeUniform2, nodeUniform2_sampler, nodeConst149, 0.0 );
		nodeVar329 = lerp( nodeVar327, nodeVar328, nodeVar324.z );
		let nodeConst150 = float2( nodeVar326, 0.75 );
		nodeVar330 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst150, 0.0 ).xy;
		let nodeConst151 = float2( nodeVar325, 0.75 );
		nodeVar331 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst151, 0.0 ).xy;
		nodeVar332 = lerp( nodeVar330, nodeVar331, nodeVar324.z );
		nodeVar333 = dot( nodeConst143, object.nodeUniform4 );
		nodeVar310 = ( nodeVar310 + ( ( ( ( ( nodeVar318.xyz * float3( atmoSkyRayleighPhase( nodeVar322, object.nodeUniform5 ) ) ) + ( float3( nodeVar318.w, nodeVar321.x, nodeVar321.y ) * float3( atmoCornetteShanks( nodeVar322, object.nodeUniform6 ) ) ) ) * float3( atmoSkyShadow( nodeConst143, object.nodeUniform0, object.nodeUniform7, ( object.nodeUniform8 * 0.017453292519943295 ) ) ) ) * object.nodeUniform9 ) + ( ( ( ( ( nodeVar329.xyz * float3( object.nodeUniform11 ) ) * float3( atmoSkyRayleighPhase( nodeVar333, object.nodeUniform5 ) ) ) + ( ( float3( nodeVar329.w, nodeVar332.x, nodeVar332.y ) * float3( object.nodeUniform12 ) ) * float3( atmoCornetteShanks( nodeVar333, object.nodeUniform6 ) ) ) ) * float3( atmoSkyShadow( nodeConst143, object.nodeUniform4, object.nodeUniform7, ( object.nodeUniform8 * 0.017453292519943295 ) ) ) ) * object.nodeUniform13 ) ) );
		let nodeConst152 = float3( ( ( ( nodeVar309.x * nodeConst141 ) - ( nodeVar309.y * nodeConst142 ) ) * 0.9797958971132712 ), 0.2, ( ( ( nodeVar309.x * nodeConst142 ) + ( nodeVar309.y * nodeConst141 ) ) * 0.9797958971132712 ) );
		nodeVar334 = atmoMuTexel( nodeConst152.y, object.nodeUniform1, 512.0 );
		nodeVar335 = atmoBsplineTaps( nodeVar334.x );
		nodeVar336 = ( clamp( nodeVar335.x, nodeVar334.y, nodeVar334.z ) / 512.0 );
		nodeVar337 = ( clamp( nodeVar335.y, nodeVar334.y, nodeVar334.z ) / 512.0 );
		let nodeConst153 = float2( nodeVar337, 0.25 );
		nodeVar338 = textureSampleLevel( nodeUniform2, nodeUniform2_sampler, nodeConst153, 0.0 );
		let nodeConst154 = float2( nodeVar336, 0.25 );
		nodeVar339 = textureSampleLevel( nodeUniform2, nodeUniform2_sampler, nodeConst154, 0.0 );
		nodeVar340 = lerp( nodeVar338, nodeVar339, nodeVar335.z );
		let nodeConst155 = float2( nodeVar337, 0.25 );
		nodeVar341 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst155, 0.0 ).xy;
		let nodeConst156 = float2( nodeVar336, 0.25 );
		nodeVar342 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst156, 0.0 ).xy;
		nodeVar343 = lerp( nodeVar341, nodeVar342, nodeVar335.z );
		nodeVar344 = dot( nodeConst152, object.nodeUniform0 );
		nodeVar345 = atmoMuTexel( nodeConst152.y, object.nodeUniform1, 512.0 );
		nodeVar346 = atmoBsplineTaps( nodeVar345.x );
		nodeVar347 = ( clamp( nodeVar346.x, nodeVar345.y, nodeVar345.z ) / 512.0 );
		nodeVar348 = ( clamp( nodeVar346.y, nodeVar345.y, nodeVar345.z ) / 512.0 );
		let nodeConst157 = float2( nodeVar348, 0.75 );
		nodeVar349 = textureSampleLevel( nodeUniform2, nodeUniform2_sampler, nodeConst157, 0.0 );
		let nodeConst158 = float2( nodeVar347, 0.75 );
		nodeVar350 = textureSampleLevel( nodeUniform2, nodeUniform2_sampler, nodeConst158, 0.0 );
		nodeVar351 = lerp( nodeVar349, nodeVar350, nodeVar346.z );
		let nodeConst159 = float2( nodeVar348, 0.75 );
		nodeVar352 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst159, 0.0 ).xy;
		let nodeConst160 = float2( nodeVar347, 0.75 );
		nodeVar353 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst160, 0.0 ).xy;
		nodeVar354 = lerp( nodeVar352, nodeVar353, nodeVar346.z );
		nodeVar355 = dot( nodeConst152, object.nodeUniform4 );
		nodeVar310 = ( nodeVar310 + ( ( ( ( ( nodeVar340.xyz * float3( atmoSkyRayleighPhase( nodeVar344, object.nodeUniform5 ) ) ) + ( float3( nodeVar340.w, nodeVar343.x, nodeVar343.y ) * float3( atmoCornetteShanks( nodeVar344, object.nodeUniform6 ) ) ) ) * float3( atmoSkyShadow( nodeConst152, object.nodeUniform0, object.nodeUniform7, ( object.nodeUniform8 * 0.017453292519943295 ) ) ) ) * object.nodeUniform9 ) + ( ( ( ( ( nodeVar351.xyz * float3( object.nodeUniform11 ) ) * float3( atmoSkyRayleighPhase( nodeVar355, object.nodeUniform5 ) ) ) + ( ( float3( nodeVar351.w, nodeVar354.x, nodeVar354.y ) * float3( object.nodeUniform12 ) ) * float3( atmoCornetteShanks( nodeVar355, object.nodeUniform6 ) ) ) ) * float3( atmoSkyShadow( nodeConst152, object.nodeUniform4, object.nodeUniform7, ( object.nodeUniform8 * 0.017453292519943295 ) ) ) ) * object.nodeUniform13 ) ) );
		let nodeConst161 = float3( ( ( ( nodeVar309.x * nodeConst141 ) - ( nodeVar309.y * nodeConst142 ) ) * 0.916515138991168 ), 0.4, ( ( ( nodeVar309.x * nodeConst142 ) + ( nodeVar309.y * nodeConst141 ) ) * 0.916515138991168 ) );
		nodeVar356 = atmoMuTexel( nodeConst161.y, object.nodeUniform1, 512.0 );
		nodeVar357 = atmoBsplineTaps( nodeVar356.x );
		nodeVar358 = ( clamp( nodeVar357.x, nodeVar356.y, nodeVar356.z ) / 512.0 );
		nodeVar359 = ( clamp( nodeVar357.y, nodeVar356.y, nodeVar356.z ) / 512.0 );
		let nodeConst162 = float2( nodeVar359, 0.25 );
		nodeVar360 = textureSampleLevel( nodeUniform2, nodeUniform2_sampler, nodeConst162, 0.0 );
		let nodeConst163 = float2( nodeVar358, 0.25 );
		nodeVar361 = textureSampleLevel( nodeUniform2, nodeUniform2_sampler, nodeConst163, 0.0 );
		nodeVar362 = lerp( nodeVar360, nodeVar361, nodeVar357.z );
		let nodeConst164 = float2( nodeVar359, 0.25 );
		nodeVar363 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst164, 0.0 ).xy;
		let nodeConst165 = float2( nodeVar358, 0.25 );
		nodeVar364 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst165, 0.0 ).xy;
		nodeVar365 = lerp( nodeVar363, nodeVar364, nodeVar357.z );
		nodeVar366 = dot( nodeConst161, object.nodeUniform0 );
		nodeVar367 = atmoMuTexel( nodeConst161.y, object.nodeUniform1, 512.0 );
		nodeVar368 = atmoBsplineTaps( nodeVar367.x );
		nodeVar369 = ( clamp( nodeVar368.x, nodeVar367.y, nodeVar367.z ) / 512.0 );
		nodeVar370 = ( clamp( nodeVar368.y, nodeVar367.y, nodeVar367.z ) / 512.0 );
		let nodeConst166 = float2( nodeVar370, 0.75 );
		nodeVar371 = textureSampleLevel( nodeUniform2, nodeUniform2_sampler, nodeConst166, 0.0 );
		let nodeConst167 = float2( nodeVar369, 0.75 );
		nodeVar372 = textureSampleLevel( nodeUniform2, nodeUniform2_sampler, nodeConst167, 0.0 );
		nodeVar373 = lerp( nodeVar371, nodeVar372, nodeVar368.z );
		let nodeConst168 = float2( nodeVar370, 0.75 );
		nodeVar374 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst168, 0.0 ).xy;
		let nodeConst169 = float2( nodeVar369, 0.75 );
		nodeVar375 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst169, 0.0 ).xy;
		nodeVar376 = lerp( nodeVar374, nodeVar375, nodeVar368.z );
		nodeVar377 = dot( nodeConst161, object.nodeUniform4 );
		nodeVar310 = ( nodeVar310 + ( ( ( ( ( nodeVar362.xyz * float3( atmoSkyRayleighPhase( nodeVar366, object.nodeUniform5 ) ) ) + ( float3( nodeVar362.w, nodeVar365.x, nodeVar365.y ) * float3( atmoCornetteShanks( nodeVar366, object.nodeUniform6 ) ) ) ) * float3( atmoSkyShadow( nodeConst161, object.nodeUniform0, object.nodeUniform7, ( object.nodeUniform8 * 0.017453292519943295 ) ) ) ) * object.nodeUniform9 ) + ( ( ( ( ( nodeVar373.xyz * float3( object.nodeUniform11 ) ) * float3( atmoSkyRayleighPhase( nodeVar377, object.nodeUniform5 ) ) ) + ( ( float3( nodeVar373.w, nodeVar376.x, nodeVar376.y ) * float3( object.nodeUniform12 ) ) * float3( atmoCornetteShanks( nodeVar377, object.nodeUniform6 ) ) ) ) * float3( atmoSkyShadow( nodeConst161, object.nodeUniform4, object.nodeUniform7, ( object.nodeUniform8 * 0.017453292519943295 ) ) ) ) * object.nodeUniform13 ) ) );

	}

	cloudColumnTop[ 3u ] = float4( ( nodeVar310 * float3( 0.020833333333333332 ) ), 0.0 );
}
