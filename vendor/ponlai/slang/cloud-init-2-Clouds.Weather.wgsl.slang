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
    uint nodeUniform1;
};

static uint instanceIndex = (uint)0;

[[vk::binding(0, 0)]] [[vk::image_format("rgba8")]] RWTexture2D<float4> nodeUniform0 : register(u0, space0);

[[vk::binding(1, 0)]] ConstantBuffer<objectStruct> object : register(b1, space0);

static float2 nodeVar0 = (float2)0;

static float3 nodeVar1 = (float3)0;

static float3 nodeVar2 = (float3)0;

static float3 nodeVar3 = (float3)0;

static uint nodeVar4 = (uint)0;

static uint nodeVar5 = (uint)0;

static uint nodeVar6 = (uint)0;

static uint nodeVar7 = (uint)0;

static uint nodeVar8 = (uint)0;

static uint nodeVar9 = (uint)0;

static uint nodeVar10 = (uint)0;

static uint nodeVar11 = (uint)0;

static uint nodeVar12 = (uint)0;

static uint nodeVar13 = (uint)0;

static uint nodeVar14 = (uint)0;

static uint nodeVar15 = (uint)0;

static uint nodeVar16 = (uint)0;

static uint nodeVar17 = (uint)0;

static uint nodeVar18 = (uint)0;

static uint nodeVar19 = (uint)0;

static uint nodeVar20 = (uint)0;

static uint nodeVar21 = (uint)0;

static uint nodeVar22 = (uint)0;

static uint nodeVar23 = (uint)0;

static uint nodeVar24 = (uint)0;

static uint nodeVar25 = (uint)0;

static uint nodeVar26 = (uint)0;

static uint nodeVar27 = (uint)0;

static uint nodeVar28 = (uint)0;

static uint nodeVar29 = (uint)0;

static uint nodeVar30 = (uint)0;

static uint nodeVar31 = (uint)0;

static uint nodeVar32 = (uint)0;

static uint nodeVar33 = (uint)0;

static uint nodeVar34 = (uint)0;

static uint nodeVar35 = (uint)0;

static float3 nodeVar36 = (float3)0;

static float3 nodeVar37 = (float3)0;

static float3 nodeVar38 = (float3)0;

static uint nodeVar39 = (uint)0;

static uint nodeVar40 = (uint)0;

static uint nodeVar41 = (uint)0;

static uint nodeVar42 = (uint)0;

static uint nodeVar43 = (uint)0;

static uint nodeVar44 = (uint)0;

static uint nodeVar45 = (uint)0;

static uint nodeVar46 = (uint)0;

static uint nodeVar47 = (uint)0;

static uint nodeVar48 = (uint)0;

static uint nodeVar49 = (uint)0;

static uint nodeVar50 = (uint)0;

static uint nodeVar51 = (uint)0;

static uint nodeVar52 = (uint)0;

static uint nodeVar53 = (uint)0;

static uint nodeVar54 = (uint)0;

static uint nodeVar55 = (uint)0;

static uint nodeVar56 = (uint)0;

static uint nodeVar57 = (uint)0;

static uint nodeVar58 = (uint)0;

static uint nodeVar59 = (uint)0;

static uint nodeVar60 = (uint)0;

static uint nodeVar61 = (uint)0;

static uint nodeVar62 = (uint)0;

static uint nodeVar63 = (uint)0;

static uint nodeVar64 = (uint)0;

static uint nodeVar65 = (uint)0;

static uint nodeVar66 = (uint)0;

static uint nodeVar67 = (uint)0;

static uint nodeVar68 = (uint)0;

static uint nodeVar69 = (uint)0;

static uint nodeVar70 = (uint)0;

static float3 nodeVar71 = (float3)0;

static float3 nodeVar72 = (float3)0;

static float3 nodeVar73 = (float3)0;

static uint nodeVar74 = (uint)0;

static uint nodeVar75 = (uint)0;

static uint nodeVar76 = (uint)0;

static uint nodeVar77 = (uint)0;

static uint nodeVar78 = (uint)0;

static uint nodeVar79 = (uint)0;

static uint nodeVar80 = (uint)0;

static uint nodeVar81 = (uint)0;

static uint nodeVar82 = (uint)0;

static uint nodeVar83 = (uint)0;

static uint nodeVar84 = (uint)0;

static uint nodeVar85 = (uint)0;

static uint nodeVar86 = (uint)0;

static uint nodeVar87 = (uint)0;

static uint nodeVar88 = (uint)0;

static uint nodeVar89 = (uint)0;

static uint nodeVar90 = (uint)0;

static uint nodeVar91 = (uint)0;

static uint nodeVar92 = (uint)0;

static uint nodeVar93 = (uint)0;

static uint nodeVar94 = (uint)0;

static uint nodeVar95 = (uint)0;

static uint nodeVar96 = (uint)0;

static uint nodeVar97 = (uint)0;

static uint nodeVar98 = (uint)0;

static uint nodeVar99 = (uint)0;

static uint nodeVar100 = (uint)0;

static uint nodeVar101 = (uint)0;

static uint nodeVar102 = (uint)0;

static uint nodeVar103 = (uint)0;

static uint nodeVar104 = (uint)0;

static uint nodeVar105 = (uint)0;

static float3 nodeVar106 = (float3)0;

static float3 nodeVar107 = (float3)0;

static float3 nodeVar108 = (float3)0;

static uint nodeVar109 = (uint)0;

static uint nodeVar110 = (uint)0;

static uint nodeVar111 = (uint)0;

static uint nodeVar112 = (uint)0;

static uint nodeVar113 = (uint)0;

static uint nodeVar114 = (uint)0;

static uint nodeVar115 = (uint)0;

static uint nodeVar116 = (uint)0;

static uint nodeVar117 = (uint)0;

static uint nodeVar118 = (uint)0;

static uint nodeVar119 = (uint)0;

static uint nodeVar120 = (uint)0;

static uint nodeVar121 = (uint)0;

static uint nodeVar122 = (uint)0;

static uint nodeVar123 = (uint)0;

static uint nodeVar124 = (uint)0;

static uint nodeVar125 = (uint)0;

static uint nodeVar126 = (uint)0;

static uint nodeVar127 = (uint)0;

static uint nodeVar128 = (uint)0;

static uint nodeVar129 = (uint)0;

static uint nodeVar130 = (uint)0;

static uint nodeVar131 = (uint)0;

static uint nodeVar132 = (uint)0;

static uint nodeVar133 = (uint)0;

static uint nodeVar134 = (uint)0;

static uint nodeVar135 = (uint)0;

static uint nodeVar136 = (uint)0;

static uint nodeVar137 = (uint)0;

static uint nodeVar138 = (uint)0;

static uint nodeVar139 = (uint)0;

static uint nodeVar140 = (uint)0;

static float3 nodeVar141 = (float3)0;

static float3 nodeVar142 = (float3)0;

static float3 nodeVar143 = (float3)0;

static uint nodeVar144 = (uint)0;

static uint nodeVar145 = (uint)0;

static uint nodeVar146 = (uint)0;

static uint nodeVar147 = (uint)0;

static uint nodeVar148 = (uint)0;

static uint nodeVar149 = (uint)0;

static uint nodeVar150 = (uint)0;

static uint nodeVar151 = (uint)0;

static uint nodeVar152 = (uint)0;

static uint nodeVar153 = (uint)0;

static uint nodeVar154 = (uint)0;

static uint nodeVar155 = (uint)0;

static uint nodeVar156 = (uint)0;

static uint nodeVar157 = (uint)0;

static uint nodeVar158 = (uint)0;

static uint nodeVar159 = (uint)0;

static uint nodeVar160 = (uint)0;

static uint nodeVar161 = (uint)0;

static uint nodeVar162 = (uint)0;

static uint nodeVar163 = (uint)0;

static uint nodeVar164 = (uint)0;

static uint nodeVar165 = (uint)0;

static uint nodeVar166 = (uint)0;

static uint nodeVar167 = (uint)0;

static uint nodeVar168 = (uint)0;

static uint nodeVar169 = (uint)0;

static uint nodeVar170 = (uint)0;

static uint nodeVar171 = (uint)0;

static uint nodeVar172 = (uint)0;

static uint nodeVar173 = (uint)0;

static uint nodeVar174 = (uint)0;

static uint nodeVar175 = (uint)0;

static float3 nodeVar176 = (float3)0;

static float3 nodeVar177 = (float3)0;

static float3 nodeVar178 = (float3)0;

static uint nodeVar179 = (uint)0;

static uint nodeVar180 = (uint)0;

static uint nodeVar181 = (uint)0;

static uint nodeVar182 = (uint)0;

static uint nodeVar183 = (uint)0;

static uint nodeVar184 = (uint)0;

static uint nodeVar185 = (uint)0;

static uint nodeVar186 = (uint)0;

static uint nodeVar187 = (uint)0;

static uint nodeVar188 = (uint)0;

static uint nodeVar189 = (uint)0;

static uint nodeVar190 = (uint)0;

static uint nodeVar191 = (uint)0;

static uint nodeVar192 = (uint)0;

static uint nodeVar193 = (uint)0;

static uint nodeVar194 = (uint)0;

static uint nodeVar195 = (uint)0;

static uint nodeVar196 = (uint)0;

static uint nodeVar197 = (uint)0;

static uint nodeVar198 = (uint)0;

static uint nodeVar199 = (uint)0;

static uint nodeVar200 = (uint)0;

static uint nodeVar201 = (uint)0;

static uint nodeVar202 = (uint)0;

static uint nodeVar203 = (uint)0;

static uint nodeVar204 = (uint)0;

static uint nodeVar205 = (uint)0;

static uint nodeVar206 = (uint)0;

static uint nodeVar207 = (uint)0;

static uint nodeVar208 = (uint)0;

static uint nodeVar209 = (uint)0;

static uint nodeVar210 = (uint)0;

static float3 nodeVar211 = (float3)0;

static float3 nodeVar212 = (float3)0;

static float3 nodeVar213 = (float3)0;

static uint nodeVar214 = (uint)0;

static uint nodeVar215 = (uint)0;

static uint nodeVar216 = (uint)0;

static uint nodeVar217 = (uint)0;

static uint nodeVar218 = (uint)0;

static uint nodeVar219 = (uint)0;

static uint nodeVar220 = (uint)0;

static uint nodeVar221 = (uint)0;

static uint nodeVar222 = (uint)0;

static uint nodeVar223 = (uint)0;

static uint nodeVar224 = (uint)0;

static uint nodeVar225 = (uint)0;

static uint nodeVar226 = (uint)0;

static uint nodeVar227 = (uint)0;

static uint nodeVar228 = (uint)0;

static uint nodeVar229 = (uint)0;

static uint nodeVar230 = (uint)0;

static uint nodeVar231 = (uint)0;

static uint nodeVar232 = (uint)0;

static uint nodeVar233 = (uint)0;

static uint nodeVar234 = (uint)0;

static uint nodeVar235 = (uint)0;

static uint nodeVar236 = (uint)0;

static uint nodeVar237 = (uint)0;

static uint nodeVar238 = (uint)0;

static uint nodeVar239 = (uint)0;

static uint nodeVar240 = (uint)0;

static uint nodeVar241 = (uint)0;

static uint nodeVar242 = (uint)0;

static uint nodeVar243 = (uint)0;

static uint nodeVar244 = (uint)0;

static uint nodeVar245 = (uint)0;

static float3 nodeVar246 = (float3)0;

static float3 nodeVar247 = (float3)0;

static float3 nodeVar248 = (float3)0;

static uint nodeVar249 = (uint)0;

static uint nodeVar250 = (uint)0;

static uint nodeVar251 = (uint)0;

static uint nodeVar252 = (uint)0;

static uint nodeVar253 = (uint)0;

static uint nodeVar254 = (uint)0;

static uint nodeVar255 = (uint)0;

static uint nodeVar256 = (uint)0;

static uint nodeVar257 = (uint)0;

static uint nodeVar258 = (uint)0;

static uint nodeVar259 = (uint)0;

static uint nodeVar260 = (uint)0;

static uint nodeVar261 = (uint)0;

static uint nodeVar262 = (uint)0;

static uint nodeVar263 = (uint)0;

static uint nodeVar264 = (uint)0;

static uint nodeVar265 = (uint)0;

static uint nodeVar266 = (uint)0;

static uint nodeVar267 = (uint)0;

static uint nodeVar268 = (uint)0;

static uint nodeVar269 = (uint)0;

static uint nodeVar270 = (uint)0;

static uint nodeVar271 = (uint)0;

static uint nodeVar272 = (uint)0;

static uint nodeVar273 = (uint)0;

static uint nodeVar274 = (uint)0;

static uint nodeVar275 = (uint)0;

static uint nodeVar276 = (uint)0;

static uint nodeVar277 = (uint)0;

static uint nodeVar278 = (uint)0;

static uint nodeVar279 = (uint)0;

static uint nodeVar280 = (uint)0;

static float3 nodeVar281 = (float3)0;

static float3 nodeVar282 = (float3)0;

static float3 nodeVar283 = (float3)0;

static uint nodeVar284 = (uint)0;

static uint nodeVar285 = (uint)0;

static uint nodeVar286 = (uint)0;

static uint nodeVar287 = (uint)0;

static uint nodeVar288 = (uint)0;

static uint nodeVar289 = (uint)0;

static uint nodeVar290 = (uint)0;

static uint nodeVar291 = (uint)0;

static uint nodeVar292 = (uint)0;

static uint nodeVar293 = (uint)0;

static uint nodeVar294 = (uint)0;

static uint nodeVar295 = (uint)0;

static uint nodeVar296 = (uint)0;

static uint nodeVar297 = (uint)0;

static uint nodeVar298 = (uint)0;

static uint nodeVar299 = (uint)0;

static uint nodeVar300 = (uint)0;

static uint nodeVar301 = (uint)0;

static uint nodeVar302 = (uint)0;

static uint nodeVar303 = (uint)0;

static uint nodeVar304 = (uint)0;

static uint nodeVar305 = (uint)0;

static uint nodeVar306 = (uint)0;

static uint nodeVar307 = (uint)0;

static uint nodeVar308 = (uint)0;

static uint nodeVar309 = (uint)0;

static uint nodeVar310 = (uint)0;

static uint nodeVar311 = (uint)0;

static uint nodeVar312 = (uint)0;

static uint nodeVar313 = (uint)0;

static uint nodeVar314 = (uint)0;

static uint nodeVar315 = (uint)0;

static float3 nodeVar316 = (float3)0;

static float3 nodeVar317 = (float3)0;

static float3 nodeVar318 = (float3)0;

static uint nodeVar319 = (uint)0;

static uint nodeVar320 = (uint)0;

static uint nodeVar321 = (uint)0;

static uint nodeVar322 = (uint)0;

static uint nodeVar323 = (uint)0;

static uint nodeVar324 = (uint)0;

static uint nodeVar325 = (uint)0;

static uint nodeVar326 = (uint)0;

static uint nodeVar327 = (uint)0;

static uint nodeVar328 = (uint)0;

static uint nodeVar329 = (uint)0;

static uint nodeVar330 = (uint)0;

static uint nodeVar331 = (uint)0;

static uint nodeVar332 = (uint)0;

static uint nodeVar333 = (uint)0;

static uint nodeVar334 = (uint)0;

static uint nodeVar335 = (uint)0;

static uint nodeVar336 = (uint)0;

static uint nodeVar337 = (uint)0;

static uint nodeVar338 = (uint)0;

static uint nodeVar339 = (uint)0;

static uint nodeVar340 = (uint)0;

static uint nodeVar341 = (uint)0;

static uint nodeVar342 = (uint)0;

static uint nodeVar343 = (uint)0;

static uint nodeVar344 = (uint)0;

static uint nodeVar345 = (uint)0;

static uint nodeVar346 = (uint)0;

static uint nodeVar347 = (uint)0;

static uint nodeVar348 = (uint)0;

static uint nodeVar349 = (uint)0;

static uint nodeVar350 = (uint)0;

static float3 nodeVar351 = (float3)0;

static float3 nodeVar352 = (float3)0;

static float3 nodeVar353 = (float3)0;

static uint nodeVar354 = (uint)0;

static uint nodeVar355 = (uint)0;

static uint nodeVar356 = (uint)0;

static uint nodeVar357 = (uint)0;

static uint nodeVar358 = (uint)0;

static uint nodeVar359 = (uint)0;

static uint nodeVar360 = (uint)0;

static uint nodeVar361 = (uint)0;

static uint nodeVar362 = (uint)0;

static uint nodeVar363 = (uint)0;

static uint nodeVar364 = (uint)0;

static uint nodeVar365 = (uint)0;

static uint nodeVar366 = (uint)0;

static uint nodeVar367 = (uint)0;

static uint nodeVar368 = (uint)0;

static uint nodeVar369 = (uint)0;

static uint nodeVar370 = (uint)0;

static uint nodeVar371 = (uint)0;

static uint nodeVar372 = (uint)0;

static uint nodeVar373 = (uint)0;

static uint nodeVar374 = (uint)0;

static uint nodeVar375 = (uint)0;

static uint nodeVar376 = (uint)0;

static uint nodeVar377 = (uint)0;

static uint nodeVar378 = (uint)0;

static uint nodeVar379 = (uint)0;

static uint nodeVar380 = (uint)0;

static uint nodeVar381 = (uint)0;

static uint nodeVar382 = (uint)0;

static uint nodeVar383 = (uint)0;

static uint nodeVar384 = (uint)0;

static uint nodeVar385 = (uint)0;

static float3 nodeVar386 = (float3)0;

static float3 nodeVar387 = (float3)0;

static float3 nodeVar388 = (float3)0;

static uint nodeVar389 = (uint)0;

static uint nodeVar390 = (uint)0;

static uint nodeVar391 = (uint)0;

static uint nodeVar392 = (uint)0;

static uint nodeVar393 = (uint)0;

static uint nodeVar394 = (uint)0;

static uint nodeVar395 = (uint)0;

static uint nodeVar396 = (uint)0;

static uint nodeVar397 = (uint)0;

static uint nodeVar398 = (uint)0;

static uint nodeVar399 = (uint)0;

static uint nodeVar400 = (uint)0;

static uint nodeVar401 = (uint)0;

static uint nodeVar402 = (uint)0;

static uint nodeVar403 = (uint)0;

static uint nodeVar404 = (uint)0;

static uint nodeVar405 = (uint)0;

static uint nodeVar406 = (uint)0;

static uint nodeVar407 = (uint)0;

static uint nodeVar408 = (uint)0;

static uint nodeVar409 = (uint)0;

static uint nodeVar410 = (uint)0;

static uint nodeVar411 = (uint)0;

static uint nodeVar412 = (uint)0;

static uint nodeVar413 = (uint)0;

static uint nodeVar414 = (uint)0;

static uint nodeVar415 = (uint)0;

static uint nodeVar416 = (uint)0;

static uint nodeVar417 = (uint)0;

static uint nodeVar418 = (uint)0;

static uint nodeVar419 = (uint)0;

static uint nodeVar420 = (uint)0;

static float nodeVar421 = (float)0;

static float nodeVar422 = (float)0;

static float nodeVar423 = (float)0;

static float nodeVar424 = (float)0;

static float nodeVar425 = (float)0;

static float nodeVar426 = (float)0;

static float nodeVar427 = (float)0;

static float nodeVar428 = (float)0;

static float nodeVar429 = (float)0;

static float nodeVar430 = (float)0;

static float nodeVar431 = (float)0;

static float nodeVar432 = (float)0;

static float nodeVar433 = (float)0;

static float nodeVar434 = (float)0;

static float nodeVar435 = (float)0;

static float nodeVar436 = (float)0;

static float nodeVar437 = (float)0;

static float nodeVar438 = (float)0;

static float nodeVar439 = (float)0;

static float nodeVar440 = (float)0;

static float nodeVar441 = (float)0;

static float nodeVar442 = (float)0;

static float nodeVar443 = (float)0;

static float nodeVar444 = (float)0;

static float nodeVar445 = (float)0;

static float nodeVar446 = (float)0;

static float nodeVar447 = (float)0;

static float nodeVar448 = (float)0;

static float nodeVar449 = (float)0;

static float nodeVar450 = (float)0;

static float nodeVar451 = (float)0;

static float nodeVar452 = (float)0;

static float nodeVar453 = (float)0;

static float nodeVar454 = (float)0;

static float nodeVar455 = (float)0;

static float nodeVar456 = (float)0;

static float nodeVar457 = (float)0;

static float nodeVar458 = (float)0;

static float nodeVar459 = (float)0;

static float nodeVar460 = (float)0;

static float nodeVar461 = (float)0;

static float nodeVar462 = (float)0;

static float nodeVar463 = (float)0;

static float nodeVar464 = (float)0;

static float nodeVar465 = (float)0;

static float nodeVar466 = (float)0;

static float nodeVar467 = (float)0;

static float nodeVar468 = (float)0;

static float nodeVar469 = (float)0;

static float nodeVar470 = (float)0;

static float nodeVar471 = (float)0;

static float nodeVar472 = (float)0;

static float nodeVar473 = (float)0;

static float nodeVar474 = (float)0;

static float nodeVar475 = (float)0;

static float nodeVar476 = (float)0;

static float nodeVar477 = (float)0;

static float nodeVar478 = (float)0;

static float nodeVar479 = (float)0;

static float nodeVar480 = (float)0;

static float nodeVar481 = (float)0;

static float nodeVar482 = (float)0;

static float nodeVar483 = (float)0;

static float nodeVar484 = (float)0;

static float nodeVar485 = (float)0;

static float nodeVar486 = (float)0;

static float nodeVar487 = (float)0;

static float nodeVar488 = (float)0;

static float nodeVar489 = (float)0;

static float nodeVar490 = (float)0;

static float nodeVar491 = (float)0;

static float nodeVar492 = (float)0;

static float nodeVar493 = (float)0;

static float nodeVar494 = (float)0;

static float nodeVar495 = (float)0;

static float nodeVar496 = (float)0;

static float nodeVar497 = (float)0;

static float nodeVar498 = (float)0;

static float nodeVar499 = (float)0;

static float nodeVar500 = (float)0;

static float nodeVar501 = (float)0;

static float nodeVar502 = (float)0;

static float nodeVar503 = (float)0;

static float nodeVar504 = (float)0;

static float nodeVar505 = (float)0;

static float nodeVar506 = (float)0;

static float nodeVar507 = (float)0;

static float nodeVar508 = (float)0;

static float nodeVar509 = (float)0;

static float nodeVar510 = (float)0;

static float nodeVar511 = (float)0;

static float nodeVar512 = (float)0;

static float nodeVar513 = (float)0;

static float nodeVar514 = (float)0;

static float nodeVar515 = (float)0;

static float nodeVar516 = (float)0;

static float nodeVar517 = (float)0;

static float nodeVar518 = (float)0;

static float nodeVar519 = (float)0;

static float nodeVar520 = (float)0;

static float nodeVar521 = (float)0;

static float nodeVar522 = (float)0;

static float nodeVar523 = (float)0;

static float nodeVar524 = (float)0;

static float nodeVar525 = (float)0;

static float nodeVar526 = (float)0;

static float nodeVar527 = (float)0;

static float nodeVar528 = (float)0;

static float nodeVar529 = (float)0;

static float nodeVar530 = (float)0;

static float nodeVar531 = (float)0;

static float nodeVar532 = (float)0;

static float nodeVar533 = (float)0;

static float nodeVar534 = (float)0;

static float nodeVar535 = (float)0;

static float nodeVar536 = (float)0;

static float nodeVar537 = (float)0;

static float nodeVar538 = (float)0;

static float nodeVar539 = (float)0;

static float nodeVar540 = (float)0;

static float nodeVar541 = (float)0;

static float nodeVar542 = (float)0;

static float nodeVar543 = (float)0;

static float nodeVar544 = (float)0;

static float nodeVar545 = (float)0;

static float nodeVar546 = (float)0;

static float nodeVar547 = (float)0;

static float nodeVar548 = (float)0;

static float nodeVar549 = (float)0;

static float nodeVar550 = (float)0;

static float nodeVar551 = (float)0;

static float nodeVar552 = (float)0;

static float nodeVar553 = (float)0;

static float nodeVar554 = (float)0;

static float nodeVar555 = (float)0;

static float nodeVar556 = (float)0;

static float nodeVar557 = (float)0;

static float nodeVar558 = (float)0;

static float nodeVar559 = (float)0;

static float nodeVar560 = (float)0;

static float nodeVar561 = (float)0;

static float nodeVar562 = (float)0;

static float nodeVar563 = (float)0;

static float nodeVar564 = (float)0;

static float nodeVar565 = (float)0;

static float nodeVar566 = (float)0;

static float nodeVar567 = (float)0;

static float nodeVar568 = (float)0;

static float nodeVar569 = (float)0;

static float nodeVar570 = (float)0;

static float nodeVar571 = (float)0;

static float nodeVar572 = (float)0;

static float nodeVar573 = (float)0;

static float nodeVar574 = (float)0;

static float nodeVar575 = (float)0;

static float nodeVar576 = (float)0;

static float nodeVar577 = (float)0;

static float nodeVar578 = (float)0;

static float nodeVar579 = (float)0;

static float nodeVar580 = (float)0;

static float nodeVar581 = (float)0;

static float nodeVar582 = (float)0;

static float nodeVar583 = (float)0;

static float nodeVar584 = (float)0;

static float nodeVar585 = (float)0;

static float nodeVar586 = (float)0;

static float nodeVar587 = (float)0;

static float nodeVar588 = (float)0;

static float nodeVar589 = (float)0;

static float nodeVar590 = (float)0;

static float nodeVar591 = (float)0;

static float nodeVar592 = (float)0;

static float nodeVar593 = (float)0;

static float nodeVar594 = (float)0;

static float nodeVar595 = (float)0;

static float nodeVar596 = (float)0;

static float nodeVar597 = (float)0;

static float nodeVar598 = (float)0;

static float nodeVar599 = (float)0;

static float nodeVar600 = (float)0;

static float nodeVar601 = (float)0;

static float nodeVar602 = (float)0;

static float nodeVar603 = (float)0;

static float nodeVar604 = (float)0;

static float nodeVar605 = (float)0;

static float nodeVar606 = (float)0;

static float nodeVar607 = (float)0;

static float nodeVar608 = (float)0;

static float nodeVar609 = (float)0;

static float nodeVar610 = (float)0;

static float nodeVar611 = (float)0;

static float nodeVar612 = (float)0;

static float nodeVar613 = (float)0;

static float nodeVar614 = (float)0;

static float nodeVar615 = (float)0;

static float nodeVar616 = (float)0;

static float nodeVar617 = (float)0;

static float nodeVar618 = (float)0;

static float nodeVar619 = (float)0;

static float nodeVar620 = (float)0;

static float nodeVar621 = (float)0;

static float nodeVar622 = (float)0;

static float nodeVar623 = (float)0;

static float nodeVar624 = (float)0;

static float nodeVar625 = (float)0;

static float nodeVar626 = (float)0;

static float nodeVar627 = (float)0;

static float nodeVar628 = (float)0;

static float nodeVar629 = (float)0;

static float nodeVar630 = (float)0;

static float nodeVar631 = (float)0;

static float nodeVar632 = (float)0;

static float nodeVar633 = (float)0;

static float nodeVar634 = (float)0;

static float nodeVar635 = (float)0;

static float nodeVar636 = (float)0;

static float nodeVar637 = (float)0;

static float nodeVar638 = (float)0;

static float nodeVar639 = (float)0;

static float nodeVar640 = (float)0;

static float nodeVar641 = (float)0;

static float nodeVar642 = (float)0;

static float nodeVar643 = (float)0;

static float nodeVar644 = (float)0;

static float nodeVar645 = (float)0;

static float nodeVar646 = (float)0;

static float nodeVar647 = (float)0;

static float nodeVar648 = (float)0;

static float nodeVar649 = (float)0;

static float nodeVar650 = (float)0;

static float nodeVar651 = (float)0;

static float nodeVar652 = (float)0;

static float nodeVar653 = (float)0;

static float nodeVar654 = (float)0;

static float nodeVar655 = (float)0;

static float nodeVar656 = (float)0;

static float nodeVar657 = (float)0;

static float nodeVar658 = (float)0;

static float nodeVar659 = (float)0;

static float nodeVar660 = (float)0;

static float nodeVar661 = (float)0;

static float nodeVar662 = (float)0;

static float nodeVar663 = (float)0;

static float nodeVar664 = (float)0;

static float nodeVar665 = (float)0;

static float nodeVar666 = (float)0;

static float nodeVar667 = (float)0;

static float nodeVar668 = (float)0;

static float nodeVar669 = (float)0;

static float nodeVar670 = (float)0;

static float nodeVar671 = (float)0;

static float nodeVar672 = (float)0;

static float nodeVar673 = (float)0;

static float nodeVar674 = (float)0;

static float nodeVar675 = (float)0;

static float nodeVar676 = (float)0;

static float nodeVar677 = (float)0;

static float nodeVar678 = (float)0;

static float nodeVar679 = (float)0;

static float nodeVar680 = (float)0;

static float nodeVar681 = (float)0;

static float nodeVar682 = (float)0;

static float nodeVar683 = (float)0;

static float nodeVar684 = (float)0;

static float nodeVar685 = (float)0;

static float nodeVar686 = (float)0;

static float nodeVar687 = (float)0;

static float nodeVar688 = (float)0;

static float nodeVar689 = (float)0;

static float nodeVar690 = (float)0;

static float nodeVar691 = (float)0;

static float nodeVar692 = (float)0;

static float nodeVar693 = (float)0;

static float nodeVar694 = (float)0;

static float nodeVar695 = (float)0;

static float nodeVar696 = (float)0;

static float nodeVar697 = (float)0;

static float nodeVar698 = (float)0;

static float nodeVar699 = (float)0;

static float nodeVar700 = (float)0;

static float nodeVar701 = (float)0;

static float nodeVar702 = (float)0;

static float nodeVar703 = (float)0;

static float nodeVar704 = (float)0;

static float nodeVar705 = (float)0;

static float nodeVar706 = (float)0;

static float nodeVar707 = (float)0;

static float nodeVar708 = (float)0;

static float nodeVar709 = (float)0;

static float nodeVar710 = (float)0;

static float nodeVar711 = (float)0;

static float nodeVar712 = (float)0;

static float nodeVar713 = (float)0;

static float nodeVar714 = (float)0;

static float nodeVar715 = (float)0;

static float nodeVar716 = (float)0;

static float nodeVar717 = (float)0;

static float nodeVar718 = (float)0;

static float nodeVar719 = (float)0;

static float nodeVar720 = (float)0;

static float nodeVar721 = (float)0;

static float nodeVar722 = (float)0;

static float nodeVar723 = (float)0;

static float nodeVar724 = (float)0;

static float nodeVar725 = (float)0;

static float nodeVar726 = (float)0;

static float nodeVar727 = (float)0;

static float nodeVar728 = (float)0;

static float nodeVar729 = (float)0;

static float nodeVar730 = (float)0;

static float nodeVar731 = (float)0;

static float nodeVar732 = (float)0;

static float nodeVar733 = (float)0;

static float nodeVar734 = (float)0;

static float nodeVar735 = (float)0;

static float nodeVar736 = (float)0;

static float nodeVar737 = (float)0;

static float nodeVar738 = (float)0;

static float nodeVar739 = (float)0;

static float nodeVar740 = (float)0;

static float nodeVar741 = (float)0;

static float nodeVar742 = (float)0;

static float nodeVar743 = (float)0;

static float nodeVar744 = (float)0;

static float nodeVar745 = (float)0;

static float nodeVar746 = (float)0;

static float nodeVar747 = (float)0;

static float nodeVar748 = (float)0;

static float nodeVar749 = (float)0;

static float nodeVar750 = (float)0;

static float nodeVar751 = (float)0;

static float nodeVar752 = (float)0;

static float nodeVar753 = (float)0;

static float nodeVar754 = (float)0;

static float nodeVar755 = (float)0;

static float nodeVar756 = (float)0;

static float nodeVar757 = (float)0;

static float nodeVar758 = (float)0;

static float nodeVar759 = (float)0;

static float nodeVar760 = (float)0;

static float nodeVar761 = (float)0;

static float nodeVar762 = (float)0;

static float nodeVar763 = (float)0;

static float nodeVar764 = (float)0;

static float nodeVar765 = (float)0;

static float nodeVar766 = (float)0;

static float nodeVar767 = (float)0;

static float nodeVar768 = (float)0;

static float nodeVar769 = (float)0;

static float nodeVar770 = (float)0;

static float nodeVar771 = (float)0;

static float nodeVar772 = (float)0;

static float nodeVar773 = (float)0;

static float nodeVar774 = (float)0;

static float nodeVar775 = (float)0;

static float nodeVar776 = (float)0;

static float nodeVar777 = (float)0;

static float nodeVar778 = (float)0;

static float nodeVar779 = (float)0;

static float nodeVar780 = (float)0;

static float nodeVar781 = (float)0;

static float nodeVar782 = (float)0;

static float nodeVar783 = (float)0;

static float nodeVar784 = (float)0;

static float nodeVar785 = (float)0;

static float nodeVar786 = (float)0;

static float nodeVar787 = (float)0;

static float nodeVar788 = (float)0;

static float nodeVar789 = (float)0;

static float nodeVar790 = (float)0;

static float nodeVar791 = (float)0;

static float nodeVar792 = (float)0;

static float nodeVar793 = (float)0;

static float nodeVar794 = (float)0;

static float nodeVar795 = (float)0;

static float nodeVar796 = (float)0;

static float nodeVar797 = (float)0;

static float nodeVar798 = (float)0;

static float nodeVar799 = (float)0;

static float nodeVar800 = (float)0;

static float nodeVar801 = (float)0;

static float nodeVar802 = (float)0;

static float nodeVar803 = (float)0;

static float nodeVar804 = (float)0;

static float nodeVar805 = (float)0;

static float nodeVar806 = (float)0;

static float nodeVar807 = (float)0;

static float nodeVar808 = (float)0;

static float nodeVar809 = (float)0;

static float nodeVar810 = (float)0;

static float nodeVar811 = (float)0;

static float nodeVar812 = (float)0;

static float nodeVar813 = (float)0;

static float nodeVar814 = (float)0;

static float nodeVar815 = (float)0;

static float nodeVar816 = (float)0;

static float nodeVar817 = (float)0;

static float nodeVar818 = (float)0;

static float nodeVar819 = (float)0;

static float nodeVar820 = (float)0;

static float nodeVar821 = (float)0;

static float nodeVar822 = (float)0;

static float nodeVar823 = (float)0;

static float nodeVar824 = (float)0;

static float nodeVar825 = (float)0;

static float nodeVar826 = (float)0;

static float nodeVar827 = (float)0;

static float nodeVar828 = (float)0;

static float nodeVar829 = (float)0;

static float nodeVar830 = (float)0;

static float nodeVar831 = (float)0;

static float nodeVar832 = (float)0;

static float nodeVar833 = (float)0;

static float nodeVar834 = (float)0;

static float nodeVar835 = (float)0;

static float nodeVar836 = (float)0;

static float nodeVar837 = (float)0;

static float nodeVar838 = (float)0;

static float nodeVar839 = (float)0;

static float nodeVar840 = (float)0;

static float nodeVar841 = (float)0;

static float nodeVar842 = (float)0;

static float nodeVar843 = (float)0;

static float nodeVar844 = (float)0;

static float nodeVar845 = (float)0;

static float nodeVar846 = (float)0;

static float nodeVar847 = (float)0;

static float nodeVar848 = (float)0;

static float nodeVar849 = (float)0;

static float nodeVar850 = (float)0;

static float nodeVar851 = (float)0;

static float nodeVar852 = (float)0;

static float nodeVar853 = (float)0;

static float nodeVar854 = (float)0;

static float nodeVar855 = (float)0;

static float nodeVar856 = (float)0;

static float nodeVar857 = (float)0;

static float nodeVar858 = (float)0;

static float nodeVar859 = (float)0;

static float nodeVar860 = (float)0;

static float nodeVar861 = (float)0;

static float nodeVar862 = (float)0;

static float nodeVar863 = (float)0;

static float nodeVar864 = (float)0;

static float nodeVar865 = (float)0;

static float nodeVar866 = (float)0;

static float nodeVar867 = (float)0;

static float nodeVar868 = (float)0;

static float nodeVar869 = (float)0;

static float nodeVar870 = (float)0;

static float nodeVar871 = (float)0;

static float nodeVar872 = (float)0;

static float nodeVar873 = (float)0;

static float nodeVar874 = (float)0;

static float nodeVar875 = (float)0;

static float nodeVar876 = (float)0;

static float nodeVar877 = (float)0;

static float nodeVar878 = (float)0;

static float nodeVar879 = (float)0;

static float nodeVar880 = (float)0;

static float nodeVar881 = (float)0;

static float nodeVar882 = (float)0;

static float nodeVar883 = (float)0;

static float nodeVar884 = (float)0;

static float nodeVar885 = (float)0;

static float nodeVar886 = (float)0;

static float nodeVar887 = (float)0;

static float nodeVar888 = (float)0;

static float nodeVar889 = (float)0;

static float nodeVar890 = (float)0;

static float nodeVar891 = (float)0;

static float nodeVar892 = (float)0;

static float nodeVar893 = (float)0;

static float nodeVar894 = (float)0;

static float nodeVar895 = (float)0;

static float nodeVar896 = (float)0;

static float nodeVar897 = (float)0;

static float nodeVar898 = (float)0;

static float nodeVar899 = (float)0;

static float nodeVar900 = (float)0;

static float nodeVar901 = (float)0;

static float nodeVar902 = (float)0;

static float nodeVar903 = (float)0;

static float nodeVar904 = (float)0;

static float nodeVar905 = (float)0;

static float nodeVar906 = (float)0;

static float nodeVar907 = (float)0;

static float nodeVar908 = (float)0;

static float nodeVar909 = (float)0;

static float nodeVar910 = (float)0;

static float nodeVar911 = (float)0;

static float nodeVar912 = (float)0;

static float nodeVar913 = (float)0;

static float nodeVar914 = (float)0;

static float nodeVar915 = (float)0;

static float nodeVar916 = (float)0;

static float nodeVar917 = (float)0;

static float nodeVar918 = (float)0;

static float nodeVar919 = (float)0;

static float nodeVar920 = (float)0;

static float nodeVar921 = (float)0;

static float nodeVar922 = (float)0;

static float nodeVar923 = (float)0;

static float nodeVar924 = (float)0;

static float nodeVar925 = (float)0;

static float nodeVar926 = (float)0;

static float nodeVar927 = (float)0;

static float nodeVar928 = (float)0;

static float nodeVar929 = (float)0;

static float nodeVar930 = (float)0;

static float nodeVar931 = (float)0;

static float nodeVar932 = (float)0;

static float nodeVar933 = (float)0;

static float nodeVar934 = (float)0;

static float nodeVar935 = (float)0;

static float nodeVar936 = (float)0;

static float nodeVar937 = (float)0;

static float nodeVar938 = (float)0;

static float nodeVar939 = (float)0;

static float nodeVar940 = (float)0;

static float nodeVar941 = (float)0;

static float nodeVar942 = (float)0;

static float nodeVar943 = (float)0;

static float nodeVar944 = (float)0;

static float nodeVar945 = (float)0;

static float nodeVar946 = (float)0;

static float nodeVar947 = (float)0;

static float nodeVar948 = (float)0;

static float nodeVar949 = (float)0;

static float nodeVar950 = (float)0;

static float nodeVar951 = (float)0;

static float nodeVar952 = (float)0;

static float nodeVar953 = (float)0;

static float nodeVar954 = (float)0;

static float nodeVar955 = (float)0;

static float nodeVar956 = (float)0;

static float nodeVar957 = (float)0;

static float nodeVar958 = (float)0;

static float nodeVar959 = (float)0;

static float nodeVar960 = (float)0;

static float nodeVar961 = (float)0;

static float nodeVar962 = (float)0;

static float nodeVar963 = (float)0;

static float nodeVar964 = (float)0;

static float nodeVar965 = (float)0;

static float nodeVar966 = (float)0;

static float nodeVar967 = (float)0;

static float nodeVar968 = (float)0;

static float nodeVar969 = (float)0;

static float nodeVar970 = (float)0;

static float nodeVar971 = (float)0;

static float nodeVar972 = (float)0;

static float nodeVar973 = (float)0;

static float nodeVar974 = (float)0;

static float nodeVar975 = (float)0;

static float nodeVar976 = (float)0;

static float nodeVar977 = (float)0;

static float nodeVar978 = (float)0;

static float nodeVar979 = (float)0;

static float nodeVar980 = (float)0;

static float nodeVar981 = (float)0;

static float nodeVar982 = (float)0;

static float nodeVar983 = (float)0;

static float nodeVar984 = (float)0;

static float nodeVar985 = (float)0;

static float nodeVar986 = (float)0;

static float nodeVar987 = (float)0;

static float nodeVar988 = (float)0;

static float nodeVar989 = (float)0;

static float nodeVar990 = (float)0;

static float nodeVar991 = (float)0;

static float nodeVar992 = (float)0;

static float nodeVar993 = (float)0;

static float nodeVar994 = (float)0;

static float nodeVar995 = (float)0;

static float nodeVar996 = (float)0;

static float nodeVar997 = (float)0;

static float nodeVar998 = (float)0;

static float nodeVar999 = (float)0;

static float nodeVar1000 = (float)0;

static float nodeVar1001 = (float)0;

static float nodeVar1002 = (float)0;

static float nodeVar1003 = (float)0;

static float nodeVar1004 = (float)0;

static float nodeVar1005 = (float)0;

static float nodeVar1006 = (float)0;

static float nodeVar1007 = (float)0;

static float nodeVar1008 = (float)0;

static float nodeVar1009 = (float)0;

static float nodeVar1010 = (float)0;

static float nodeVar1011 = (float)0;

static float nodeVar1012 = (float)0;

static float nodeVar1013 = (float)0;

static float nodeVar1014 = (float)0;

static float nodeVar1015 = (float)0;

static float nodeVar1016 = (float)0;

static float nodeVar1017 = (float)0;

static float nodeVar1018 = (float)0;

static float nodeVar1019 = (float)0;

static float nodeVar1020 = (float)0;

static float nodeVar1021 = (float)0;

static float nodeVar1022 = (float)0;

static float nodeVar1023 = (float)0;

static float nodeVar1024 = (float)0;

static float nodeVar1025 = (float)0;

static float nodeVar1026 = (float)0;

static float nodeVar1027 = (float)0;

static float nodeVar1028 = (float)0;

static float nodeVar1029 = (float)0;

static float nodeVar1030 = (float)0;

static float nodeVar1031 = (float)0;

static float nodeVar1032 = (float)0;

static float nodeVar1033 = (float)0;

static float nodeVar1034 = (float)0;

static float nodeVar1035 = (float)0;

static float nodeVar1036 = (float)0;

static float nodeVar1037 = (float)0;

static float nodeVar1038 = (float)0;

static float nodeVar1039 = (float)0;

static float nodeVar1040 = (float)0;

static float nodeVar1041 = (float)0;

static float nodeVar1042 = (float)0;

static float nodeVar1043 = (float)0;

static float nodeVar1044 = (float)0;

static float nodeVar1045 = (float)0;

static float nodeVar1046 = (float)0;

static float nodeVar1047 = (float)0;

static float nodeVar1048 = (float)0;

static float nodeVar1049 = (float)0;

static float nodeVar1050 = (float)0;

static float nodeVar1051 = (float)0;

static float nodeVar1052 = (float)0;

static float nodeVar1053 = (float)0;

static float nodeVar1054 = (float)0;

static float nodeVar1055 = (float)0;

static float nodeVar1056 = (float)0;

static float nodeVar1057 = (float)0;

static float nodeVar1058 = (float)0;

static float nodeVar1059 = (float)0;

static float nodeVar1060 = (float)0;

static float nodeVar1061 = (float)0;

static float nodeVar1062 = (float)0;

static float nodeVar1063 = (float)0;

static float nodeVar1064 = (float)0;

static float nodeVar1065 = (float)0;

static float nodeVar1066 = (float)0;

static float nodeVar1067 = (float)0;

static float nodeVar1068 = (float)0;

static float nodeVar1069 = (float)0;

static float nodeVar1070 = (float)0;

static float nodeVar1071 = (float)0;

static float nodeVar1072 = (float)0;

static float nodeVar1073 = (float)0;

static float nodeVar1074 = (float)0;

static float nodeVar1075 = (float)0;

static float nodeVar1076 = (float)0;

static float nodeVar1077 = (float)0;

static float nodeVar1078 = (float)0;

static float nodeVar1079 = (float)0;

static float nodeVar1080 = (float)0;

static float nodeVar1081 = (float)0;

static float nodeVar1082 = (float)0;

static float nodeVar1083 = (float)0;

static float nodeVar1084 = (float)0;

static float nodeVar1085 = (float)0;

static float nodeVar1086 = (float)0;

static float nodeVar1087 = (float)0;

static float nodeVar1088 = (float)0;

static float nodeVar1089 = (float)0;

static float nodeVar1090 = (float)0;

static float nodeVar1091 = (float)0;

static float nodeVar1092 = (float)0;

static float nodeVar1093 = (float)0;

static float nodeVar1094 = (float)0;

static float nodeVar1095 = (float)0;

static float nodeVar1096 = (float)0;

static float nodeVar1097 = (float)0;

static float nodeVar1098 = (float)0;

static float nodeVar1099 = (float)0;

static float nodeVar1100 = (float)0;

static float nodeVar1101 = (float)0;

static float nodeVar1102 = (float)0;

static float nodeVar1103 = (float)0;

static float nodeVar1104 = (float)0;

static float nodeVar1105 = (float)0;

static float nodeVar1106 = (float)0;

static float nodeVar1107 = (float)0;

static float nodeVar1108 = (float)0;

static float nodeVar1109 = (float)0;

static float nodeVar1110 = (float)0;

static float nodeVar1111 = (float)0;

static float nodeVar1112 = (float)0;

static float nodeVar1113 = (float)0;

static float nodeVar1114 = (float)0;

static float nodeVar1115 = (float)0;

static float nodeVar1116 = (float)0;

static float nodeVar1117 = (float)0;

static float nodeVar1118 = (float)0;

static float nodeVar1119 = (float)0;

static float nodeVar1120 = (float)0;

static float nodeVar1121 = (float)0;

static float nodeVar1122 = (float)0;

static float nodeVar1123 = (float)0;

static float nodeVar1124 = (float)0;

static float nodeVar1125 = (float)0;

static float nodeVar1126 = (float)0;

static float nodeVar1127 = (float)0;

static float nodeVar1128 = (float)0;

static float nodeVar1129 = (float)0;

static float nodeVar1130 = (float)0;

static float nodeVar1131 = (float)0;

static float nodeVar1132 = (float)0;

static float nodeVar1133 = (float)0;

static float nodeVar1134 = (float)0;

static float nodeVar1135 = (float)0;

static float nodeVar1136 = (float)0;

static float nodeVar1137 = (float)0;

static float nodeVar1138 = (float)0;

static float nodeVar1139 = (float)0;

static float nodeVar1140 = (float)0;

static float nodeVar1141 = (float)0;

static float nodeVar1142 = (float)0;

static float nodeVar1143 = (float)0;

static float nodeVar1144 = (float)0;

static float nodeVar1145 = (float)0;

static float nodeVar1146 = (float)0;

static float nodeVar1147 = (float)0;

static float nodeVar1148 = (float)0;

static float nodeVar1149 = (float)0;

static float nodeVar1150 = (float)0;

static float nodeVar1151 = (float)0;

static float nodeVar1152 = (float)0;

static float nodeVar1153 = (float)0;

static float nodeVar1154 = (float)0;

static float nodeVar1155 = (float)0;

static float nodeVar1156 = (float)0;

static float nodeVar1157 = (float)0;

static float nodeVar1158 = (float)0;

static float nodeVar1159 = (float)0;

static float nodeVar1160 = (float)0;

static float nodeVar1161 = (float)0;

static float nodeVar1162 = (float)0;

static float nodeVar1163 = (float)0;

static float nodeVar1164 = (float)0;

static float nodeVar1165 = (float)0;

static float nodeVar1166 = (float)0;

static float nodeVar1167 = (float)0;

static float nodeVar1168 = (float)0;

static float nodeVar1169 = (float)0;

static float nodeVar1170 = (float)0;

static float nodeVar1171 = (float)0;

static float nodeVar1172 = (float)0;

static float nodeVar1173 = (float)0;

static float nodeVar1174 = (float)0;

static float nodeVar1175 = (float)0;

static float nodeVar1176 = (float)0;

static float nodeVar1177 = (float)0;

static float nodeVar1178 = (float)0;

static float nodeVar1179 = (float)0;

static float nodeVar1180 = (float)0;

static float nodeVar1181 = (float)0;

static float nodeVar1182 = (float)0;

static float nodeVar1183 = (float)0;

static float nodeVar1184 = (float)0;

static float nodeVar1185 = (float)0;

static float nodeVar1186 = (float)0;

static float nodeVar1187 = (float)0;

static float nodeVar1188 = (float)0;

float3 tsl_mod_vec3(float3 x, float3 y);


float3 tsl_mod_vec3(float3 x, float3 y) {
return x - y * floor( x / y );
}


[shader("compute")]
[numthreads(64, 1, 1)]
void main(uint3 globalId : SV_DispatchThreadID, uint3 workgroupId : SV_GroupID, uint3 localId : SV_GroupThreadID) {
let numWorkgroups = WorkgroupCount();

	
	

	
	instanceIndex = globalId.x
		+ globalId.y * ( 64 * numWorkgroups.x )
		+ globalId.z * ( 64 * numWorkgroups.x ) * ( 1 * numWorkgroups.y );

	
	


	
	if (( instanceIndex >= object.nodeUniform1 )) { return; }

	let nodeConst0 = int2( int( ( instanceIndex % 1024u ) ), int( ( instanceIndex / 1024u ) ) );
	nodeVar0 = ( float2( nodeConst0 ) / float2( 1024.0 ) );
	let nodeConst1 = ( float3( nodeVar0, 0.5 ) * float3( 4.0 ) );
	nodeVar1 = floor( nodeConst1 );
	nodeVar2 = frac( nodeConst1 );
	nodeVar3 = ( ( ( nodeVar2 * nodeVar2 ) * nodeVar2 ) * ( ( nodeVar2 * ( ( nodeVar2 * float3( 6.0 ) ) - float3( 15.0 ) ) ) + float3( 10.0 ) ) );
	let nodeConst2 = uint3( tsl_mod_vec3( ( nodeVar1 + float3( 0.0, 0.0, 0.0 ) ), float3( 4.0 ) ) );
	nodeVar4 = ( ( nodeConst2.x * 1664525u ) + 1013904223u );
	nodeVar5 = ( ( nodeConst2.y * 1664525u ) + 1013904223u );
	nodeVar6 = ( ( nodeConst2.z * 1664525u ) + 1013904223u );
	nodeVar4 = ( nodeVar4 + ( nodeVar5 * nodeVar6 ) );
	nodeVar5 = ( nodeVar5 + ( nodeVar6 * nodeVar4 ) );
	nodeVar6 = ( nodeVar6 + ( nodeVar4 * nodeVar5 ) );
	nodeVar4 = ( nodeVar4 ^ ( nodeVar4 >> 16u ) );
	nodeVar5 = ( nodeVar5 ^ ( nodeVar5 >> 16u ) );
	nodeVar6 = ( nodeVar6 ^ ( nodeVar6 >> 16u ) );
	nodeVar4 = ( nodeVar4 + ( nodeVar5 * nodeVar6 ) );
	nodeVar5 = ( nodeVar5 + ( nodeVar6 * nodeVar4 ) );
	nodeVar6 = ( nodeVar6 + ( nodeVar4 * nodeVar5 ) );
	nodeVar7 = ( ( nodeVar4 >> 24u ) & 15u );
	let nodeConst3 = uint3( tsl_mod_vec3( ( nodeVar1 + float3( 1.0, 0.0, 0.0 ) ), float3( 4.0 ) ) );
	nodeVar8 = ( ( nodeConst3.x * 1664525u ) + 1013904223u );
	nodeVar9 = ( ( nodeConst3.y * 1664525u ) + 1013904223u );
	nodeVar10 = ( ( nodeConst3.z * 1664525u ) + 1013904223u );
	nodeVar8 = ( nodeVar8 + ( nodeVar9 * nodeVar10 ) );
	nodeVar9 = ( nodeVar9 + ( nodeVar10 * nodeVar8 ) );
	nodeVar10 = ( nodeVar10 + ( nodeVar8 * nodeVar9 ) );
	nodeVar8 = ( nodeVar8 ^ ( nodeVar8 >> 16u ) );
	nodeVar9 = ( nodeVar9 ^ ( nodeVar9 >> 16u ) );
	nodeVar10 = ( nodeVar10 ^ ( nodeVar10 >> 16u ) );
	nodeVar8 = ( nodeVar8 + ( nodeVar9 * nodeVar10 ) );
	nodeVar9 = ( nodeVar9 + ( nodeVar10 * nodeVar8 ) );
	nodeVar10 = ( nodeVar10 + ( nodeVar8 * nodeVar9 ) );
	nodeVar11 = ( ( nodeVar8 >> 24u ) & 15u );
	let nodeConst4 = uint3( tsl_mod_vec3( ( nodeVar1 + float3( 0.0, 1.0, 0.0 ) ), float3( 4.0 ) ) );
	nodeVar12 = ( ( nodeConst4.x * 1664525u ) + 1013904223u );
	nodeVar13 = ( ( nodeConst4.y * 1664525u ) + 1013904223u );
	nodeVar14 = ( ( nodeConst4.z * 1664525u ) + 1013904223u );
	nodeVar12 = ( nodeVar12 + ( nodeVar13 * nodeVar14 ) );
	nodeVar13 = ( nodeVar13 + ( nodeVar14 * nodeVar12 ) );
	nodeVar14 = ( nodeVar14 + ( nodeVar12 * nodeVar13 ) );
	nodeVar12 = ( nodeVar12 ^ ( nodeVar12 >> 16u ) );
	nodeVar13 = ( nodeVar13 ^ ( nodeVar13 >> 16u ) );
	nodeVar14 = ( nodeVar14 ^ ( nodeVar14 >> 16u ) );
	nodeVar12 = ( nodeVar12 + ( nodeVar13 * nodeVar14 ) );
	nodeVar13 = ( nodeVar13 + ( nodeVar14 * nodeVar12 ) );
	nodeVar14 = ( nodeVar14 + ( nodeVar12 * nodeVar13 ) );
	nodeVar15 = ( ( nodeVar12 >> 24u ) & 15u );
	let nodeConst5 = uint3( tsl_mod_vec3( ( nodeVar1 + float3( 1.0, 1.0, 0.0 ) ), float3( 4.0 ) ) );
	nodeVar16 = ( ( nodeConst5.x * 1664525u ) + 1013904223u );
	nodeVar17 = ( ( nodeConst5.y * 1664525u ) + 1013904223u );
	nodeVar18 = ( ( nodeConst5.z * 1664525u ) + 1013904223u );
	nodeVar16 = ( nodeVar16 + ( nodeVar17 * nodeVar18 ) );
	nodeVar17 = ( nodeVar17 + ( nodeVar18 * nodeVar16 ) );
	nodeVar18 = ( nodeVar18 + ( nodeVar16 * nodeVar17 ) );
	nodeVar16 = ( nodeVar16 ^ ( nodeVar16 >> 16u ) );
	nodeVar17 = ( nodeVar17 ^ ( nodeVar17 >> 16u ) );
	nodeVar18 = ( nodeVar18 ^ ( nodeVar18 >> 16u ) );
	nodeVar16 = ( nodeVar16 + ( nodeVar17 * nodeVar18 ) );
	nodeVar17 = ( nodeVar17 + ( nodeVar18 * nodeVar16 ) );
	nodeVar18 = ( nodeVar18 + ( nodeVar16 * nodeVar17 ) );
	nodeVar19 = ( ( nodeVar16 >> 24u ) & 15u );
	let nodeConst6 = uint3( tsl_mod_vec3( ( nodeVar1 + float3( 0.0, 0.0, 1.0 ) ), float3( 4.0 ) ) );
	nodeVar20 = ( ( nodeConst6.x * 1664525u ) + 1013904223u );
	nodeVar21 = ( ( nodeConst6.y * 1664525u ) + 1013904223u );
	nodeVar22 = ( ( nodeConst6.z * 1664525u ) + 1013904223u );
	nodeVar20 = ( nodeVar20 + ( nodeVar21 * nodeVar22 ) );
	nodeVar21 = ( nodeVar21 + ( nodeVar22 * nodeVar20 ) );
	nodeVar22 = ( nodeVar22 + ( nodeVar20 * nodeVar21 ) );
	nodeVar20 = ( nodeVar20 ^ ( nodeVar20 >> 16u ) );
	nodeVar21 = ( nodeVar21 ^ ( nodeVar21 >> 16u ) );
	nodeVar22 = ( nodeVar22 ^ ( nodeVar22 >> 16u ) );
	nodeVar20 = ( nodeVar20 + ( nodeVar21 * nodeVar22 ) );
	nodeVar21 = ( nodeVar21 + ( nodeVar22 * nodeVar20 ) );
	nodeVar22 = ( nodeVar22 + ( nodeVar20 * nodeVar21 ) );
	nodeVar23 = ( ( nodeVar20 >> 24u ) & 15u );
	let nodeConst7 = uint3( tsl_mod_vec3( ( nodeVar1 + float3( 1.0, 0.0, 1.0 ) ), float3( 4.0 ) ) );
	nodeVar24 = ( ( nodeConst7.x * 1664525u ) + 1013904223u );
	nodeVar25 = ( ( nodeConst7.y * 1664525u ) + 1013904223u );
	nodeVar26 = ( ( nodeConst7.z * 1664525u ) + 1013904223u );
	nodeVar24 = ( nodeVar24 + ( nodeVar25 * nodeVar26 ) );
	nodeVar25 = ( nodeVar25 + ( nodeVar26 * nodeVar24 ) );
	nodeVar26 = ( nodeVar26 + ( nodeVar24 * nodeVar25 ) );
	nodeVar24 = ( nodeVar24 ^ ( nodeVar24 >> 16u ) );
	nodeVar25 = ( nodeVar25 ^ ( nodeVar25 >> 16u ) );
	nodeVar26 = ( nodeVar26 ^ ( nodeVar26 >> 16u ) );
	nodeVar24 = ( nodeVar24 + ( nodeVar25 * nodeVar26 ) );
	nodeVar25 = ( nodeVar25 + ( nodeVar26 * nodeVar24 ) );
	nodeVar26 = ( nodeVar26 + ( nodeVar24 * nodeVar25 ) );
	nodeVar27 = ( ( nodeVar24 >> 24u ) & 15u );
	let nodeConst8 = uint3( tsl_mod_vec3( ( nodeVar1 + float3( 0.0, 1.0, 1.0 ) ), float3( 4.0 ) ) );
	nodeVar28 = ( ( nodeConst8.x * 1664525u ) + 1013904223u );
	nodeVar29 = ( ( nodeConst8.y * 1664525u ) + 1013904223u );
	nodeVar30 = ( ( nodeConst8.z * 1664525u ) + 1013904223u );
	nodeVar28 = ( nodeVar28 + ( nodeVar29 * nodeVar30 ) );
	nodeVar29 = ( nodeVar29 + ( nodeVar30 * nodeVar28 ) );
	nodeVar30 = ( nodeVar30 + ( nodeVar28 * nodeVar29 ) );
	nodeVar28 = ( nodeVar28 ^ ( nodeVar28 >> 16u ) );
	nodeVar29 = ( nodeVar29 ^ ( nodeVar29 >> 16u ) );
	nodeVar30 = ( nodeVar30 ^ ( nodeVar30 >> 16u ) );
	nodeVar28 = ( nodeVar28 + ( nodeVar29 * nodeVar30 ) );
	nodeVar29 = ( nodeVar29 + ( nodeVar30 * nodeVar28 ) );
	nodeVar30 = ( nodeVar30 + ( nodeVar28 * nodeVar29 ) );
	nodeVar31 = ( ( nodeVar28 >> 24u ) & 15u );
	let nodeConst9 = uint3( tsl_mod_vec3( ( nodeVar1 + float3( 1.0, 1.0, 1.0 ) ), float3( 4.0 ) ) );
	nodeVar32 = ( ( nodeConst9.x * 1664525u ) + 1013904223u );
	nodeVar33 = ( ( nodeConst9.y * 1664525u ) + 1013904223u );
	nodeVar34 = ( ( nodeConst9.z * 1664525u ) + 1013904223u );
	nodeVar32 = ( nodeVar32 + ( nodeVar33 * nodeVar34 ) );
	nodeVar33 = ( nodeVar33 + ( nodeVar34 * nodeVar32 ) );
	nodeVar34 = ( nodeVar34 + ( nodeVar32 * nodeVar33 ) );
	nodeVar32 = ( nodeVar32 ^ ( nodeVar32 >> 16u ) );
	nodeVar33 = ( nodeVar33 ^ ( nodeVar33 >> 16u ) );
	nodeVar34 = ( nodeVar34 ^ ( nodeVar34 >> 16u ) );
	nodeVar32 = ( nodeVar32 + ( nodeVar33 * nodeVar34 ) );
	nodeVar33 = ( nodeVar33 + ( nodeVar34 * nodeVar32 ) );
	nodeVar34 = ( nodeVar34 + ( nodeVar32 * nodeVar33 ) );
	nodeVar35 = ( ( nodeVar32 >> 24u ) & 15u );
	let nodeConst10 = ( float3( nodeVar0, 0.5 ) * float3( 8.0 ) );
	nodeVar36 = floor( nodeConst10 );
	nodeVar37 = frac( nodeConst10 );
	nodeVar38 = ( ( ( nodeVar37 * nodeVar37 ) * nodeVar37 ) * ( ( nodeVar37 * ( ( nodeVar37 * float3( 6.0 ) ) - float3( 15.0 ) ) ) + float3( 10.0 ) ) );
	let nodeConst11 = uint3( tsl_mod_vec3( ( nodeVar36 + float3( 0.0, 0.0, 0.0 ) ), float3( 8.0 ) ) );
	nodeVar39 = ( ( nodeConst11.x * 1664525u ) + 1013904223u );
	nodeVar40 = ( ( nodeConst11.y * 1664525u ) + 1013904223u );
	nodeVar41 = ( ( nodeConst11.z * 1664525u ) + 1013904223u );
	nodeVar39 = ( nodeVar39 + ( nodeVar40 * nodeVar41 ) );
	nodeVar40 = ( nodeVar40 + ( nodeVar41 * nodeVar39 ) );
	nodeVar41 = ( nodeVar41 + ( nodeVar39 * nodeVar40 ) );
	nodeVar39 = ( nodeVar39 ^ ( nodeVar39 >> 16u ) );
	nodeVar40 = ( nodeVar40 ^ ( nodeVar40 >> 16u ) );
	nodeVar41 = ( nodeVar41 ^ ( nodeVar41 >> 16u ) );
	nodeVar39 = ( nodeVar39 + ( nodeVar40 * nodeVar41 ) );
	nodeVar40 = ( nodeVar40 + ( nodeVar41 * nodeVar39 ) );
	nodeVar41 = ( nodeVar41 + ( nodeVar39 * nodeVar40 ) );
	nodeVar42 = ( ( nodeVar39 >> 24u ) & 15u );
	let nodeConst12 = uint3( tsl_mod_vec3( ( nodeVar36 + float3( 1.0, 0.0, 0.0 ) ), float3( 8.0 ) ) );
	nodeVar43 = ( ( nodeConst12.x * 1664525u ) + 1013904223u );
	nodeVar44 = ( ( nodeConst12.y * 1664525u ) + 1013904223u );
	nodeVar45 = ( ( nodeConst12.z * 1664525u ) + 1013904223u );
	nodeVar43 = ( nodeVar43 + ( nodeVar44 * nodeVar45 ) );
	nodeVar44 = ( nodeVar44 + ( nodeVar45 * nodeVar43 ) );
	nodeVar45 = ( nodeVar45 + ( nodeVar43 * nodeVar44 ) );
	nodeVar43 = ( nodeVar43 ^ ( nodeVar43 >> 16u ) );
	nodeVar44 = ( nodeVar44 ^ ( nodeVar44 >> 16u ) );
	nodeVar45 = ( nodeVar45 ^ ( nodeVar45 >> 16u ) );
	nodeVar43 = ( nodeVar43 + ( nodeVar44 * nodeVar45 ) );
	nodeVar44 = ( nodeVar44 + ( nodeVar45 * nodeVar43 ) );
	nodeVar45 = ( nodeVar45 + ( nodeVar43 * nodeVar44 ) );
	nodeVar46 = ( ( nodeVar43 >> 24u ) & 15u );
	let nodeConst13 = uint3( tsl_mod_vec3( ( nodeVar36 + float3( 0.0, 1.0, 0.0 ) ), float3( 8.0 ) ) );
	nodeVar47 = ( ( nodeConst13.x * 1664525u ) + 1013904223u );
	nodeVar48 = ( ( nodeConst13.y * 1664525u ) + 1013904223u );
	nodeVar49 = ( ( nodeConst13.z * 1664525u ) + 1013904223u );
	nodeVar47 = ( nodeVar47 + ( nodeVar48 * nodeVar49 ) );
	nodeVar48 = ( nodeVar48 + ( nodeVar49 * nodeVar47 ) );
	nodeVar49 = ( nodeVar49 + ( nodeVar47 * nodeVar48 ) );
	nodeVar47 = ( nodeVar47 ^ ( nodeVar47 >> 16u ) );
	nodeVar48 = ( nodeVar48 ^ ( nodeVar48 >> 16u ) );
	nodeVar49 = ( nodeVar49 ^ ( nodeVar49 >> 16u ) );
	nodeVar47 = ( nodeVar47 + ( nodeVar48 * nodeVar49 ) );
	nodeVar48 = ( nodeVar48 + ( nodeVar49 * nodeVar47 ) );
	nodeVar49 = ( nodeVar49 + ( nodeVar47 * nodeVar48 ) );
	nodeVar50 = ( ( nodeVar47 >> 24u ) & 15u );
	let nodeConst14 = uint3( tsl_mod_vec3( ( nodeVar36 + float3( 1.0, 1.0, 0.0 ) ), float3( 8.0 ) ) );
	nodeVar51 = ( ( nodeConst14.x * 1664525u ) + 1013904223u );
	nodeVar52 = ( ( nodeConst14.y * 1664525u ) + 1013904223u );
	nodeVar53 = ( ( nodeConst14.z * 1664525u ) + 1013904223u );
	nodeVar51 = ( nodeVar51 + ( nodeVar52 * nodeVar53 ) );
	nodeVar52 = ( nodeVar52 + ( nodeVar53 * nodeVar51 ) );
	nodeVar53 = ( nodeVar53 + ( nodeVar51 * nodeVar52 ) );
	nodeVar51 = ( nodeVar51 ^ ( nodeVar51 >> 16u ) );
	nodeVar52 = ( nodeVar52 ^ ( nodeVar52 >> 16u ) );
	nodeVar53 = ( nodeVar53 ^ ( nodeVar53 >> 16u ) );
	nodeVar51 = ( nodeVar51 + ( nodeVar52 * nodeVar53 ) );
	nodeVar52 = ( nodeVar52 + ( nodeVar53 * nodeVar51 ) );
	nodeVar53 = ( nodeVar53 + ( nodeVar51 * nodeVar52 ) );
	nodeVar54 = ( ( nodeVar51 >> 24u ) & 15u );
	let nodeConst15 = uint3( tsl_mod_vec3( ( nodeVar36 + float3( 0.0, 0.0, 1.0 ) ), float3( 8.0 ) ) );
	nodeVar55 = ( ( nodeConst15.x * 1664525u ) + 1013904223u );
	nodeVar56 = ( ( nodeConst15.y * 1664525u ) + 1013904223u );
	nodeVar57 = ( ( nodeConst15.z * 1664525u ) + 1013904223u );
	nodeVar55 = ( nodeVar55 + ( nodeVar56 * nodeVar57 ) );
	nodeVar56 = ( nodeVar56 + ( nodeVar57 * nodeVar55 ) );
	nodeVar57 = ( nodeVar57 + ( nodeVar55 * nodeVar56 ) );
	nodeVar55 = ( nodeVar55 ^ ( nodeVar55 >> 16u ) );
	nodeVar56 = ( nodeVar56 ^ ( nodeVar56 >> 16u ) );
	nodeVar57 = ( nodeVar57 ^ ( nodeVar57 >> 16u ) );
	nodeVar55 = ( nodeVar55 + ( nodeVar56 * nodeVar57 ) );
	nodeVar56 = ( nodeVar56 + ( nodeVar57 * nodeVar55 ) );
	nodeVar57 = ( nodeVar57 + ( nodeVar55 * nodeVar56 ) );
	nodeVar58 = ( ( nodeVar55 >> 24u ) & 15u );
	let nodeConst16 = uint3( tsl_mod_vec3( ( nodeVar36 + float3( 1.0, 0.0, 1.0 ) ), float3( 8.0 ) ) );
	nodeVar59 = ( ( nodeConst16.x * 1664525u ) + 1013904223u );
	nodeVar60 = ( ( nodeConst16.y * 1664525u ) + 1013904223u );
	nodeVar61 = ( ( nodeConst16.z * 1664525u ) + 1013904223u );
	nodeVar59 = ( nodeVar59 + ( nodeVar60 * nodeVar61 ) );
	nodeVar60 = ( nodeVar60 + ( nodeVar61 * nodeVar59 ) );
	nodeVar61 = ( nodeVar61 + ( nodeVar59 * nodeVar60 ) );
	nodeVar59 = ( nodeVar59 ^ ( nodeVar59 >> 16u ) );
	nodeVar60 = ( nodeVar60 ^ ( nodeVar60 >> 16u ) );
	nodeVar61 = ( nodeVar61 ^ ( nodeVar61 >> 16u ) );
	nodeVar59 = ( nodeVar59 + ( nodeVar60 * nodeVar61 ) );
	nodeVar60 = ( nodeVar60 + ( nodeVar61 * nodeVar59 ) );
	nodeVar61 = ( nodeVar61 + ( nodeVar59 * nodeVar60 ) );
	nodeVar62 = ( ( nodeVar59 >> 24u ) & 15u );
	let nodeConst17 = uint3( tsl_mod_vec3( ( nodeVar36 + float3( 0.0, 1.0, 1.0 ) ), float3( 8.0 ) ) );
	nodeVar63 = ( ( nodeConst17.x * 1664525u ) + 1013904223u );
	nodeVar64 = ( ( nodeConst17.y * 1664525u ) + 1013904223u );
	nodeVar65 = ( ( nodeConst17.z * 1664525u ) + 1013904223u );
	nodeVar63 = ( nodeVar63 + ( nodeVar64 * nodeVar65 ) );
	nodeVar64 = ( nodeVar64 + ( nodeVar65 * nodeVar63 ) );
	nodeVar65 = ( nodeVar65 + ( nodeVar63 * nodeVar64 ) );
	nodeVar63 = ( nodeVar63 ^ ( nodeVar63 >> 16u ) );
	nodeVar64 = ( nodeVar64 ^ ( nodeVar64 >> 16u ) );
	nodeVar65 = ( nodeVar65 ^ ( nodeVar65 >> 16u ) );
	nodeVar63 = ( nodeVar63 + ( nodeVar64 * nodeVar65 ) );
	nodeVar64 = ( nodeVar64 + ( nodeVar65 * nodeVar63 ) );
	nodeVar65 = ( nodeVar65 + ( nodeVar63 * nodeVar64 ) );
	nodeVar66 = ( ( nodeVar63 >> 24u ) & 15u );
	let nodeConst18 = uint3( tsl_mod_vec3( ( nodeVar36 + float3( 1.0, 1.0, 1.0 ) ), float3( 8.0 ) ) );
	nodeVar67 = ( ( nodeConst18.x * 1664525u ) + 1013904223u );
	nodeVar68 = ( ( nodeConst18.y * 1664525u ) + 1013904223u );
	nodeVar69 = ( ( nodeConst18.z * 1664525u ) + 1013904223u );
	nodeVar67 = ( nodeVar67 + ( nodeVar68 * nodeVar69 ) );
	nodeVar68 = ( nodeVar68 + ( nodeVar69 * nodeVar67 ) );
	nodeVar69 = ( nodeVar69 + ( nodeVar67 * nodeVar68 ) );
	nodeVar67 = ( nodeVar67 ^ ( nodeVar67 >> 16u ) );
	nodeVar68 = ( nodeVar68 ^ ( nodeVar68 >> 16u ) );
	nodeVar69 = ( nodeVar69 ^ ( nodeVar69 >> 16u ) );
	nodeVar67 = ( nodeVar67 + ( nodeVar68 * nodeVar69 ) );
	nodeVar68 = ( nodeVar68 + ( nodeVar69 * nodeVar67 ) );
	nodeVar69 = ( nodeVar69 + ( nodeVar67 * nodeVar68 ) );
	nodeVar70 = ( ( nodeVar67 >> 24u ) & 15u );
	let nodeConst19 = ( float3( nodeVar0, 0.5 ) * float3( 16.0 ) );
	nodeVar71 = floor( nodeConst19 );
	nodeVar72 = frac( nodeConst19 );
	nodeVar73 = ( ( ( nodeVar72 * nodeVar72 ) * nodeVar72 ) * ( ( nodeVar72 * ( ( nodeVar72 * float3( 6.0 ) ) - float3( 15.0 ) ) ) + float3( 10.0 ) ) );
	let nodeConst20 = uint3( tsl_mod_vec3( ( nodeVar71 + float3( 0.0, 0.0, 0.0 ) ), float3( 16.0 ) ) );
	nodeVar74 = ( ( nodeConst20.x * 1664525u ) + 1013904223u );
	nodeVar75 = ( ( nodeConst20.y * 1664525u ) + 1013904223u );
	nodeVar76 = ( ( nodeConst20.z * 1664525u ) + 1013904223u );
	nodeVar74 = ( nodeVar74 + ( nodeVar75 * nodeVar76 ) );
	nodeVar75 = ( nodeVar75 + ( nodeVar76 * nodeVar74 ) );
	nodeVar76 = ( nodeVar76 + ( nodeVar74 * nodeVar75 ) );
	nodeVar74 = ( nodeVar74 ^ ( nodeVar74 >> 16u ) );
	nodeVar75 = ( nodeVar75 ^ ( nodeVar75 >> 16u ) );
	nodeVar76 = ( nodeVar76 ^ ( nodeVar76 >> 16u ) );
	nodeVar74 = ( nodeVar74 + ( nodeVar75 * nodeVar76 ) );
	nodeVar75 = ( nodeVar75 + ( nodeVar76 * nodeVar74 ) );
	nodeVar76 = ( nodeVar76 + ( nodeVar74 * nodeVar75 ) );
	nodeVar77 = ( ( nodeVar74 >> 24u ) & 15u );
	let nodeConst21 = uint3( tsl_mod_vec3( ( nodeVar71 + float3( 1.0, 0.0, 0.0 ) ), float3( 16.0 ) ) );
	nodeVar78 = ( ( nodeConst21.x * 1664525u ) + 1013904223u );
	nodeVar79 = ( ( nodeConst21.y * 1664525u ) + 1013904223u );
	nodeVar80 = ( ( nodeConst21.z * 1664525u ) + 1013904223u );
	nodeVar78 = ( nodeVar78 + ( nodeVar79 * nodeVar80 ) );
	nodeVar79 = ( nodeVar79 + ( nodeVar80 * nodeVar78 ) );
	nodeVar80 = ( nodeVar80 + ( nodeVar78 * nodeVar79 ) );
	nodeVar78 = ( nodeVar78 ^ ( nodeVar78 >> 16u ) );
	nodeVar79 = ( nodeVar79 ^ ( nodeVar79 >> 16u ) );
	nodeVar80 = ( nodeVar80 ^ ( nodeVar80 >> 16u ) );
	nodeVar78 = ( nodeVar78 + ( nodeVar79 * nodeVar80 ) );
	nodeVar79 = ( nodeVar79 + ( nodeVar80 * nodeVar78 ) );
	nodeVar80 = ( nodeVar80 + ( nodeVar78 * nodeVar79 ) );
	nodeVar81 = ( ( nodeVar78 >> 24u ) & 15u );
	let nodeConst22 = uint3( tsl_mod_vec3( ( nodeVar71 + float3( 0.0, 1.0, 0.0 ) ), float3( 16.0 ) ) );
	nodeVar82 = ( ( nodeConst22.x * 1664525u ) + 1013904223u );
	nodeVar83 = ( ( nodeConst22.y * 1664525u ) + 1013904223u );
	nodeVar84 = ( ( nodeConst22.z * 1664525u ) + 1013904223u );
	nodeVar82 = ( nodeVar82 + ( nodeVar83 * nodeVar84 ) );
	nodeVar83 = ( nodeVar83 + ( nodeVar84 * nodeVar82 ) );
	nodeVar84 = ( nodeVar84 + ( nodeVar82 * nodeVar83 ) );
	nodeVar82 = ( nodeVar82 ^ ( nodeVar82 >> 16u ) );
	nodeVar83 = ( nodeVar83 ^ ( nodeVar83 >> 16u ) );
	nodeVar84 = ( nodeVar84 ^ ( nodeVar84 >> 16u ) );
	nodeVar82 = ( nodeVar82 + ( nodeVar83 * nodeVar84 ) );
	nodeVar83 = ( nodeVar83 + ( nodeVar84 * nodeVar82 ) );
	nodeVar84 = ( nodeVar84 + ( nodeVar82 * nodeVar83 ) );
	nodeVar85 = ( ( nodeVar82 >> 24u ) & 15u );
	let nodeConst23 = uint3( tsl_mod_vec3( ( nodeVar71 + float3( 1.0, 1.0, 0.0 ) ), float3( 16.0 ) ) );
	nodeVar86 = ( ( nodeConst23.x * 1664525u ) + 1013904223u );
	nodeVar87 = ( ( nodeConst23.y * 1664525u ) + 1013904223u );
	nodeVar88 = ( ( nodeConst23.z * 1664525u ) + 1013904223u );
	nodeVar86 = ( nodeVar86 + ( nodeVar87 * nodeVar88 ) );
	nodeVar87 = ( nodeVar87 + ( nodeVar88 * nodeVar86 ) );
	nodeVar88 = ( nodeVar88 + ( nodeVar86 * nodeVar87 ) );
	nodeVar86 = ( nodeVar86 ^ ( nodeVar86 >> 16u ) );
	nodeVar87 = ( nodeVar87 ^ ( nodeVar87 >> 16u ) );
	nodeVar88 = ( nodeVar88 ^ ( nodeVar88 >> 16u ) );
	nodeVar86 = ( nodeVar86 + ( nodeVar87 * nodeVar88 ) );
	nodeVar87 = ( nodeVar87 + ( nodeVar88 * nodeVar86 ) );
	nodeVar88 = ( nodeVar88 + ( nodeVar86 * nodeVar87 ) );
	nodeVar89 = ( ( nodeVar86 >> 24u ) & 15u );
	let nodeConst24 = uint3( tsl_mod_vec3( ( nodeVar71 + float3( 0.0, 0.0, 1.0 ) ), float3( 16.0 ) ) );
	nodeVar90 = ( ( nodeConst24.x * 1664525u ) + 1013904223u );
	nodeVar91 = ( ( nodeConst24.y * 1664525u ) + 1013904223u );
	nodeVar92 = ( ( nodeConst24.z * 1664525u ) + 1013904223u );
	nodeVar90 = ( nodeVar90 + ( nodeVar91 * nodeVar92 ) );
	nodeVar91 = ( nodeVar91 + ( nodeVar92 * nodeVar90 ) );
	nodeVar92 = ( nodeVar92 + ( nodeVar90 * nodeVar91 ) );
	nodeVar90 = ( nodeVar90 ^ ( nodeVar90 >> 16u ) );
	nodeVar91 = ( nodeVar91 ^ ( nodeVar91 >> 16u ) );
	nodeVar92 = ( nodeVar92 ^ ( nodeVar92 >> 16u ) );
	nodeVar90 = ( nodeVar90 + ( nodeVar91 * nodeVar92 ) );
	nodeVar91 = ( nodeVar91 + ( nodeVar92 * nodeVar90 ) );
	nodeVar92 = ( nodeVar92 + ( nodeVar90 * nodeVar91 ) );
	nodeVar93 = ( ( nodeVar90 >> 24u ) & 15u );
	let nodeConst25 = uint3( tsl_mod_vec3( ( nodeVar71 + float3( 1.0, 0.0, 1.0 ) ), float3( 16.0 ) ) );
	nodeVar94 = ( ( nodeConst25.x * 1664525u ) + 1013904223u );
	nodeVar95 = ( ( nodeConst25.y * 1664525u ) + 1013904223u );
	nodeVar96 = ( ( nodeConst25.z * 1664525u ) + 1013904223u );
	nodeVar94 = ( nodeVar94 + ( nodeVar95 * nodeVar96 ) );
	nodeVar95 = ( nodeVar95 + ( nodeVar96 * nodeVar94 ) );
	nodeVar96 = ( nodeVar96 + ( nodeVar94 * nodeVar95 ) );
	nodeVar94 = ( nodeVar94 ^ ( nodeVar94 >> 16u ) );
	nodeVar95 = ( nodeVar95 ^ ( nodeVar95 >> 16u ) );
	nodeVar96 = ( nodeVar96 ^ ( nodeVar96 >> 16u ) );
	nodeVar94 = ( nodeVar94 + ( nodeVar95 * nodeVar96 ) );
	nodeVar95 = ( nodeVar95 + ( nodeVar96 * nodeVar94 ) );
	nodeVar96 = ( nodeVar96 + ( nodeVar94 * nodeVar95 ) );
	nodeVar97 = ( ( nodeVar94 >> 24u ) & 15u );
	let nodeConst26 = uint3( tsl_mod_vec3( ( nodeVar71 + float3( 0.0, 1.0, 1.0 ) ), float3( 16.0 ) ) );
	nodeVar98 = ( ( nodeConst26.x * 1664525u ) + 1013904223u );
	nodeVar99 = ( ( nodeConst26.y * 1664525u ) + 1013904223u );
	nodeVar100 = ( ( nodeConst26.z * 1664525u ) + 1013904223u );
	nodeVar98 = ( nodeVar98 + ( nodeVar99 * nodeVar100 ) );
	nodeVar99 = ( nodeVar99 + ( nodeVar100 * nodeVar98 ) );
	nodeVar100 = ( nodeVar100 + ( nodeVar98 * nodeVar99 ) );
	nodeVar98 = ( nodeVar98 ^ ( nodeVar98 >> 16u ) );
	nodeVar99 = ( nodeVar99 ^ ( nodeVar99 >> 16u ) );
	nodeVar100 = ( nodeVar100 ^ ( nodeVar100 >> 16u ) );
	nodeVar98 = ( nodeVar98 + ( nodeVar99 * nodeVar100 ) );
	nodeVar99 = ( nodeVar99 + ( nodeVar100 * nodeVar98 ) );
	nodeVar100 = ( nodeVar100 + ( nodeVar98 * nodeVar99 ) );
	nodeVar101 = ( ( nodeVar98 >> 24u ) & 15u );
	let nodeConst27 = uint3( tsl_mod_vec3( ( nodeVar71 + float3( 1.0, 1.0, 1.0 ) ), float3( 16.0 ) ) );
	nodeVar102 = ( ( nodeConst27.x * 1664525u ) + 1013904223u );
	nodeVar103 = ( ( nodeConst27.y * 1664525u ) + 1013904223u );
	nodeVar104 = ( ( nodeConst27.z * 1664525u ) + 1013904223u );
	nodeVar102 = ( nodeVar102 + ( nodeVar103 * nodeVar104 ) );
	nodeVar103 = ( nodeVar103 + ( nodeVar104 * nodeVar102 ) );
	nodeVar104 = ( nodeVar104 + ( nodeVar102 * nodeVar103 ) );
	nodeVar102 = ( nodeVar102 ^ ( nodeVar102 >> 16u ) );
	nodeVar103 = ( nodeVar103 ^ ( nodeVar103 >> 16u ) );
	nodeVar104 = ( nodeVar104 ^ ( nodeVar104 >> 16u ) );
	nodeVar102 = ( nodeVar102 + ( nodeVar103 * nodeVar104 ) );
	nodeVar103 = ( nodeVar103 + ( nodeVar104 * nodeVar102 ) );
	nodeVar104 = ( nodeVar104 + ( nodeVar102 * nodeVar103 ) );
	nodeVar105 = ( ( nodeVar102 >> 24u ) & 15u );
	let nodeConst28 = ( float3( nodeVar0, 0.5 ) * float3( 32.0 ) );
	nodeVar106 = floor( nodeConst28 );
	nodeVar107 = frac( nodeConst28 );
	nodeVar108 = ( ( ( nodeVar107 * nodeVar107 ) * nodeVar107 ) * ( ( nodeVar107 * ( ( nodeVar107 * float3( 6.0 ) ) - float3( 15.0 ) ) ) + float3( 10.0 ) ) );
	let nodeConst29 = uint3( tsl_mod_vec3( ( nodeVar106 + float3( 0.0, 0.0, 0.0 ) ), float3( 32.0 ) ) );
	nodeVar109 = ( ( nodeConst29.x * 1664525u ) + 1013904223u );
	nodeVar110 = ( ( nodeConst29.y * 1664525u ) + 1013904223u );
	nodeVar111 = ( ( nodeConst29.z * 1664525u ) + 1013904223u );
	nodeVar109 = ( nodeVar109 + ( nodeVar110 * nodeVar111 ) );
	nodeVar110 = ( nodeVar110 + ( nodeVar111 * nodeVar109 ) );
	nodeVar111 = ( nodeVar111 + ( nodeVar109 * nodeVar110 ) );
	nodeVar109 = ( nodeVar109 ^ ( nodeVar109 >> 16u ) );
	nodeVar110 = ( nodeVar110 ^ ( nodeVar110 >> 16u ) );
	nodeVar111 = ( nodeVar111 ^ ( nodeVar111 >> 16u ) );
	nodeVar109 = ( nodeVar109 + ( nodeVar110 * nodeVar111 ) );
	nodeVar110 = ( nodeVar110 + ( nodeVar111 * nodeVar109 ) );
	nodeVar111 = ( nodeVar111 + ( nodeVar109 * nodeVar110 ) );
	nodeVar112 = ( ( nodeVar109 >> 24u ) & 15u );
	let nodeConst30 = uint3( tsl_mod_vec3( ( nodeVar106 + float3( 1.0, 0.0, 0.0 ) ), float3( 32.0 ) ) );
	nodeVar113 = ( ( nodeConst30.x * 1664525u ) + 1013904223u );
	nodeVar114 = ( ( nodeConst30.y * 1664525u ) + 1013904223u );
	nodeVar115 = ( ( nodeConst30.z * 1664525u ) + 1013904223u );
	nodeVar113 = ( nodeVar113 + ( nodeVar114 * nodeVar115 ) );
	nodeVar114 = ( nodeVar114 + ( nodeVar115 * nodeVar113 ) );
	nodeVar115 = ( nodeVar115 + ( nodeVar113 * nodeVar114 ) );
	nodeVar113 = ( nodeVar113 ^ ( nodeVar113 >> 16u ) );
	nodeVar114 = ( nodeVar114 ^ ( nodeVar114 >> 16u ) );
	nodeVar115 = ( nodeVar115 ^ ( nodeVar115 >> 16u ) );
	nodeVar113 = ( nodeVar113 + ( nodeVar114 * nodeVar115 ) );
	nodeVar114 = ( nodeVar114 + ( nodeVar115 * nodeVar113 ) );
	nodeVar115 = ( nodeVar115 + ( nodeVar113 * nodeVar114 ) );
	nodeVar116 = ( ( nodeVar113 >> 24u ) & 15u );
	let nodeConst31 = uint3( tsl_mod_vec3( ( nodeVar106 + float3( 0.0, 1.0, 0.0 ) ), float3( 32.0 ) ) );
	nodeVar117 = ( ( nodeConst31.x * 1664525u ) + 1013904223u );
	nodeVar118 = ( ( nodeConst31.y * 1664525u ) + 1013904223u );
	nodeVar119 = ( ( nodeConst31.z * 1664525u ) + 1013904223u );
	nodeVar117 = ( nodeVar117 + ( nodeVar118 * nodeVar119 ) );
	nodeVar118 = ( nodeVar118 + ( nodeVar119 * nodeVar117 ) );
	nodeVar119 = ( nodeVar119 + ( nodeVar117 * nodeVar118 ) );
	nodeVar117 = ( nodeVar117 ^ ( nodeVar117 >> 16u ) );
	nodeVar118 = ( nodeVar118 ^ ( nodeVar118 >> 16u ) );
	nodeVar119 = ( nodeVar119 ^ ( nodeVar119 >> 16u ) );
	nodeVar117 = ( nodeVar117 + ( nodeVar118 * nodeVar119 ) );
	nodeVar118 = ( nodeVar118 + ( nodeVar119 * nodeVar117 ) );
	nodeVar119 = ( nodeVar119 + ( nodeVar117 * nodeVar118 ) );
	nodeVar120 = ( ( nodeVar117 >> 24u ) & 15u );
	let nodeConst32 = uint3( tsl_mod_vec3( ( nodeVar106 + float3( 1.0, 1.0, 0.0 ) ), float3( 32.0 ) ) );
	nodeVar121 = ( ( nodeConst32.x * 1664525u ) + 1013904223u );
	nodeVar122 = ( ( nodeConst32.y * 1664525u ) + 1013904223u );
	nodeVar123 = ( ( nodeConst32.z * 1664525u ) + 1013904223u );
	nodeVar121 = ( nodeVar121 + ( nodeVar122 * nodeVar123 ) );
	nodeVar122 = ( nodeVar122 + ( nodeVar123 * nodeVar121 ) );
	nodeVar123 = ( nodeVar123 + ( nodeVar121 * nodeVar122 ) );
	nodeVar121 = ( nodeVar121 ^ ( nodeVar121 >> 16u ) );
	nodeVar122 = ( nodeVar122 ^ ( nodeVar122 >> 16u ) );
	nodeVar123 = ( nodeVar123 ^ ( nodeVar123 >> 16u ) );
	nodeVar121 = ( nodeVar121 + ( nodeVar122 * nodeVar123 ) );
	nodeVar122 = ( nodeVar122 + ( nodeVar123 * nodeVar121 ) );
	nodeVar123 = ( nodeVar123 + ( nodeVar121 * nodeVar122 ) );
	nodeVar124 = ( ( nodeVar121 >> 24u ) & 15u );
	let nodeConst33 = uint3( tsl_mod_vec3( ( nodeVar106 + float3( 0.0, 0.0, 1.0 ) ), float3( 32.0 ) ) );
	nodeVar125 = ( ( nodeConst33.x * 1664525u ) + 1013904223u );
	nodeVar126 = ( ( nodeConst33.y * 1664525u ) + 1013904223u );
	nodeVar127 = ( ( nodeConst33.z * 1664525u ) + 1013904223u );
	nodeVar125 = ( nodeVar125 + ( nodeVar126 * nodeVar127 ) );
	nodeVar126 = ( nodeVar126 + ( nodeVar127 * nodeVar125 ) );
	nodeVar127 = ( nodeVar127 + ( nodeVar125 * nodeVar126 ) );
	nodeVar125 = ( nodeVar125 ^ ( nodeVar125 >> 16u ) );
	nodeVar126 = ( nodeVar126 ^ ( nodeVar126 >> 16u ) );
	nodeVar127 = ( nodeVar127 ^ ( nodeVar127 >> 16u ) );
	nodeVar125 = ( nodeVar125 + ( nodeVar126 * nodeVar127 ) );
	nodeVar126 = ( nodeVar126 + ( nodeVar127 * nodeVar125 ) );
	nodeVar127 = ( nodeVar127 + ( nodeVar125 * nodeVar126 ) );
	nodeVar128 = ( ( nodeVar125 >> 24u ) & 15u );
	let nodeConst34 = uint3( tsl_mod_vec3( ( nodeVar106 + float3( 1.0, 0.0, 1.0 ) ), float3( 32.0 ) ) );
	nodeVar129 = ( ( nodeConst34.x * 1664525u ) + 1013904223u );
	nodeVar130 = ( ( nodeConst34.y * 1664525u ) + 1013904223u );
	nodeVar131 = ( ( nodeConst34.z * 1664525u ) + 1013904223u );
	nodeVar129 = ( nodeVar129 + ( nodeVar130 * nodeVar131 ) );
	nodeVar130 = ( nodeVar130 + ( nodeVar131 * nodeVar129 ) );
	nodeVar131 = ( nodeVar131 + ( nodeVar129 * nodeVar130 ) );
	nodeVar129 = ( nodeVar129 ^ ( nodeVar129 >> 16u ) );
	nodeVar130 = ( nodeVar130 ^ ( nodeVar130 >> 16u ) );
	nodeVar131 = ( nodeVar131 ^ ( nodeVar131 >> 16u ) );
	nodeVar129 = ( nodeVar129 + ( nodeVar130 * nodeVar131 ) );
	nodeVar130 = ( nodeVar130 + ( nodeVar131 * nodeVar129 ) );
	nodeVar131 = ( nodeVar131 + ( nodeVar129 * nodeVar130 ) );
	nodeVar132 = ( ( nodeVar129 >> 24u ) & 15u );
	let nodeConst35 = uint3( tsl_mod_vec3( ( nodeVar106 + float3( 0.0, 1.0, 1.0 ) ), float3( 32.0 ) ) );
	nodeVar133 = ( ( nodeConst35.x * 1664525u ) + 1013904223u );
	nodeVar134 = ( ( nodeConst35.y * 1664525u ) + 1013904223u );
	nodeVar135 = ( ( nodeConst35.z * 1664525u ) + 1013904223u );
	nodeVar133 = ( nodeVar133 + ( nodeVar134 * nodeVar135 ) );
	nodeVar134 = ( nodeVar134 + ( nodeVar135 * nodeVar133 ) );
	nodeVar135 = ( nodeVar135 + ( nodeVar133 * nodeVar134 ) );
	nodeVar133 = ( nodeVar133 ^ ( nodeVar133 >> 16u ) );
	nodeVar134 = ( nodeVar134 ^ ( nodeVar134 >> 16u ) );
	nodeVar135 = ( nodeVar135 ^ ( nodeVar135 >> 16u ) );
	nodeVar133 = ( nodeVar133 + ( nodeVar134 * nodeVar135 ) );
	nodeVar134 = ( nodeVar134 + ( nodeVar135 * nodeVar133 ) );
	nodeVar135 = ( nodeVar135 + ( nodeVar133 * nodeVar134 ) );
	nodeVar136 = ( ( nodeVar133 >> 24u ) & 15u );
	let nodeConst36 = uint3( tsl_mod_vec3( ( nodeVar106 + float3( 1.0, 1.0, 1.0 ) ), float3( 32.0 ) ) );
	nodeVar137 = ( ( nodeConst36.x * 1664525u ) + 1013904223u );
	nodeVar138 = ( ( nodeConst36.y * 1664525u ) + 1013904223u );
	nodeVar139 = ( ( nodeConst36.z * 1664525u ) + 1013904223u );
	nodeVar137 = ( nodeVar137 + ( nodeVar138 * nodeVar139 ) );
	nodeVar138 = ( nodeVar138 + ( nodeVar139 * nodeVar137 ) );
	nodeVar139 = ( nodeVar139 + ( nodeVar137 * nodeVar138 ) );
	nodeVar137 = ( nodeVar137 ^ ( nodeVar137 >> 16u ) );
	nodeVar138 = ( nodeVar138 ^ ( nodeVar138 >> 16u ) );
	nodeVar139 = ( nodeVar139 ^ ( nodeVar139 >> 16u ) );
	nodeVar137 = ( nodeVar137 + ( nodeVar138 * nodeVar139 ) );
	nodeVar138 = ( nodeVar138 + ( nodeVar139 * nodeVar137 ) );
	nodeVar139 = ( nodeVar139 + ( nodeVar137 * nodeVar138 ) );
	nodeVar140 = ( ( nodeVar137 >> 24u ) & 15u );
	let nodeConst37 = ( float3( nodeVar0, 0.5 ) * float3( 64.0 ) );
	nodeVar141 = floor( nodeConst37 );
	nodeVar142 = frac( nodeConst37 );
	nodeVar143 = ( ( ( nodeVar142 * nodeVar142 ) * nodeVar142 ) * ( ( nodeVar142 * ( ( nodeVar142 * float3( 6.0 ) ) - float3( 15.0 ) ) ) + float3( 10.0 ) ) );
	let nodeConst38 = uint3( tsl_mod_vec3( ( nodeVar141 + float3( 0.0, 0.0, 0.0 ) ), float3( 64.0 ) ) );
	nodeVar144 = ( ( nodeConst38.x * 1664525u ) + 1013904223u );
	nodeVar145 = ( ( nodeConst38.y * 1664525u ) + 1013904223u );
	nodeVar146 = ( ( nodeConst38.z * 1664525u ) + 1013904223u );
	nodeVar144 = ( nodeVar144 + ( nodeVar145 * nodeVar146 ) );
	nodeVar145 = ( nodeVar145 + ( nodeVar146 * nodeVar144 ) );
	nodeVar146 = ( nodeVar146 + ( nodeVar144 * nodeVar145 ) );
	nodeVar144 = ( nodeVar144 ^ ( nodeVar144 >> 16u ) );
	nodeVar145 = ( nodeVar145 ^ ( nodeVar145 >> 16u ) );
	nodeVar146 = ( nodeVar146 ^ ( nodeVar146 >> 16u ) );
	nodeVar144 = ( nodeVar144 + ( nodeVar145 * nodeVar146 ) );
	nodeVar145 = ( nodeVar145 + ( nodeVar146 * nodeVar144 ) );
	nodeVar146 = ( nodeVar146 + ( nodeVar144 * nodeVar145 ) );
	nodeVar147 = ( ( nodeVar144 >> 24u ) & 15u );
	let nodeConst39 = uint3( tsl_mod_vec3( ( nodeVar141 + float3( 1.0, 0.0, 0.0 ) ), float3( 64.0 ) ) );
	nodeVar148 = ( ( nodeConst39.x * 1664525u ) + 1013904223u );
	nodeVar149 = ( ( nodeConst39.y * 1664525u ) + 1013904223u );
	nodeVar150 = ( ( nodeConst39.z * 1664525u ) + 1013904223u );
	nodeVar148 = ( nodeVar148 + ( nodeVar149 * nodeVar150 ) );
	nodeVar149 = ( nodeVar149 + ( nodeVar150 * nodeVar148 ) );
	nodeVar150 = ( nodeVar150 + ( nodeVar148 * nodeVar149 ) );
	nodeVar148 = ( nodeVar148 ^ ( nodeVar148 >> 16u ) );
	nodeVar149 = ( nodeVar149 ^ ( nodeVar149 >> 16u ) );
	nodeVar150 = ( nodeVar150 ^ ( nodeVar150 >> 16u ) );
	nodeVar148 = ( nodeVar148 + ( nodeVar149 * nodeVar150 ) );
	nodeVar149 = ( nodeVar149 + ( nodeVar150 * nodeVar148 ) );
	nodeVar150 = ( nodeVar150 + ( nodeVar148 * nodeVar149 ) );
	nodeVar151 = ( ( nodeVar148 >> 24u ) & 15u );
	let nodeConst40 = uint3( tsl_mod_vec3( ( nodeVar141 + float3( 0.0, 1.0, 0.0 ) ), float3( 64.0 ) ) );
	nodeVar152 = ( ( nodeConst40.x * 1664525u ) + 1013904223u );
	nodeVar153 = ( ( nodeConst40.y * 1664525u ) + 1013904223u );
	nodeVar154 = ( ( nodeConst40.z * 1664525u ) + 1013904223u );
	nodeVar152 = ( nodeVar152 + ( nodeVar153 * nodeVar154 ) );
	nodeVar153 = ( nodeVar153 + ( nodeVar154 * nodeVar152 ) );
	nodeVar154 = ( nodeVar154 + ( nodeVar152 * nodeVar153 ) );
	nodeVar152 = ( nodeVar152 ^ ( nodeVar152 >> 16u ) );
	nodeVar153 = ( nodeVar153 ^ ( nodeVar153 >> 16u ) );
	nodeVar154 = ( nodeVar154 ^ ( nodeVar154 >> 16u ) );
	nodeVar152 = ( nodeVar152 + ( nodeVar153 * nodeVar154 ) );
	nodeVar153 = ( nodeVar153 + ( nodeVar154 * nodeVar152 ) );
	nodeVar154 = ( nodeVar154 + ( nodeVar152 * nodeVar153 ) );
	nodeVar155 = ( ( nodeVar152 >> 24u ) & 15u );
	let nodeConst41 = uint3( tsl_mod_vec3( ( nodeVar141 + float3( 1.0, 1.0, 0.0 ) ), float3( 64.0 ) ) );
	nodeVar156 = ( ( nodeConst41.x * 1664525u ) + 1013904223u );
	nodeVar157 = ( ( nodeConst41.y * 1664525u ) + 1013904223u );
	nodeVar158 = ( ( nodeConst41.z * 1664525u ) + 1013904223u );
	nodeVar156 = ( nodeVar156 + ( nodeVar157 * nodeVar158 ) );
	nodeVar157 = ( nodeVar157 + ( nodeVar158 * nodeVar156 ) );
	nodeVar158 = ( nodeVar158 + ( nodeVar156 * nodeVar157 ) );
	nodeVar156 = ( nodeVar156 ^ ( nodeVar156 >> 16u ) );
	nodeVar157 = ( nodeVar157 ^ ( nodeVar157 >> 16u ) );
	nodeVar158 = ( nodeVar158 ^ ( nodeVar158 >> 16u ) );
	nodeVar156 = ( nodeVar156 + ( nodeVar157 * nodeVar158 ) );
	nodeVar157 = ( nodeVar157 + ( nodeVar158 * nodeVar156 ) );
	nodeVar158 = ( nodeVar158 + ( nodeVar156 * nodeVar157 ) );
	nodeVar159 = ( ( nodeVar156 >> 24u ) & 15u );
	let nodeConst42 = uint3( tsl_mod_vec3( ( nodeVar141 + float3( 0.0, 0.0, 1.0 ) ), float3( 64.0 ) ) );
	nodeVar160 = ( ( nodeConst42.x * 1664525u ) + 1013904223u );
	nodeVar161 = ( ( nodeConst42.y * 1664525u ) + 1013904223u );
	nodeVar162 = ( ( nodeConst42.z * 1664525u ) + 1013904223u );
	nodeVar160 = ( nodeVar160 + ( nodeVar161 * nodeVar162 ) );
	nodeVar161 = ( nodeVar161 + ( nodeVar162 * nodeVar160 ) );
	nodeVar162 = ( nodeVar162 + ( nodeVar160 * nodeVar161 ) );
	nodeVar160 = ( nodeVar160 ^ ( nodeVar160 >> 16u ) );
	nodeVar161 = ( nodeVar161 ^ ( nodeVar161 >> 16u ) );
	nodeVar162 = ( nodeVar162 ^ ( nodeVar162 >> 16u ) );
	nodeVar160 = ( nodeVar160 + ( nodeVar161 * nodeVar162 ) );
	nodeVar161 = ( nodeVar161 + ( nodeVar162 * nodeVar160 ) );
	nodeVar162 = ( nodeVar162 + ( nodeVar160 * nodeVar161 ) );
	nodeVar163 = ( ( nodeVar160 >> 24u ) & 15u );
	let nodeConst43 = uint3( tsl_mod_vec3( ( nodeVar141 + float3( 1.0, 0.0, 1.0 ) ), float3( 64.0 ) ) );
	nodeVar164 = ( ( nodeConst43.x * 1664525u ) + 1013904223u );
	nodeVar165 = ( ( nodeConst43.y * 1664525u ) + 1013904223u );
	nodeVar166 = ( ( nodeConst43.z * 1664525u ) + 1013904223u );
	nodeVar164 = ( nodeVar164 + ( nodeVar165 * nodeVar166 ) );
	nodeVar165 = ( nodeVar165 + ( nodeVar166 * nodeVar164 ) );
	nodeVar166 = ( nodeVar166 + ( nodeVar164 * nodeVar165 ) );
	nodeVar164 = ( nodeVar164 ^ ( nodeVar164 >> 16u ) );
	nodeVar165 = ( nodeVar165 ^ ( nodeVar165 >> 16u ) );
	nodeVar166 = ( nodeVar166 ^ ( nodeVar166 >> 16u ) );
	nodeVar164 = ( nodeVar164 + ( nodeVar165 * nodeVar166 ) );
	nodeVar165 = ( nodeVar165 + ( nodeVar166 * nodeVar164 ) );
	nodeVar166 = ( nodeVar166 + ( nodeVar164 * nodeVar165 ) );
	nodeVar167 = ( ( nodeVar164 >> 24u ) & 15u );
	let nodeConst44 = uint3( tsl_mod_vec3( ( nodeVar141 + float3( 0.0, 1.0, 1.0 ) ), float3( 64.0 ) ) );
	nodeVar168 = ( ( nodeConst44.x * 1664525u ) + 1013904223u );
	nodeVar169 = ( ( nodeConst44.y * 1664525u ) + 1013904223u );
	nodeVar170 = ( ( nodeConst44.z * 1664525u ) + 1013904223u );
	nodeVar168 = ( nodeVar168 + ( nodeVar169 * nodeVar170 ) );
	nodeVar169 = ( nodeVar169 + ( nodeVar170 * nodeVar168 ) );
	nodeVar170 = ( nodeVar170 + ( nodeVar168 * nodeVar169 ) );
	nodeVar168 = ( nodeVar168 ^ ( nodeVar168 >> 16u ) );
	nodeVar169 = ( nodeVar169 ^ ( nodeVar169 >> 16u ) );
	nodeVar170 = ( nodeVar170 ^ ( nodeVar170 >> 16u ) );
	nodeVar168 = ( nodeVar168 + ( nodeVar169 * nodeVar170 ) );
	nodeVar169 = ( nodeVar169 + ( nodeVar170 * nodeVar168 ) );
	nodeVar170 = ( nodeVar170 + ( nodeVar168 * nodeVar169 ) );
	nodeVar171 = ( ( nodeVar168 >> 24u ) & 15u );
	let nodeConst45 = uint3( tsl_mod_vec3( ( nodeVar141 + float3( 1.0, 1.0, 1.0 ) ), float3( 64.0 ) ) );
	nodeVar172 = ( ( nodeConst45.x * 1664525u ) + 1013904223u );
	nodeVar173 = ( ( nodeConst45.y * 1664525u ) + 1013904223u );
	nodeVar174 = ( ( nodeConst45.z * 1664525u ) + 1013904223u );
	nodeVar172 = ( nodeVar172 + ( nodeVar173 * nodeVar174 ) );
	nodeVar173 = ( nodeVar173 + ( nodeVar174 * nodeVar172 ) );
	nodeVar174 = ( nodeVar174 + ( nodeVar172 * nodeVar173 ) );
	nodeVar172 = ( nodeVar172 ^ ( nodeVar172 >> 16u ) );
	nodeVar173 = ( nodeVar173 ^ ( nodeVar173 >> 16u ) );
	nodeVar174 = ( nodeVar174 ^ ( nodeVar174 >> 16u ) );
	nodeVar172 = ( nodeVar172 + ( nodeVar173 * nodeVar174 ) );
	nodeVar173 = ( nodeVar173 + ( nodeVar174 * nodeVar172 ) );
	nodeVar174 = ( nodeVar174 + ( nodeVar172 * nodeVar173 ) );
	nodeVar175 = ( ( nodeVar172 >> 24u ) & 15u );
	let nodeConst46 = ( float3( nodeVar0, 13.87 ) * float3( 6.0 ) );
	nodeVar176 = floor( nodeConst46 );
	nodeVar177 = frac( nodeConst46 );
	nodeVar178 = ( ( ( nodeVar177 * nodeVar177 ) * nodeVar177 ) * ( ( nodeVar177 * ( ( nodeVar177 * float3( 6.0 ) ) - float3( 15.0 ) ) ) + float3( 10.0 ) ) );
	let nodeConst47 = uint3( tsl_mod_vec3( ( nodeVar176 + float3( 0.0, 0.0, 0.0 ) ), float3( 6.0 ) ) );
	nodeVar179 = ( ( nodeConst47.x * 1664525u ) + 1013904223u );
	nodeVar180 = ( ( nodeConst47.y * 1664525u ) + 1013904223u );
	nodeVar181 = ( ( nodeConst47.z * 1664525u ) + 1013904223u );
	nodeVar179 = ( nodeVar179 + ( nodeVar180 * nodeVar181 ) );
	nodeVar180 = ( nodeVar180 + ( nodeVar181 * nodeVar179 ) );
	nodeVar181 = ( nodeVar181 + ( nodeVar179 * nodeVar180 ) );
	nodeVar179 = ( nodeVar179 ^ ( nodeVar179 >> 16u ) );
	nodeVar180 = ( nodeVar180 ^ ( nodeVar180 >> 16u ) );
	nodeVar181 = ( nodeVar181 ^ ( nodeVar181 >> 16u ) );
	nodeVar179 = ( nodeVar179 + ( nodeVar180 * nodeVar181 ) );
	nodeVar180 = ( nodeVar180 + ( nodeVar181 * nodeVar179 ) );
	nodeVar181 = ( nodeVar181 + ( nodeVar179 * nodeVar180 ) );
	nodeVar182 = ( ( nodeVar179 >> 24u ) & 15u );
	let nodeConst48 = uint3( tsl_mod_vec3( ( nodeVar176 + float3( 1.0, 0.0, 0.0 ) ), float3( 6.0 ) ) );
	nodeVar183 = ( ( nodeConst48.x * 1664525u ) + 1013904223u );
	nodeVar184 = ( ( nodeConst48.y * 1664525u ) + 1013904223u );
	nodeVar185 = ( ( nodeConst48.z * 1664525u ) + 1013904223u );
	nodeVar183 = ( nodeVar183 + ( nodeVar184 * nodeVar185 ) );
	nodeVar184 = ( nodeVar184 + ( nodeVar185 * nodeVar183 ) );
	nodeVar185 = ( nodeVar185 + ( nodeVar183 * nodeVar184 ) );
	nodeVar183 = ( nodeVar183 ^ ( nodeVar183 >> 16u ) );
	nodeVar184 = ( nodeVar184 ^ ( nodeVar184 >> 16u ) );
	nodeVar185 = ( nodeVar185 ^ ( nodeVar185 >> 16u ) );
	nodeVar183 = ( nodeVar183 + ( nodeVar184 * nodeVar185 ) );
	nodeVar184 = ( nodeVar184 + ( nodeVar185 * nodeVar183 ) );
	nodeVar185 = ( nodeVar185 + ( nodeVar183 * nodeVar184 ) );
	nodeVar186 = ( ( nodeVar183 >> 24u ) & 15u );
	let nodeConst49 = uint3( tsl_mod_vec3( ( nodeVar176 + float3( 0.0, 1.0, 0.0 ) ), float3( 6.0 ) ) );
	nodeVar187 = ( ( nodeConst49.x * 1664525u ) + 1013904223u );
	nodeVar188 = ( ( nodeConst49.y * 1664525u ) + 1013904223u );
	nodeVar189 = ( ( nodeConst49.z * 1664525u ) + 1013904223u );
	nodeVar187 = ( nodeVar187 + ( nodeVar188 * nodeVar189 ) );
	nodeVar188 = ( nodeVar188 + ( nodeVar189 * nodeVar187 ) );
	nodeVar189 = ( nodeVar189 + ( nodeVar187 * nodeVar188 ) );
	nodeVar187 = ( nodeVar187 ^ ( nodeVar187 >> 16u ) );
	nodeVar188 = ( nodeVar188 ^ ( nodeVar188 >> 16u ) );
	nodeVar189 = ( nodeVar189 ^ ( nodeVar189 >> 16u ) );
	nodeVar187 = ( nodeVar187 + ( nodeVar188 * nodeVar189 ) );
	nodeVar188 = ( nodeVar188 + ( nodeVar189 * nodeVar187 ) );
	nodeVar189 = ( nodeVar189 + ( nodeVar187 * nodeVar188 ) );
	nodeVar190 = ( ( nodeVar187 >> 24u ) & 15u );
	let nodeConst50 = uint3( tsl_mod_vec3( ( nodeVar176 + float3( 1.0, 1.0, 0.0 ) ), float3( 6.0 ) ) );
	nodeVar191 = ( ( nodeConst50.x * 1664525u ) + 1013904223u );
	nodeVar192 = ( ( nodeConst50.y * 1664525u ) + 1013904223u );
	nodeVar193 = ( ( nodeConst50.z * 1664525u ) + 1013904223u );
	nodeVar191 = ( nodeVar191 + ( nodeVar192 * nodeVar193 ) );
	nodeVar192 = ( nodeVar192 + ( nodeVar193 * nodeVar191 ) );
	nodeVar193 = ( nodeVar193 + ( nodeVar191 * nodeVar192 ) );
	nodeVar191 = ( nodeVar191 ^ ( nodeVar191 >> 16u ) );
	nodeVar192 = ( nodeVar192 ^ ( nodeVar192 >> 16u ) );
	nodeVar193 = ( nodeVar193 ^ ( nodeVar193 >> 16u ) );
	nodeVar191 = ( nodeVar191 + ( nodeVar192 * nodeVar193 ) );
	nodeVar192 = ( nodeVar192 + ( nodeVar193 * nodeVar191 ) );
	nodeVar193 = ( nodeVar193 + ( nodeVar191 * nodeVar192 ) );
	nodeVar194 = ( ( nodeVar191 >> 24u ) & 15u );
	let nodeConst51 = uint3( tsl_mod_vec3( ( nodeVar176 + float3( 0.0, 0.0, 1.0 ) ), float3( 6.0 ) ) );
	nodeVar195 = ( ( nodeConst51.x * 1664525u ) + 1013904223u );
	nodeVar196 = ( ( nodeConst51.y * 1664525u ) + 1013904223u );
	nodeVar197 = ( ( nodeConst51.z * 1664525u ) + 1013904223u );
	nodeVar195 = ( nodeVar195 + ( nodeVar196 * nodeVar197 ) );
	nodeVar196 = ( nodeVar196 + ( nodeVar197 * nodeVar195 ) );
	nodeVar197 = ( nodeVar197 + ( nodeVar195 * nodeVar196 ) );
	nodeVar195 = ( nodeVar195 ^ ( nodeVar195 >> 16u ) );
	nodeVar196 = ( nodeVar196 ^ ( nodeVar196 >> 16u ) );
	nodeVar197 = ( nodeVar197 ^ ( nodeVar197 >> 16u ) );
	nodeVar195 = ( nodeVar195 + ( nodeVar196 * nodeVar197 ) );
	nodeVar196 = ( nodeVar196 + ( nodeVar197 * nodeVar195 ) );
	nodeVar197 = ( nodeVar197 + ( nodeVar195 * nodeVar196 ) );
	nodeVar198 = ( ( nodeVar195 >> 24u ) & 15u );
	let nodeConst52 = uint3( tsl_mod_vec3( ( nodeVar176 + float3( 1.0, 0.0, 1.0 ) ), float3( 6.0 ) ) );
	nodeVar199 = ( ( nodeConst52.x * 1664525u ) + 1013904223u );
	nodeVar200 = ( ( nodeConst52.y * 1664525u ) + 1013904223u );
	nodeVar201 = ( ( nodeConst52.z * 1664525u ) + 1013904223u );
	nodeVar199 = ( nodeVar199 + ( nodeVar200 * nodeVar201 ) );
	nodeVar200 = ( nodeVar200 + ( nodeVar201 * nodeVar199 ) );
	nodeVar201 = ( nodeVar201 + ( nodeVar199 * nodeVar200 ) );
	nodeVar199 = ( nodeVar199 ^ ( nodeVar199 >> 16u ) );
	nodeVar200 = ( nodeVar200 ^ ( nodeVar200 >> 16u ) );
	nodeVar201 = ( nodeVar201 ^ ( nodeVar201 >> 16u ) );
	nodeVar199 = ( nodeVar199 + ( nodeVar200 * nodeVar201 ) );
	nodeVar200 = ( nodeVar200 + ( nodeVar201 * nodeVar199 ) );
	nodeVar201 = ( nodeVar201 + ( nodeVar199 * nodeVar200 ) );
	nodeVar202 = ( ( nodeVar199 >> 24u ) & 15u );
	let nodeConst53 = uint3( tsl_mod_vec3( ( nodeVar176 + float3( 0.0, 1.0, 1.0 ) ), float3( 6.0 ) ) );
	nodeVar203 = ( ( nodeConst53.x * 1664525u ) + 1013904223u );
	nodeVar204 = ( ( nodeConst53.y * 1664525u ) + 1013904223u );
	nodeVar205 = ( ( nodeConst53.z * 1664525u ) + 1013904223u );
	nodeVar203 = ( nodeVar203 + ( nodeVar204 * nodeVar205 ) );
	nodeVar204 = ( nodeVar204 + ( nodeVar205 * nodeVar203 ) );
	nodeVar205 = ( nodeVar205 + ( nodeVar203 * nodeVar204 ) );
	nodeVar203 = ( nodeVar203 ^ ( nodeVar203 >> 16u ) );
	nodeVar204 = ( nodeVar204 ^ ( nodeVar204 >> 16u ) );
	nodeVar205 = ( nodeVar205 ^ ( nodeVar205 >> 16u ) );
	nodeVar203 = ( nodeVar203 + ( nodeVar204 * nodeVar205 ) );
	nodeVar204 = ( nodeVar204 + ( nodeVar205 * nodeVar203 ) );
	nodeVar205 = ( nodeVar205 + ( nodeVar203 * nodeVar204 ) );
	nodeVar206 = ( ( nodeVar203 >> 24u ) & 15u );
	let nodeConst54 = uint3( tsl_mod_vec3( ( nodeVar176 + float3( 1.0, 1.0, 1.0 ) ), float3( 6.0 ) ) );
	nodeVar207 = ( ( nodeConst54.x * 1664525u ) + 1013904223u );
	nodeVar208 = ( ( nodeConst54.y * 1664525u ) + 1013904223u );
	nodeVar209 = ( ( nodeConst54.z * 1664525u ) + 1013904223u );
	nodeVar207 = ( nodeVar207 + ( nodeVar208 * nodeVar209 ) );
	nodeVar208 = ( nodeVar208 + ( nodeVar209 * nodeVar207 ) );
	nodeVar209 = ( nodeVar209 + ( nodeVar207 * nodeVar208 ) );
	nodeVar207 = ( nodeVar207 ^ ( nodeVar207 >> 16u ) );
	nodeVar208 = ( nodeVar208 ^ ( nodeVar208 >> 16u ) );
	nodeVar209 = ( nodeVar209 ^ ( nodeVar209 >> 16u ) );
	nodeVar207 = ( nodeVar207 + ( nodeVar208 * nodeVar209 ) );
	nodeVar208 = ( nodeVar208 + ( nodeVar209 * nodeVar207 ) );
	nodeVar209 = ( nodeVar209 + ( nodeVar207 * nodeVar208 ) );
	nodeVar210 = ( ( nodeVar207 >> 24u ) & 15u );
	let nodeConst55 = ( float3( nodeVar0, 13.87 ) * float3( 12.0 ) );
	nodeVar211 = floor( nodeConst55 );
	nodeVar212 = frac( nodeConst55 );
	nodeVar213 = ( ( ( nodeVar212 * nodeVar212 ) * nodeVar212 ) * ( ( nodeVar212 * ( ( nodeVar212 * float3( 6.0 ) ) - float3( 15.0 ) ) ) + float3( 10.0 ) ) );
	let nodeConst56 = uint3( tsl_mod_vec3( ( nodeVar211 + float3( 0.0, 0.0, 0.0 ) ), float3( 12.0 ) ) );
	nodeVar214 = ( ( nodeConst56.x * 1664525u ) + 1013904223u );
	nodeVar215 = ( ( nodeConst56.y * 1664525u ) + 1013904223u );
	nodeVar216 = ( ( nodeConst56.z * 1664525u ) + 1013904223u );
	nodeVar214 = ( nodeVar214 + ( nodeVar215 * nodeVar216 ) );
	nodeVar215 = ( nodeVar215 + ( nodeVar216 * nodeVar214 ) );
	nodeVar216 = ( nodeVar216 + ( nodeVar214 * nodeVar215 ) );
	nodeVar214 = ( nodeVar214 ^ ( nodeVar214 >> 16u ) );
	nodeVar215 = ( nodeVar215 ^ ( nodeVar215 >> 16u ) );
	nodeVar216 = ( nodeVar216 ^ ( nodeVar216 >> 16u ) );
	nodeVar214 = ( nodeVar214 + ( nodeVar215 * nodeVar216 ) );
	nodeVar215 = ( nodeVar215 + ( nodeVar216 * nodeVar214 ) );
	nodeVar216 = ( nodeVar216 + ( nodeVar214 * nodeVar215 ) );
	nodeVar217 = ( ( nodeVar214 >> 24u ) & 15u );
	let nodeConst57 = uint3( tsl_mod_vec3( ( nodeVar211 + float3( 1.0, 0.0, 0.0 ) ), float3( 12.0 ) ) );
	nodeVar218 = ( ( nodeConst57.x * 1664525u ) + 1013904223u );
	nodeVar219 = ( ( nodeConst57.y * 1664525u ) + 1013904223u );
	nodeVar220 = ( ( nodeConst57.z * 1664525u ) + 1013904223u );
	nodeVar218 = ( nodeVar218 + ( nodeVar219 * nodeVar220 ) );
	nodeVar219 = ( nodeVar219 + ( nodeVar220 * nodeVar218 ) );
	nodeVar220 = ( nodeVar220 + ( nodeVar218 * nodeVar219 ) );
	nodeVar218 = ( nodeVar218 ^ ( nodeVar218 >> 16u ) );
	nodeVar219 = ( nodeVar219 ^ ( nodeVar219 >> 16u ) );
	nodeVar220 = ( nodeVar220 ^ ( nodeVar220 >> 16u ) );
	nodeVar218 = ( nodeVar218 + ( nodeVar219 * nodeVar220 ) );
	nodeVar219 = ( nodeVar219 + ( nodeVar220 * nodeVar218 ) );
	nodeVar220 = ( nodeVar220 + ( nodeVar218 * nodeVar219 ) );
	nodeVar221 = ( ( nodeVar218 >> 24u ) & 15u );
	let nodeConst58 = uint3( tsl_mod_vec3( ( nodeVar211 + float3( 0.0, 1.0, 0.0 ) ), float3( 12.0 ) ) );
	nodeVar222 = ( ( nodeConst58.x * 1664525u ) + 1013904223u );
	nodeVar223 = ( ( nodeConst58.y * 1664525u ) + 1013904223u );
	nodeVar224 = ( ( nodeConst58.z * 1664525u ) + 1013904223u );
	nodeVar222 = ( nodeVar222 + ( nodeVar223 * nodeVar224 ) );
	nodeVar223 = ( nodeVar223 + ( nodeVar224 * nodeVar222 ) );
	nodeVar224 = ( nodeVar224 + ( nodeVar222 * nodeVar223 ) );
	nodeVar222 = ( nodeVar222 ^ ( nodeVar222 >> 16u ) );
	nodeVar223 = ( nodeVar223 ^ ( nodeVar223 >> 16u ) );
	nodeVar224 = ( nodeVar224 ^ ( nodeVar224 >> 16u ) );
	nodeVar222 = ( nodeVar222 + ( nodeVar223 * nodeVar224 ) );
	nodeVar223 = ( nodeVar223 + ( nodeVar224 * nodeVar222 ) );
	nodeVar224 = ( nodeVar224 + ( nodeVar222 * nodeVar223 ) );
	nodeVar225 = ( ( nodeVar222 >> 24u ) & 15u );
	let nodeConst59 = uint3( tsl_mod_vec3( ( nodeVar211 + float3( 1.0, 1.0, 0.0 ) ), float3( 12.0 ) ) );
	nodeVar226 = ( ( nodeConst59.x * 1664525u ) + 1013904223u );
	nodeVar227 = ( ( nodeConst59.y * 1664525u ) + 1013904223u );
	nodeVar228 = ( ( nodeConst59.z * 1664525u ) + 1013904223u );
	nodeVar226 = ( nodeVar226 + ( nodeVar227 * nodeVar228 ) );
	nodeVar227 = ( nodeVar227 + ( nodeVar228 * nodeVar226 ) );
	nodeVar228 = ( nodeVar228 + ( nodeVar226 * nodeVar227 ) );
	nodeVar226 = ( nodeVar226 ^ ( nodeVar226 >> 16u ) );
	nodeVar227 = ( nodeVar227 ^ ( nodeVar227 >> 16u ) );
	nodeVar228 = ( nodeVar228 ^ ( nodeVar228 >> 16u ) );
	nodeVar226 = ( nodeVar226 + ( nodeVar227 * nodeVar228 ) );
	nodeVar227 = ( nodeVar227 + ( nodeVar228 * nodeVar226 ) );
	nodeVar228 = ( nodeVar228 + ( nodeVar226 * nodeVar227 ) );
	nodeVar229 = ( ( nodeVar226 >> 24u ) & 15u );
	let nodeConst60 = uint3( tsl_mod_vec3( ( nodeVar211 + float3( 0.0, 0.0, 1.0 ) ), float3( 12.0 ) ) );
	nodeVar230 = ( ( nodeConst60.x * 1664525u ) + 1013904223u );
	nodeVar231 = ( ( nodeConst60.y * 1664525u ) + 1013904223u );
	nodeVar232 = ( ( nodeConst60.z * 1664525u ) + 1013904223u );
	nodeVar230 = ( nodeVar230 + ( nodeVar231 * nodeVar232 ) );
	nodeVar231 = ( nodeVar231 + ( nodeVar232 * nodeVar230 ) );
	nodeVar232 = ( nodeVar232 + ( nodeVar230 * nodeVar231 ) );
	nodeVar230 = ( nodeVar230 ^ ( nodeVar230 >> 16u ) );
	nodeVar231 = ( nodeVar231 ^ ( nodeVar231 >> 16u ) );
	nodeVar232 = ( nodeVar232 ^ ( nodeVar232 >> 16u ) );
	nodeVar230 = ( nodeVar230 + ( nodeVar231 * nodeVar232 ) );
	nodeVar231 = ( nodeVar231 + ( nodeVar232 * nodeVar230 ) );
	nodeVar232 = ( nodeVar232 + ( nodeVar230 * nodeVar231 ) );
	nodeVar233 = ( ( nodeVar230 >> 24u ) & 15u );
	let nodeConst61 = uint3( tsl_mod_vec3( ( nodeVar211 + float3( 1.0, 0.0, 1.0 ) ), float3( 12.0 ) ) );
	nodeVar234 = ( ( nodeConst61.x * 1664525u ) + 1013904223u );
	nodeVar235 = ( ( nodeConst61.y * 1664525u ) + 1013904223u );
	nodeVar236 = ( ( nodeConst61.z * 1664525u ) + 1013904223u );
	nodeVar234 = ( nodeVar234 + ( nodeVar235 * nodeVar236 ) );
	nodeVar235 = ( nodeVar235 + ( nodeVar236 * nodeVar234 ) );
	nodeVar236 = ( nodeVar236 + ( nodeVar234 * nodeVar235 ) );
	nodeVar234 = ( nodeVar234 ^ ( nodeVar234 >> 16u ) );
	nodeVar235 = ( nodeVar235 ^ ( nodeVar235 >> 16u ) );
	nodeVar236 = ( nodeVar236 ^ ( nodeVar236 >> 16u ) );
	nodeVar234 = ( nodeVar234 + ( nodeVar235 * nodeVar236 ) );
	nodeVar235 = ( nodeVar235 + ( nodeVar236 * nodeVar234 ) );
	nodeVar236 = ( nodeVar236 + ( nodeVar234 * nodeVar235 ) );
	nodeVar237 = ( ( nodeVar234 >> 24u ) & 15u );
	let nodeConst62 = uint3( tsl_mod_vec3( ( nodeVar211 + float3( 0.0, 1.0, 1.0 ) ), float3( 12.0 ) ) );
	nodeVar238 = ( ( nodeConst62.x * 1664525u ) + 1013904223u );
	nodeVar239 = ( ( nodeConst62.y * 1664525u ) + 1013904223u );
	nodeVar240 = ( ( nodeConst62.z * 1664525u ) + 1013904223u );
	nodeVar238 = ( nodeVar238 + ( nodeVar239 * nodeVar240 ) );
	nodeVar239 = ( nodeVar239 + ( nodeVar240 * nodeVar238 ) );
	nodeVar240 = ( nodeVar240 + ( nodeVar238 * nodeVar239 ) );
	nodeVar238 = ( nodeVar238 ^ ( nodeVar238 >> 16u ) );
	nodeVar239 = ( nodeVar239 ^ ( nodeVar239 >> 16u ) );
	nodeVar240 = ( nodeVar240 ^ ( nodeVar240 >> 16u ) );
	nodeVar238 = ( nodeVar238 + ( nodeVar239 * nodeVar240 ) );
	nodeVar239 = ( nodeVar239 + ( nodeVar240 * nodeVar238 ) );
	nodeVar240 = ( nodeVar240 + ( nodeVar238 * nodeVar239 ) );
	nodeVar241 = ( ( nodeVar238 >> 24u ) & 15u );
	let nodeConst63 = uint3( tsl_mod_vec3( ( nodeVar211 + float3( 1.0, 1.0, 1.0 ) ), float3( 12.0 ) ) );
	nodeVar242 = ( ( nodeConst63.x * 1664525u ) + 1013904223u );
	nodeVar243 = ( ( nodeConst63.y * 1664525u ) + 1013904223u );
	nodeVar244 = ( ( nodeConst63.z * 1664525u ) + 1013904223u );
	nodeVar242 = ( nodeVar242 + ( nodeVar243 * nodeVar244 ) );
	nodeVar243 = ( nodeVar243 + ( nodeVar244 * nodeVar242 ) );
	nodeVar244 = ( nodeVar244 + ( nodeVar242 * nodeVar243 ) );
	nodeVar242 = ( nodeVar242 ^ ( nodeVar242 >> 16u ) );
	nodeVar243 = ( nodeVar243 ^ ( nodeVar243 >> 16u ) );
	nodeVar244 = ( nodeVar244 ^ ( nodeVar244 >> 16u ) );
	nodeVar242 = ( nodeVar242 + ( nodeVar243 * nodeVar244 ) );
	nodeVar243 = ( nodeVar243 + ( nodeVar244 * nodeVar242 ) );
	nodeVar244 = ( nodeVar244 + ( nodeVar242 * nodeVar243 ) );
	nodeVar245 = ( ( nodeVar242 >> 24u ) & 15u );
	let nodeConst64 = ( float3( nodeVar0, 13.87 ) * float3( 24.0 ) );
	nodeVar246 = floor( nodeConst64 );
	nodeVar247 = frac( nodeConst64 );
	nodeVar248 = ( ( ( nodeVar247 * nodeVar247 ) * nodeVar247 ) * ( ( nodeVar247 * ( ( nodeVar247 * float3( 6.0 ) ) - float3( 15.0 ) ) ) + float3( 10.0 ) ) );
	let nodeConst65 = uint3( tsl_mod_vec3( ( nodeVar246 + float3( 0.0, 0.0, 0.0 ) ), float3( 24.0 ) ) );
	nodeVar249 = ( ( nodeConst65.x * 1664525u ) + 1013904223u );
	nodeVar250 = ( ( nodeConst65.y * 1664525u ) + 1013904223u );
	nodeVar251 = ( ( nodeConst65.z * 1664525u ) + 1013904223u );
	nodeVar249 = ( nodeVar249 + ( nodeVar250 * nodeVar251 ) );
	nodeVar250 = ( nodeVar250 + ( nodeVar251 * nodeVar249 ) );
	nodeVar251 = ( nodeVar251 + ( nodeVar249 * nodeVar250 ) );
	nodeVar249 = ( nodeVar249 ^ ( nodeVar249 >> 16u ) );
	nodeVar250 = ( nodeVar250 ^ ( nodeVar250 >> 16u ) );
	nodeVar251 = ( nodeVar251 ^ ( nodeVar251 >> 16u ) );
	nodeVar249 = ( nodeVar249 + ( nodeVar250 * nodeVar251 ) );
	nodeVar250 = ( nodeVar250 + ( nodeVar251 * nodeVar249 ) );
	nodeVar251 = ( nodeVar251 + ( nodeVar249 * nodeVar250 ) );
	nodeVar252 = ( ( nodeVar249 >> 24u ) & 15u );
	let nodeConst66 = uint3( tsl_mod_vec3( ( nodeVar246 + float3( 1.0, 0.0, 0.0 ) ), float3( 24.0 ) ) );
	nodeVar253 = ( ( nodeConst66.x * 1664525u ) + 1013904223u );
	nodeVar254 = ( ( nodeConst66.y * 1664525u ) + 1013904223u );
	nodeVar255 = ( ( nodeConst66.z * 1664525u ) + 1013904223u );
	nodeVar253 = ( nodeVar253 + ( nodeVar254 * nodeVar255 ) );
	nodeVar254 = ( nodeVar254 + ( nodeVar255 * nodeVar253 ) );
	nodeVar255 = ( nodeVar255 + ( nodeVar253 * nodeVar254 ) );
	nodeVar253 = ( nodeVar253 ^ ( nodeVar253 >> 16u ) );
	nodeVar254 = ( nodeVar254 ^ ( nodeVar254 >> 16u ) );
	nodeVar255 = ( nodeVar255 ^ ( nodeVar255 >> 16u ) );
	nodeVar253 = ( nodeVar253 + ( nodeVar254 * nodeVar255 ) );
	nodeVar254 = ( nodeVar254 + ( nodeVar255 * nodeVar253 ) );
	nodeVar255 = ( nodeVar255 + ( nodeVar253 * nodeVar254 ) );
	nodeVar256 = ( ( nodeVar253 >> 24u ) & 15u );
	let nodeConst67 = uint3( tsl_mod_vec3( ( nodeVar246 + float3( 0.0, 1.0, 0.0 ) ), float3( 24.0 ) ) );
	nodeVar257 = ( ( nodeConst67.x * 1664525u ) + 1013904223u );
	nodeVar258 = ( ( nodeConst67.y * 1664525u ) + 1013904223u );
	nodeVar259 = ( ( nodeConst67.z * 1664525u ) + 1013904223u );
	nodeVar257 = ( nodeVar257 + ( nodeVar258 * nodeVar259 ) );
	nodeVar258 = ( nodeVar258 + ( nodeVar259 * nodeVar257 ) );
	nodeVar259 = ( nodeVar259 + ( nodeVar257 * nodeVar258 ) );
	nodeVar257 = ( nodeVar257 ^ ( nodeVar257 >> 16u ) );
	nodeVar258 = ( nodeVar258 ^ ( nodeVar258 >> 16u ) );
	nodeVar259 = ( nodeVar259 ^ ( nodeVar259 >> 16u ) );
	nodeVar257 = ( nodeVar257 + ( nodeVar258 * nodeVar259 ) );
	nodeVar258 = ( nodeVar258 + ( nodeVar259 * nodeVar257 ) );
	nodeVar259 = ( nodeVar259 + ( nodeVar257 * nodeVar258 ) );
	nodeVar260 = ( ( nodeVar257 >> 24u ) & 15u );
	let nodeConst68 = uint3( tsl_mod_vec3( ( nodeVar246 + float3( 1.0, 1.0, 0.0 ) ), float3( 24.0 ) ) );
	nodeVar261 = ( ( nodeConst68.x * 1664525u ) + 1013904223u );
	nodeVar262 = ( ( nodeConst68.y * 1664525u ) + 1013904223u );
	nodeVar263 = ( ( nodeConst68.z * 1664525u ) + 1013904223u );
	nodeVar261 = ( nodeVar261 + ( nodeVar262 * nodeVar263 ) );
	nodeVar262 = ( nodeVar262 + ( nodeVar263 * nodeVar261 ) );
	nodeVar263 = ( nodeVar263 + ( nodeVar261 * nodeVar262 ) );
	nodeVar261 = ( nodeVar261 ^ ( nodeVar261 >> 16u ) );
	nodeVar262 = ( nodeVar262 ^ ( nodeVar262 >> 16u ) );
	nodeVar263 = ( nodeVar263 ^ ( nodeVar263 >> 16u ) );
	nodeVar261 = ( nodeVar261 + ( nodeVar262 * nodeVar263 ) );
	nodeVar262 = ( nodeVar262 + ( nodeVar263 * nodeVar261 ) );
	nodeVar263 = ( nodeVar263 + ( nodeVar261 * nodeVar262 ) );
	nodeVar264 = ( ( nodeVar261 >> 24u ) & 15u );
	let nodeConst69 = uint3( tsl_mod_vec3( ( nodeVar246 + float3( 0.0, 0.0, 1.0 ) ), float3( 24.0 ) ) );
	nodeVar265 = ( ( nodeConst69.x * 1664525u ) + 1013904223u );
	nodeVar266 = ( ( nodeConst69.y * 1664525u ) + 1013904223u );
	nodeVar267 = ( ( nodeConst69.z * 1664525u ) + 1013904223u );
	nodeVar265 = ( nodeVar265 + ( nodeVar266 * nodeVar267 ) );
	nodeVar266 = ( nodeVar266 + ( nodeVar267 * nodeVar265 ) );
	nodeVar267 = ( nodeVar267 + ( nodeVar265 * nodeVar266 ) );
	nodeVar265 = ( nodeVar265 ^ ( nodeVar265 >> 16u ) );
	nodeVar266 = ( nodeVar266 ^ ( nodeVar266 >> 16u ) );
	nodeVar267 = ( nodeVar267 ^ ( nodeVar267 >> 16u ) );
	nodeVar265 = ( nodeVar265 + ( nodeVar266 * nodeVar267 ) );
	nodeVar266 = ( nodeVar266 + ( nodeVar267 * nodeVar265 ) );
	nodeVar267 = ( nodeVar267 + ( nodeVar265 * nodeVar266 ) );
	nodeVar268 = ( ( nodeVar265 >> 24u ) & 15u );
	let nodeConst70 = uint3( tsl_mod_vec3( ( nodeVar246 + float3( 1.0, 0.0, 1.0 ) ), float3( 24.0 ) ) );
	nodeVar269 = ( ( nodeConst70.x * 1664525u ) + 1013904223u );
	nodeVar270 = ( ( nodeConst70.y * 1664525u ) + 1013904223u );
	nodeVar271 = ( ( nodeConst70.z * 1664525u ) + 1013904223u );
	nodeVar269 = ( nodeVar269 + ( nodeVar270 * nodeVar271 ) );
	nodeVar270 = ( nodeVar270 + ( nodeVar271 * nodeVar269 ) );
	nodeVar271 = ( nodeVar271 + ( nodeVar269 * nodeVar270 ) );
	nodeVar269 = ( nodeVar269 ^ ( nodeVar269 >> 16u ) );
	nodeVar270 = ( nodeVar270 ^ ( nodeVar270 >> 16u ) );
	nodeVar271 = ( nodeVar271 ^ ( nodeVar271 >> 16u ) );
	nodeVar269 = ( nodeVar269 + ( nodeVar270 * nodeVar271 ) );
	nodeVar270 = ( nodeVar270 + ( nodeVar271 * nodeVar269 ) );
	nodeVar271 = ( nodeVar271 + ( nodeVar269 * nodeVar270 ) );
	nodeVar272 = ( ( nodeVar269 >> 24u ) & 15u );
	let nodeConst71 = uint3( tsl_mod_vec3( ( nodeVar246 + float3( 0.0, 1.0, 1.0 ) ), float3( 24.0 ) ) );
	nodeVar273 = ( ( nodeConst71.x * 1664525u ) + 1013904223u );
	nodeVar274 = ( ( nodeConst71.y * 1664525u ) + 1013904223u );
	nodeVar275 = ( ( nodeConst71.z * 1664525u ) + 1013904223u );
	nodeVar273 = ( nodeVar273 + ( nodeVar274 * nodeVar275 ) );
	nodeVar274 = ( nodeVar274 + ( nodeVar275 * nodeVar273 ) );
	nodeVar275 = ( nodeVar275 + ( nodeVar273 * nodeVar274 ) );
	nodeVar273 = ( nodeVar273 ^ ( nodeVar273 >> 16u ) );
	nodeVar274 = ( nodeVar274 ^ ( nodeVar274 >> 16u ) );
	nodeVar275 = ( nodeVar275 ^ ( nodeVar275 >> 16u ) );
	nodeVar273 = ( nodeVar273 + ( nodeVar274 * nodeVar275 ) );
	nodeVar274 = ( nodeVar274 + ( nodeVar275 * nodeVar273 ) );
	nodeVar275 = ( nodeVar275 + ( nodeVar273 * nodeVar274 ) );
	nodeVar276 = ( ( nodeVar273 >> 24u ) & 15u );
	let nodeConst72 = uint3( tsl_mod_vec3( ( nodeVar246 + float3( 1.0, 1.0, 1.0 ) ), float3( 24.0 ) ) );
	nodeVar277 = ( ( nodeConst72.x * 1664525u ) + 1013904223u );
	nodeVar278 = ( ( nodeConst72.y * 1664525u ) + 1013904223u );
	nodeVar279 = ( ( nodeConst72.z * 1664525u ) + 1013904223u );
	nodeVar277 = ( nodeVar277 + ( nodeVar278 * nodeVar279 ) );
	nodeVar278 = ( nodeVar278 + ( nodeVar279 * nodeVar277 ) );
	nodeVar279 = ( nodeVar279 + ( nodeVar277 * nodeVar278 ) );
	nodeVar277 = ( nodeVar277 ^ ( nodeVar277 >> 16u ) );
	nodeVar278 = ( nodeVar278 ^ ( nodeVar278 >> 16u ) );
	nodeVar279 = ( nodeVar279 ^ ( nodeVar279 >> 16u ) );
	nodeVar277 = ( nodeVar277 + ( nodeVar278 * nodeVar279 ) );
	nodeVar278 = ( nodeVar278 + ( nodeVar279 * nodeVar277 ) );
	nodeVar279 = ( nodeVar279 + ( nodeVar277 * nodeVar278 ) );
	nodeVar280 = ( ( nodeVar277 >> 24u ) & 15u );
	let nodeConst73 = ( float3( nodeVar0, 13.87 ) * float3( 48.0 ) );
	nodeVar281 = floor( nodeConst73 );
	nodeVar282 = frac( nodeConst73 );
	nodeVar283 = ( ( ( nodeVar282 * nodeVar282 ) * nodeVar282 ) * ( ( nodeVar282 * ( ( nodeVar282 * float3( 6.0 ) ) - float3( 15.0 ) ) ) + float3( 10.0 ) ) );
	let nodeConst74 = uint3( tsl_mod_vec3( ( nodeVar281 + float3( 0.0, 0.0, 0.0 ) ), float3( 48.0 ) ) );
	nodeVar284 = ( ( nodeConst74.x * 1664525u ) + 1013904223u );
	nodeVar285 = ( ( nodeConst74.y * 1664525u ) + 1013904223u );
	nodeVar286 = ( ( nodeConst74.z * 1664525u ) + 1013904223u );
	nodeVar284 = ( nodeVar284 + ( nodeVar285 * nodeVar286 ) );
	nodeVar285 = ( nodeVar285 + ( nodeVar286 * nodeVar284 ) );
	nodeVar286 = ( nodeVar286 + ( nodeVar284 * nodeVar285 ) );
	nodeVar284 = ( nodeVar284 ^ ( nodeVar284 >> 16u ) );
	nodeVar285 = ( nodeVar285 ^ ( nodeVar285 >> 16u ) );
	nodeVar286 = ( nodeVar286 ^ ( nodeVar286 >> 16u ) );
	nodeVar284 = ( nodeVar284 + ( nodeVar285 * nodeVar286 ) );
	nodeVar285 = ( nodeVar285 + ( nodeVar286 * nodeVar284 ) );
	nodeVar286 = ( nodeVar286 + ( nodeVar284 * nodeVar285 ) );
	nodeVar287 = ( ( nodeVar284 >> 24u ) & 15u );
	let nodeConst75 = uint3( tsl_mod_vec3( ( nodeVar281 + float3( 1.0, 0.0, 0.0 ) ), float3( 48.0 ) ) );
	nodeVar288 = ( ( nodeConst75.x * 1664525u ) + 1013904223u );
	nodeVar289 = ( ( nodeConst75.y * 1664525u ) + 1013904223u );
	nodeVar290 = ( ( nodeConst75.z * 1664525u ) + 1013904223u );
	nodeVar288 = ( nodeVar288 + ( nodeVar289 * nodeVar290 ) );
	nodeVar289 = ( nodeVar289 + ( nodeVar290 * nodeVar288 ) );
	nodeVar290 = ( nodeVar290 + ( nodeVar288 * nodeVar289 ) );
	nodeVar288 = ( nodeVar288 ^ ( nodeVar288 >> 16u ) );
	nodeVar289 = ( nodeVar289 ^ ( nodeVar289 >> 16u ) );
	nodeVar290 = ( nodeVar290 ^ ( nodeVar290 >> 16u ) );
	nodeVar288 = ( nodeVar288 + ( nodeVar289 * nodeVar290 ) );
	nodeVar289 = ( nodeVar289 + ( nodeVar290 * nodeVar288 ) );
	nodeVar290 = ( nodeVar290 + ( nodeVar288 * nodeVar289 ) );
	nodeVar291 = ( ( nodeVar288 >> 24u ) & 15u );
	let nodeConst76 = uint3( tsl_mod_vec3( ( nodeVar281 + float3( 0.0, 1.0, 0.0 ) ), float3( 48.0 ) ) );
	nodeVar292 = ( ( nodeConst76.x * 1664525u ) + 1013904223u );
	nodeVar293 = ( ( nodeConst76.y * 1664525u ) + 1013904223u );
	nodeVar294 = ( ( nodeConst76.z * 1664525u ) + 1013904223u );
	nodeVar292 = ( nodeVar292 + ( nodeVar293 * nodeVar294 ) );
	nodeVar293 = ( nodeVar293 + ( nodeVar294 * nodeVar292 ) );
	nodeVar294 = ( nodeVar294 + ( nodeVar292 * nodeVar293 ) );
	nodeVar292 = ( nodeVar292 ^ ( nodeVar292 >> 16u ) );
	nodeVar293 = ( nodeVar293 ^ ( nodeVar293 >> 16u ) );
	nodeVar294 = ( nodeVar294 ^ ( nodeVar294 >> 16u ) );
	nodeVar292 = ( nodeVar292 + ( nodeVar293 * nodeVar294 ) );
	nodeVar293 = ( nodeVar293 + ( nodeVar294 * nodeVar292 ) );
	nodeVar294 = ( nodeVar294 + ( nodeVar292 * nodeVar293 ) );
	nodeVar295 = ( ( nodeVar292 >> 24u ) & 15u );
	let nodeConst77 = uint3( tsl_mod_vec3( ( nodeVar281 + float3( 1.0, 1.0, 0.0 ) ), float3( 48.0 ) ) );
	nodeVar296 = ( ( nodeConst77.x * 1664525u ) + 1013904223u );
	nodeVar297 = ( ( nodeConst77.y * 1664525u ) + 1013904223u );
	nodeVar298 = ( ( nodeConst77.z * 1664525u ) + 1013904223u );
	nodeVar296 = ( nodeVar296 + ( nodeVar297 * nodeVar298 ) );
	nodeVar297 = ( nodeVar297 + ( nodeVar298 * nodeVar296 ) );
	nodeVar298 = ( nodeVar298 + ( nodeVar296 * nodeVar297 ) );
	nodeVar296 = ( nodeVar296 ^ ( nodeVar296 >> 16u ) );
	nodeVar297 = ( nodeVar297 ^ ( nodeVar297 >> 16u ) );
	nodeVar298 = ( nodeVar298 ^ ( nodeVar298 >> 16u ) );
	nodeVar296 = ( nodeVar296 + ( nodeVar297 * nodeVar298 ) );
	nodeVar297 = ( nodeVar297 + ( nodeVar298 * nodeVar296 ) );
	nodeVar298 = ( nodeVar298 + ( nodeVar296 * nodeVar297 ) );
	nodeVar299 = ( ( nodeVar296 >> 24u ) & 15u );
	let nodeConst78 = uint3( tsl_mod_vec3( ( nodeVar281 + float3( 0.0, 0.0, 1.0 ) ), float3( 48.0 ) ) );
	nodeVar300 = ( ( nodeConst78.x * 1664525u ) + 1013904223u );
	nodeVar301 = ( ( nodeConst78.y * 1664525u ) + 1013904223u );
	nodeVar302 = ( ( nodeConst78.z * 1664525u ) + 1013904223u );
	nodeVar300 = ( nodeVar300 + ( nodeVar301 * nodeVar302 ) );
	nodeVar301 = ( nodeVar301 + ( nodeVar302 * nodeVar300 ) );
	nodeVar302 = ( nodeVar302 + ( nodeVar300 * nodeVar301 ) );
	nodeVar300 = ( nodeVar300 ^ ( nodeVar300 >> 16u ) );
	nodeVar301 = ( nodeVar301 ^ ( nodeVar301 >> 16u ) );
	nodeVar302 = ( nodeVar302 ^ ( nodeVar302 >> 16u ) );
	nodeVar300 = ( nodeVar300 + ( nodeVar301 * nodeVar302 ) );
	nodeVar301 = ( nodeVar301 + ( nodeVar302 * nodeVar300 ) );
	nodeVar302 = ( nodeVar302 + ( nodeVar300 * nodeVar301 ) );
	nodeVar303 = ( ( nodeVar300 >> 24u ) & 15u );
	let nodeConst79 = uint3( tsl_mod_vec3( ( nodeVar281 + float3( 1.0, 0.0, 1.0 ) ), float3( 48.0 ) ) );
	nodeVar304 = ( ( nodeConst79.x * 1664525u ) + 1013904223u );
	nodeVar305 = ( ( nodeConst79.y * 1664525u ) + 1013904223u );
	nodeVar306 = ( ( nodeConst79.z * 1664525u ) + 1013904223u );
	nodeVar304 = ( nodeVar304 + ( nodeVar305 * nodeVar306 ) );
	nodeVar305 = ( nodeVar305 + ( nodeVar306 * nodeVar304 ) );
	nodeVar306 = ( nodeVar306 + ( nodeVar304 * nodeVar305 ) );
	nodeVar304 = ( nodeVar304 ^ ( nodeVar304 >> 16u ) );
	nodeVar305 = ( nodeVar305 ^ ( nodeVar305 >> 16u ) );
	nodeVar306 = ( nodeVar306 ^ ( nodeVar306 >> 16u ) );
	nodeVar304 = ( nodeVar304 + ( nodeVar305 * nodeVar306 ) );
	nodeVar305 = ( nodeVar305 + ( nodeVar306 * nodeVar304 ) );
	nodeVar306 = ( nodeVar306 + ( nodeVar304 * nodeVar305 ) );
	nodeVar307 = ( ( nodeVar304 >> 24u ) & 15u );
	let nodeConst80 = uint3( tsl_mod_vec3( ( nodeVar281 + float3( 0.0, 1.0, 1.0 ) ), float3( 48.0 ) ) );
	nodeVar308 = ( ( nodeConst80.x * 1664525u ) + 1013904223u );
	nodeVar309 = ( ( nodeConst80.y * 1664525u ) + 1013904223u );
	nodeVar310 = ( ( nodeConst80.z * 1664525u ) + 1013904223u );
	nodeVar308 = ( nodeVar308 + ( nodeVar309 * nodeVar310 ) );
	nodeVar309 = ( nodeVar309 + ( nodeVar310 * nodeVar308 ) );
	nodeVar310 = ( nodeVar310 + ( nodeVar308 * nodeVar309 ) );
	nodeVar308 = ( nodeVar308 ^ ( nodeVar308 >> 16u ) );
	nodeVar309 = ( nodeVar309 ^ ( nodeVar309 >> 16u ) );
	nodeVar310 = ( nodeVar310 ^ ( nodeVar310 >> 16u ) );
	nodeVar308 = ( nodeVar308 + ( nodeVar309 * nodeVar310 ) );
	nodeVar309 = ( nodeVar309 + ( nodeVar310 * nodeVar308 ) );
	nodeVar310 = ( nodeVar310 + ( nodeVar308 * nodeVar309 ) );
	nodeVar311 = ( ( nodeVar308 >> 24u ) & 15u );
	let nodeConst81 = uint3( tsl_mod_vec3( ( nodeVar281 + float3( 1.0, 1.0, 1.0 ) ), float3( 48.0 ) ) );
	nodeVar312 = ( ( nodeConst81.x * 1664525u ) + 1013904223u );
	nodeVar313 = ( ( nodeConst81.y * 1664525u ) + 1013904223u );
	nodeVar314 = ( ( nodeConst81.z * 1664525u ) + 1013904223u );
	nodeVar312 = ( nodeVar312 + ( nodeVar313 * nodeVar314 ) );
	nodeVar313 = ( nodeVar313 + ( nodeVar314 * nodeVar312 ) );
	nodeVar314 = ( nodeVar314 + ( nodeVar312 * nodeVar313 ) );
	nodeVar312 = ( nodeVar312 ^ ( nodeVar312 >> 16u ) );
	nodeVar313 = ( nodeVar313 ^ ( nodeVar313 >> 16u ) );
	nodeVar314 = ( nodeVar314 ^ ( nodeVar314 >> 16u ) );
	nodeVar312 = ( nodeVar312 + ( nodeVar313 * nodeVar314 ) );
	nodeVar313 = ( nodeVar313 + ( nodeVar314 * nodeVar312 ) );
	nodeVar314 = ( nodeVar314 + ( nodeVar312 * nodeVar313 ) );
	nodeVar315 = ( ( nodeVar312 >> 24u ) & 15u );
	let nodeConst82 = ( float3( nodeVar0, 13.87 ) * float3( 96.0 ) );
	nodeVar316 = floor( nodeConst82 );
	nodeVar317 = frac( nodeConst82 );
	nodeVar318 = ( ( ( nodeVar317 * nodeVar317 ) * nodeVar317 ) * ( ( nodeVar317 * ( ( nodeVar317 * float3( 6.0 ) ) - float3( 15.0 ) ) ) + float3( 10.0 ) ) );
	let nodeConst83 = uint3( tsl_mod_vec3( ( nodeVar316 + float3( 0.0, 0.0, 0.0 ) ), float3( 96.0 ) ) );
	nodeVar319 = ( ( nodeConst83.x * 1664525u ) + 1013904223u );
	nodeVar320 = ( ( nodeConst83.y * 1664525u ) + 1013904223u );
	nodeVar321 = ( ( nodeConst83.z * 1664525u ) + 1013904223u );
	nodeVar319 = ( nodeVar319 + ( nodeVar320 * nodeVar321 ) );
	nodeVar320 = ( nodeVar320 + ( nodeVar321 * nodeVar319 ) );
	nodeVar321 = ( nodeVar321 + ( nodeVar319 * nodeVar320 ) );
	nodeVar319 = ( nodeVar319 ^ ( nodeVar319 >> 16u ) );
	nodeVar320 = ( nodeVar320 ^ ( nodeVar320 >> 16u ) );
	nodeVar321 = ( nodeVar321 ^ ( nodeVar321 >> 16u ) );
	nodeVar319 = ( nodeVar319 + ( nodeVar320 * nodeVar321 ) );
	nodeVar320 = ( nodeVar320 + ( nodeVar321 * nodeVar319 ) );
	nodeVar321 = ( nodeVar321 + ( nodeVar319 * nodeVar320 ) );
	nodeVar322 = ( ( nodeVar319 >> 24u ) & 15u );
	let nodeConst84 = uint3( tsl_mod_vec3( ( nodeVar316 + float3( 1.0, 0.0, 0.0 ) ), float3( 96.0 ) ) );
	nodeVar323 = ( ( nodeConst84.x * 1664525u ) + 1013904223u );
	nodeVar324 = ( ( nodeConst84.y * 1664525u ) + 1013904223u );
	nodeVar325 = ( ( nodeConst84.z * 1664525u ) + 1013904223u );
	nodeVar323 = ( nodeVar323 + ( nodeVar324 * nodeVar325 ) );
	nodeVar324 = ( nodeVar324 + ( nodeVar325 * nodeVar323 ) );
	nodeVar325 = ( nodeVar325 + ( nodeVar323 * nodeVar324 ) );
	nodeVar323 = ( nodeVar323 ^ ( nodeVar323 >> 16u ) );
	nodeVar324 = ( nodeVar324 ^ ( nodeVar324 >> 16u ) );
	nodeVar325 = ( nodeVar325 ^ ( nodeVar325 >> 16u ) );
	nodeVar323 = ( nodeVar323 + ( nodeVar324 * nodeVar325 ) );
	nodeVar324 = ( nodeVar324 + ( nodeVar325 * nodeVar323 ) );
	nodeVar325 = ( nodeVar325 + ( nodeVar323 * nodeVar324 ) );
	nodeVar326 = ( ( nodeVar323 >> 24u ) & 15u );
	let nodeConst85 = uint3( tsl_mod_vec3( ( nodeVar316 + float3( 0.0, 1.0, 0.0 ) ), float3( 96.0 ) ) );
	nodeVar327 = ( ( nodeConst85.x * 1664525u ) + 1013904223u );
	nodeVar328 = ( ( nodeConst85.y * 1664525u ) + 1013904223u );
	nodeVar329 = ( ( nodeConst85.z * 1664525u ) + 1013904223u );
	nodeVar327 = ( nodeVar327 + ( nodeVar328 * nodeVar329 ) );
	nodeVar328 = ( nodeVar328 + ( nodeVar329 * nodeVar327 ) );
	nodeVar329 = ( nodeVar329 + ( nodeVar327 * nodeVar328 ) );
	nodeVar327 = ( nodeVar327 ^ ( nodeVar327 >> 16u ) );
	nodeVar328 = ( nodeVar328 ^ ( nodeVar328 >> 16u ) );
	nodeVar329 = ( nodeVar329 ^ ( nodeVar329 >> 16u ) );
	nodeVar327 = ( nodeVar327 + ( nodeVar328 * nodeVar329 ) );
	nodeVar328 = ( nodeVar328 + ( nodeVar329 * nodeVar327 ) );
	nodeVar329 = ( nodeVar329 + ( nodeVar327 * nodeVar328 ) );
	nodeVar330 = ( ( nodeVar327 >> 24u ) & 15u );
	let nodeConst86 = uint3( tsl_mod_vec3( ( nodeVar316 + float3( 1.0, 1.0, 0.0 ) ), float3( 96.0 ) ) );
	nodeVar331 = ( ( nodeConst86.x * 1664525u ) + 1013904223u );
	nodeVar332 = ( ( nodeConst86.y * 1664525u ) + 1013904223u );
	nodeVar333 = ( ( nodeConst86.z * 1664525u ) + 1013904223u );
	nodeVar331 = ( nodeVar331 + ( nodeVar332 * nodeVar333 ) );
	nodeVar332 = ( nodeVar332 + ( nodeVar333 * nodeVar331 ) );
	nodeVar333 = ( nodeVar333 + ( nodeVar331 * nodeVar332 ) );
	nodeVar331 = ( nodeVar331 ^ ( nodeVar331 >> 16u ) );
	nodeVar332 = ( nodeVar332 ^ ( nodeVar332 >> 16u ) );
	nodeVar333 = ( nodeVar333 ^ ( nodeVar333 >> 16u ) );
	nodeVar331 = ( nodeVar331 + ( nodeVar332 * nodeVar333 ) );
	nodeVar332 = ( nodeVar332 + ( nodeVar333 * nodeVar331 ) );
	nodeVar333 = ( nodeVar333 + ( nodeVar331 * nodeVar332 ) );
	nodeVar334 = ( ( nodeVar331 >> 24u ) & 15u );
	let nodeConst87 = uint3( tsl_mod_vec3( ( nodeVar316 + float3( 0.0, 0.0, 1.0 ) ), float3( 96.0 ) ) );
	nodeVar335 = ( ( nodeConst87.x * 1664525u ) + 1013904223u );
	nodeVar336 = ( ( nodeConst87.y * 1664525u ) + 1013904223u );
	nodeVar337 = ( ( nodeConst87.z * 1664525u ) + 1013904223u );
	nodeVar335 = ( nodeVar335 + ( nodeVar336 * nodeVar337 ) );
	nodeVar336 = ( nodeVar336 + ( nodeVar337 * nodeVar335 ) );
	nodeVar337 = ( nodeVar337 + ( nodeVar335 * nodeVar336 ) );
	nodeVar335 = ( nodeVar335 ^ ( nodeVar335 >> 16u ) );
	nodeVar336 = ( nodeVar336 ^ ( nodeVar336 >> 16u ) );
	nodeVar337 = ( nodeVar337 ^ ( nodeVar337 >> 16u ) );
	nodeVar335 = ( nodeVar335 + ( nodeVar336 * nodeVar337 ) );
	nodeVar336 = ( nodeVar336 + ( nodeVar337 * nodeVar335 ) );
	nodeVar337 = ( nodeVar337 + ( nodeVar335 * nodeVar336 ) );
	nodeVar338 = ( ( nodeVar335 >> 24u ) & 15u );
	let nodeConst88 = uint3( tsl_mod_vec3( ( nodeVar316 + float3( 1.0, 0.0, 1.0 ) ), float3( 96.0 ) ) );
	nodeVar339 = ( ( nodeConst88.x * 1664525u ) + 1013904223u );
	nodeVar340 = ( ( nodeConst88.y * 1664525u ) + 1013904223u );
	nodeVar341 = ( ( nodeConst88.z * 1664525u ) + 1013904223u );
	nodeVar339 = ( nodeVar339 + ( nodeVar340 * nodeVar341 ) );
	nodeVar340 = ( nodeVar340 + ( nodeVar341 * nodeVar339 ) );
	nodeVar341 = ( nodeVar341 + ( nodeVar339 * nodeVar340 ) );
	nodeVar339 = ( nodeVar339 ^ ( nodeVar339 >> 16u ) );
	nodeVar340 = ( nodeVar340 ^ ( nodeVar340 >> 16u ) );
	nodeVar341 = ( nodeVar341 ^ ( nodeVar341 >> 16u ) );
	nodeVar339 = ( nodeVar339 + ( nodeVar340 * nodeVar341 ) );
	nodeVar340 = ( nodeVar340 + ( nodeVar341 * nodeVar339 ) );
	nodeVar341 = ( nodeVar341 + ( nodeVar339 * nodeVar340 ) );
	nodeVar342 = ( ( nodeVar339 >> 24u ) & 15u );
	let nodeConst89 = uint3( tsl_mod_vec3( ( nodeVar316 + float3( 0.0, 1.0, 1.0 ) ), float3( 96.0 ) ) );
	nodeVar343 = ( ( nodeConst89.x * 1664525u ) + 1013904223u );
	nodeVar344 = ( ( nodeConst89.y * 1664525u ) + 1013904223u );
	nodeVar345 = ( ( nodeConst89.z * 1664525u ) + 1013904223u );
	nodeVar343 = ( nodeVar343 + ( nodeVar344 * nodeVar345 ) );
	nodeVar344 = ( nodeVar344 + ( nodeVar345 * nodeVar343 ) );
	nodeVar345 = ( nodeVar345 + ( nodeVar343 * nodeVar344 ) );
	nodeVar343 = ( nodeVar343 ^ ( nodeVar343 >> 16u ) );
	nodeVar344 = ( nodeVar344 ^ ( nodeVar344 >> 16u ) );
	nodeVar345 = ( nodeVar345 ^ ( nodeVar345 >> 16u ) );
	nodeVar343 = ( nodeVar343 + ( nodeVar344 * nodeVar345 ) );
	nodeVar344 = ( nodeVar344 + ( nodeVar345 * nodeVar343 ) );
	nodeVar345 = ( nodeVar345 + ( nodeVar343 * nodeVar344 ) );
	nodeVar346 = ( ( nodeVar343 >> 24u ) & 15u );
	let nodeConst90 = uint3( tsl_mod_vec3( ( nodeVar316 + float3( 1.0, 1.0, 1.0 ) ), float3( 96.0 ) ) );
	nodeVar347 = ( ( nodeConst90.x * 1664525u ) + 1013904223u );
	nodeVar348 = ( ( nodeConst90.y * 1664525u ) + 1013904223u );
	nodeVar349 = ( ( nodeConst90.z * 1664525u ) + 1013904223u );
	nodeVar347 = ( nodeVar347 + ( nodeVar348 * nodeVar349 ) );
	nodeVar348 = ( nodeVar348 + ( nodeVar349 * nodeVar347 ) );
	nodeVar349 = ( nodeVar349 + ( nodeVar347 * nodeVar348 ) );
	nodeVar347 = ( nodeVar347 ^ ( nodeVar347 >> 16u ) );
	nodeVar348 = ( nodeVar348 ^ ( nodeVar348 >> 16u ) );
	nodeVar349 = ( nodeVar349 ^ ( nodeVar349 >> 16u ) );
	nodeVar347 = ( nodeVar347 + ( nodeVar348 * nodeVar349 ) );
	nodeVar348 = ( nodeVar348 + ( nodeVar349 * nodeVar347 ) );
	nodeVar349 = ( nodeVar349 + ( nodeVar347 * nodeVar348 ) );
	nodeVar350 = ( ( nodeVar347 >> 24u ) & 15u );
	let nodeConst91 = ( float3( nodeVar0, 13.87 ) * float3( 192.0 ) );
	nodeVar351 = floor( nodeConst91 );
	nodeVar352 = frac( nodeConst91 );
	nodeVar353 = ( ( ( nodeVar352 * nodeVar352 ) * nodeVar352 ) * ( ( nodeVar352 * ( ( nodeVar352 * float3( 6.0 ) ) - float3( 15.0 ) ) ) + float3( 10.0 ) ) );
	let nodeConst92 = uint3( tsl_mod_vec3( ( nodeVar351 + float3( 0.0, 0.0, 0.0 ) ), float3( 192.0 ) ) );
	nodeVar354 = ( ( nodeConst92.x * 1664525u ) + 1013904223u );
	nodeVar355 = ( ( nodeConst92.y * 1664525u ) + 1013904223u );
	nodeVar356 = ( ( nodeConst92.z * 1664525u ) + 1013904223u );
	nodeVar354 = ( nodeVar354 + ( nodeVar355 * nodeVar356 ) );
	nodeVar355 = ( nodeVar355 + ( nodeVar356 * nodeVar354 ) );
	nodeVar356 = ( nodeVar356 + ( nodeVar354 * nodeVar355 ) );
	nodeVar354 = ( nodeVar354 ^ ( nodeVar354 >> 16u ) );
	nodeVar355 = ( nodeVar355 ^ ( nodeVar355 >> 16u ) );
	nodeVar356 = ( nodeVar356 ^ ( nodeVar356 >> 16u ) );
	nodeVar354 = ( nodeVar354 + ( nodeVar355 * nodeVar356 ) );
	nodeVar355 = ( nodeVar355 + ( nodeVar356 * nodeVar354 ) );
	nodeVar356 = ( nodeVar356 + ( nodeVar354 * nodeVar355 ) );
	nodeVar357 = ( ( nodeVar354 >> 24u ) & 15u );
	let nodeConst93 = uint3( tsl_mod_vec3( ( nodeVar351 + float3( 1.0, 0.0, 0.0 ) ), float3( 192.0 ) ) );
	nodeVar358 = ( ( nodeConst93.x * 1664525u ) + 1013904223u );
	nodeVar359 = ( ( nodeConst93.y * 1664525u ) + 1013904223u );
	nodeVar360 = ( ( nodeConst93.z * 1664525u ) + 1013904223u );
	nodeVar358 = ( nodeVar358 + ( nodeVar359 * nodeVar360 ) );
	nodeVar359 = ( nodeVar359 + ( nodeVar360 * nodeVar358 ) );
	nodeVar360 = ( nodeVar360 + ( nodeVar358 * nodeVar359 ) );
	nodeVar358 = ( nodeVar358 ^ ( nodeVar358 >> 16u ) );
	nodeVar359 = ( nodeVar359 ^ ( nodeVar359 >> 16u ) );
	nodeVar360 = ( nodeVar360 ^ ( nodeVar360 >> 16u ) );
	nodeVar358 = ( nodeVar358 + ( nodeVar359 * nodeVar360 ) );
	nodeVar359 = ( nodeVar359 + ( nodeVar360 * nodeVar358 ) );
	nodeVar360 = ( nodeVar360 + ( nodeVar358 * nodeVar359 ) );
	nodeVar361 = ( ( nodeVar358 >> 24u ) & 15u );
	let nodeConst94 = uint3( tsl_mod_vec3( ( nodeVar351 + float3( 0.0, 1.0, 0.0 ) ), float3( 192.0 ) ) );
	nodeVar362 = ( ( nodeConst94.x * 1664525u ) + 1013904223u );
	nodeVar363 = ( ( nodeConst94.y * 1664525u ) + 1013904223u );
	nodeVar364 = ( ( nodeConst94.z * 1664525u ) + 1013904223u );
	nodeVar362 = ( nodeVar362 + ( nodeVar363 * nodeVar364 ) );
	nodeVar363 = ( nodeVar363 + ( nodeVar364 * nodeVar362 ) );
	nodeVar364 = ( nodeVar364 + ( nodeVar362 * nodeVar363 ) );
	nodeVar362 = ( nodeVar362 ^ ( nodeVar362 >> 16u ) );
	nodeVar363 = ( nodeVar363 ^ ( nodeVar363 >> 16u ) );
	nodeVar364 = ( nodeVar364 ^ ( nodeVar364 >> 16u ) );
	nodeVar362 = ( nodeVar362 + ( nodeVar363 * nodeVar364 ) );
	nodeVar363 = ( nodeVar363 + ( nodeVar364 * nodeVar362 ) );
	nodeVar364 = ( nodeVar364 + ( nodeVar362 * nodeVar363 ) );
	nodeVar365 = ( ( nodeVar362 >> 24u ) & 15u );
	let nodeConst95 = uint3( tsl_mod_vec3( ( nodeVar351 + float3( 1.0, 1.0, 0.0 ) ), float3( 192.0 ) ) );
	nodeVar366 = ( ( nodeConst95.x * 1664525u ) + 1013904223u );
	nodeVar367 = ( ( nodeConst95.y * 1664525u ) + 1013904223u );
	nodeVar368 = ( ( nodeConst95.z * 1664525u ) + 1013904223u );
	nodeVar366 = ( nodeVar366 + ( nodeVar367 * nodeVar368 ) );
	nodeVar367 = ( nodeVar367 + ( nodeVar368 * nodeVar366 ) );
	nodeVar368 = ( nodeVar368 + ( nodeVar366 * nodeVar367 ) );
	nodeVar366 = ( nodeVar366 ^ ( nodeVar366 >> 16u ) );
	nodeVar367 = ( nodeVar367 ^ ( nodeVar367 >> 16u ) );
	nodeVar368 = ( nodeVar368 ^ ( nodeVar368 >> 16u ) );
	nodeVar366 = ( nodeVar366 + ( nodeVar367 * nodeVar368 ) );
	nodeVar367 = ( nodeVar367 + ( nodeVar368 * nodeVar366 ) );
	nodeVar368 = ( nodeVar368 + ( nodeVar366 * nodeVar367 ) );
	nodeVar369 = ( ( nodeVar366 >> 24u ) & 15u );
	let nodeConst96 = uint3( tsl_mod_vec3( ( nodeVar351 + float3( 0.0, 0.0, 1.0 ) ), float3( 192.0 ) ) );
	nodeVar370 = ( ( nodeConst96.x * 1664525u ) + 1013904223u );
	nodeVar371 = ( ( nodeConst96.y * 1664525u ) + 1013904223u );
	nodeVar372 = ( ( nodeConst96.z * 1664525u ) + 1013904223u );
	nodeVar370 = ( nodeVar370 + ( nodeVar371 * nodeVar372 ) );
	nodeVar371 = ( nodeVar371 + ( nodeVar372 * nodeVar370 ) );
	nodeVar372 = ( nodeVar372 + ( nodeVar370 * nodeVar371 ) );
	nodeVar370 = ( nodeVar370 ^ ( nodeVar370 >> 16u ) );
	nodeVar371 = ( nodeVar371 ^ ( nodeVar371 >> 16u ) );
	nodeVar372 = ( nodeVar372 ^ ( nodeVar372 >> 16u ) );
	nodeVar370 = ( nodeVar370 + ( nodeVar371 * nodeVar372 ) );
	nodeVar371 = ( nodeVar371 + ( nodeVar372 * nodeVar370 ) );
	nodeVar372 = ( nodeVar372 + ( nodeVar370 * nodeVar371 ) );
	nodeVar373 = ( ( nodeVar370 >> 24u ) & 15u );
	let nodeConst97 = uint3( tsl_mod_vec3( ( nodeVar351 + float3( 1.0, 0.0, 1.0 ) ), float3( 192.0 ) ) );
	nodeVar374 = ( ( nodeConst97.x * 1664525u ) + 1013904223u );
	nodeVar375 = ( ( nodeConst97.y * 1664525u ) + 1013904223u );
	nodeVar376 = ( ( nodeConst97.z * 1664525u ) + 1013904223u );
	nodeVar374 = ( nodeVar374 + ( nodeVar375 * nodeVar376 ) );
	nodeVar375 = ( nodeVar375 + ( nodeVar376 * nodeVar374 ) );
	nodeVar376 = ( nodeVar376 + ( nodeVar374 * nodeVar375 ) );
	nodeVar374 = ( nodeVar374 ^ ( nodeVar374 >> 16u ) );
	nodeVar375 = ( nodeVar375 ^ ( nodeVar375 >> 16u ) );
	nodeVar376 = ( nodeVar376 ^ ( nodeVar376 >> 16u ) );
	nodeVar374 = ( nodeVar374 + ( nodeVar375 * nodeVar376 ) );
	nodeVar375 = ( nodeVar375 + ( nodeVar376 * nodeVar374 ) );
	nodeVar376 = ( nodeVar376 + ( nodeVar374 * nodeVar375 ) );
	nodeVar377 = ( ( nodeVar374 >> 24u ) & 15u );
	let nodeConst98 = uint3( tsl_mod_vec3( ( nodeVar351 + float3( 0.0, 1.0, 1.0 ) ), float3( 192.0 ) ) );
	nodeVar378 = ( ( nodeConst98.x * 1664525u ) + 1013904223u );
	nodeVar379 = ( ( nodeConst98.y * 1664525u ) + 1013904223u );
	nodeVar380 = ( ( nodeConst98.z * 1664525u ) + 1013904223u );
	nodeVar378 = ( nodeVar378 + ( nodeVar379 * nodeVar380 ) );
	nodeVar379 = ( nodeVar379 + ( nodeVar380 * nodeVar378 ) );
	nodeVar380 = ( nodeVar380 + ( nodeVar378 * nodeVar379 ) );
	nodeVar378 = ( nodeVar378 ^ ( nodeVar378 >> 16u ) );
	nodeVar379 = ( nodeVar379 ^ ( nodeVar379 >> 16u ) );
	nodeVar380 = ( nodeVar380 ^ ( nodeVar380 >> 16u ) );
	nodeVar378 = ( nodeVar378 + ( nodeVar379 * nodeVar380 ) );
	nodeVar379 = ( nodeVar379 + ( nodeVar380 * nodeVar378 ) );
	nodeVar380 = ( nodeVar380 + ( nodeVar378 * nodeVar379 ) );
	nodeVar381 = ( ( nodeVar378 >> 24u ) & 15u );
	let nodeConst99 = uint3( tsl_mod_vec3( ( nodeVar351 + float3( 1.0, 1.0, 1.0 ) ), float3( 192.0 ) ) );
	nodeVar382 = ( ( nodeConst99.x * 1664525u ) + 1013904223u );
	nodeVar383 = ( ( nodeConst99.y * 1664525u ) + 1013904223u );
	nodeVar384 = ( ( nodeConst99.z * 1664525u ) + 1013904223u );
	nodeVar382 = ( nodeVar382 + ( nodeVar383 * nodeVar384 ) );
	nodeVar383 = ( nodeVar383 + ( nodeVar384 * nodeVar382 ) );
	nodeVar384 = ( nodeVar384 + ( nodeVar382 * nodeVar383 ) );
	nodeVar382 = ( nodeVar382 ^ ( nodeVar382 >> 16u ) );
	nodeVar383 = ( nodeVar383 ^ ( nodeVar383 >> 16u ) );
	nodeVar384 = ( nodeVar384 ^ ( nodeVar384 >> 16u ) );
	nodeVar382 = ( nodeVar382 + ( nodeVar383 * nodeVar384 ) );
	nodeVar383 = ( nodeVar383 + ( nodeVar384 * nodeVar382 ) );
	nodeVar384 = ( nodeVar384 + ( nodeVar382 * nodeVar383 ) );
	nodeVar385 = ( ( nodeVar382 >> 24u ) & 15u );
	let nodeConst100 = ( float3( nodeVar0, 27.24 ) * float3( 2.0 ) );
	nodeVar386 = floor( nodeConst100 );
	nodeVar387 = frac( nodeConst100 );
	nodeVar388 = ( ( ( nodeVar387 * nodeVar387 ) * nodeVar387 ) * ( ( nodeVar387 * ( ( nodeVar387 * float3( 6.0 ) ) - float3( 15.0 ) ) ) + float3( 10.0 ) ) );
	let nodeConst101 = uint3( tsl_mod_vec3( ( nodeVar386 + float3( 0.0, 0.0, 0.0 ) ), float3( 2.0 ) ) );
	nodeVar389 = ( ( nodeConst101.x * 1664525u ) + 1013904223u );
	nodeVar390 = ( ( nodeConst101.y * 1664525u ) + 1013904223u );
	nodeVar391 = ( ( nodeConst101.z * 1664525u ) + 1013904223u );
	nodeVar389 = ( nodeVar389 + ( nodeVar390 * nodeVar391 ) );
	nodeVar390 = ( nodeVar390 + ( nodeVar391 * nodeVar389 ) );
	nodeVar391 = ( nodeVar391 + ( nodeVar389 * nodeVar390 ) );
	nodeVar389 = ( nodeVar389 ^ ( nodeVar389 >> 16u ) );
	nodeVar390 = ( nodeVar390 ^ ( nodeVar390 >> 16u ) );
	nodeVar391 = ( nodeVar391 ^ ( nodeVar391 >> 16u ) );
	nodeVar389 = ( nodeVar389 + ( nodeVar390 * nodeVar391 ) );
	nodeVar390 = ( nodeVar390 + ( nodeVar391 * nodeVar389 ) );
	nodeVar391 = ( nodeVar391 + ( nodeVar389 * nodeVar390 ) );
	nodeVar392 = ( ( nodeVar389 >> 24u ) & 15u );
	let nodeConst102 = uint3( tsl_mod_vec3( ( nodeVar386 + float3( 1.0, 0.0, 0.0 ) ), float3( 2.0 ) ) );
	nodeVar393 = ( ( nodeConst102.x * 1664525u ) + 1013904223u );
	nodeVar394 = ( ( nodeConst102.y * 1664525u ) + 1013904223u );
	nodeVar395 = ( ( nodeConst102.z * 1664525u ) + 1013904223u );
	nodeVar393 = ( nodeVar393 + ( nodeVar394 * nodeVar395 ) );
	nodeVar394 = ( nodeVar394 + ( nodeVar395 * nodeVar393 ) );
	nodeVar395 = ( nodeVar395 + ( nodeVar393 * nodeVar394 ) );
	nodeVar393 = ( nodeVar393 ^ ( nodeVar393 >> 16u ) );
	nodeVar394 = ( nodeVar394 ^ ( nodeVar394 >> 16u ) );
	nodeVar395 = ( nodeVar395 ^ ( nodeVar395 >> 16u ) );
	nodeVar393 = ( nodeVar393 + ( nodeVar394 * nodeVar395 ) );
	nodeVar394 = ( nodeVar394 + ( nodeVar395 * nodeVar393 ) );
	nodeVar395 = ( nodeVar395 + ( nodeVar393 * nodeVar394 ) );
	nodeVar396 = ( ( nodeVar393 >> 24u ) & 15u );
	let nodeConst103 = uint3( tsl_mod_vec3( ( nodeVar386 + float3( 0.0, 1.0, 0.0 ) ), float3( 2.0 ) ) );
	nodeVar397 = ( ( nodeConst103.x * 1664525u ) + 1013904223u );
	nodeVar398 = ( ( nodeConst103.y * 1664525u ) + 1013904223u );
	nodeVar399 = ( ( nodeConst103.z * 1664525u ) + 1013904223u );
	nodeVar397 = ( nodeVar397 + ( nodeVar398 * nodeVar399 ) );
	nodeVar398 = ( nodeVar398 + ( nodeVar399 * nodeVar397 ) );
	nodeVar399 = ( nodeVar399 + ( nodeVar397 * nodeVar398 ) );
	nodeVar397 = ( nodeVar397 ^ ( nodeVar397 >> 16u ) );
	nodeVar398 = ( nodeVar398 ^ ( nodeVar398 >> 16u ) );
	nodeVar399 = ( nodeVar399 ^ ( nodeVar399 >> 16u ) );
	nodeVar397 = ( nodeVar397 + ( nodeVar398 * nodeVar399 ) );
	nodeVar398 = ( nodeVar398 + ( nodeVar399 * nodeVar397 ) );
	nodeVar399 = ( nodeVar399 + ( nodeVar397 * nodeVar398 ) );
	nodeVar400 = ( ( nodeVar397 >> 24u ) & 15u );
	let nodeConst104 = uint3( tsl_mod_vec3( ( nodeVar386 + float3( 1.0, 1.0, 0.0 ) ), float3( 2.0 ) ) );
	nodeVar401 = ( ( nodeConst104.x * 1664525u ) + 1013904223u );
	nodeVar402 = ( ( nodeConst104.y * 1664525u ) + 1013904223u );
	nodeVar403 = ( ( nodeConst104.z * 1664525u ) + 1013904223u );
	nodeVar401 = ( nodeVar401 + ( nodeVar402 * nodeVar403 ) );
	nodeVar402 = ( nodeVar402 + ( nodeVar403 * nodeVar401 ) );
	nodeVar403 = ( nodeVar403 + ( nodeVar401 * nodeVar402 ) );
	nodeVar401 = ( nodeVar401 ^ ( nodeVar401 >> 16u ) );
	nodeVar402 = ( nodeVar402 ^ ( nodeVar402 >> 16u ) );
	nodeVar403 = ( nodeVar403 ^ ( nodeVar403 >> 16u ) );
	nodeVar401 = ( nodeVar401 + ( nodeVar402 * nodeVar403 ) );
	nodeVar402 = ( nodeVar402 + ( nodeVar403 * nodeVar401 ) );
	nodeVar403 = ( nodeVar403 + ( nodeVar401 * nodeVar402 ) );
	nodeVar404 = ( ( nodeVar401 >> 24u ) & 15u );
	let nodeConst105 = uint3( tsl_mod_vec3( ( nodeVar386 + float3( 0.0, 0.0, 1.0 ) ), float3( 2.0 ) ) );
	nodeVar405 = ( ( nodeConst105.x * 1664525u ) + 1013904223u );
	nodeVar406 = ( ( nodeConst105.y * 1664525u ) + 1013904223u );
	nodeVar407 = ( ( nodeConst105.z * 1664525u ) + 1013904223u );
	nodeVar405 = ( nodeVar405 + ( nodeVar406 * nodeVar407 ) );
	nodeVar406 = ( nodeVar406 + ( nodeVar407 * nodeVar405 ) );
	nodeVar407 = ( nodeVar407 + ( nodeVar405 * nodeVar406 ) );
	nodeVar405 = ( nodeVar405 ^ ( nodeVar405 >> 16u ) );
	nodeVar406 = ( nodeVar406 ^ ( nodeVar406 >> 16u ) );
	nodeVar407 = ( nodeVar407 ^ ( nodeVar407 >> 16u ) );
	nodeVar405 = ( nodeVar405 + ( nodeVar406 * nodeVar407 ) );
	nodeVar406 = ( nodeVar406 + ( nodeVar407 * nodeVar405 ) );
	nodeVar407 = ( nodeVar407 + ( nodeVar405 * nodeVar406 ) );
	nodeVar408 = ( ( nodeVar405 >> 24u ) & 15u );
	let nodeConst106 = uint3( tsl_mod_vec3( ( nodeVar386 + float3( 1.0, 0.0, 1.0 ) ), float3( 2.0 ) ) );
	nodeVar409 = ( ( nodeConst106.x * 1664525u ) + 1013904223u );
	nodeVar410 = ( ( nodeConst106.y * 1664525u ) + 1013904223u );
	nodeVar411 = ( ( nodeConst106.z * 1664525u ) + 1013904223u );
	nodeVar409 = ( nodeVar409 + ( nodeVar410 * nodeVar411 ) );
	nodeVar410 = ( nodeVar410 + ( nodeVar411 * nodeVar409 ) );
	nodeVar411 = ( nodeVar411 + ( nodeVar409 * nodeVar410 ) );
	nodeVar409 = ( nodeVar409 ^ ( nodeVar409 >> 16u ) );
	nodeVar410 = ( nodeVar410 ^ ( nodeVar410 >> 16u ) );
	nodeVar411 = ( nodeVar411 ^ ( nodeVar411 >> 16u ) );
	nodeVar409 = ( nodeVar409 + ( nodeVar410 * nodeVar411 ) );
	nodeVar410 = ( nodeVar410 + ( nodeVar411 * nodeVar409 ) );
	nodeVar411 = ( nodeVar411 + ( nodeVar409 * nodeVar410 ) );
	nodeVar412 = ( ( nodeVar409 >> 24u ) & 15u );
	let nodeConst107 = uint3( tsl_mod_vec3( ( nodeVar386 + float3( 0.0, 1.0, 1.0 ) ), float3( 2.0 ) ) );
	nodeVar413 = ( ( nodeConst107.x * 1664525u ) + 1013904223u );
	nodeVar414 = ( ( nodeConst107.y * 1664525u ) + 1013904223u );
	nodeVar415 = ( ( nodeConst107.z * 1664525u ) + 1013904223u );
	nodeVar413 = ( nodeVar413 + ( nodeVar414 * nodeVar415 ) );
	nodeVar414 = ( nodeVar414 + ( nodeVar415 * nodeVar413 ) );
	nodeVar415 = ( nodeVar415 + ( nodeVar413 * nodeVar414 ) );
	nodeVar413 = ( nodeVar413 ^ ( nodeVar413 >> 16u ) );
	nodeVar414 = ( nodeVar414 ^ ( nodeVar414 >> 16u ) );
	nodeVar415 = ( nodeVar415 ^ ( nodeVar415 >> 16u ) );
	nodeVar413 = ( nodeVar413 + ( nodeVar414 * nodeVar415 ) );
	nodeVar414 = ( nodeVar414 + ( nodeVar415 * nodeVar413 ) );
	nodeVar415 = ( nodeVar415 + ( nodeVar413 * nodeVar414 ) );
	nodeVar416 = ( ( nodeVar413 >> 24u ) & 15u );
	let nodeConst108 = uint3( tsl_mod_vec3( ( nodeVar386 + float3( 1.0, 1.0, 1.0 ) ), float3( 2.0 ) ) );
	nodeVar417 = ( ( nodeConst108.x * 1664525u ) + 1013904223u );
	nodeVar418 = ( ( nodeConst108.y * 1664525u ) + 1013904223u );
	nodeVar419 = ( ( nodeConst108.z * 1664525u ) + 1013904223u );
	nodeVar417 = ( nodeVar417 + ( nodeVar418 * nodeVar419 ) );
	nodeVar418 = ( nodeVar418 + ( nodeVar419 * nodeVar417 ) );
	nodeVar419 = ( nodeVar419 + ( nodeVar417 * nodeVar418 ) );
	nodeVar417 = ( nodeVar417 ^ ( nodeVar417 >> 16u ) );
	nodeVar418 = ( nodeVar418 ^ ( nodeVar418 >> 16u ) );
	nodeVar419 = ( nodeVar419 ^ ( nodeVar419 >> 16u ) );
	nodeVar417 = ( nodeVar417 + ( nodeVar418 * nodeVar419 ) );
	nodeVar418 = ( nodeVar418 + ( nodeVar419 * nodeVar417 ) );
	nodeVar419 = ( nodeVar419 + ( nodeVar417 * nodeVar418 ) );
	nodeVar420 = ( ( nodeVar417 >> 24u ) & 15u );

	if (( ( ( nodeVar7 & 1u ) == 0u ) )) {


		if (( ( nodeVar7 < 8u ) )) {

			let nodeConst109 = ( nodeVar2 - float3( 0.0, 0.0, 0.0 ) );
			nodeVar422 = nodeConst109.x;

		} else {

			let nodeConst109 = ( nodeVar2 - float3( 0.0, 0.0, 0.0 ) );
			nodeVar422 = nodeConst109.y;

		}

		nodeVar421 = nodeVar422;

	} else {


		if (( ( nodeVar7 < 8u ) )) {

			let nodeConst109 = ( nodeVar2 - float3( 0.0, 0.0, 0.0 ) );
			nodeVar423 = nodeConst109.x;

		} else {

			let nodeConst109 = ( nodeVar2 - float3( 0.0, 0.0, 0.0 ) );
			nodeVar423 = nodeConst109.y;

		}

		nodeVar421 = ( - nodeVar423 );

	}


	if (( ( ( nodeVar7 & 2u ) == 0u ) )) {


		if (( ( nodeVar7 < 4u ) )) {

			let nodeConst109 = ( nodeVar2 - float3( 0.0, 0.0, 0.0 ) );
			nodeVar425 = nodeConst109.y;

		} else {


			if (( ( ( nodeVar7 == 12u ) || ( nodeVar7 == 14u ) ) )) {

				let nodeConst109 = ( nodeVar2 - float3( 0.0, 0.0, 0.0 ) );
				nodeVar426 = nodeConst109.x;

			} else {

				let nodeConst109 = ( nodeVar2 - float3( 0.0, 0.0, 0.0 ) );
				nodeVar426 = nodeConst109.z;

			}

			nodeVar425 = nodeVar426;

		}

		nodeVar424 = nodeVar425;

	} else {


		if (( ( nodeVar7 < 4u ) )) {

			let nodeConst109 = ( nodeVar2 - float3( 0.0, 0.0, 0.0 ) );
			nodeVar427 = nodeConst109.y;

		} else {


			if (( ( ( nodeVar7 == 12u ) || ( nodeVar7 == 14u ) ) )) {

				let nodeConst109 = ( nodeVar2 - float3( 0.0, 0.0, 0.0 ) );
				nodeVar428 = nodeConst109.x;

			} else {

				let nodeConst109 = ( nodeVar2 - float3( 0.0, 0.0, 0.0 ) );
				nodeVar428 = nodeConst109.z;

			}

			nodeVar427 = nodeVar428;

		}

		nodeVar424 = ( - nodeVar427 );

	}


	if (( ( ( nodeVar11 & 1u ) == 0u ) )) {


		if (( ( nodeVar11 < 8u ) )) {

			let nodeConst110 = ( nodeVar2 - float3( 1.0, 0.0, 0.0 ) );
			nodeVar430 = nodeConst110.x;

		} else {

			let nodeConst110 = ( nodeVar2 - float3( 1.0, 0.0, 0.0 ) );
			nodeVar430 = nodeConst110.y;

		}

		nodeVar429 = nodeVar430;

	} else {


		if (( ( nodeVar11 < 8u ) )) {

			let nodeConst110 = ( nodeVar2 - float3( 1.0, 0.0, 0.0 ) );
			nodeVar431 = nodeConst110.x;

		} else {

			let nodeConst110 = ( nodeVar2 - float3( 1.0, 0.0, 0.0 ) );
			nodeVar431 = nodeConst110.y;

		}

		nodeVar429 = ( - nodeVar431 );

	}


	if (( ( ( nodeVar11 & 2u ) == 0u ) )) {


		if (( ( nodeVar11 < 4u ) )) {

			let nodeConst110 = ( nodeVar2 - float3( 1.0, 0.0, 0.0 ) );
			nodeVar433 = nodeConst110.y;

		} else {


			if (( ( ( nodeVar11 == 12u ) || ( nodeVar11 == 14u ) ) )) {

				let nodeConst110 = ( nodeVar2 - float3( 1.0, 0.0, 0.0 ) );
				nodeVar434 = nodeConst110.x;

			} else {

				let nodeConst110 = ( nodeVar2 - float3( 1.0, 0.0, 0.0 ) );
				nodeVar434 = nodeConst110.z;

			}

			nodeVar433 = nodeVar434;

		}

		nodeVar432 = nodeVar433;

	} else {


		if (( ( nodeVar11 < 4u ) )) {

			let nodeConst110 = ( nodeVar2 - float3( 1.0, 0.0, 0.0 ) );
			nodeVar435 = nodeConst110.y;

		} else {


			if (( ( ( nodeVar11 == 12u ) || ( nodeVar11 == 14u ) ) )) {

				let nodeConst110 = ( nodeVar2 - float3( 1.0, 0.0, 0.0 ) );
				nodeVar436 = nodeConst110.x;

			} else {

				let nodeConst110 = ( nodeVar2 - float3( 1.0, 0.0, 0.0 ) );
				nodeVar436 = nodeConst110.z;

			}

			nodeVar435 = nodeVar436;

		}

		nodeVar432 = ( - nodeVar435 );

	}


	if (( ( ( nodeVar15 & 1u ) == 0u ) )) {


		if (( ( nodeVar15 < 8u ) )) {

			let nodeConst111 = ( nodeVar2 - float3( 0.0, 1.0, 0.0 ) );
			nodeVar438 = nodeConst111.x;

		} else {

			let nodeConst111 = ( nodeVar2 - float3( 0.0, 1.0, 0.0 ) );
			nodeVar438 = nodeConst111.y;

		}

		nodeVar437 = nodeVar438;

	} else {


		if (( ( nodeVar15 < 8u ) )) {

			let nodeConst111 = ( nodeVar2 - float3( 0.0, 1.0, 0.0 ) );
			nodeVar439 = nodeConst111.x;

		} else {

			let nodeConst111 = ( nodeVar2 - float3( 0.0, 1.0, 0.0 ) );
			nodeVar439 = nodeConst111.y;

		}

		nodeVar437 = ( - nodeVar439 );

	}


	if (( ( ( nodeVar15 & 2u ) == 0u ) )) {


		if (( ( nodeVar15 < 4u ) )) {

			let nodeConst111 = ( nodeVar2 - float3( 0.0, 1.0, 0.0 ) );
			nodeVar441 = nodeConst111.y;

		} else {


			if (( ( ( nodeVar15 == 12u ) || ( nodeVar15 == 14u ) ) )) {

				let nodeConst111 = ( nodeVar2 - float3( 0.0, 1.0, 0.0 ) );
				nodeVar442 = nodeConst111.x;

			} else {

				let nodeConst111 = ( nodeVar2 - float3( 0.0, 1.0, 0.0 ) );
				nodeVar442 = nodeConst111.z;

			}

			nodeVar441 = nodeVar442;

		}

		nodeVar440 = nodeVar441;

	} else {


		if (( ( nodeVar15 < 4u ) )) {

			let nodeConst111 = ( nodeVar2 - float3( 0.0, 1.0, 0.0 ) );
			nodeVar443 = nodeConst111.y;

		} else {


			if (( ( ( nodeVar15 == 12u ) || ( nodeVar15 == 14u ) ) )) {

				let nodeConst111 = ( nodeVar2 - float3( 0.0, 1.0, 0.0 ) );
				nodeVar444 = nodeConst111.x;

			} else {

				let nodeConst111 = ( nodeVar2 - float3( 0.0, 1.0, 0.0 ) );
				nodeVar444 = nodeConst111.z;

			}

			nodeVar443 = nodeVar444;

		}

		nodeVar440 = ( - nodeVar443 );

	}


	if (( ( ( nodeVar19 & 1u ) == 0u ) )) {


		if (( ( nodeVar19 < 8u ) )) {

			let nodeConst112 = ( nodeVar2 - float3( 1.0, 1.0, 0.0 ) );
			nodeVar446 = nodeConst112.x;

		} else {

			let nodeConst112 = ( nodeVar2 - float3( 1.0, 1.0, 0.0 ) );
			nodeVar446 = nodeConst112.y;

		}

		nodeVar445 = nodeVar446;

	} else {


		if (( ( nodeVar19 < 8u ) )) {

			let nodeConst112 = ( nodeVar2 - float3( 1.0, 1.0, 0.0 ) );
			nodeVar447 = nodeConst112.x;

		} else {

			let nodeConst112 = ( nodeVar2 - float3( 1.0, 1.0, 0.0 ) );
			nodeVar447 = nodeConst112.y;

		}

		nodeVar445 = ( - nodeVar447 );

	}


	if (( ( ( nodeVar19 & 2u ) == 0u ) )) {


		if (( ( nodeVar19 < 4u ) )) {

			let nodeConst112 = ( nodeVar2 - float3( 1.0, 1.0, 0.0 ) );
			nodeVar449 = nodeConst112.y;

		} else {


			if (( ( ( nodeVar19 == 12u ) || ( nodeVar19 == 14u ) ) )) {

				let nodeConst112 = ( nodeVar2 - float3( 1.0, 1.0, 0.0 ) );
				nodeVar450 = nodeConst112.x;

			} else {

				let nodeConst112 = ( nodeVar2 - float3( 1.0, 1.0, 0.0 ) );
				nodeVar450 = nodeConst112.z;

			}

			nodeVar449 = nodeVar450;

		}

		nodeVar448 = nodeVar449;

	} else {


		if (( ( nodeVar19 < 4u ) )) {

			let nodeConst112 = ( nodeVar2 - float3( 1.0, 1.0, 0.0 ) );
			nodeVar451 = nodeConst112.y;

		} else {


			if (( ( ( nodeVar19 == 12u ) || ( nodeVar19 == 14u ) ) )) {

				let nodeConst112 = ( nodeVar2 - float3( 1.0, 1.0, 0.0 ) );
				nodeVar452 = nodeConst112.x;

			} else {

				let nodeConst112 = ( nodeVar2 - float3( 1.0, 1.0, 0.0 ) );
				nodeVar452 = nodeConst112.z;

			}

			nodeVar451 = nodeVar452;

		}

		nodeVar448 = ( - nodeVar451 );

	}


	if (( ( ( nodeVar23 & 1u ) == 0u ) )) {


		if (( ( nodeVar23 < 8u ) )) {

			let nodeConst113 = ( nodeVar2 - float3( 0.0, 0.0, 1.0 ) );
			nodeVar454 = nodeConst113.x;

		} else {

			let nodeConst113 = ( nodeVar2 - float3( 0.0, 0.0, 1.0 ) );
			nodeVar454 = nodeConst113.y;

		}

		nodeVar453 = nodeVar454;

	} else {


		if (( ( nodeVar23 < 8u ) )) {

			let nodeConst113 = ( nodeVar2 - float3( 0.0, 0.0, 1.0 ) );
			nodeVar455 = nodeConst113.x;

		} else {

			let nodeConst113 = ( nodeVar2 - float3( 0.0, 0.0, 1.0 ) );
			nodeVar455 = nodeConst113.y;

		}

		nodeVar453 = ( - nodeVar455 );

	}


	if (( ( ( nodeVar23 & 2u ) == 0u ) )) {


		if (( ( nodeVar23 < 4u ) )) {

			let nodeConst113 = ( nodeVar2 - float3( 0.0, 0.0, 1.0 ) );
			nodeVar457 = nodeConst113.y;

		} else {


			if (( ( ( nodeVar23 == 12u ) || ( nodeVar23 == 14u ) ) )) {

				let nodeConst113 = ( nodeVar2 - float3( 0.0, 0.0, 1.0 ) );
				nodeVar458 = nodeConst113.x;

			} else {

				let nodeConst113 = ( nodeVar2 - float3( 0.0, 0.0, 1.0 ) );
				nodeVar458 = nodeConst113.z;

			}

			nodeVar457 = nodeVar458;

		}

		nodeVar456 = nodeVar457;

	} else {


		if (( ( nodeVar23 < 4u ) )) {

			let nodeConst113 = ( nodeVar2 - float3( 0.0, 0.0, 1.0 ) );
			nodeVar459 = nodeConst113.y;

		} else {


			if (( ( ( nodeVar23 == 12u ) || ( nodeVar23 == 14u ) ) )) {

				let nodeConst113 = ( nodeVar2 - float3( 0.0, 0.0, 1.0 ) );
				nodeVar460 = nodeConst113.x;

			} else {

				let nodeConst113 = ( nodeVar2 - float3( 0.0, 0.0, 1.0 ) );
				nodeVar460 = nodeConst113.z;

			}

			nodeVar459 = nodeVar460;

		}

		nodeVar456 = ( - nodeVar459 );

	}


	if (( ( ( nodeVar27 & 1u ) == 0u ) )) {


		if (( ( nodeVar27 < 8u ) )) {

			let nodeConst114 = ( nodeVar2 - float3( 1.0, 0.0, 1.0 ) );
			nodeVar462 = nodeConst114.x;

		} else {

			let nodeConst114 = ( nodeVar2 - float3( 1.0, 0.0, 1.0 ) );
			nodeVar462 = nodeConst114.y;

		}

		nodeVar461 = nodeVar462;

	} else {


		if (( ( nodeVar27 < 8u ) )) {

			let nodeConst114 = ( nodeVar2 - float3( 1.0, 0.0, 1.0 ) );
			nodeVar463 = nodeConst114.x;

		} else {

			let nodeConst114 = ( nodeVar2 - float3( 1.0, 0.0, 1.0 ) );
			nodeVar463 = nodeConst114.y;

		}

		nodeVar461 = ( - nodeVar463 );

	}


	if (( ( ( nodeVar27 & 2u ) == 0u ) )) {


		if (( ( nodeVar27 < 4u ) )) {

			let nodeConst114 = ( nodeVar2 - float3( 1.0, 0.0, 1.0 ) );
			nodeVar465 = nodeConst114.y;

		} else {


			if (( ( ( nodeVar27 == 12u ) || ( nodeVar27 == 14u ) ) )) {

				let nodeConst114 = ( nodeVar2 - float3( 1.0, 0.0, 1.0 ) );
				nodeVar466 = nodeConst114.x;

			} else {

				let nodeConst114 = ( nodeVar2 - float3( 1.0, 0.0, 1.0 ) );
				nodeVar466 = nodeConst114.z;

			}

			nodeVar465 = nodeVar466;

		}

		nodeVar464 = nodeVar465;

	} else {


		if (( ( nodeVar27 < 4u ) )) {

			let nodeConst114 = ( nodeVar2 - float3( 1.0, 0.0, 1.0 ) );
			nodeVar467 = nodeConst114.y;

		} else {


			if (( ( ( nodeVar27 == 12u ) || ( nodeVar27 == 14u ) ) )) {

				let nodeConst114 = ( nodeVar2 - float3( 1.0, 0.0, 1.0 ) );
				nodeVar468 = nodeConst114.x;

			} else {

				let nodeConst114 = ( nodeVar2 - float3( 1.0, 0.0, 1.0 ) );
				nodeVar468 = nodeConst114.z;

			}

			nodeVar467 = nodeVar468;

		}

		nodeVar464 = ( - nodeVar467 );

	}


	if (( ( ( nodeVar31 & 1u ) == 0u ) )) {


		if (( ( nodeVar31 < 8u ) )) {

			let nodeConst115 = ( nodeVar2 - float3( 0.0, 1.0, 1.0 ) );
			nodeVar470 = nodeConst115.x;

		} else {

			let nodeConst115 = ( nodeVar2 - float3( 0.0, 1.0, 1.0 ) );
			nodeVar470 = nodeConst115.y;

		}

		nodeVar469 = nodeVar470;

	} else {


		if (( ( nodeVar31 < 8u ) )) {

			let nodeConst115 = ( nodeVar2 - float3( 0.0, 1.0, 1.0 ) );
			nodeVar471 = nodeConst115.x;

		} else {

			let nodeConst115 = ( nodeVar2 - float3( 0.0, 1.0, 1.0 ) );
			nodeVar471 = nodeConst115.y;

		}

		nodeVar469 = ( - nodeVar471 );

	}


	if (( ( ( nodeVar31 & 2u ) == 0u ) )) {


		if (( ( nodeVar31 < 4u ) )) {

			let nodeConst115 = ( nodeVar2 - float3( 0.0, 1.0, 1.0 ) );
			nodeVar473 = nodeConst115.y;

		} else {


			if (( ( ( nodeVar31 == 12u ) || ( nodeVar31 == 14u ) ) )) {

				let nodeConst115 = ( nodeVar2 - float3( 0.0, 1.0, 1.0 ) );
				nodeVar474 = nodeConst115.x;

			} else {

				let nodeConst115 = ( nodeVar2 - float3( 0.0, 1.0, 1.0 ) );
				nodeVar474 = nodeConst115.z;

			}

			nodeVar473 = nodeVar474;

		}

		nodeVar472 = nodeVar473;

	} else {


		if (( ( nodeVar31 < 4u ) )) {

			let nodeConst115 = ( nodeVar2 - float3( 0.0, 1.0, 1.0 ) );
			nodeVar475 = nodeConst115.y;

		} else {


			if (( ( ( nodeVar31 == 12u ) || ( nodeVar31 == 14u ) ) )) {

				let nodeConst115 = ( nodeVar2 - float3( 0.0, 1.0, 1.0 ) );
				nodeVar476 = nodeConst115.x;

			} else {

				let nodeConst115 = ( nodeVar2 - float3( 0.0, 1.0, 1.0 ) );
				nodeVar476 = nodeConst115.z;

			}

			nodeVar475 = nodeVar476;

		}

		nodeVar472 = ( - nodeVar475 );

	}


	if (( ( ( nodeVar35 & 1u ) == 0u ) )) {


		if (( ( nodeVar35 < 8u ) )) {

			let nodeConst116 = ( nodeVar2 - float3( 1.0, 1.0, 1.0 ) );
			nodeVar478 = nodeConst116.x;

		} else {

			let nodeConst116 = ( nodeVar2 - float3( 1.0, 1.0, 1.0 ) );
			nodeVar478 = nodeConst116.y;

		}

		nodeVar477 = nodeVar478;

	} else {


		if (( ( nodeVar35 < 8u ) )) {

			let nodeConst116 = ( nodeVar2 - float3( 1.0, 1.0, 1.0 ) );
			nodeVar479 = nodeConst116.x;

		} else {

			let nodeConst116 = ( nodeVar2 - float3( 1.0, 1.0, 1.0 ) );
			nodeVar479 = nodeConst116.y;

		}

		nodeVar477 = ( - nodeVar479 );

	}


	if (( ( ( nodeVar35 & 2u ) == 0u ) )) {


		if (( ( nodeVar35 < 4u ) )) {

			let nodeConst116 = ( nodeVar2 - float3( 1.0, 1.0, 1.0 ) );
			nodeVar481 = nodeConst116.y;

		} else {


			if (( ( ( nodeVar35 == 12u ) || ( nodeVar35 == 14u ) ) )) {

				let nodeConst116 = ( nodeVar2 - float3( 1.0, 1.0, 1.0 ) );
				nodeVar482 = nodeConst116.x;

			} else {

				let nodeConst116 = ( nodeVar2 - float3( 1.0, 1.0, 1.0 ) );
				nodeVar482 = nodeConst116.z;

			}

			nodeVar481 = nodeVar482;

		}

		nodeVar480 = nodeVar481;

	} else {


		if (( ( nodeVar35 < 4u ) )) {

			let nodeConst116 = ( nodeVar2 - float3( 1.0, 1.0, 1.0 ) );
			nodeVar483 = nodeConst116.y;

		} else {


			if (( ( ( nodeVar35 == 12u ) || ( nodeVar35 == 14u ) ) )) {

				let nodeConst116 = ( nodeVar2 - float3( 1.0, 1.0, 1.0 ) );
				nodeVar484 = nodeConst116.x;

			} else {

				let nodeConst116 = ( nodeVar2 - float3( 1.0, 1.0, 1.0 ) );
				nodeVar484 = nodeConst116.z;

			}

			nodeVar483 = nodeVar484;

		}

		nodeVar480 = ( - nodeVar483 );

	}


	if (( ( ( nodeVar42 & 1u ) == 0u ) )) {


		if (( ( nodeVar42 < 8u ) )) {

			let nodeConst117 = ( nodeVar37 - float3( 0.0, 0.0, 0.0 ) );
			nodeVar486 = nodeConst117.x;

		} else {

			let nodeConst117 = ( nodeVar37 - float3( 0.0, 0.0, 0.0 ) );
			nodeVar486 = nodeConst117.y;

		}

		nodeVar485 = nodeVar486;

	} else {


		if (( ( nodeVar42 < 8u ) )) {

			let nodeConst117 = ( nodeVar37 - float3( 0.0, 0.0, 0.0 ) );
			nodeVar487 = nodeConst117.x;

		} else {

			let nodeConst117 = ( nodeVar37 - float3( 0.0, 0.0, 0.0 ) );
			nodeVar487 = nodeConst117.y;

		}

		nodeVar485 = ( - nodeVar487 );

	}


	if (( ( ( nodeVar42 & 2u ) == 0u ) )) {


		if (( ( nodeVar42 < 4u ) )) {

			let nodeConst117 = ( nodeVar37 - float3( 0.0, 0.0, 0.0 ) );
			nodeVar489 = nodeConst117.y;

		} else {


			if (( ( ( nodeVar42 == 12u ) || ( nodeVar42 == 14u ) ) )) {

				let nodeConst117 = ( nodeVar37 - float3( 0.0, 0.0, 0.0 ) );
				nodeVar490 = nodeConst117.x;

			} else {

				let nodeConst117 = ( nodeVar37 - float3( 0.0, 0.0, 0.0 ) );
				nodeVar490 = nodeConst117.z;

			}

			nodeVar489 = nodeVar490;

		}

		nodeVar488 = nodeVar489;

	} else {


		if (( ( nodeVar42 < 4u ) )) {

			let nodeConst117 = ( nodeVar37 - float3( 0.0, 0.0, 0.0 ) );
			nodeVar491 = nodeConst117.y;

		} else {


			if (( ( ( nodeVar42 == 12u ) || ( nodeVar42 == 14u ) ) )) {

				let nodeConst117 = ( nodeVar37 - float3( 0.0, 0.0, 0.0 ) );
				nodeVar492 = nodeConst117.x;

			} else {

				let nodeConst117 = ( nodeVar37 - float3( 0.0, 0.0, 0.0 ) );
				nodeVar492 = nodeConst117.z;

			}

			nodeVar491 = nodeVar492;

		}

		nodeVar488 = ( - nodeVar491 );

	}


	if (( ( ( nodeVar46 & 1u ) == 0u ) )) {


		if (( ( nodeVar46 < 8u ) )) {

			let nodeConst118 = ( nodeVar37 - float3( 1.0, 0.0, 0.0 ) );
			nodeVar494 = nodeConst118.x;

		} else {

			let nodeConst118 = ( nodeVar37 - float3( 1.0, 0.0, 0.0 ) );
			nodeVar494 = nodeConst118.y;

		}

		nodeVar493 = nodeVar494;

	} else {


		if (( ( nodeVar46 < 8u ) )) {

			let nodeConst118 = ( nodeVar37 - float3( 1.0, 0.0, 0.0 ) );
			nodeVar495 = nodeConst118.x;

		} else {

			let nodeConst118 = ( nodeVar37 - float3( 1.0, 0.0, 0.0 ) );
			nodeVar495 = nodeConst118.y;

		}

		nodeVar493 = ( - nodeVar495 );

	}


	if (( ( ( nodeVar46 & 2u ) == 0u ) )) {


		if (( ( nodeVar46 < 4u ) )) {

			let nodeConst118 = ( nodeVar37 - float3( 1.0, 0.0, 0.0 ) );
			nodeVar497 = nodeConst118.y;

		} else {


			if (( ( ( nodeVar46 == 12u ) || ( nodeVar46 == 14u ) ) )) {

				let nodeConst118 = ( nodeVar37 - float3( 1.0, 0.0, 0.0 ) );
				nodeVar498 = nodeConst118.x;

			} else {

				let nodeConst118 = ( nodeVar37 - float3( 1.0, 0.0, 0.0 ) );
				nodeVar498 = nodeConst118.z;

			}

			nodeVar497 = nodeVar498;

		}

		nodeVar496 = nodeVar497;

	} else {


		if (( ( nodeVar46 < 4u ) )) {

			let nodeConst118 = ( nodeVar37 - float3( 1.0, 0.0, 0.0 ) );
			nodeVar499 = nodeConst118.y;

		} else {


			if (( ( ( nodeVar46 == 12u ) || ( nodeVar46 == 14u ) ) )) {

				let nodeConst118 = ( nodeVar37 - float3( 1.0, 0.0, 0.0 ) );
				nodeVar500 = nodeConst118.x;

			} else {

				let nodeConst118 = ( nodeVar37 - float3( 1.0, 0.0, 0.0 ) );
				nodeVar500 = nodeConst118.z;

			}

			nodeVar499 = nodeVar500;

		}

		nodeVar496 = ( - nodeVar499 );

	}


	if (( ( ( nodeVar50 & 1u ) == 0u ) )) {


		if (( ( nodeVar50 < 8u ) )) {

			let nodeConst119 = ( nodeVar37 - float3( 0.0, 1.0, 0.0 ) );
			nodeVar502 = nodeConst119.x;

		} else {

			let nodeConst119 = ( nodeVar37 - float3( 0.0, 1.0, 0.0 ) );
			nodeVar502 = nodeConst119.y;

		}

		nodeVar501 = nodeVar502;

	} else {


		if (( ( nodeVar50 < 8u ) )) {

			let nodeConst119 = ( nodeVar37 - float3( 0.0, 1.0, 0.0 ) );
			nodeVar503 = nodeConst119.x;

		} else {

			let nodeConst119 = ( nodeVar37 - float3( 0.0, 1.0, 0.0 ) );
			nodeVar503 = nodeConst119.y;

		}

		nodeVar501 = ( - nodeVar503 );

	}


	if (( ( ( nodeVar50 & 2u ) == 0u ) )) {


		if (( ( nodeVar50 < 4u ) )) {

			let nodeConst119 = ( nodeVar37 - float3( 0.0, 1.0, 0.0 ) );
			nodeVar505 = nodeConst119.y;

		} else {


			if (( ( ( nodeVar50 == 12u ) || ( nodeVar50 == 14u ) ) )) {

				let nodeConst119 = ( nodeVar37 - float3( 0.0, 1.0, 0.0 ) );
				nodeVar506 = nodeConst119.x;

			} else {

				let nodeConst119 = ( nodeVar37 - float3( 0.0, 1.0, 0.0 ) );
				nodeVar506 = nodeConst119.z;

			}

			nodeVar505 = nodeVar506;

		}

		nodeVar504 = nodeVar505;

	} else {


		if (( ( nodeVar50 < 4u ) )) {

			let nodeConst119 = ( nodeVar37 - float3( 0.0, 1.0, 0.0 ) );
			nodeVar507 = nodeConst119.y;

		} else {


			if (( ( ( nodeVar50 == 12u ) || ( nodeVar50 == 14u ) ) )) {

				let nodeConst119 = ( nodeVar37 - float3( 0.0, 1.0, 0.0 ) );
				nodeVar508 = nodeConst119.x;

			} else {

				let nodeConst119 = ( nodeVar37 - float3( 0.0, 1.0, 0.0 ) );
				nodeVar508 = nodeConst119.z;

			}

			nodeVar507 = nodeVar508;

		}

		nodeVar504 = ( - nodeVar507 );

	}


	if (( ( ( nodeVar54 & 1u ) == 0u ) )) {


		if (( ( nodeVar54 < 8u ) )) {

			let nodeConst120 = ( nodeVar37 - float3( 1.0, 1.0, 0.0 ) );
			nodeVar510 = nodeConst120.x;

		} else {

			let nodeConst120 = ( nodeVar37 - float3( 1.0, 1.0, 0.0 ) );
			nodeVar510 = nodeConst120.y;

		}

		nodeVar509 = nodeVar510;

	} else {


		if (( ( nodeVar54 < 8u ) )) {

			let nodeConst120 = ( nodeVar37 - float3( 1.0, 1.0, 0.0 ) );
			nodeVar511 = nodeConst120.x;

		} else {

			let nodeConst120 = ( nodeVar37 - float3( 1.0, 1.0, 0.0 ) );
			nodeVar511 = nodeConst120.y;

		}

		nodeVar509 = ( - nodeVar511 );

	}


	if (( ( ( nodeVar54 & 2u ) == 0u ) )) {


		if (( ( nodeVar54 < 4u ) )) {

			let nodeConst120 = ( nodeVar37 - float3( 1.0, 1.0, 0.0 ) );
			nodeVar513 = nodeConst120.y;

		} else {


			if (( ( ( nodeVar54 == 12u ) || ( nodeVar54 == 14u ) ) )) {

				let nodeConst120 = ( nodeVar37 - float3( 1.0, 1.0, 0.0 ) );
				nodeVar514 = nodeConst120.x;

			} else {

				let nodeConst120 = ( nodeVar37 - float3( 1.0, 1.0, 0.0 ) );
				nodeVar514 = nodeConst120.z;

			}

			nodeVar513 = nodeVar514;

		}

		nodeVar512 = nodeVar513;

	} else {


		if (( ( nodeVar54 < 4u ) )) {

			let nodeConst120 = ( nodeVar37 - float3( 1.0, 1.0, 0.0 ) );
			nodeVar515 = nodeConst120.y;

		} else {


			if (( ( ( nodeVar54 == 12u ) || ( nodeVar54 == 14u ) ) )) {

				let nodeConst120 = ( nodeVar37 - float3( 1.0, 1.0, 0.0 ) );
				nodeVar516 = nodeConst120.x;

			} else {

				let nodeConst120 = ( nodeVar37 - float3( 1.0, 1.0, 0.0 ) );
				nodeVar516 = nodeConst120.z;

			}

			nodeVar515 = nodeVar516;

		}

		nodeVar512 = ( - nodeVar515 );

	}


	if (( ( ( nodeVar58 & 1u ) == 0u ) )) {


		if (( ( nodeVar58 < 8u ) )) {

			let nodeConst121 = ( nodeVar37 - float3( 0.0, 0.0, 1.0 ) );
			nodeVar518 = nodeConst121.x;

		} else {

			let nodeConst121 = ( nodeVar37 - float3( 0.0, 0.0, 1.0 ) );
			nodeVar518 = nodeConst121.y;

		}

		nodeVar517 = nodeVar518;

	} else {


		if (( ( nodeVar58 < 8u ) )) {

			let nodeConst121 = ( nodeVar37 - float3( 0.0, 0.0, 1.0 ) );
			nodeVar519 = nodeConst121.x;

		} else {

			let nodeConst121 = ( nodeVar37 - float3( 0.0, 0.0, 1.0 ) );
			nodeVar519 = nodeConst121.y;

		}

		nodeVar517 = ( - nodeVar519 );

	}


	if (( ( ( nodeVar58 & 2u ) == 0u ) )) {


		if (( ( nodeVar58 < 4u ) )) {

			let nodeConst121 = ( nodeVar37 - float3( 0.0, 0.0, 1.0 ) );
			nodeVar521 = nodeConst121.y;

		} else {


			if (( ( ( nodeVar58 == 12u ) || ( nodeVar58 == 14u ) ) )) {

				let nodeConst121 = ( nodeVar37 - float3( 0.0, 0.0, 1.0 ) );
				nodeVar522 = nodeConst121.x;

			} else {

				let nodeConst121 = ( nodeVar37 - float3( 0.0, 0.0, 1.0 ) );
				nodeVar522 = nodeConst121.z;

			}

			nodeVar521 = nodeVar522;

		}

		nodeVar520 = nodeVar521;

	} else {


		if (( ( nodeVar58 < 4u ) )) {

			let nodeConst121 = ( nodeVar37 - float3( 0.0, 0.0, 1.0 ) );
			nodeVar523 = nodeConst121.y;

		} else {


			if (( ( ( nodeVar58 == 12u ) || ( nodeVar58 == 14u ) ) )) {

				let nodeConst121 = ( nodeVar37 - float3( 0.0, 0.0, 1.0 ) );
				nodeVar524 = nodeConst121.x;

			} else {

				let nodeConst121 = ( nodeVar37 - float3( 0.0, 0.0, 1.0 ) );
				nodeVar524 = nodeConst121.z;

			}

			nodeVar523 = nodeVar524;

		}

		nodeVar520 = ( - nodeVar523 );

	}


	if (( ( ( nodeVar62 & 1u ) == 0u ) )) {


		if (( ( nodeVar62 < 8u ) )) {

			let nodeConst122 = ( nodeVar37 - float3( 1.0, 0.0, 1.0 ) );
			nodeVar526 = nodeConst122.x;

		} else {

			let nodeConst122 = ( nodeVar37 - float3( 1.0, 0.0, 1.0 ) );
			nodeVar526 = nodeConst122.y;

		}

		nodeVar525 = nodeVar526;

	} else {


		if (( ( nodeVar62 < 8u ) )) {

			let nodeConst122 = ( nodeVar37 - float3( 1.0, 0.0, 1.0 ) );
			nodeVar527 = nodeConst122.x;

		} else {

			let nodeConst122 = ( nodeVar37 - float3( 1.0, 0.0, 1.0 ) );
			nodeVar527 = nodeConst122.y;

		}

		nodeVar525 = ( - nodeVar527 );

	}


	if (( ( ( nodeVar62 & 2u ) == 0u ) )) {


		if (( ( nodeVar62 < 4u ) )) {

			let nodeConst122 = ( nodeVar37 - float3( 1.0, 0.0, 1.0 ) );
			nodeVar529 = nodeConst122.y;

		} else {


			if (( ( ( nodeVar62 == 12u ) || ( nodeVar62 == 14u ) ) )) {

				let nodeConst122 = ( nodeVar37 - float3( 1.0, 0.0, 1.0 ) );
				nodeVar530 = nodeConst122.x;

			} else {

				let nodeConst122 = ( nodeVar37 - float3( 1.0, 0.0, 1.0 ) );
				nodeVar530 = nodeConst122.z;

			}

			nodeVar529 = nodeVar530;

		}

		nodeVar528 = nodeVar529;

	} else {


		if (( ( nodeVar62 < 4u ) )) {

			let nodeConst122 = ( nodeVar37 - float3( 1.0, 0.0, 1.0 ) );
			nodeVar531 = nodeConst122.y;

		} else {


			if (( ( ( nodeVar62 == 12u ) || ( nodeVar62 == 14u ) ) )) {

				let nodeConst122 = ( nodeVar37 - float3( 1.0, 0.0, 1.0 ) );
				nodeVar532 = nodeConst122.x;

			} else {

				let nodeConst122 = ( nodeVar37 - float3( 1.0, 0.0, 1.0 ) );
				nodeVar532 = nodeConst122.z;

			}

			nodeVar531 = nodeVar532;

		}

		nodeVar528 = ( - nodeVar531 );

	}


	if (( ( ( nodeVar66 & 1u ) == 0u ) )) {


		if (( ( nodeVar66 < 8u ) )) {

			let nodeConst123 = ( nodeVar37 - float3( 0.0, 1.0, 1.0 ) );
			nodeVar534 = nodeConst123.x;

		} else {

			let nodeConst123 = ( nodeVar37 - float3( 0.0, 1.0, 1.0 ) );
			nodeVar534 = nodeConst123.y;

		}

		nodeVar533 = nodeVar534;

	} else {


		if (( ( nodeVar66 < 8u ) )) {

			let nodeConst123 = ( nodeVar37 - float3( 0.0, 1.0, 1.0 ) );
			nodeVar535 = nodeConst123.x;

		} else {

			let nodeConst123 = ( nodeVar37 - float3( 0.0, 1.0, 1.0 ) );
			nodeVar535 = nodeConst123.y;

		}

		nodeVar533 = ( - nodeVar535 );

	}


	if (( ( ( nodeVar66 & 2u ) == 0u ) )) {


		if (( ( nodeVar66 < 4u ) )) {

			let nodeConst123 = ( nodeVar37 - float3( 0.0, 1.0, 1.0 ) );
			nodeVar537 = nodeConst123.y;

		} else {


			if (( ( ( nodeVar66 == 12u ) || ( nodeVar66 == 14u ) ) )) {

				let nodeConst123 = ( nodeVar37 - float3( 0.0, 1.0, 1.0 ) );
				nodeVar538 = nodeConst123.x;

			} else {

				let nodeConst123 = ( nodeVar37 - float3( 0.0, 1.0, 1.0 ) );
				nodeVar538 = nodeConst123.z;

			}

			nodeVar537 = nodeVar538;

		}

		nodeVar536 = nodeVar537;

	} else {


		if (( ( nodeVar66 < 4u ) )) {

			let nodeConst123 = ( nodeVar37 - float3( 0.0, 1.0, 1.0 ) );
			nodeVar539 = nodeConst123.y;

		} else {


			if (( ( ( nodeVar66 == 12u ) || ( nodeVar66 == 14u ) ) )) {

				let nodeConst123 = ( nodeVar37 - float3( 0.0, 1.0, 1.0 ) );
				nodeVar540 = nodeConst123.x;

			} else {

				let nodeConst123 = ( nodeVar37 - float3( 0.0, 1.0, 1.0 ) );
				nodeVar540 = nodeConst123.z;

			}

			nodeVar539 = nodeVar540;

		}

		nodeVar536 = ( - nodeVar539 );

	}


	if (( ( ( nodeVar70 & 1u ) == 0u ) )) {


		if (( ( nodeVar70 < 8u ) )) {

			let nodeConst124 = ( nodeVar37 - float3( 1.0, 1.0, 1.0 ) );
			nodeVar542 = nodeConst124.x;

		} else {

			let nodeConst124 = ( nodeVar37 - float3( 1.0, 1.0, 1.0 ) );
			nodeVar542 = nodeConst124.y;

		}

		nodeVar541 = nodeVar542;

	} else {


		if (( ( nodeVar70 < 8u ) )) {

			let nodeConst124 = ( nodeVar37 - float3( 1.0, 1.0, 1.0 ) );
			nodeVar543 = nodeConst124.x;

		} else {

			let nodeConst124 = ( nodeVar37 - float3( 1.0, 1.0, 1.0 ) );
			nodeVar543 = nodeConst124.y;

		}

		nodeVar541 = ( - nodeVar543 );

	}


	if (( ( ( nodeVar70 & 2u ) == 0u ) )) {


		if (( ( nodeVar70 < 4u ) )) {

			let nodeConst124 = ( nodeVar37 - float3( 1.0, 1.0, 1.0 ) );
			nodeVar545 = nodeConst124.y;

		} else {


			if (( ( ( nodeVar70 == 12u ) || ( nodeVar70 == 14u ) ) )) {

				let nodeConst124 = ( nodeVar37 - float3( 1.0, 1.0, 1.0 ) );
				nodeVar546 = nodeConst124.x;

			} else {

				let nodeConst124 = ( nodeVar37 - float3( 1.0, 1.0, 1.0 ) );
				nodeVar546 = nodeConst124.z;

			}

			nodeVar545 = nodeVar546;

		}

		nodeVar544 = nodeVar545;

	} else {


		if (( ( nodeVar70 < 4u ) )) {

			let nodeConst124 = ( nodeVar37 - float3( 1.0, 1.0, 1.0 ) );
			nodeVar547 = nodeConst124.y;

		} else {


			if (( ( ( nodeVar70 == 12u ) || ( nodeVar70 == 14u ) ) )) {

				let nodeConst124 = ( nodeVar37 - float3( 1.0, 1.0, 1.0 ) );
				nodeVar548 = nodeConst124.x;

			} else {

				let nodeConst124 = ( nodeVar37 - float3( 1.0, 1.0, 1.0 ) );
				nodeVar548 = nodeConst124.z;

			}

			nodeVar547 = nodeVar548;

		}

		nodeVar544 = ( - nodeVar547 );

	}


	if (( ( ( nodeVar77 & 1u ) == 0u ) )) {


		if (( ( nodeVar77 < 8u ) )) {

			let nodeConst125 = ( nodeVar72 - float3( 0.0, 0.0, 0.0 ) );
			nodeVar550 = nodeConst125.x;

		} else {

			let nodeConst125 = ( nodeVar72 - float3( 0.0, 0.0, 0.0 ) );
			nodeVar550 = nodeConst125.y;

		}

		nodeVar549 = nodeVar550;

	} else {


		if (( ( nodeVar77 < 8u ) )) {

			let nodeConst125 = ( nodeVar72 - float3( 0.0, 0.0, 0.0 ) );
			nodeVar551 = nodeConst125.x;

		} else {

			let nodeConst125 = ( nodeVar72 - float3( 0.0, 0.0, 0.0 ) );
			nodeVar551 = nodeConst125.y;

		}

		nodeVar549 = ( - nodeVar551 );

	}


	if (( ( ( nodeVar77 & 2u ) == 0u ) )) {


		if (( ( nodeVar77 < 4u ) )) {

			let nodeConst125 = ( nodeVar72 - float3( 0.0, 0.0, 0.0 ) );
			nodeVar553 = nodeConst125.y;

		} else {


			if (( ( ( nodeVar77 == 12u ) || ( nodeVar77 == 14u ) ) )) {

				let nodeConst125 = ( nodeVar72 - float3( 0.0, 0.0, 0.0 ) );
				nodeVar554 = nodeConst125.x;

			} else {

				let nodeConst125 = ( nodeVar72 - float3( 0.0, 0.0, 0.0 ) );
				nodeVar554 = nodeConst125.z;

			}

			nodeVar553 = nodeVar554;

		}

		nodeVar552 = nodeVar553;

	} else {


		if (( ( nodeVar77 < 4u ) )) {

			let nodeConst125 = ( nodeVar72 - float3( 0.0, 0.0, 0.0 ) );
			nodeVar555 = nodeConst125.y;

		} else {


			if (( ( ( nodeVar77 == 12u ) || ( nodeVar77 == 14u ) ) )) {

				let nodeConst125 = ( nodeVar72 - float3( 0.0, 0.0, 0.0 ) );
				nodeVar556 = nodeConst125.x;

			} else {

				let nodeConst125 = ( nodeVar72 - float3( 0.0, 0.0, 0.0 ) );
				nodeVar556 = nodeConst125.z;

			}

			nodeVar555 = nodeVar556;

		}

		nodeVar552 = ( - nodeVar555 );

	}


	if (( ( ( nodeVar81 & 1u ) == 0u ) )) {


		if (( ( nodeVar81 < 8u ) )) {

			let nodeConst126 = ( nodeVar72 - float3( 1.0, 0.0, 0.0 ) );
			nodeVar558 = nodeConst126.x;

		} else {

			let nodeConst126 = ( nodeVar72 - float3( 1.0, 0.0, 0.0 ) );
			nodeVar558 = nodeConst126.y;

		}

		nodeVar557 = nodeVar558;

	} else {


		if (( ( nodeVar81 < 8u ) )) {

			let nodeConst126 = ( nodeVar72 - float3( 1.0, 0.0, 0.0 ) );
			nodeVar559 = nodeConst126.x;

		} else {

			let nodeConst126 = ( nodeVar72 - float3( 1.0, 0.0, 0.0 ) );
			nodeVar559 = nodeConst126.y;

		}

		nodeVar557 = ( - nodeVar559 );

	}


	if (( ( ( nodeVar81 & 2u ) == 0u ) )) {


		if (( ( nodeVar81 < 4u ) )) {

			let nodeConst126 = ( nodeVar72 - float3( 1.0, 0.0, 0.0 ) );
			nodeVar561 = nodeConst126.y;

		} else {


			if (( ( ( nodeVar81 == 12u ) || ( nodeVar81 == 14u ) ) )) {

				let nodeConst126 = ( nodeVar72 - float3( 1.0, 0.0, 0.0 ) );
				nodeVar562 = nodeConst126.x;

			} else {

				let nodeConst126 = ( nodeVar72 - float3( 1.0, 0.0, 0.0 ) );
				nodeVar562 = nodeConst126.z;

			}

			nodeVar561 = nodeVar562;

		}

		nodeVar560 = nodeVar561;

	} else {


		if (( ( nodeVar81 < 4u ) )) {

			let nodeConst126 = ( nodeVar72 - float3( 1.0, 0.0, 0.0 ) );
			nodeVar563 = nodeConst126.y;

		} else {


			if (( ( ( nodeVar81 == 12u ) || ( nodeVar81 == 14u ) ) )) {

				let nodeConst126 = ( nodeVar72 - float3( 1.0, 0.0, 0.0 ) );
				nodeVar564 = nodeConst126.x;

			} else {

				let nodeConst126 = ( nodeVar72 - float3( 1.0, 0.0, 0.0 ) );
				nodeVar564 = nodeConst126.z;

			}

			nodeVar563 = nodeVar564;

		}

		nodeVar560 = ( - nodeVar563 );

	}


	if (( ( ( nodeVar85 & 1u ) == 0u ) )) {


		if (( ( nodeVar85 < 8u ) )) {

			let nodeConst127 = ( nodeVar72 - float3( 0.0, 1.0, 0.0 ) );
			nodeVar566 = nodeConst127.x;

		} else {

			let nodeConst127 = ( nodeVar72 - float3( 0.0, 1.0, 0.0 ) );
			nodeVar566 = nodeConst127.y;

		}

		nodeVar565 = nodeVar566;

	} else {


		if (( ( nodeVar85 < 8u ) )) {

			let nodeConst127 = ( nodeVar72 - float3( 0.0, 1.0, 0.0 ) );
			nodeVar567 = nodeConst127.x;

		} else {

			let nodeConst127 = ( nodeVar72 - float3( 0.0, 1.0, 0.0 ) );
			nodeVar567 = nodeConst127.y;

		}

		nodeVar565 = ( - nodeVar567 );

	}


	if (( ( ( nodeVar85 & 2u ) == 0u ) )) {


		if (( ( nodeVar85 < 4u ) )) {

			let nodeConst127 = ( nodeVar72 - float3( 0.0, 1.0, 0.0 ) );
			nodeVar569 = nodeConst127.y;

		} else {


			if (( ( ( nodeVar85 == 12u ) || ( nodeVar85 == 14u ) ) )) {

				let nodeConst127 = ( nodeVar72 - float3( 0.0, 1.0, 0.0 ) );
				nodeVar570 = nodeConst127.x;

			} else {

				let nodeConst127 = ( nodeVar72 - float3( 0.0, 1.0, 0.0 ) );
				nodeVar570 = nodeConst127.z;

			}

			nodeVar569 = nodeVar570;

		}

		nodeVar568 = nodeVar569;

	} else {


		if (( ( nodeVar85 < 4u ) )) {

			let nodeConst127 = ( nodeVar72 - float3( 0.0, 1.0, 0.0 ) );
			nodeVar571 = nodeConst127.y;

		} else {


			if (( ( ( nodeVar85 == 12u ) || ( nodeVar85 == 14u ) ) )) {

				let nodeConst127 = ( nodeVar72 - float3( 0.0, 1.0, 0.0 ) );
				nodeVar572 = nodeConst127.x;

			} else {

				let nodeConst127 = ( nodeVar72 - float3( 0.0, 1.0, 0.0 ) );
				nodeVar572 = nodeConst127.z;

			}

			nodeVar571 = nodeVar572;

		}

		nodeVar568 = ( - nodeVar571 );

	}


	if (( ( ( nodeVar89 & 1u ) == 0u ) )) {


		if (( ( nodeVar89 < 8u ) )) {

			let nodeConst128 = ( nodeVar72 - float3( 1.0, 1.0, 0.0 ) );
			nodeVar574 = nodeConst128.x;

		} else {

			let nodeConst128 = ( nodeVar72 - float3( 1.0, 1.0, 0.0 ) );
			nodeVar574 = nodeConst128.y;

		}

		nodeVar573 = nodeVar574;

	} else {


		if (( ( nodeVar89 < 8u ) )) {

			let nodeConst128 = ( nodeVar72 - float3( 1.0, 1.0, 0.0 ) );
			nodeVar575 = nodeConst128.x;

		} else {

			let nodeConst128 = ( nodeVar72 - float3( 1.0, 1.0, 0.0 ) );
			nodeVar575 = nodeConst128.y;

		}

		nodeVar573 = ( - nodeVar575 );

	}


	if (( ( ( nodeVar89 & 2u ) == 0u ) )) {


		if (( ( nodeVar89 < 4u ) )) {

			let nodeConst128 = ( nodeVar72 - float3( 1.0, 1.0, 0.0 ) );
			nodeVar577 = nodeConst128.y;

		} else {


			if (( ( ( nodeVar89 == 12u ) || ( nodeVar89 == 14u ) ) )) {

				let nodeConst128 = ( nodeVar72 - float3( 1.0, 1.0, 0.0 ) );
				nodeVar578 = nodeConst128.x;

			} else {

				let nodeConst128 = ( nodeVar72 - float3( 1.0, 1.0, 0.0 ) );
				nodeVar578 = nodeConst128.z;

			}

			nodeVar577 = nodeVar578;

		}

		nodeVar576 = nodeVar577;

	} else {


		if (( ( nodeVar89 < 4u ) )) {

			let nodeConst128 = ( nodeVar72 - float3( 1.0, 1.0, 0.0 ) );
			nodeVar579 = nodeConst128.y;

		} else {


			if (( ( ( nodeVar89 == 12u ) || ( nodeVar89 == 14u ) ) )) {

				let nodeConst128 = ( nodeVar72 - float3( 1.0, 1.0, 0.0 ) );
				nodeVar580 = nodeConst128.x;

			} else {

				let nodeConst128 = ( nodeVar72 - float3( 1.0, 1.0, 0.0 ) );
				nodeVar580 = nodeConst128.z;

			}

			nodeVar579 = nodeVar580;

		}

		nodeVar576 = ( - nodeVar579 );

	}


	if (( ( ( nodeVar93 & 1u ) == 0u ) )) {


		if (( ( nodeVar93 < 8u ) )) {

			let nodeConst129 = ( nodeVar72 - float3( 0.0, 0.0, 1.0 ) );
			nodeVar582 = nodeConst129.x;

		} else {

			let nodeConst129 = ( nodeVar72 - float3( 0.0, 0.0, 1.0 ) );
			nodeVar582 = nodeConst129.y;

		}

		nodeVar581 = nodeVar582;

	} else {


		if (( ( nodeVar93 < 8u ) )) {

			let nodeConst129 = ( nodeVar72 - float3( 0.0, 0.0, 1.0 ) );
			nodeVar583 = nodeConst129.x;

		} else {

			let nodeConst129 = ( nodeVar72 - float3( 0.0, 0.0, 1.0 ) );
			nodeVar583 = nodeConst129.y;

		}

		nodeVar581 = ( - nodeVar583 );

	}


	if (( ( ( nodeVar93 & 2u ) == 0u ) )) {


		if (( ( nodeVar93 < 4u ) )) {

			let nodeConst129 = ( nodeVar72 - float3( 0.0, 0.0, 1.0 ) );
			nodeVar585 = nodeConst129.y;

		} else {


			if (( ( ( nodeVar93 == 12u ) || ( nodeVar93 == 14u ) ) )) {

				let nodeConst129 = ( nodeVar72 - float3( 0.0, 0.0, 1.0 ) );
				nodeVar586 = nodeConst129.x;

			} else {

				let nodeConst129 = ( nodeVar72 - float3( 0.0, 0.0, 1.0 ) );
				nodeVar586 = nodeConst129.z;

			}

			nodeVar585 = nodeVar586;

		}

		nodeVar584 = nodeVar585;

	} else {


		if (( ( nodeVar93 < 4u ) )) {

			let nodeConst129 = ( nodeVar72 - float3( 0.0, 0.0, 1.0 ) );
			nodeVar587 = nodeConst129.y;

		} else {


			if (( ( ( nodeVar93 == 12u ) || ( nodeVar93 == 14u ) ) )) {

				let nodeConst129 = ( nodeVar72 - float3( 0.0, 0.0, 1.0 ) );
				nodeVar588 = nodeConst129.x;

			} else {

				let nodeConst129 = ( nodeVar72 - float3( 0.0, 0.0, 1.0 ) );
				nodeVar588 = nodeConst129.z;

			}

			nodeVar587 = nodeVar588;

		}

		nodeVar584 = ( - nodeVar587 );

	}


	if (( ( ( nodeVar97 & 1u ) == 0u ) )) {


		if (( ( nodeVar97 < 8u ) )) {

			let nodeConst130 = ( nodeVar72 - float3( 1.0, 0.0, 1.0 ) );
			nodeVar590 = nodeConst130.x;

		} else {

			let nodeConst130 = ( nodeVar72 - float3( 1.0, 0.0, 1.0 ) );
			nodeVar590 = nodeConst130.y;

		}

		nodeVar589 = nodeVar590;

	} else {


		if (( ( nodeVar97 < 8u ) )) {

			let nodeConst130 = ( nodeVar72 - float3( 1.0, 0.0, 1.0 ) );
			nodeVar591 = nodeConst130.x;

		} else {

			let nodeConst130 = ( nodeVar72 - float3( 1.0, 0.0, 1.0 ) );
			nodeVar591 = nodeConst130.y;

		}

		nodeVar589 = ( - nodeVar591 );

	}


	if (( ( ( nodeVar97 & 2u ) == 0u ) )) {


		if (( ( nodeVar97 < 4u ) )) {

			let nodeConst130 = ( nodeVar72 - float3( 1.0, 0.0, 1.0 ) );
			nodeVar593 = nodeConst130.y;

		} else {


			if (( ( ( nodeVar97 == 12u ) || ( nodeVar97 == 14u ) ) )) {

				let nodeConst130 = ( nodeVar72 - float3( 1.0, 0.0, 1.0 ) );
				nodeVar594 = nodeConst130.x;

			} else {

				let nodeConst130 = ( nodeVar72 - float3( 1.0, 0.0, 1.0 ) );
				nodeVar594 = nodeConst130.z;

			}

			nodeVar593 = nodeVar594;

		}

		nodeVar592 = nodeVar593;

	} else {


		if (( ( nodeVar97 < 4u ) )) {

			let nodeConst130 = ( nodeVar72 - float3( 1.0, 0.0, 1.0 ) );
			nodeVar595 = nodeConst130.y;

		} else {


			if (( ( ( nodeVar97 == 12u ) || ( nodeVar97 == 14u ) ) )) {

				let nodeConst130 = ( nodeVar72 - float3( 1.0, 0.0, 1.0 ) );
				nodeVar596 = nodeConst130.x;

			} else {

				let nodeConst130 = ( nodeVar72 - float3( 1.0, 0.0, 1.0 ) );
				nodeVar596 = nodeConst130.z;

			}

			nodeVar595 = nodeVar596;

		}

		nodeVar592 = ( - nodeVar595 );

	}


	if (( ( ( nodeVar101 & 1u ) == 0u ) )) {


		if (( ( nodeVar101 < 8u ) )) {

			let nodeConst131 = ( nodeVar72 - float3( 0.0, 1.0, 1.0 ) );
			nodeVar598 = nodeConst131.x;

		} else {

			let nodeConst131 = ( nodeVar72 - float3( 0.0, 1.0, 1.0 ) );
			nodeVar598 = nodeConst131.y;

		}

		nodeVar597 = nodeVar598;

	} else {


		if (( ( nodeVar101 < 8u ) )) {

			let nodeConst131 = ( nodeVar72 - float3( 0.0, 1.0, 1.0 ) );
			nodeVar599 = nodeConst131.x;

		} else {

			let nodeConst131 = ( nodeVar72 - float3( 0.0, 1.0, 1.0 ) );
			nodeVar599 = nodeConst131.y;

		}

		nodeVar597 = ( - nodeVar599 );

	}


	if (( ( ( nodeVar101 & 2u ) == 0u ) )) {


		if (( ( nodeVar101 < 4u ) )) {

			let nodeConst131 = ( nodeVar72 - float3( 0.0, 1.0, 1.0 ) );
			nodeVar601 = nodeConst131.y;

		} else {


			if (( ( ( nodeVar101 == 12u ) || ( nodeVar101 == 14u ) ) )) {

				let nodeConst131 = ( nodeVar72 - float3( 0.0, 1.0, 1.0 ) );
				nodeVar602 = nodeConst131.x;

			} else {

				let nodeConst131 = ( nodeVar72 - float3( 0.0, 1.0, 1.0 ) );
				nodeVar602 = nodeConst131.z;

			}

			nodeVar601 = nodeVar602;

		}

		nodeVar600 = nodeVar601;

	} else {


		if (( ( nodeVar101 < 4u ) )) {

			let nodeConst131 = ( nodeVar72 - float3( 0.0, 1.0, 1.0 ) );
			nodeVar603 = nodeConst131.y;

		} else {


			if (( ( ( nodeVar101 == 12u ) || ( nodeVar101 == 14u ) ) )) {

				let nodeConst131 = ( nodeVar72 - float3( 0.0, 1.0, 1.0 ) );
				nodeVar604 = nodeConst131.x;

			} else {

				let nodeConst131 = ( nodeVar72 - float3( 0.0, 1.0, 1.0 ) );
				nodeVar604 = nodeConst131.z;

			}

			nodeVar603 = nodeVar604;

		}

		nodeVar600 = ( - nodeVar603 );

	}


	if (( ( ( nodeVar105 & 1u ) == 0u ) )) {


		if (( ( nodeVar105 < 8u ) )) {

			let nodeConst132 = ( nodeVar72 - float3( 1.0, 1.0, 1.0 ) );
			nodeVar606 = nodeConst132.x;

		} else {

			let nodeConst132 = ( nodeVar72 - float3( 1.0, 1.0, 1.0 ) );
			nodeVar606 = nodeConst132.y;

		}

		nodeVar605 = nodeVar606;

	} else {


		if (( ( nodeVar105 < 8u ) )) {

			let nodeConst132 = ( nodeVar72 - float3( 1.0, 1.0, 1.0 ) );
			nodeVar607 = nodeConst132.x;

		} else {

			let nodeConst132 = ( nodeVar72 - float3( 1.0, 1.0, 1.0 ) );
			nodeVar607 = nodeConst132.y;

		}

		nodeVar605 = ( - nodeVar607 );

	}


	if (( ( ( nodeVar105 & 2u ) == 0u ) )) {


		if (( ( nodeVar105 < 4u ) )) {

			let nodeConst132 = ( nodeVar72 - float3( 1.0, 1.0, 1.0 ) );
			nodeVar609 = nodeConst132.y;

		} else {


			if (( ( ( nodeVar105 == 12u ) || ( nodeVar105 == 14u ) ) )) {

				let nodeConst132 = ( nodeVar72 - float3( 1.0, 1.0, 1.0 ) );
				nodeVar610 = nodeConst132.x;

			} else {

				let nodeConst132 = ( nodeVar72 - float3( 1.0, 1.0, 1.0 ) );
				nodeVar610 = nodeConst132.z;

			}

			nodeVar609 = nodeVar610;

		}

		nodeVar608 = nodeVar609;

	} else {


		if (( ( nodeVar105 < 4u ) )) {

			let nodeConst132 = ( nodeVar72 - float3( 1.0, 1.0, 1.0 ) );
			nodeVar611 = nodeConst132.y;

		} else {


			if (( ( ( nodeVar105 == 12u ) || ( nodeVar105 == 14u ) ) )) {

				let nodeConst132 = ( nodeVar72 - float3( 1.0, 1.0, 1.0 ) );
				nodeVar612 = nodeConst132.x;

			} else {

				let nodeConst132 = ( nodeVar72 - float3( 1.0, 1.0, 1.0 ) );
				nodeVar612 = nodeConst132.z;

			}

			nodeVar611 = nodeVar612;

		}

		nodeVar608 = ( - nodeVar611 );

	}


	if (( ( ( nodeVar112 & 1u ) == 0u ) )) {


		if (( ( nodeVar112 < 8u ) )) {

			let nodeConst133 = ( nodeVar107 - float3( 0.0, 0.0, 0.0 ) );
			nodeVar614 = nodeConst133.x;

		} else {

			let nodeConst133 = ( nodeVar107 - float3( 0.0, 0.0, 0.0 ) );
			nodeVar614 = nodeConst133.y;

		}

		nodeVar613 = nodeVar614;

	} else {


		if (( ( nodeVar112 < 8u ) )) {

			let nodeConst133 = ( nodeVar107 - float3( 0.0, 0.0, 0.0 ) );
			nodeVar615 = nodeConst133.x;

		} else {

			let nodeConst133 = ( nodeVar107 - float3( 0.0, 0.0, 0.0 ) );
			nodeVar615 = nodeConst133.y;

		}

		nodeVar613 = ( - nodeVar615 );

	}


	if (( ( ( nodeVar112 & 2u ) == 0u ) )) {


		if (( ( nodeVar112 < 4u ) )) {

			let nodeConst133 = ( nodeVar107 - float3( 0.0, 0.0, 0.0 ) );
			nodeVar617 = nodeConst133.y;

		} else {


			if (( ( ( nodeVar112 == 12u ) || ( nodeVar112 == 14u ) ) )) {

				let nodeConst133 = ( nodeVar107 - float3( 0.0, 0.0, 0.0 ) );
				nodeVar618 = nodeConst133.x;

			} else {

				let nodeConst133 = ( nodeVar107 - float3( 0.0, 0.0, 0.0 ) );
				nodeVar618 = nodeConst133.z;

			}

			nodeVar617 = nodeVar618;

		}

		nodeVar616 = nodeVar617;

	} else {


		if (( ( nodeVar112 < 4u ) )) {

			let nodeConst133 = ( nodeVar107 - float3( 0.0, 0.0, 0.0 ) );
			nodeVar619 = nodeConst133.y;

		} else {


			if (( ( ( nodeVar112 == 12u ) || ( nodeVar112 == 14u ) ) )) {

				let nodeConst133 = ( nodeVar107 - float3( 0.0, 0.0, 0.0 ) );
				nodeVar620 = nodeConst133.x;

			} else {

				let nodeConst133 = ( nodeVar107 - float3( 0.0, 0.0, 0.0 ) );
				nodeVar620 = nodeConst133.z;

			}

			nodeVar619 = nodeVar620;

		}

		nodeVar616 = ( - nodeVar619 );

	}


	if (( ( ( nodeVar116 & 1u ) == 0u ) )) {


		if (( ( nodeVar116 < 8u ) )) {

			let nodeConst134 = ( nodeVar107 - float3( 1.0, 0.0, 0.0 ) );
			nodeVar622 = nodeConst134.x;

		} else {

			let nodeConst134 = ( nodeVar107 - float3( 1.0, 0.0, 0.0 ) );
			nodeVar622 = nodeConst134.y;

		}

		nodeVar621 = nodeVar622;

	} else {


		if (( ( nodeVar116 < 8u ) )) {

			let nodeConst134 = ( nodeVar107 - float3( 1.0, 0.0, 0.0 ) );
			nodeVar623 = nodeConst134.x;

		} else {

			let nodeConst134 = ( nodeVar107 - float3( 1.0, 0.0, 0.0 ) );
			nodeVar623 = nodeConst134.y;

		}

		nodeVar621 = ( - nodeVar623 );

	}


	if (( ( ( nodeVar116 & 2u ) == 0u ) )) {


		if (( ( nodeVar116 < 4u ) )) {

			let nodeConst134 = ( nodeVar107 - float3( 1.0, 0.0, 0.0 ) );
			nodeVar625 = nodeConst134.y;

		} else {


			if (( ( ( nodeVar116 == 12u ) || ( nodeVar116 == 14u ) ) )) {

				let nodeConst134 = ( nodeVar107 - float3( 1.0, 0.0, 0.0 ) );
				nodeVar626 = nodeConst134.x;

			} else {

				let nodeConst134 = ( nodeVar107 - float3( 1.0, 0.0, 0.0 ) );
				nodeVar626 = nodeConst134.z;

			}

			nodeVar625 = nodeVar626;

		}

		nodeVar624 = nodeVar625;

	} else {


		if (( ( nodeVar116 < 4u ) )) {

			let nodeConst134 = ( nodeVar107 - float3( 1.0, 0.0, 0.0 ) );
			nodeVar627 = nodeConst134.y;

		} else {


			if (( ( ( nodeVar116 == 12u ) || ( nodeVar116 == 14u ) ) )) {

				let nodeConst134 = ( nodeVar107 - float3( 1.0, 0.0, 0.0 ) );
				nodeVar628 = nodeConst134.x;

			} else {

				let nodeConst134 = ( nodeVar107 - float3( 1.0, 0.0, 0.0 ) );
				nodeVar628 = nodeConst134.z;

			}

			nodeVar627 = nodeVar628;

		}

		nodeVar624 = ( - nodeVar627 );

	}


	if (( ( ( nodeVar120 & 1u ) == 0u ) )) {


		if (( ( nodeVar120 < 8u ) )) {

			let nodeConst135 = ( nodeVar107 - float3( 0.0, 1.0, 0.0 ) );
			nodeVar630 = nodeConst135.x;

		} else {

			let nodeConst135 = ( nodeVar107 - float3( 0.0, 1.0, 0.0 ) );
			nodeVar630 = nodeConst135.y;

		}

		nodeVar629 = nodeVar630;

	} else {


		if (( ( nodeVar120 < 8u ) )) {

			let nodeConst135 = ( nodeVar107 - float3( 0.0, 1.0, 0.0 ) );
			nodeVar631 = nodeConst135.x;

		} else {

			let nodeConst135 = ( nodeVar107 - float3( 0.0, 1.0, 0.0 ) );
			nodeVar631 = nodeConst135.y;

		}

		nodeVar629 = ( - nodeVar631 );

	}


	if (( ( ( nodeVar120 & 2u ) == 0u ) )) {


		if (( ( nodeVar120 < 4u ) )) {

			let nodeConst135 = ( nodeVar107 - float3( 0.0, 1.0, 0.0 ) );
			nodeVar633 = nodeConst135.y;

		} else {


			if (( ( ( nodeVar120 == 12u ) || ( nodeVar120 == 14u ) ) )) {

				let nodeConst135 = ( nodeVar107 - float3( 0.0, 1.0, 0.0 ) );
				nodeVar634 = nodeConst135.x;

			} else {

				let nodeConst135 = ( nodeVar107 - float3( 0.0, 1.0, 0.0 ) );
				nodeVar634 = nodeConst135.z;

			}

			nodeVar633 = nodeVar634;

		}

		nodeVar632 = nodeVar633;

	} else {


		if (( ( nodeVar120 < 4u ) )) {

			let nodeConst135 = ( nodeVar107 - float3( 0.0, 1.0, 0.0 ) );
			nodeVar635 = nodeConst135.y;

		} else {


			if (( ( ( nodeVar120 == 12u ) || ( nodeVar120 == 14u ) ) )) {

				let nodeConst135 = ( nodeVar107 - float3( 0.0, 1.0, 0.0 ) );
				nodeVar636 = nodeConst135.x;

			} else {

				let nodeConst135 = ( nodeVar107 - float3( 0.0, 1.0, 0.0 ) );
				nodeVar636 = nodeConst135.z;

			}

			nodeVar635 = nodeVar636;

		}

		nodeVar632 = ( - nodeVar635 );

	}


	if (( ( ( nodeVar124 & 1u ) == 0u ) )) {


		if (( ( nodeVar124 < 8u ) )) {

			let nodeConst136 = ( nodeVar107 - float3( 1.0, 1.0, 0.0 ) );
			nodeVar638 = nodeConst136.x;

		} else {

			let nodeConst136 = ( nodeVar107 - float3( 1.0, 1.0, 0.0 ) );
			nodeVar638 = nodeConst136.y;

		}

		nodeVar637 = nodeVar638;

	} else {


		if (( ( nodeVar124 < 8u ) )) {

			let nodeConst136 = ( nodeVar107 - float3( 1.0, 1.0, 0.0 ) );
			nodeVar639 = nodeConst136.x;

		} else {

			let nodeConst136 = ( nodeVar107 - float3( 1.0, 1.0, 0.0 ) );
			nodeVar639 = nodeConst136.y;

		}

		nodeVar637 = ( - nodeVar639 );

	}


	if (( ( ( nodeVar124 & 2u ) == 0u ) )) {


		if (( ( nodeVar124 < 4u ) )) {

			let nodeConst136 = ( nodeVar107 - float3( 1.0, 1.0, 0.0 ) );
			nodeVar641 = nodeConst136.y;

		} else {


			if (( ( ( nodeVar124 == 12u ) || ( nodeVar124 == 14u ) ) )) {

				let nodeConst136 = ( nodeVar107 - float3( 1.0, 1.0, 0.0 ) );
				nodeVar642 = nodeConst136.x;

			} else {

				let nodeConst136 = ( nodeVar107 - float3( 1.0, 1.0, 0.0 ) );
				nodeVar642 = nodeConst136.z;

			}

			nodeVar641 = nodeVar642;

		}

		nodeVar640 = nodeVar641;

	} else {


		if (( ( nodeVar124 < 4u ) )) {

			let nodeConst136 = ( nodeVar107 - float3( 1.0, 1.0, 0.0 ) );
			nodeVar643 = nodeConst136.y;

		} else {


			if (( ( ( nodeVar124 == 12u ) || ( nodeVar124 == 14u ) ) )) {

				let nodeConst136 = ( nodeVar107 - float3( 1.0, 1.0, 0.0 ) );
				nodeVar644 = nodeConst136.x;

			} else {

				let nodeConst136 = ( nodeVar107 - float3( 1.0, 1.0, 0.0 ) );
				nodeVar644 = nodeConst136.z;

			}

			nodeVar643 = nodeVar644;

		}

		nodeVar640 = ( - nodeVar643 );

	}


	if (( ( ( nodeVar128 & 1u ) == 0u ) )) {


		if (( ( nodeVar128 < 8u ) )) {

			let nodeConst137 = ( nodeVar107 - float3( 0.0, 0.0, 1.0 ) );
			nodeVar646 = nodeConst137.x;

		} else {

			let nodeConst137 = ( nodeVar107 - float3( 0.0, 0.0, 1.0 ) );
			nodeVar646 = nodeConst137.y;

		}

		nodeVar645 = nodeVar646;

	} else {


		if (( ( nodeVar128 < 8u ) )) {

			let nodeConst137 = ( nodeVar107 - float3( 0.0, 0.0, 1.0 ) );
			nodeVar647 = nodeConst137.x;

		} else {

			let nodeConst137 = ( nodeVar107 - float3( 0.0, 0.0, 1.0 ) );
			nodeVar647 = nodeConst137.y;

		}

		nodeVar645 = ( - nodeVar647 );

	}


	if (( ( ( nodeVar128 & 2u ) == 0u ) )) {


		if (( ( nodeVar128 < 4u ) )) {

			let nodeConst137 = ( nodeVar107 - float3( 0.0, 0.0, 1.0 ) );
			nodeVar649 = nodeConst137.y;

		} else {


			if (( ( ( nodeVar128 == 12u ) || ( nodeVar128 == 14u ) ) )) {

				let nodeConst137 = ( nodeVar107 - float3( 0.0, 0.0, 1.0 ) );
				nodeVar650 = nodeConst137.x;

			} else {

				let nodeConst137 = ( nodeVar107 - float3( 0.0, 0.0, 1.0 ) );
				nodeVar650 = nodeConst137.z;

			}

			nodeVar649 = nodeVar650;

		}

		nodeVar648 = nodeVar649;

	} else {


		if (( ( nodeVar128 < 4u ) )) {

			let nodeConst137 = ( nodeVar107 - float3( 0.0, 0.0, 1.0 ) );
			nodeVar651 = nodeConst137.y;

		} else {


			if (( ( ( nodeVar128 == 12u ) || ( nodeVar128 == 14u ) ) )) {

				let nodeConst137 = ( nodeVar107 - float3( 0.0, 0.0, 1.0 ) );
				nodeVar652 = nodeConst137.x;

			} else {

				let nodeConst137 = ( nodeVar107 - float3( 0.0, 0.0, 1.0 ) );
				nodeVar652 = nodeConst137.z;

			}

			nodeVar651 = nodeVar652;

		}

		nodeVar648 = ( - nodeVar651 );

	}


	if (( ( ( nodeVar132 & 1u ) == 0u ) )) {


		if (( ( nodeVar132 < 8u ) )) {

			let nodeConst138 = ( nodeVar107 - float3( 1.0, 0.0, 1.0 ) );
			nodeVar654 = nodeConst138.x;

		} else {

			let nodeConst138 = ( nodeVar107 - float3( 1.0, 0.0, 1.0 ) );
			nodeVar654 = nodeConst138.y;

		}

		nodeVar653 = nodeVar654;

	} else {


		if (( ( nodeVar132 < 8u ) )) {

			let nodeConst138 = ( nodeVar107 - float3( 1.0, 0.0, 1.0 ) );
			nodeVar655 = nodeConst138.x;

		} else {

			let nodeConst138 = ( nodeVar107 - float3( 1.0, 0.0, 1.0 ) );
			nodeVar655 = nodeConst138.y;

		}

		nodeVar653 = ( - nodeVar655 );

	}


	if (( ( ( nodeVar132 & 2u ) == 0u ) )) {


		if (( ( nodeVar132 < 4u ) )) {

			let nodeConst138 = ( nodeVar107 - float3( 1.0, 0.0, 1.0 ) );
			nodeVar657 = nodeConst138.y;

		} else {


			if (( ( ( nodeVar132 == 12u ) || ( nodeVar132 == 14u ) ) )) {

				let nodeConst138 = ( nodeVar107 - float3( 1.0, 0.0, 1.0 ) );
				nodeVar658 = nodeConst138.x;

			} else {

				let nodeConst138 = ( nodeVar107 - float3( 1.0, 0.0, 1.0 ) );
				nodeVar658 = nodeConst138.z;

			}

			nodeVar657 = nodeVar658;

		}

		nodeVar656 = nodeVar657;

	} else {


		if (( ( nodeVar132 < 4u ) )) {

			let nodeConst138 = ( nodeVar107 - float3( 1.0, 0.0, 1.0 ) );
			nodeVar659 = nodeConst138.y;

		} else {


			if (( ( ( nodeVar132 == 12u ) || ( nodeVar132 == 14u ) ) )) {

				let nodeConst138 = ( nodeVar107 - float3( 1.0, 0.0, 1.0 ) );
				nodeVar660 = nodeConst138.x;

			} else {

				let nodeConst138 = ( nodeVar107 - float3( 1.0, 0.0, 1.0 ) );
				nodeVar660 = nodeConst138.z;

			}

			nodeVar659 = nodeVar660;

		}

		nodeVar656 = ( - nodeVar659 );

	}


	if (( ( ( nodeVar136 & 1u ) == 0u ) )) {


		if (( ( nodeVar136 < 8u ) )) {

			let nodeConst139 = ( nodeVar107 - float3( 0.0, 1.0, 1.0 ) );
			nodeVar662 = nodeConst139.x;

		} else {

			let nodeConst139 = ( nodeVar107 - float3( 0.0, 1.0, 1.0 ) );
			nodeVar662 = nodeConst139.y;

		}

		nodeVar661 = nodeVar662;

	} else {


		if (( ( nodeVar136 < 8u ) )) {

			let nodeConst139 = ( nodeVar107 - float3( 0.0, 1.0, 1.0 ) );
			nodeVar663 = nodeConst139.x;

		} else {

			let nodeConst139 = ( nodeVar107 - float3( 0.0, 1.0, 1.0 ) );
			nodeVar663 = nodeConst139.y;

		}

		nodeVar661 = ( - nodeVar663 );

	}


	if (( ( ( nodeVar136 & 2u ) == 0u ) )) {


		if (( ( nodeVar136 < 4u ) )) {

			let nodeConst139 = ( nodeVar107 - float3( 0.0, 1.0, 1.0 ) );
			nodeVar665 = nodeConst139.y;

		} else {


			if (( ( ( nodeVar136 == 12u ) || ( nodeVar136 == 14u ) ) )) {

				let nodeConst139 = ( nodeVar107 - float3( 0.0, 1.0, 1.0 ) );
				nodeVar666 = nodeConst139.x;

			} else {

				let nodeConst139 = ( nodeVar107 - float3( 0.0, 1.0, 1.0 ) );
				nodeVar666 = nodeConst139.z;

			}

			nodeVar665 = nodeVar666;

		}

		nodeVar664 = nodeVar665;

	} else {


		if (( ( nodeVar136 < 4u ) )) {

			let nodeConst139 = ( nodeVar107 - float3( 0.0, 1.0, 1.0 ) );
			nodeVar667 = nodeConst139.y;

		} else {


			if (( ( ( nodeVar136 == 12u ) || ( nodeVar136 == 14u ) ) )) {

				let nodeConst139 = ( nodeVar107 - float3( 0.0, 1.0, 1.0 ) );
				nodeVar668 = nodeConst139.x;

			} else {

				let nodeConst139 = ( nodeVar107 - float3( 0.0, 1.0, 1.0 ) );
				nodeVar668 = nodeConst139.z;

			}

			nodeVar667 = nodeVar668;

		}

		nodeVar664 = ( - nodeVar667 );

	}


	if (( ( ( nodeVar140 & 1u ) == 0u ) )) {


		if (( ( nodeVar140 < 8u ) )) {

			let nodeConst140 = ( nodeVar107 - float3( 1.0, 1.0, 1.0 ) );
			nodeVar670 = nodeConst140.x;

		} else {

			let nodeConst140 = ( nodeVar107 - float3( 1.0, 1.0, 1.0 ) );
			nodeVar670 = nodeConst140.y;

		}

		nodeVar669 = nodeVar670;

	} else {


		if (( ( nodeVar140 < 8u ) )) {

			let nodeConst140 = ( nodeVar107 - float3( 1.0, 1.0, 1.0 ) );
			nodeVar671 = nodeConst140.x;

		} else {

			let nodeConst140 = ( nodeVar107 - float3( 1.0, 1.0, 1.0 ) );
			nodeVar671 = nodeConst140.y;

		}

		nodeVar669 = ( - nodeVar671 );

	}


	if (( ( ( nodeVar140 & 2u ) == 0u ) )) {


		if (( ( nodeVar140 < 4u ) )) {

			let nodeConst140 = ( nodeVar107 - float3( 1.0, 1.0, 1.0 ) );
			nodeVar673 = nodeConst140.y;

		} else {


			if (( ( ( nodeVar140 == 12u ) || ( nodeVar140 == 14u ) ) )) {

				let nodeConst140 = ( nodeVar107 - float3( 1.0, 1.0, 1.0 ) );
				nodeVar674 = nodeConst140.x;

			} else {

				let nodeConst140 = ( nodeVar107 - float3( 1.0, 1.0, 1.0 ) );
				nodeVar674 = nodeConst140.z;

			}

			nodeVar673 = nodeVar674;

		}

		nodeVar672 = nodeVar673;

	} else {


		if (( ( nodeVar140 < 4u ) )) {

			let nodeConst140 = ( nodeVar107 - float3( 1.0, 1.0, 1.0 ) );
			nodeVar675 = nodeConst140.y;

		} else {


			if (( ( ( nodeVar140 == 12u ) || ( nodeVar140 == 14u ) ) )) {

				let nodeConst140 = ( nodeVar107 - float3( 1.0, 1.0, 1.0 ) );
				nodeVar676 = nodeConst140.x;

			} else {

				let nodeConst140 = ( nodeVar107 - float3( 1.0, 1.0, 1.0 ) );
				nodeVar676 = nodeConst140.z;

			}

			nodeVar675 = nodeVar676;

		}

		nodeVar672 = ( - nodeVar675 );

	}


	if (( ( ( nodeVar147 & 1u ) == 0u ) )) {


		if (( ( nodeVar147 < 8u ) )) {

			let nodeConst141 = ( nodeVar142 - float3( 0.0, 0.0, 0.0 ) );
			nodeVar678 = nodeConst141.x;

		} else {

			let nodeConst141 = ( nodeVar142 - float3( 0.0, 0.0, 0.0 ) );
			nodeVar678 = nodeConst141.y;

		}

		nodeVar677 = nodeVar678;

	} else {


		if (( ( nodeVar147 < 8u ) )) {

			let nodeConst141 = ( nodeVar142 - float3( 0.0, 0.0, 0.0 ) );
			nodeVar679 = nodeConst141.x;

		} else {

			let nodeConst141 = ( nodeVar142 - float3( 0.0, 0.0, 0.0 ) );
			nodeVar679 = nodeConst141.y;

		}

		nodeVar677 = ( - nodeVar679 );

	}


	if (( ( ( nodeVar147 & 2u ) == 0u ) )) {


		if (( ( nodeVar147 < 4u ) )) {

			let nodeConst141 = ( nodeVar142 - float3( 0.0, 0.0, 0.0 ) );
			nodeVar681 = nodeConst141.y;

		} else {


			if (( ( ( nodeVar147 == 12u ) || ( nodeVar147 == 14u ) ) )) {

				let nodeConst141 = ( nodeVar142 - float3( 0.0, 0.0, 0.0 ) );
				nodeVar682 = nodeConst141.x;

			} else {

				let nodeConst141 = ( nodeVar142 - float3( 0.0, 0.0, 0.0 ) );
				nodeVar682 = nodeConst141.z;

			}

			nodeVar681 = nodeVar682;

		}

		nodeVar680 = nodeVar681;

	} else {


		if (( ( nodeVar147 < 4u ) )) {

			let nodeConst141 = ( nodeVar142 - float3( 0.0, 0.0, 0.0 ) );
			nodeVar683 = nodeConst141.y;

		} else {


			if (( ( ( nodeVar147 == 12u ) || ( nodeVar147 == 14u ) ) )) {

				let nodeConst141 = ( nodeVar142 - float3( 0.0, 0.0, 0.0 ) );
				nodeVar684 = nodeConst141.x;

			} else {

				let nodeConst141 = ( nodeVar142 - float3( 0.0, 0.0, 0.0 ) );
				nodeVar684 = nodeConst141.z;

			}

			nodeVar683 = nodeVar684;

		}

		nodeVar680 = ( - nodeVar683 );

	}


	if (( ( ( nodeVar151 & 1u ) == 0u ) )) {


		if (( ( nodeVar151 < 8u ) )) {

			let nodeConst142 = ( nodeVar142 - float3( 1.0, 0.0, 0.0 ) );
			nodeVar686 = nodeConst142.x;

		} else {

			let nodeConst142 = ( nodeVar142 - float3( 1.0, 0.0, 0.0 ) );
			nodeVar686 = nodeConst142.y;

		}

		nodeVar685 = nodeVar686;

	} else {


		if (( ( nodeVar151 < 8u ) )) {

			let nodeConst142 = ( nodeVar142 - float3( 1.0, 0.0, 0.0 ) );
			nodeVar687 = nodeConst142.x;

		} else {

			let nodeConst142 = ( nodeVar142 - float3( 1.0, 0.0, 0.0 ) );
			nodeVar687 = nodeConst142.y;

		}

		nodeVar685 = ( - nodeVar687 );

	}


	if (( ( ( nodeVar151 & 2u ) == 0u ) )) {


		if (( ( nodeVar151 < 4u ) )) {

			let nodeConst142 = ( nodeVar142 - float3( 1.0, 0.0, 0.0 ) );
			nodeVar689 = nodeConst142.y;

		} else {


			if (( ( ( nodeVar151 == 12u ) || ( nodeVar151 == 14u ) ) )) {

				let nodeConst142 = ( nodeVar142 - float3( 1.0, 0.0, 0.0 ) );
				nodeVar690 = nodeConst142.x;

			} else {

				let nodeConst142 = ( nodeVar142 - float3( 1.0, 0.0, 0.0 ) );
				nodeVar690 = nodeConst142.z;

			}

			nodeVar689 = nodeVar690;

		}

		nodeVar688 = nodeVar689;

	} else {


		if (( ( nodeVar151 < 4u ) )) {

			let nodeConst142 = ( nodeVar142 - float3( 1.0, 0.0, 0.0 ) );
			nodeVar691 = nodeConst142.y;

		} else {


			if (( ( ( nodeVar151 == 12u ) || ( nodeVar151 == 14u ) ) )) {

				let nodeConst142 = ( nodeVar142 - float3( 1.0, 0.0, 0.0 ) );
				nodeVar692 = nodeConst142.x;

			} else {

				let nodeConst142 = ( nodeVar142 - float3( 1.0, 0.0, 0.0 ) );
				nodeVar692 = nodeConst142.z;

			}

			nodeVar691 = nodeVar692;

		}

		nodeVar688 = ( - nodeVar691 );

	}


	if (( ( ( nodeVar155 & 1u ) == 0u ) )) {


		if (( ( nodeVar155 < 8u ) )) {

			let nodeConst143 = ( nodeVar142 - float3( 0.0, 1.0, 0.0 ) );
			nodeVar694 = nodeConst143.x;

		} else {

			let nodeConst143 = ( nodeVar142 - float3( 0.0, 1.0, 0.0 ) );
			nodeVar694 = nodeConst143.y;

		}

		nodeVar693 = nodeVar694;

	} else {


		if (( ( nodeVar155 < 8u ) )) {

			let nodeConst143 = ( nodeVar142 - float3( 0.0, 1.0, 0.0 ) );
			nodeVar695 = nodeConst143.x;

		} else {

			let nodeConst143 = ( nodeVar142 - float3( 0.0, 1.0, 0.0 ) );
			nodeVar695 = nodeConst143.y;

		}

		nodeVar693 = ( - nodeVar695 );

	}


	if (( ( ( nodeVar155 & 2u ) == 0u ) )) {


		if (( ( nodeVar155 < 4u ) )) {

			let nodeConst143 = ( nodeVar142 - float3( 0.0, 1.0, 0.0 ) );
			nodeVar697 = nodeConst143.y;

		} else {


			if (( ( ( nodeVar155 == 12u ) || ( nodeVar155 == 14u ) ) )) {

				let nodeConst143 = ( nodeVar142 - float3( 0.0, 1.0, 0.0 ) );
				nodeVar698 = nodeConst143.x;

			} else {

				let nodeConst143 = ( nodeVar142 - float3( 0.0, 1.0, 0.0 ) );
				nodeVar698 = nodeConst143.z;

			}

			nodeVar697 = nodeVar698;

		}

		nodeVar696 = nodeVar697;

	} else {


		if (( ( nodeVar155 < 4u ) )) {

			let nodeConst143 = ( nodeVar142 - float3( 0.0, 1.0, 0.0 ) );
			nodeVar699 = nodeConst143.y;

		} else {


			if (( ( ( nodeVar155 == 12u ) || ( nodeVar155 == 14u ) ) )) {

				let nodeConst143 = ( nodeVar142 - float3( 0.0, 1.0, 0.0 ) );
				nodeVar700 = nodeConst143.x;

			} else {

				let nodeConst143 = ( nodeVar142 - float3( 0.0, 1.0, 0.0 ) );
				nodeVar700 = nodeConst143.z;

			}

			nodeVar699 = nodeVar700;

		}

		nodeVar696 = ( - nodeVar699 );

	}


	if (( ( ( nodeVar159 & 1u ) == 0u ) )) {


		if (( ( nodeVar159 < 8u ) )) {

			let nodeConst144 = ( nodeVar142 - float3( 1.0, 1.0, 0.0 ) );
			nodeVar702 = nodeConst144.x;

		} else {

			let nodeConst144 = ( nodeVar142 - float3( 1.0, 1.0, 0.0 ) );
			nodeVar702 = nodeConst144.y;

		}

		nodeVar701 = nodeVar702;

	} else {


		if (( ( nodeVar159 < 8u ) )) {

			let nodeConst144 = ( nodeVar142 - float3( 1.0, 1.0, 0.0 ) );
			nodeVar703 = nodeConst144.x;

		} else {

			let nodeConst144 = ( nodeVar142 - float3( 1.0, 1.0, 0.0 ) );
			nodeVar703 = nodeConst144.y;

		}

		nodeVar701 = ( - nodeVar703 );

	}


	if (( ( ( nodeVar159 & 2u ) == 0u ) )) {


		if (( ( nodeVar159 < 4u ) )) {

			let nodeConst144 = ( nodeVar142 - float3( 1.0, 1.0, 0.0 ) );
			nodeVar705 = nodeConst144.y;

		} else {


			if (( ( ( nodeVar159 == 12u ) || ( nodeVar159 == 14u ) ) )) {

				let nodeConst144 = ( nodeVar142 - float3( 1.0, 1.0, 0.0 ) );
				nodeVar706 = nodeConst144.x;

			} else {

				let nodeConst144 = ( nodeVar142 - float3( 1.0, 1.0, 0.0 ) );
				nodeVar706 = nodeConst144.z;

			}

			nodeVar705 = nodeVar706;

		}

		nodeVar704 = nodeVar705;

	} else {


		if (( ( nodeVar159 < 4u ) )) {

			let nodeConst144 = ( nodeVar142 - float3( 1.0, 1.0, 0.0 ) );
			nodeVar707 = nodeConst144.y;

		} else {


			if (( ( ( nodeVar159 == 12u ) || ( nodeVar159 == 14u ) ) )) {

				let nodeConst144 = ( nodeVar142 - float3( 1.0, 1.0, 0.0 ) );
				nodeVar708 = nodeConst144.x;

			} else {

				let nodeConst144 = ( nodeVar142 - float3( 1.0, 1.0, 0.0 ) );
				nodeVar708 = nodeConst144.z;

			}

			nodeVar707 = nodeVar708;

		}

		nodeVar704 = ( - nodeVar707 );

	}


	if (( ( ( nodeVar163 & 1u ) == 0u ) )) {


		if (( ( nodeVar163 < 8u ) )) {

			let nodeConst145 = ( nodeVar142 - float3( 0.0, 0.0, 1.0 ) );
			nodeVar710 = nodeConst145.x;

		} else {

			let nodeConst145 = ( nodeVar142 - float3( 0.0, 0.0, 1.0 ) );
			nodeVar710 = nodeConst145.y;

		}

		nodeVar709 = nodeVar710;

	} else {


		if (( ( nodeVar163 < 8u ) )) {

			let nodeConst145 = ( nodeVar142 - float3( 0.0, 0.0, 1.0 ) );
			nodeVar711 = nodeConst145.x;

		} else {

			let nodeConst145 = ( nodeVar142 - float3( 0.0, 0.0, 1.0 ) );
			nodeVar711 = nodeConst145.y;

		}

		nodeVar709 = ( - nodeVar711 );

	}


	if (( ( ( nodeVar163 & 2u ) == 0u ) )) {


		if (( ( nodeVar163 < 4u ) )) {

			let nodeConst145 = ( nodeVar142 - float3( 0.0, 0.0, 1.0 ) );
			nodeVar713 = nodeConst145.y;

		} else {


			if (( ( ( nodeVar163 == 12u ) || ( nodeVar163 == 14u ) ) )) {

				let nodeConst145 = ( nodeVar142 - float3( 0.0, 0.0, 1.0 ) );
				nodeVar714 = nodeConst145.x;

			} else {

				let nodeConst145 = ( nodeVar142 - float3( 0.0, 0.0, 1.0 ) );
				nodeVar714 = nodeConst145.z;

			}

			nodeVar713 = nodeVar714;

		}

		nodeVar712 = nodeVar713;

	} else {


		if (( ( nodeVar163 < 4u ) )) {

			let nodeConst145 = ( nodeVar142 - float3( 0.0, 0.0, 1.0 ) );
			nodeVar715 = nodeConst145.y;

		} else {


			if (( ( ( nodeVar163 == 12u ) || ( nodeVar163 == 14u ) ) )) {

				let nodeConst145 = ( nodeVar142 - float3( 0.0, 0.0, 1.0 ) );
				nodeVar716 = nodeConst145.x;

			} else {

				let nodeConst145 = ( nodeVar142 - float3( 0.0, 0.0, 1.0 ) );
				nodeVar716 = nodeConst145.z;

			}

			nodeVar715 = nodeVar716;

		}

		nodeVar712 = ( - nodeVar715 );

	}


	if (( ( ( nodeVar167 & 1u ) == 0u ) )) {


		if (( ( nodeVar167 < 8u ) )) {

			let nodeConst146 = ( nodeVar142 - float3( 1.0, 0.0, 1.0 ) );
			nodeVar718 = nodeConst146.x;

		} else {

			let nodeConst146 = ( nodeVar142 - float3( 1.0, 0.0, 1.0 ) );
			nodeVar718 = nodeConst146.y;

		}

		nodeVar717 = nodeVar718;

	} else {


		if (( ( nodeVar167 < 8u ) )) {

			let nodeConst146 = ( nodeVar142 - float3( 1.0, 0.0, 1.0 ) );
			nodeVar719 = nodeConst146.x;

		} else {

			let nodeConst146 = ( nodeVar142 - float3( 1.0, 0.0, 1.0 ) );
			nodeVar719 = nodeConst146.y;

		}

		nodeVar717 = ( - nodeVar719 );

	}


	if (( ( ( nodeVar167 & 2u ) == 0u ) )) {


		if (( ( nodeVar167 < 4u ) )) {

			let nodeConst146 = ( nodeVar142 - float3( 1.0, 0.0, 1.0 ) );
			nodeVar721 = nodeConst146.y;

		} else {


			if (( ( ( nodeVar167 == 12u ) || ( nodeVar167 == 14u ) ) )) {

				let nodeConst146 = ( nodeVar142 - float3( 1.0, 0.0, 1.0 ) );
				nodeVar722 = nodeConst146.x;

			} else {

				let nodeConst146 = ( nodeVar142 - float3( 1.0, 0.0, 1.0 ) );
				nodeVar722 = nodeConst146.z;

			}

			nodeVar721 = nodeVar722;

		}

		nodeVar720 = nodeVar721;

	} else {


		if (( ( nodeVar167 < 4u ) )) {

			let nodeConst146 = ( nodeVar142 - float3( 1.0, 0.0, 1.0 ) );
			nodeVar723 = nodeConst146.y;

		} else {


			if (( ( ( nodeVar167 == 12u ) || ( nodeVar167 == 14u ) ) )) {

				let nodeConst146 = ( nodeVar142 - float3( 1.0, 0.0, 1.0 ) );
				nodeVar724 = nodeConst146.x;

			} else {

				let nodeConst146 = ( nodeVar142 - float3( 1.0, 0.0, 1.0 ) );
				nodeVar724 = nodeConst146.z;

			}

			nodeVar723 = nodeVar724;

		}

		nodeVar720 = ( - nodeVar723 );

	}


	if (( ( ( nodeVar171 & 1u ) == 0u ) )) {


		if (( ( nodeVar171 < 8u ) )) {

			let nodeConst147 = ( nodeVar142 - float3( 0.0, 1.0, 1.0 ) );
			nodeVar726 = nodeConst147.x;

		} else {

			let nodeConst147 = ( nodeVar142 - float3( 0.0, 1.0, 1.0 ) );
			nodeVar726 = nodeConst147.y;

		}

		nodeVar725 = nodeVar726;

	} else {


		if (( ( nodeVar171 < 8u ) )) {

			let nodeConst147 = ( nodeVar142 - float3( 0.0, 1.0, 1.0 ) );
			nodeVar727 = nodeConst147.x;

		} else {

			let nodeConst147 = ( nodeVar142 - float3( 0.0, 1.0, 1.0 ) );
			nodeVar727 = nodeConst147.y;

		}

		nodeVar725 = ( - nodeVar727 );

	}


	if (( ( ( nodeVar171 & 2u ) == 0u ) )) {


		if (( ( nodeVar171 < 4u ) )) {

			let nodeConst147 = ( nodeVar142 - float3( 0.0, 1.0, 1.0 ) );
			nodeVar729 = nodeConst147.y;

		} else {


			if (( ( ( nodeVar171 == 12u ) || ( nodeVar171 == 14u ) ) )) {

				let nodeConst147 = ( nodeVar142 - float3( 0.0, 1.0, 1.0 ) );
				nodeVar730 = nodeConst147.x;

			} else {

				let nodeConst147 = ( nodeVar142 - float3( 0.0, 1.0, 1.0 ) );
				nodeVar730 = nodeConst147.z;

			}

			nodeVar729 = nodeVar730;

		}

		nodeVar728 = nodeVar729;

	} else {


		if (( ( nodeVar171 < 4u ) )) {

			let nodeConst147 = ( nodeVar142 - float3( 0.0, 1.0, 1.0 ) );
			nodeVar731 = nodeConst147.y;

		} else {


			if (( ( ( nodeVar171 == 12u ) || ( nodeVar171 == 14u ) ) )) {

				let nodeConst147 = ( nodeVar142 - float3( 0.0, 1.0, 1.0 ) );
				nodeVar732 = nodeConst147.x;

			} else {

				let nodeConst147 = ( nodeVar142 - float3( 0.0, 1.0, 1.0 ) );
				nodeVar732 = nodeConst147.z;

			}

			nodeVar731 = nodeVar732;

		}

		nodeVar728 = ( - nodeVar731 );

	}


	if (( ( ( nodeVar175 & 1u ) == 0u ) )) {


		if (( ( nodeVar175 < 8u ) )) {

			let nodeConst148 = ( nodeVar142 - float3( 1.0, 1.0, 1.0 ) );
			nodeVar734 = nodeConst148.x;

		} else {

			let nodeConst148 = ( nodeVar142 - float3( 1.0, 1.0, 1.0 ) );
			nodeVar734 = nodeConst148.y;

		}

		nodeVar733 = nodeVar734;

	} else {


		if (( ( nodeVar175 < 8u ) )) {

			let nodeConst148 = ( nodeVar142 - float3( 1.0, 1.0, 1.0 ) );
			nodeVar735 = nodeConst148.x;

		} else {

			let nodeConst148 = ( nodeVar142 - float3( 1.0, 1.0, 1.0 ) );
			nodeVar735 = nodeConst148.y;

		}

		nodeVar733 = ( - nodeVar735 );

	}


	if (( ( ( nodeVar175 & 2u ) == 0u ) )) {


		if (( ( nodeVar175 < 4u ) )) {

			let nodeConst148 = ( nodeVar142 - float3( 1.0, 1.0, 1.0 ) );
			nodeVar737 = nodeConst148.y;

		} else {


			if (( ( ( nodeVar175 == 12u ) || ( nodeVar175 == 14u ) ) )) {

				let nodeConst148 = ( nodeVar142 - float3( 1.0, 1.0, 1.0 ) );
				nodeVar738 = nodeConst148.x;

			} else {

				let nodeConst148 = ( nodeVar142 - float3( 1.0, 1.0, 1.0 ) );
				nodeVar738 = nodeConst148.z;

			}

			nodeVar737 = nodeVar738;

		}

		nodeVar736 = nodeVar737;

	} else {


		if (( ( nodeVar175 < 4u ) )) {

			let nodeConst148 = ( nodeVar142 - float3( 1.0, 1.0, 1.0 ) );
			nodeVar739 = nodeConst148.y;

		} else {


			if (( ( ( nodeVar175 == 12u ) || ( nodeVar175 == 14u ) ) )) {

				let nodeConst148 = ( nodeVar142 - float3( 1.0, 1.0, 1.0 ) );
				nodeVar740 = nodeConst148.x;

			} else {

				let nodeConst148 = ( nodeVar142 - float3( 1.0, 1.0, 1.0 ) );
				nodeVar740 = nodeConst148.z;

			}

			nodeVar739 = nodeVar740;

		}

		nodeVar736 = ( - nodeVar739 );

	}


	if (( ( ( nodeVar182 & 1u ) == 0u ) )) {


		if (( ( nodeVar182 < 8u ) )) {

			let nodeConst149 = ( nodeVar177 - float3( 0.0, 0.0, 0.0 ) );
			nodeVar742 = nodeConst149.x;

		} else {

			let nodeConst149 = ( nodeVar177 - float3( 0.0, 0.0, 0.0 ) );
			nodeVar742 = nodeConst149.y;

		}

		nodeVar741 = nodeVar742;

	} else {


		if (( ( nodeVar182 < 8u ) )) {

			let nodeConst149 = ( nodeVar177 - float3( 0.0, 0.0, 0.0 ) );
			nodeVar743 = nodeConst149.x;

		} else {

			let nodeConst149 = ( nodeVar177 - float3( 0.0, 0.0, 0.0 ) );
			nodeVar743 = nodeConst149.y;

		}

		nodeVar741 = ( - nodeVar743 );

	}


	if (( ( ( nodeVar182 & 2u ) == 0u ) )) {


		if (( ( nodeVar182 < 4u ) )) {

			let nodeConst149 = ( nodeVar177 - float3( 0.0, 0.0, 0.0 ) );
			nodeVar745 = nodeConst149.y;

		} else {


			if (( ( ( nodeVar182 == 12u ) || ( nodeVar182 == 14u ) ) )) {

				let nodeConst149 = ( nodeVar177 - float3( 0.0, 0.0, 0.0 ) );
				nodeVar746 = nodeConst149.x;

			} else {

				let nodeConst149 = ( nodeVar177 - float3( 0.0, 0.0, 0.0 ) );
				nodeVar746 = nodeConst149.z;

			}

			nodeVar745 = nodeVar746;

		}

		nodeVar744 = nodeVar745;

	} else {


		if (( ( nodeVar182 < 4u ) )) {

			let nodeConst149 = ( nodeVar177 - float3( 0.0, 0.0, 0.0 ) );
			nodeVar747 = nodeConst149.y;

		} else {


			if (( ( ( nodeVar182 == 12u ) || ( nodeVar182 == 14u ) ) )) {

				let nodeConst149 = ( nodeVar177 - float3( 0.0, 0.0, 0.0 ) );
				nodeVar748 = nodeConst149.x;

			} else {

				let nodeConst149 = ( nodeVar177 - float3( 0.0, 0.0, 0.0 ) );
				nodeVar748 = nodeConst149.z;

			}

			nodeVar747 = nodeVar748;

		}

		nodeVar744 = ( - nodeVar747 );

	}


	if (( ( ( nodeVar186 & 1u ) == 0u ) )) {


		if (( ( nodeVar186 < 8u ) )) {

			let nodeConst150 = ( nodeVar177 - float3( 1.0, 0.0, 0.0 ) );
			nodeVar750 = nodeConst150.x;

		} else {

			let nodeConst150 = ( nodeVar177 - float3( 1.0, 0.0, 0.0 ) );
			nodeVar750 = nodeConst150.y;

		}

		nodeVar749 = nodeVar750;

	} else {


		if (( ( nodeVar186 < 8u ) )) {

			let nodeConst150 = ( nodeVar177 - float3( 1.0, 0.0, 0.0 ) );
			nodeVar751 = nodeConst150.x;

		} else {

			let nodeConst150 = ( nodeVar177 - float3( 1.0, 0.0, 0.0 ) );
			nodeVar751 = nodeConst150.y;

		}

		nodeVar749 = ( - nodeVar751 );

	}


	if (( ( ( nodeVar186 & 2u ) == 0u ) )) {


		if (( ( nodeVar186 < 4u ) )) {

			let nodeConst150 = ( nodeVar177 - float3( 1.0, 0.0, 0.0 ) );
			nodeVar753 = nodeConst150.y;

		} else {


			if (( ( ( nodeVar186 == 12u ) || ( nodeVar186 == 14u ) ) )) {

				let nodeConst150 = ( nodeVar177 - float3( 1.0, 0.0, 0.0 ) );
				nodeVar754 = nodeConst150.x;

			} else {

				let nodeConst150 = ( nodeVar177 - float3( 1.0, 0.0, 0.0 ) );
				nodeVar754 = nodeConst150.z;

			}

			nodeVar753 = nodeVar754;

		}

		nodeVar752 = nodeVar753;

	} else {


		if (( ( nodeVar186 < 4u ) )) {

			let nodeConst150 = ( nodeVar177 - float3( 1.0, 0.0, 0.0 ) );
			nodeVar755 = nodeConst150.y;

		} else {


			if (( ( ( nodeVar186 == 12u ) || ( nodeVar186 == 14u ) ) )) {

				let nodeConst150 = ( nodeVar177 - float3( 1.0, 0.0, 0.0 ) );
				nodeVar756 = nodeConst150.x;

			} else {

				let nodeConst150 = ( nodeVar177 - float3( 1.0, 0.0, 0.0 ) );
				nodeVar756 = nodeConst150.z;

			}

			nodeVar755 = nodeVar756;

		}

		nodeVar752 = ( - nodeVar755 );

	}


	if (( ( ( nodeVar190 & 1u ) == 0u ) )) {


		if (( ( nodeVar190 < 8u ) )) {

			let nodeConst151 = ( nodeVar177 - float3( 0.0, 1.0, 0.0 ) );
			nodeVar758 = nodeConst151.x;

		} else {

			let nodeConst151 = ( nodeVar177 - float3( 0.0, 1.0, 0.0 ) );
			nodeVar758 = nodeConst151.y;

		}

		nodeVar757 = nodeVar758;

	} else {


		if (( ( nodeVar190 < 8u ) )) {

			let nodeConst151 = ( nodeVar177 - float3( 0.0, 1.0, 0.0 ) );
			nodeVar759 = nodeConst151.x;

		} else {

			let nodeConst151 = ( nodeVar177 - float3( 0.0, 1.0, 0.0 ) );
			nodeVar759 = nodeConst151.y;

		}

		nodeVar757 = ( - nodeVar759 );

	}


	if (( ( ( nodeVar190 & 2u ) == 0u ) )) {


		if (( ( nodeVar190 < 4u ) )) {

			let nodeConst151 = ( nodeVar177 - float3( 0.0, 1.0, 0.0 ) );
			nodeVar761 = nodeConst151.y;

		} else {


			if (( ( ( nodeVar190 == 12u ) || ( nodeVar190 == 14u ) ) )) {

				let nodeConst151 = ( nodeVar177 - float3( 0.0, 1.0, 0.0 ) );
				nodeVar762 = nodeConst151.x;

			} else {

				let nodeConst151 = ( nodeVar177 - float3( 0.0, 1.0, 0.0 ) );
				nodeVar762 = nodeConst151.z;

			}

			nodeVar761 = nodeVar762;

		}

		nodeVar760 = nodeVar761;

	} else {


		if (( ( nodeVar190 < 4u ) )) {

			let nodeConst151 = ( nodeVar177 - float3( 0.0, 1.0, 0.0 ) );
			nodeVar763 = nodeConst151.y;

		} else {


			if (( ( ( nodeVar190 == 12u ) || ( nodeVar190 == 14u ) ) )) {

				let nodeConst151 = ( nodeVar177 - float3( 0.0, 1.0, 0.0 ) );
				nodeVar764 = nodeConst151.x;

			} else {

				let nodeConst151 = ( nodeVar177 - float3( 0.0, 1.0, 0.0 ) );
				nodeVar764 = nodeConst151.z;

			}

			nodeVar763 = nodeVar764;

		}

		nodeVar760 = ( - nodeVar763 );

	}


	if (( ( ( nodeVar194 & 1u ) == 0u ) )) {


		if (( ( nodeVar194 < 8u ) )) {

			let nodeConst152 = ( nodeVar177 - float3( 1.0, 1.0, 0.0 ) );
			nodeVar766 = nodeConst152.x;

		} else {

			let nodeConst152 = ( nodeVar177 - float3( 1.0, 1.0, 0.0 ) );
			nodeVar766 = nodeConst152.y;

		}

		nodeVar765 = nodeVar766;

	} else {


		if (( ( nodeVar194 < 8u ) )) {

			let nodeConst152 = ( nodeVar177 - float3( 1.0, 1.0, 0.0 ) );
			nodeVar767 = nodeConst152.x;

		} else {

			let nodeConst152 = ( nodeVar177 - float3( 1.0, 1.0, 0.0 ) );
			nodeVar767 = nodeConst152.y;

		}

		nodeVar765 = ( - nodeVar767 );

	}


	if (( ( ( nodeVar194 & 2u ) == 0u ) )) {


		if (( ( nodeVar194 < 4u ) )) {

			let nodeConst152 = ( nodeVar177 - float3( 1.0, 1.0, 0.0 ) );
			nodeVar769 = nodeConst152.y;

		} else {


			if (( ( ( nodeVar194 == 12u ) || ( nodeVar194 == 14u ) ) )) {

				let nodeConst152 = ( nodeVar177 - float3( 1.0, 1.0, 0.0 ) );
				nodeVar770 = nodeConst152.x;

			} else {

				let nodeConst152 = ( nodeVar177 - float3( 1.0, 1.0, 0.0 ) );
				nodeVar770 = nodeConst152.z;

			}

			nodeVar769 = nodeVar770;

		}

		nodeVar768 = nodeVar769;

	} else {


		if (( ( nodeVar194 < 4u ) )) {

			let nodeConst152 = ( nodeVar177 - float3( 1.0, 1.0, 0.0 ) );
			nodeVar771 = nodeConst152.y;

		} else {


			if (( ( ( nodeVar194 == 12u ) || ( nodeVar194 == 14u ) ) )) {

				let nodeConst152 = ( nodeVar177 - float3( 1.0, 1.0, 0.0 ) );
				nodeVar772 = nodeConst152.x;

			} else {

				let nodeConst152 = ( nodeVar177 - float3( 1.0, 1.0, 0.0 ) );
				nodeVar772 = nodeConst152.z;

			}

			nodeVar771 = nodeVar772;

		}

		nodeVar768 = ( - nodeVar771 );

	}


	if (( ( ( nodeVar198 & 1u ) == 0u ) )) {


		if (( ( nodeVar198 < 8u ) )) {

			let nodeConst153 = ( nodeVar177 - float3( 0.0, 0.0, 1.0 ) );
			nodeVar774 = nodeConst153.x;

		} else {

			let nodeConst153 = ( nodeVar177 - float3( 0.0, 0.0, 1.0 ) );
			nodeVar774 = nodeConst153.y;

		}

		nodeVar773 = nodeVar774;

	} else {


		if (( ( nodeVar198 < 8u ) )) {

			let nodeConst153 = ( nodeVar177 - float3( 0.0, 0.0, 1.0 ) );
			nodeVar775 = nodeConst153.x;

		} else {

			let nodeConst153 = ( nodeVar177 - float3( 0.0, 0.0, 1.0 ) );
			nodeVar775 = nodeConst153.y;

		}

		nodeVar773 = ( - nodeVar775 );

	}


	if (( ( ( nodeVar198 & 2u ) == 0u ) )) {


		if (( ( nodeVar198 < 4u ) )) {

			let nodeConst153 = ( nodeVar177 - float3( 0.0, 0.0, 1.0 ) );
			nodeVar777 = nodeConst153.y;

		} else {


			if (( ( ( nodeVar198 == 12u ) || ( nodeVar198 == 14u ) ) )) {

				let nodeConst153 = ( nodeVar177 - float3( 0.0, 0.0, 1.0 ) );
				nodeVar778 = nodeConst153.x;

			} else {

				let nodeConst153 = ( nodeVar177 - float3( 0.0, 0.0, 1.0 ) );
				nodeVar778 = nodeConst153.z;

			}

			nodeVar777 = nodeVar778;

		}

		nodeVar776 = nodeVar777;

	} else {


		if (( ( nodeVar198 < 4u ) )) {

			let nodeConst153 = ( nodeVar177 - float3( 0.0, 0.0, 1.0 ) );
			nodeVar779 = nodeConst153.y;

		} else {


			if (( ( ( nodeVar198 == 12u ) || ( nodeVar198 == 14u ) ) )) {

				let nodeConst153 = ( nodeVar177 - float3( 0.0, 0.0, 1.0 ) );
				nodeVar780 = nodeConst153.x;

			} else {

				let nodeConst153 = ( nodeVar177 - float3( 0.0, 0.0, 1.0 ) );
				nodeVar780 = nodeConst153.z;

			}

			nodeVar779 = nodeVar780;

		}

		nodeVar776 = ( - nodeVar779 );

	}


	if (( ( ( nodeVar202 & 1u ) == 0u ) )) {


		if (( ( nodeVar202 < 8u ) )) {

			let nodeConst154 = ( nodeVar177 - float3( 1.0, 0.0, 1.0 ) );
			nodeVar782 = nodeConst154.x;

		} else {

			let nodeConst154 = ( nodeVar177 - float3( 1.0, 0.0, 1.0 ) );
			nodeVar782 = nodeConst154.y;

		}

		nodeVar781 = nodeVar782;

	} else {


		if (( ( nodeVar202 < 8u ) )) {

			let nodeConst154 = ( nodeVar177 - float3( 1.0, 0.0, 1.0 ) );
			nodeVar783 = nodeConst154.x;

		} else {

			let nodeConst154 = ( nodeVar177 - float3( 1.0, 0.0, 1.0 ) );
			nodeVar783 = nodeConst154.y;

		}

		nodeVar781 = ( - nodeVar783 );

	}


	if (( ( ( nodeVar202 & 2u ) == 0u ) )) {


		if (( ( nodeVar202 < 4u ) )) {

			let nodeConst154 = ( nodeVar177 - float3( 1.0, 0.0, 1.0 ) );
			nodeVar785 = nodeConst154.y;

		} else {


			if (( ( ( nodeVar202 == 12u ) || ( nodeVar202 == 14u ) ) )) {

				let nodeConst154 = ( nodeVar177 - float3( 1.0, 0.0, 1.0 ) );
				nodeVar786 = nodeConst154.x;

			} else {

				let nodeConst154 = ( nodeVar177 - float3( 1.0, 0.0, 1.0 ) );
				nodeVar786 = nodeConst154.z;

			}

			nodeVar785 = nodeVar786;

		}

		nodeVar784 = nodeVar785;

	} else {


		if (( ( nodeVar202 < 4u ) )) {

			let nodeConst154 = ( nodeVar177 - float3( 1.0, 0.0, 1.0 ) );
			nodeVar787 = nodeConst154.y;

		} else {


			if (( ( ( nodeVar202 == 12u ) || ( nodeVar202 == 14u ) ) )) {

				let nodeConst154 = ( nodeVar177 - float3( 1.0, 0.0, 1.0 ) );
				nodeVar788 = nodeConst154.x;

			} else {

				let nodeConst154 = ( nodeVar177 - float3( 1.0, 0.0, 1.0 ) );
				nodeVar788 = nodeConst154.z;

			}

			nodeVar787 = nodeVar788;

		}

		nodeVar784 = ( - nodeVar787 );

	}


	if (( ( ( nodeVar206 & 1u ) == 0u ) )) {


		if (( ( nodeVar206 < 8u ) )) {

			let nodeConst155 = ( nodeVar177 - float3( 0.0, 1.0, 1.0 ) );
			nodeVar790 = nodeConst155.x;

		} else {

			let nodeConst155 = ( nodeVar177 - float3( 0.0, 1.0, 1.0 ) );
			nodeVar790 = nodeConst155.y;

		}

		nodeVar789 = nodeVar790;

	} else {


		if (( ( nodeVar206 < 8u ) )) {

			let nodeConst155 = ( nodeVar177 - float3( 0.0, 1.0, 1.0 ) );
			nodeVar791 = nodeConst155.x;

		} else {

			let nodeConst155 = ( nodeVar177 - float3( 0.0, 1.0, 1.0 ) );
			nodeVar791 = nodeConst155.y;

		}

		nodeVar789 = ( - nodeVar791 );

	}


	if (( ( ( nodeVar206 & 2u ) == 0u ) )) {


		if (( ( nodeVar206 < 4u ) )) {

			let nodeConst155 = ( nodeVar177 - float3( 0.0, 1.0, 1.0 ) );
			nodeVar793 = nodeConst155.y;

		} else {


			if (( ( ( nodeVar206 == 12u ) || ( nodeVar206 == 14u ) ) )) {

				let nodeConst155 = ( nodeVar177 - float3( 0.0, 1.0, 1.0 ) );
				nodeVar794 = nodeConst155.x;

			} else {

				let nodeConst155 = ( nodeVar177 - float3( 0.0, 1.0, 1.0 ) );
				nodeVar794 = nodeConst155.z;

			}

			nodeVar793 = nodeVar794;

		}

		nodeVar792 = nodeVar793;

	} else {


		if (( ( nodeVar206 < 4u ) )) {

			let nodeConst155 = ( nodeVar177 - float3( 0.0, 1.0, 1.0 ) );
			nodeVar795 = nodeConst155.y;

		} else {


			if (( ( ( nodeVar206 == 12u ) || ( nodeVar206 == 14u ) ) )) {

				let nodeConst155 = ( nodeVar177 - float3( 0.0, 1.0, 1.0 ) );
				nodeVar796 = nodeConst155.x;

			} else {

				let nodeConst155 = ( nodeVar177 - float3( 0.0, 1.0, 1.0 ) );
				nodeVar796 = nodeConst155.z;

			}

			nodeVar795 = nodeVar796;

		}

		nodeVar792 = ( - nodeVar795 );

	}


	if (( ( ( nodeVar210 & 1u ) == 0u ) )) {


		if (( ( nodeVar210 < 8u ) )) {

			let nodeConst156 = ( nodeVar177 - float3( 1.0, 1.0, 1.0 ) );
			nodeVar798 = nodeConst156.x;

		} else {

			let nodeConst156 = ( nodeVar177 - float3( 1.0, 1.0, 1.0 ) );
			nodeVar798 = nodeConst156.y;

		}

		nodeVar797 = nodeVar798;

	} else {


		if (( ( nodeVar210 < 8u ) )) {

			let nodeConst156 = ( nodeVar177 - float3( 1.0, 1.0, 1.0 ) );
			nodeVar799 = nodeConst156.x;

		} else {

			let nodeConst156 = ( nodeVar177 - float3( 1.0, 1.0, 1.0 ) );
			nodeVar799 = nodeConst156.y;

		}

		nodeVar797 = ( - nodeVar799 );

	}


	if (( ( ( nodeVar210 & 2u ) == 0u ) )) {


		if (( ( nodeVar210 < 4u ) )) {

			let nodeConst156 = ( nodeVar177 - float3( 1.0, 1.0, 1.0 ) );
			nodeVar801 = nodeConst156.y;

		} else {


			if (( ( ( nodeVar210 == 12u ) || ( nodeVar210 == 14u ) ) )) {

				let nodeConst156 = ( nodeVar177 - float3( 1.0, 1.0, 1.0 ) );
				nodeVar802 = nodeConst156.x;

			} else {

				let nodeConst156 = ( nodeVar177 - float3( 1.0, 1.0, 1.0 ) );
				nodeVar802 = nodeConst156.z;

			}

			nodeVar801 = nodeVar802;

		}

		nodeVar800 = nodeVar801;

	} else {


		if (( ( nodeVar210 < 4u ) )) {

			let nodeConst156 = ( nodeVar177 - float3( 1.0, 1.0, 1.0 ) );
			nodeVar803 = nodeConst156.y;

		} else {


			if (( ( ( nodeVar210 == 12u ) || ( nodeVar210 == 14u ) ) )) {

				let nodeConst156 = ( nodeVar177 - float3( 1.0, 1.0, 1.0 ) );
				nodeVar804 = nodeConst156.x;

			} else {

				let nodeConst156 = ( nodeVar177 - float3( 1.0, 1.0, 1.0 ) );
				nodeVar804 = nodeConst156.z;

			}

			nodeVar803 = nodeVar804;

		}

		nodeVar800 = ( - nodeVar803 );

	}


	if (( ( ( nodeVar217 & 1u ) == 0u ) )) {


		if (( ( nodeVar217 < 8u ) )) {

			let nodeConst157 = ( nodeVar212 - float3( 0.0, 0.0, 0.0 ) );
			nodeVar806 = nodeConst157.x;

		} else {

			let nodeConst157 = ( nodeVar212 - float3( 0.0, 0.0, 0.0 ) );
			nodeVar806 = nodeConst157.y;

		}

		nodeVar805 = nodeVar806;

	} else {


		if (( ( nodeVar217 < 8u ) )) {

			let nodeConst157 = ( nodeVar212 - float3( 0.0, 0.0, 0.0 ) );
			nodeVar807 = nodeConst157.x;

		} else {

			let nodeConst157 = ( nodeVar212 - float3( 0.0, 0.0, 0.0 ) );
			nodeVar807 = nodeConst157.y;

		}

		nodeVar805 = ( - nodeVar807 );

	}


	if (( ( ( nodeVar217 & 2u ) == 0u ) )) {


		if (( ( nodeVar217 < 4u ) )) {

			let nodeConst157 = ( nodeVar212 - float3( 0.0, 0.0, 0.0 ) );
			nodeVar809 = nodeConst157.y;

		} else {


			if (( ( ( nodeVar217 == 12u ) || ( nodeVar217 == 14u ) ) )) {

				let nodeConst157 = ( nodeVar212 - float3( 0.0, 0.0, 0.0 ) );
				nodeVar810 = nodeConst157.x;

			} else {

				let nodeConst157 = ( nodeVar212 - float3( 0.0, 0.0, 0.0 ) );
				nodeVar810 = nodeConst157.z;

			}

			nodeVar809 = nodeVar810;

		}

		nodeVar808 = nodeVar809;

	} else {


		if (( ( nodeVar217 < 4u ) )) {

			let nodeConst157 = ( nodeVar212 - float3( 0.0, 0.0, 0.0 ) );
			nodeVar811 = nodeConst157.y;

		} else {


			if (( ( ( nodeVar217 == 12u ) || ( nodeVar217 == 14u ) ) )) {

				let nodeConst157 = ( nodeVar212 - float3( 0.0, 0.0, 0.0 ) );
				nodeVar812 = nodeConst157.x;

			} else {

				let nodeConst157 = ( nodeVar212 - float3( 0.0, 0.0, 0.0 ) );
				nodeVar812 = nodeConst157.z;

			}

			nodeVar811 = nodeVar812;

		}

		nodeVar808 = ( - nodeVar811 );

	}


	if (( ( ( nodeVar221 & 1u ) == 0u ) )) {


		if (( ( nodeVar221 < 8u ) )) {

			let nodeConst158 = ( nodeVar212 - float3( 1.0, 0.0, 0.0 ) );
			nodeVar814 = nodeConst158.x;

		} else {

			let nodeConst158 = ( nodeVar212 - float3( 1.0, 0.0, 0.0 ) );
			nodeVar814 = nodeConst158.y;

		}

		nodeVar813 = nodeVar814;

	} else {


		if (( ( nodeVar221 < 8u ) )) {

			let nodeConst158 = ( nodeVar212 - float3( 1.0, 0.0, 0.0 ) );
			nodeVar815 = nodeConst158.x;

		} else {

			let nodeConst158 = ( nodeVar212 - float3( 1.0, 0.0, 0.0 ) );
			nodeVar815 = nodeConst158.y;

		}

		nodeVar813 = ( - nodeVar815 );

	}


	if (( ( ( nodeVar221 & 2u ) == 0u ) )) {


		if (( ( nodeVar221 < 4u ) )) {

			let nodeConst158 = ( nodeVar212 - float3( 1.0, 0.0, 0.0 ) );
			nodeVar817 = nodeConst158.y;

		} else {


			if (( ( ( nodeVar221 == 12u ) || ( nodeVar221 == 14u ) ) )) {

				let nodeConst158 = ( nodeVar212 - float3( 1.0, 0.0, 0.0 ) );
				nodeVar818 = nodeConst158.x;

			} else {

				let nodeConst158 = ( nodeVar212 - float3( 1.0, 0.0, 0.0 ) );
				nodeVar818 = nodeConst158.z;

			}

			nodeVar817 = nodeVar818;

		}

		nodeVar816 = nodeVar817;

	} else {


		if (( ( nodeVar221 < 4u ) )) {

			let nodeConst158 = ( nodeVar212 - float3( 1.0, 0.0, 0.0 ) );
			nodeVar819 = nodeConst158.y;

		} else {


			if (( ( ( nodeVar221 == 12u ) || ( nodeVar221 == 14u ) ) )) {

				let nodeConst158 = ( nodeVar212 - float3( 1.0, 0.0, 0.0 ) );
				nodeVar820 = nodeConst158.x;

			} else {

				let nodeConst158 = ( nodeVar212 - float3( 1.0, 0.0, 0.0 ) );
				nodeVar820 = nodeConst158.z;

			}

			nodeVar819 = nodeVar820;

		}

		nodeVar816 = ( - nodeVar819 );

	}


	if (( ( ( nodeVar225 & 1u ) == 0u ) )) {


		if (( ( nodeVar225 < 8u ) )) {

			let nodeConst159 = ( nodeVar212 - float3( 0.0, 1.0, 0.0 ) );
			nodeVar822 = nodeConst159.x;

		} else {

			let nodeConst159 = ( nodeVar212 - float3( 0.0, 1.0, 0.0 ) );
			nodeVar822 = nodeConst159.y;

		}

		nodeVar821 = nodeVar822;

	} else {


		if (( ( nodeVar225 < 8u ) )) {

			let nodeConst159 = ( nodeVar212 - float3( 0.0, 1.0, 0.0 ) );
			nodeVar823 = nodeConst159.x;

		} else {

			let nodeConst159 = ( nodeVar212 - float3( 0.0, 1.0, 0.0 ) );
			nodeVar823 = nodeConst159.y;

		}

		nodeVar821 = ( - nodeVar823 );

	}


	if (( ( ( nodeVar225 & 2u ) == 0u ) )) {


		if (( ( nodeVar225 < 4u ) )) {

			let nodeConst159 = ( nodeVar212 - float3( 0.0, 1.0, 0.0 ) );
			nodeVar825 = nodeConst159.y;

		} else {


			if (( ( ( nodeVar225 == 12u ) || ( nodeVar225 == 14u ) ) )) {

				let nodeConst159 = ( nodeVar212 - float3( 0.0, 1.0, 0.0 ) );
				nodeVar826 = nodeConst159.x;

			} else {

				let nodeConst159 = ( nodeVar212 - float3( 0.0, 1.0, 0.0 ) );
				nodeVar826 = nodeConst159.z;

			}

			nodeVar825 = nodeVar826;

		}

		nodeVar824 = nodeVar825;

	} else {


		if (( ( nodeVar225 < 4u ) )) {

			let nodeConst159 = ( nodeVar212 - float3( 0.0, 1.0, 0.0 ) );
			nodeVar827 = nodeConst159.y;

		} else {


			if (( ( ( nodeVar225 == 12u ) || ( nodeVar225 == 14u ) ) )) {

				let nodeConst159 = ( nodeVar212 - float3( 0.0, 1.0, 0.0 ) );
				nodeVar828 = nodeConst159.x;

			} else {

				let nodeConst159 = ( nodeVar212 - float3( 0.0, 1.0, 0.0 ) );
				nodeVar828 = nodeConst159.z;

			}

			nodeVar827 = nodeVar828;

		}

		nodeVar824 = ( - nodeVar827 );

	}


	if (( ( ( nodeVar229 & 1u ) == 0u ) )) {


		if (( ( nodeVar229 < 8u ) )) {

			let nodeConst160 = ( nodeVar212 - float3( 1.0, 1.0, 0.0 ) );
			nodeVar830 = nodeConst160.x;

		} else {

			let nodeConst160 = ( nodeVar212 - float3( 1.0, 1.0, 0.0 ) );
			nodeVar830 = nodeConst160.y;

		}

		nodeVar829 = nodeVar830;

	} else {


		if (( ( nodeVar229 < 8u ) )) {

			let nodeConst160 = ( nodeVar212 - float3( 1.0, 1.0, 0.0 ) );
			nodeVar831 = nodeConst160.x;

		} else {

			let nodeConst160 = ( nodeVar212 - float3( 1.0, 1.0, 0.0 ) );
			nodeVar831 = nodeConst160.y;

		}

		nodeVar829 = ( - nodeVar831 );

	}


	if (( ( ( nodeVar229 & 2u ) == 0u ) )) {


		if (( ( nodeVar229 < 4u ) )) {

			let nodeConst160 = ( nodeVar212 - float3( 1.0, 1.0, 0.0 ) );
			nodeVar833 = nodeConst160.y;

		} else {


			if (( ( ( nodeVar229 == 12u ) || ( nodeVar229 == 14u ) ) )) {

				let nodeConst160 = ( nodeVar212 - float3( 1.0, 1.0, 0.0 ) );
				nodeVar834 = nodeConst160.x;

			} else {

				let nodeConst160 = ( nodeVar212 - float3( 1.0, 1.0, 0.0 ) );
				nodeVar834 = nodeConst160.z;

			}

			nodeVar833 = nodeVar834;

		}

		nodeVar832 = nodeVar833;

	} else {


		if (( ( nodeVar229 < 4u ) )) {

			let nodeConst160 = ( nodeVar212 - float3( 1.0, 1.0, 0.0 ) );
			nodeVar835 = nodeConst160.y;

		} else {


			if (( ( ( nodeVar229 == 12u ) || ( nodeVar229 == 14u ) ) )) {

				let nodeConst160 = ( nodeVar212 - float3( 1.0, 1.0, 0.0 ) );
				nodeVar836 = nodeConst160.x;

			} else {

				let nodeConst160 = ( nodeVar212 - float3( 1.0, 1.0, 0.0 ) );
				nodeVar836 = nodeConst160.z;

			}

			nodeVar835 = nodeVar836;

		}

		nodeVar832 = ( - nodeVar835 );

	}


	if (( ( ( nodeVar233 & 1u ) == 0u ) )) {


		if (( ( nodeVar233 < 8u ) )) {

			let nodeConst161 = ( nodeVar212 - float3( 0.0, 0.0, 1.0 ) );
			nodeVar838 = nodeConst161.x;

		} else {

			let nodeConst161 = ( nodeVar212 - float3( 0.0, 0.0, 1.0 ) );
			nodeVar838 = nodeConst161.y;

		}

		nodeVar837 = nodeVar838;

	} else {


		if (( ( nodeVar233 < 8u ) )) {

			let nodeConst161 = ( nodeVar212 - float3( 0.0, 0.0, 1.0 ) );
			nodeVar839 = nodeConst161.x;

		} else {

			let nodeConst161 = ( nodeVar212 - float3( 0.0, 0.0, 1.0 ) );
			nodeVar839 = nodeConst161.y;

		}

		nodeVar837 = ( - nodeVar839 );

	}


	if (( ( ( nodeVar233 & 2u ) == 0u ) )) {


		if (( ( nodeVar233 < 4u ) )) {

			let nodeConst161 = ( nodeVar212 - float3( 0.0, 0.0, 1.0 ) );
			nodeVar841 = nodeConst161.y;

		} else {


			if (( ( ( nodeVar233 == 12u ) || ( nodeVar233 == 14u ) ) )) {

				let nodeConst161 = ( nodeVar212 - float3( 0.0, 0.0, 1.0 ) );
				nodeVar842 = nodeConst161.x;

			} else {

				let nodeConst161 = ( nodeVar212 - float3( 0.0, 0.0, 1.0 ) );
				nodeVar842 = nodeConst161.z;

			}

			nodeVar841 = nodeVar842;

		}

		nodeVar840 = nodeVar841;

	} else {


		if (( ( nodeVar233 < 4u ) )) {

			let nodeConst161 = ( nodeVar212 - float3( 0.0, 0.0, 1.0 ) );
			nodeVar843 = nodeConst161.y;

		} else {


			if (( ( ( nodeVar233 == 12u ) || ( nodeVar233 == 14u ) ) )) {

				let nodeConst161 = ( nodeVar212 - float3( 0.0, 0.0, 1.0 ) );
				nodeVar844 = nodeConst161.x;

			} else {

				let nodeConst161 = ( nodeVar212 - float3( 0.0, 0.0, 1.0 ) );
				nodeVar844 = nodeConst161.z;

			}

			nodeVar843 = nodeVar844;

		}

		nodeVar840 = ( - nodeVar843 );

	}


	if (( ( ( nodeVar237 & 1u ) == 0u ) )) {


		if (( ( nodeVar237 < 8u ) )) {

			let nodeConst162 = ( nodeVar212 - float3( 1.0, 0.0, 1.0 ) );
			nodeVar846 = nodeConst162.x;

		} else {

			let nodeConst162 = ( nodeVar212 - float3( 1.0, 0.0, 1.0 ) );
			nodeVar846 = nodeConst162.y;

		}

		nodeVar845 = nodeVar846;

	} else {


		if (( ( nodeVar237 < 8u ) )) {

			let nodeConst162 = ( nodeVar212 - float3( 1.0, 0.0, 1.0 ) );
			nodeVar847 = nodeConst162.x;

		} else {

			let nodeConst162 = ( nodeVar212 - float3( 1.0, 0.0, 1.0 ) );
			nodeVar847 = nodeConst162.y;

		}

		nodeVar845 = ( - nodeVar847 );

	}


	if (( ( ( nodeVar237 & 2u ) == 0u ) )) {


		if (( ( nodeVar237 < 4u ) )) {

			let nodeConst162 = ( nodeVar212 - float3( 1.0, 0.0, 1.0 ) );
			nodeVar849 = nodeConst162.y;

		} else {


			if (( ( ( nodeVar237 == 12u ) || ( nodeVar237 == 14u ) ) )) {

				let nodeConst162 = ( nodeVar212 - float3( 1.0, 0.0, 1.0 ) );
				nodeVar850 = nodeConst162.x;

			} else {

				let nodeConst162 = ( nodeVar212 - float3( 1.0, 0.0, 1.0 ) );
				nodeVar850 = nodeConst162.z;

			}

			nodeVar849 = nodeVar850;

		}

		nodeVar848 = nodeVar849;

	} else {


		if (( ( nodeVar237 < 4u ) )) {

			let nodeConst162 = ( nodeVar212 - float3( 1.0, 0.0, 1.0 ) );
			nodeVar851 = nodeConst162.y;

		} else {


			if (( ( ( nodeVar237 == 12u ) || ( nodeVar237 == 14u ) ) )) {

				let nodeConst162 = ( nodeVar212 - float3( 1.0, 0.0, 1.0 ) );
				nodeVar852 = nodeConst162.x;

			} else {

				let nodeConst162 = ( nodeVar212 - float3( 1.0, 0.0, 1.0 ) );
				nodeVar852 = nodeConst162.z;

			}

			nodeVar851 = nodeVar852;

		}

		nodeVar848 = ( - nodeVar851 );

	}


	if (( ( ( nodeVar241 & 1u ) == 0u ) )) {


		if (( ( nodeVar241 < 8u ) )) {

			let nodeConst163 = ( nodeVar212 - float3( 0.0, 1.0, 1.0 ) );
			nodeVar854 = nodeConst163.x;

		} else {

			let nodeConst163 = ( nodeVar212 - float3( 0.0, 1.0, 1.0 ) );
			nodeVar854 = nodeConst163.y;

		}

		nodeVar853 = nodeVar854;

	} else {


		if (( ( nodeVar241 < 8u ) )) {

			let nodeConst163 = ( nodeVar212 - float3( 0.0, 1.0, 1.0 ) );
			nodeVar855 = nodeConst163.x;

		} else {

			let nodeConst163 = ( nodeVar212 - float3( 0.0, 1.0, 1.0 ) );
			nodeVar855 = nodeConst163.y;

		}

		nodeVar853 = ( - nodeVar855 );

	}


	if (( ( ( nodeVar241 & 2u ) == 0u ) )) {


		if (( ( nodeVar241 < 4u ) )) {

			let nodeConst163 = ( nodeVar212 - float3( 0.0, 1.0, 1.0 ) );
			nodeVar857 = nodeConst163.y;

		} else {


			if (( ( ( nodeVar241 == 12u ) || ( nodeVar241 == 14u ) ) )) {

				let nodeConst163 = ( nodeVar212 - float3( 0.0, 1.0, 1.0 ) );
				nodeVar858 = nodeConst163.x;

			} else {

				let nodeConst163 = ( nodeVar212 - float3( 0.0, 1.0, 1.0 ) );
				nodeVar858 = nodeConst163.z;

			}

			nodeVar857 = nodeVar858;

		}

		nodeVar856 = nodeVar857;

	} else {


		if (( ( nodeVar241 < 4u ) )) {

			let nodeConst163 = ( nodeVar212 - float3( 0.0, 1.0, 1.0 ) );
			nodeVar859 = nodeConst163.y;

		} else {


			if (( ( ( nodeVar241 == 12u ) || ( nodeVar241 == 14u ) ) )) {

				let nodeConst163 = ( nodeVar212 - float3( 0.0, 1.0, 1.0 ) );
				nodeVar860 = nodeConst163.x;

			} else {

				let nodeConst163 = ( nodeVar212 - float3( 0.0, 1.0, 1.0 ) );
				nodeVar860 = nodeConst163.z;

			}

			nodeVar859 = nodeVar860;

		}

		nodeVar856 = ( - nodeVar859 );

	}


	if (( ( ( nodeVar245 & 1u ) == 0u ) )) {


		if (( ( nodeVar245 < 8u ) )) {

			let nodeConst164 = ( nodeVar212 - float3( 1.0, 1.0, 1.0 ) );
			nodeVar862 = nodeConst164.x;

		} else {

			let nodeConst164 = ( nodeVar212 - float3( 1.0, 1.0, 1.0 ) );
			nodeVar862 = nodeConst164.y;

		}

		nodeVar861 = nodeVar862;

	} else {


		if (( ( nodeVar245 < 8u ) )) {

			let nodeConst164 = ( nodeVar212 - float3( 1.0, 1.0, 1.0 ) );
			nodeVar863 = nodeConst164.x;

		} else {

			let nodeConst164 = ( nodeVar212 - float3( 1.0, 1.0, 1.0 ) );
			nodeVar863 = nodeConst164.y;

		}

		nodeVar861 = ( - nodeVar863 );

	}


	if (( ( ( nodeVar245 & 2u ) == 0u ) )) {


		if (( ( nodeVar245 < 4u ) )) {

			let nodeConst164 = ( nodeVar212 - float3( 1.0, 1.0, 1.0 ) );
			nodeVar865 = nodeConst164.y;

		} else {


			if (( ( ( nodeVar245 == 12u ) || ( nodeVar245 == 14u ) ) )) {

				let nodeConst164 = ( nodeVar212 - float3( 1.0, 1.0, 1.0 ) );
				nodeVar866 = nodeConst164.x;

			} else {

				let nodeConst164 = ( nodeVar212 - float3( 1.0, 1.0, 1.0 ) );
				nodeVar866 = nodeConst164.z;

			}

			nodeVar865 = nodeVar866;

		}

		nodeVar864 = nodeVar865;

	} else {


		if (( ( nodeVar245 < 4u ) )) {

			let nodeConst164 = ( nodeVar212 - float3( 1.0, 1.0, 1.0 ) );
			nodeVar867 = nodeConst164.y;

		} else {


			if (( ( ( nodeVar245 == 12u ) || ( nodeVar245 == 14u ) ) )) {

				let nodeConst164 = ( nodeVar212 - float3( 1.0, 1.0, 1.0 ) );
				nodeVar868 = nodeConst164.x;

			} else {

				let nodeConst164 = ( nodeVar212 - float3( 1.0, 1.0, 1.0 ) );
				nodeVar868 = nodeConst164.z;

			}

			nodeVar867 = nodeVar868;

		}

		nodeVar864 = ( - nodeVar867 );

	}


	if (( ( ( nodeVar252 & 1u ) == 0u ) )) {


		if (( ( nodeVar252 < 8u ) )) {

			let nodeConst165 = ( nodeVar247 - float3( 0.0, 0.0, 0.0 ) );
			nodeVar870 = nodeConst165.x;

		} else {

			let nodeConst165 = ( nodeVar247 - float3( 0.0, 0.0, 0.0 ) );
			nodeVar870 = nodeConst165.y;

		}

		nodeVar869 = nodeVar870;

	} else {


		if (( ( nodeVar252 < 8u ) )) {

			let nodeConst165 = ( nodeVar247 - float3( 0.0, 0.0, 0.0 ) );
			nodeVar871 = nodeConst165.x;

		} else {

			let nodeConst165 = ( nodeVar247 - float3( 0.0, 0.0, 0.0 ) );
			nodeVar871 = nodeConst165.y;

		}

		nodeVar869 = ( - nodeVar871 );

	}


	if (( ( ( nodeVar252 & 2u ) == 0u ) )) {


		if (( ( nodeVar252 < 4u ) )) {

			let nodeConst165 = ( nodeVar247 - float3( 0.0, 0.0, 0.0 ) );
			nodeVar873 = nodeConst165.y;

		} else {


			if (( ( ( nodeVar252 == 12u ) || ( nodeVar252 == 14u ) ) )) {

				let nodeConst165 = ( nodeVar247 - float3( 0.0, 0.0, 0.0 ) );
				nodeVar874 = nodeConst165.x;

			} else {

				let nodeConst165 = ( nodeVar247 - float3( 0.0, 0.0, 0.0 ) );
				nodeVar874 = nodeConst165.z;

			}

			nodeVar873 = nodeVar874;

		}

		nodeVar872 = nodeVar873;

	} else {


		if (( ( nodeVar252 < 4u ) )) {

			let nodeConst165 = ( nodeVar247 - float3( 0.0, 0.0, 0.0 ) );
			nodeVar875 = nodeConst165.y;

		} else {


			if (( ( ( nodeVar252 == 12u ) || ( nodeVar252 == 14u ) ) )) {

				let nodeConst165 = ( nodeVar247 - float3( 0.0, 0.0, 0.0 ) );
				nodeVar876 = nodeConst165.x;

			} else {

				let nodeConst165 = ( nodeVar247 - float3( 0.0, 0.0, 0.0 ) );
				nodeVar876 = nodeConst165.z;

			}

			nodeVar875 = nodeVar876;

		}

		nodeVar872 = ( - nodeVar875 );

	}


	if (( ( ( nodeVar256 & 1u ) == 0u ) )) {


		if (( ( nodeVar256 < 8u ) )) {

			let nodeConst166 = ( nodeVar247 - float3( 1.0, 0.0, 0.0 ) );
			nodeVar878 = nodeConst166.x;

		} else {

			let nodeConst166 = ( nodeVar247 - float3( 1.0, 0.0, 0.0 ) );
			nodeVar878 = nodeConst166.y;

		}

		nodeVar877 = nodeVar878;

	} else {


		if (( ( nodeVar256 < 8u ) )) {

			let nodeConst166 = ( nodeVar247 - float3( 1.0, 0.0, 0.0 ) );
			nodeVar879 = nodeConst166.x;

		} else {

			let nodeConst166 = ( nodeVar247 - float3( 1.0, 0.0, 0.0 ) );
			nodeVar879 = nodeConst166.y;

		}

		nodeVar877 = ( - nodeVar879 );

	}


	if (( ( ( nodeVar256 & 2u ) == 0u ) )) {


		if (( ( nodeVar256 < 4u ) )) {

			let nodeConst166 = ( nodeVar247 - float3( 1.0, 0.0, 0.0 ) );
			nodeVar881 = nodeConst166.y;

		} else {


			if (( ( ( nodeVar256 == 12u ) || ( nodeVar256 == 14u ) ) )) {

				let nodeConst166 = ( nodeVar247 - float3( 1.0, 0.0, 0.0 ) );
				nodeVar882 = nodeConst166.x;

			} else {

				let nodeConst166 = ( nodeVar247 - float3( 1.0, 0.0, 0.0 ) );
				nodeVar882 = nodeConst166.z;

			}

			nodeVar881 = nodeVar882;

		}

		nodeVar880 = nodeVar881;

	} else {


		if (( ( nodeVar256 < 4u ) )) {

			let nodeConst166 = ( nodeVar247 - float3( 1.0, 0.0, 0.0 ) );
			nodeVar883 = nodeConst166.y;

		} else {


			if (( ( ( nodeVar256 == 12u ) || ( nodeVar256 == 14u ) ) )) {

				let nodeConst166 = ( nodeVar247 - float3( 1.0, 0.0, 0.0 ) );
				nodeVar884 = nodeConst166.x;

			} else {

				let nodeConst166 = ( nodeVar247 - float3( 1.0, 0.0, 0.0 ) );
				nodeVar884 = nodeConst166.z;

			}

			nodeVar883 = nodeVar884;

		}

		nodeVar880 = ( - nodeVar883 );

	}


	if (( ( ( nodeVar260 & 1u ) == 0u ) )) {


		if (( ( nodeVar260 < 8u ) )) {

			let nodeConst167 = ( nodeVar247 - float3( 0.0, 1.0, 0.0 ) );
			nodeVar886 = nodeConst167.x;

		} else {

			let nodeConst167 = ( nodeVar247 - float3( 0.0, 1.0, 0.0 ) );
			nodeVar886 = nodeConst167.y;

		}

		nodeVar885 = nodeVar886;

	} else {


		if (( ( nodeVar260 < 8u ) )) {

			let nodeConst167 = ( nodeVar247 - float3( 0.0, 1.0, 0.0 ) );
			nodeVar887 = nodeConst167.x;

		} else {

			let nodeConst167 = ( nodeVar247 - float3( 0.0, 1.0, 0.0 ) );
			nodeVar887 = nodeConst167.y;

		}

		nodeVar885 = ( - nodeVar887 );

	}


	if (( ( ( nodeVar260 & 2u ) == 0u ) )) {


		if (( ( nodeVar260 < 4u ) )) {

			let nodeConst167 = ( nodeVar247 - float3( 0.0, 1.0, 0.0 ) );
			nodeVar889 = nodeConst167.y;

		} else {


			if (( ( ( nodeVar260 == 12u ) || ( nodeVar260 == 14u ) ) )) {

				let nodeConst167 = ( nodeVar247 - float3( 0.0, 1.0, 0.0 ) );
				nodeVar890 = nodeConst167.x;

			} else {

				let nodeConst167 = ( nodeVar247 - float3( 0.0, 1.0, 0.0 ) );
				nodeVar890 = nodeConst167.z;

			}

			nodeVar889 = nodeVar890;

		}

		nodeVar888 = nodeVar889;

	} else {


		if (( ( nodeVar260 < 4u ) )) {

			let nodeConst167 = ( nodeVar247 - float3( 0.0, 1.0, 0.0 ) );
			nodeVar891 = nodeConst167.y;

		} else {


			if (( ( ( nodeVar260 == 12u ) || ( nodeVar260 == 14u ) ) )) {

				let nodeConst167 = ( nodeVar247 - float3( 0.0, 1.0, 0.0 ) );
				nodeVar892 = nodeConst167.x;

			} else {

				let nodeConst167 = ( nodeVar247 - float3( 0.0, 1.0, 0.0 ) );
				nodeVar892 = nodeConst167.z;

			}

			nodeVar891 = nodeVar892;

		}

		nodeVar888 = ( - nodeVar891 );

	}


	if (( ( ( nodeVar264 & 1u ) == 0u ) )) {


		if (( ( nodeVar264 < 8u ) )) {

			let nodeConst168 = ( nodeVar247 - float3( 1.0, 1.0, 0.0 ) );
			nodeVar894 = nodeConst168.x;

		} else {

			let nodeConst168 = ( nodeVar247 - float3( 1.0, 1.0, 0.0 ) );
			nodeVar894 = nodeConst168.y;

		}

		nodeVar893 = nodeVar894;

	} else {


		if (( ( nodeVar264 < 8u ) )) {

			let nodeConst168 = ( nodeVar247 - float3( 1.0, 1.0, 0.0 ) );
			nodeVar895 = nodeConst168.x;

		} else {

			let nodeConst168 = ( nodeVar247 - float3( 1.0, 1.0, 0.0 ) );
			nodeVar895 = nodeConst168.y;

		}

		nodeVar893 = ( - nodeVar895 );

	}


	if (( ( ( nodeVar264 & 2u ) == 0u ) )) {


		if (( ( nodeVar264 < 4u ) )) {

			let nodeConst168 = ( nodeVar247 - float3( 1.0, 1.0, 0.0 ) );
			nodeVar897 = nodeConst168.y;

		} else {


			if (( ( ( nodeVar264 == 12u ) || ( nodeVar264 == 14u ) ) )) {

				let nodeConst168 = ( nodeVar247 - float3( 1.0, 1.0, 0.0 ) );
				nodeVar898 = nodeConst168.x;

			} else {

				let nodeConst168 = ( nodeVar247 - float3( 1.0, 1.0, 0.0 ) );
				nodeVar898 = nodeConst168.z;

			}

			nodeVar897 = nodeVar898;

		}

		nodeVar896 = nodeVar897;

	} else {


		if (( ( nodeVar264 < 4u ) )) {

			let nodeConst168 = ( nodeVar247 - float3( 1.0, 1.0, 0.0 ) );
			nodeVar899 = nodeConst168.y;

		} else {


			if (( ( ( nodeVar264 == 12u ) || ( nodeVar264 == 14u ) ) )) {

				let nodeConst168 = ( nodeVar247 - float3( 1.0, 1.0, 0.0 ) );
				nodeVar900 = nodeConst168.x;

			} else {

				let nodeConst168 = ( nodeVar247 - float3( 1.0, 1.0, 0.0 ) );
				nodeVar900 = nodeConst168.z;

			}

			nodeVar899 = nodeVar900;

		}

		nodeVar896 = ( - nodeVar899 );

	}


	if (( ( ( nodeVar268 & 1u ) == 0u ) )) {


		if (( ( nodeVar268 < 8u ) )) {

			let nodeConst169 = ( nodeVar247 - float3( 0.0, 0.0, 1.0 ) );
			nodeVar902 = nodeConst169.x;

		} else {

			let nodeConst169 = ( nodeVar247 - float3( 0.0, 0.0, 1.0 ) );
			nodeVar902 = nodeConst169.y;

		}

		nodeVar901 = nodeVar902;

	} else {


		if (( ( nodeVar268 < 8u ) )) {

			let nodeConst169 = ( nodeVar247 - float3( 0.0, 0.0, 1.0 ) );
			nodeVar903 = nodeConst169.x;

		} else {

			let nodeConst169 = ( nodeVar247 - float3( 0.0, 0.0, 1.0 ) );
			nodeVar903 = nodeConst169.y;

		}

		nodeVar901 = ( - nodeVar903 );

	}


	if (( ( ( nodeVar268 & 2u ) == 0u ) )) {


		if (( ( nodeVar268 < 4u ) )) {

			let nodeConst169 = ( nodeVar247 - float3( 0.0, 0.0, 1.0 ) );
			nodeVar905 = nodeConst169.y;

		} else {


			if (( ( ( nodeVar268 == 12u ) || ( nodeVar268 == 14u ) ) )) {

				let nodeConst169 = ( nodeVar247 - float3( 0.0, 0.0, 1.0 ) );
				nodeVar906 = nodeConst169.x;

			} else {

				let nodeConst169 = ( nodeVar247 - float3( 0.0, 0.0, 1.0 ) );
				nodeVar906 = nodeConst169.z;

			}

			nodeVar905 = nodeVar906;

		}

		nodeVar904 = nodeVar905;

	} else {


		if (( ( nodeVar268 < 4u ) )) {

			let nodeConst169 = ( nodeVar247 - float3( 0.0, 0.0, 1.0 ) );
			nodeVar907 = nodeConst169.y;

		} else {


			if (( ( ( nodeVar268 == 12u ) || ( nodeVar268 == 14u ) ) )) {

				let nodeConst169 = ( nodeVar247 - float3( 0.0, 0.0, 1.0 ) );
				nodeVar908 = nodeConst169.x;

			} else {

				let nodeConst169 = ( nodeVar247 - float3( 0.0, 0.0, 1.0 ) );
				nodeVar908 = nodeConst169.z;

			}

			nodeVar907 = nodeVar908;

		}

		nodeVar904 = ( - nodeVar907 );

	}


	if (( ( ( nodeVar272 & 1u ) == 0u ) )) {


		if (( ( nodeVar272 < 8u ) )) {

			let nodeConst170 = ( nodeVar247 - float3( 1.0, 0.0, 1.0 ) );
			nodeVar910 = nodeConst170.x;

		} else {

			let nodeConst170 = ( nodeVar247 - float3( 1.0, 0.0, 1.0 ) );
			nodeVar910 = nodeConst170.y;

		}

		nodeVar909 = nodeVar910;

	} else {


		if (( ( nodeVar272 < 8u ) )) {

			let nodeConst170 = ( nodeVar247 - float3( 1.0, 0.0, 1.0 ) );
			nodeVar911 = nodeConst170.x;

		} else {

			let nodeConst170 = ( nodeVar247 - float3( 1.0, 0.0, 1.0 ) );
			nodeVar911 = nodeConst170.y;

		}

		nodeVar909 = ( - nodeVar911 );

	}


	if (( ( ( nodeVar272 & 2u ) == 0u ) )) {


		if (( ( nodeVar272 < 4u ) )) {

			let nodeConst170 = ( nodeVar247 - float3( 1.0, 0.0, 1.0 ) );
			nodeVar913 = nodeConst170.y;

		} else {


			if (( ( ( nodeVar272 == 12u ) || ( nodeVar272 == 14u ) ) )) {

				let nodeConst170 = ( nodeVar247 - float3( 1.0, 0.0, 1.0 ) );
				nodeVar914 = nodeConst170.x;

			} else {

				let nodeConst170 = ( nodeVar247 - float3( 1.0, 0.0, 1.0 ) );
				nodeVar914 = nodeConst170.z;

			}

			nodeVar913 = nodeVar914;

		}

		nodeVar912 = nodeVar913;

	} else {


		if (( ( nodeVar272 < 4u ) )) {

			let nodeConst170 = ( nodeVar247 - float3( 1.0, 0.0, 1.0 ) );
			nodeVar915 = nodeConst170.y;

		} else {


			if (( ( ( nodeVar272 == 12u ) || ( nodeVar272 == 14u ) ) )) {

				let nodeConst170 = ( nodeVar247 - float3( 1.0, 0.0, 1.0 ) );
				nodeVar916 = nodeConst170.x;

			} else {

				let nodeConst170 = ( nodeVar247 - float3( 1.0, 0.0, 1.0 ) );
				nodeVar916 = nodeConst170.z;

			}

			nodeVar915 = nodeVar916;

		}

		nodeVar912 = ( - nodeVar915 );

	}


	if (( ( ( nodeVar276 & 1u ) == 0u ) )) {


		if (( ( nodeVar276 < 8u ) )) {

			let nodeConst171 = ( nodeVar247 - float3( 0.0, 1.0, 1.0 ) );
			nodeVar918 = nodeConst171.x;

		} else {

			let nodeConst171 = ( nodeVar247 - float3( 0.0, 1.0, 1.0 ) );
			nodeVar918 = nodeConst171.y;

		}

		nodeVar917 = nodeVar918;

	} else {


		if (( ( nodeVar276 < 8u ) )) {

			let nodeConst171 = ( nodeVar247 - float3( 0.0, 1.0, 1.0 ) );
			nodeVar919 = nodeConst171.x;

		} else {

			let nodeConst171 = ( nodeVar247 - float3( 0.0, 1.0, 1.0 ) );
			nodeVar919 = nodeConst171.y;

		}

		nodeVar917 = ( - nodeVar919 );

	}


	if (( ( ( nodeVar276 & 2u ) == 0u ) )) {


		if (( ( nodeVar276 < 4u ) )) {

			let nodeConst171 = ( nodeVar247 - float3( 0.0, 1.0, 1.0 ) );
			nodeVar921 = nodeConst171.y;

		} else {


			if (( ( ( nodeVar276 == 12u ) || ( nodeVar276 == 14u ) ) )) {

				let nodeConst171 = ( nodeVar247 - float3( 0.0, 1.0, 1.0 ) );
				nodeVar922 = nodeConst171.x;

			} else {

				let nodeConst171 = ( nodeVar247 - float3( 0.0, 1.0, 1.0 ) );
				nodeVar922 = nodeConst171.z;

			}

			nodeVar921 = nodeVar922;

		}

		nodeVar920 = nodeVar921;

	} else {


		if (( ( nodeVar276 < 4u ) )) {

			let nodeConst171 = ( nodeVar247 - float3( 0.0, 1.0, 1.0 ) );
			nodeVar923 = nodeConst171.y;

		} else {


			if (( ( ( nodeVar276 == 12u ) || ( nodeVar276 == 14u ) ) )) {

				let nodeConst171 = ( nodeVar247 - float3( 0.0, 1.0, 1.0 ) );
				nodeVar924 = nodeConst171.x;

			} else {

				let nodeConst171 = ( nodeVar247 - float3( 0.0, 1.0, 1.0 ) );
				nodeVar924 = nodeConst171.z;

			}

			nodeVar923 = nodeVar924;

		}

		nodeVar920 = ( - nodeVar923 );

	}


	if (( ( ( nodeVar280 & 1u ) == 0u ) )) {


		if (( ( nodeVar280 < 8u ) )) {

			let nodeConst172 = ( nodeVar247 - float3( 1.0, 1.0, 1.0 ) );
			nodeVar926 = nodeConst172.x;

		} else {

			let nodeConst172 = ( nodeVar247 - float3( 1.0, 1.0, 1.0 ) );
			nodeVar926 = nodeConst172.y;

		}

		nodeVar925 = nodeVar926;

	} else {


		if (( ( nodeVar280 < 8u ) )) {

			let nodeConst172 = ( nodeVar247 - float3( 1.0, 1.0, 1.0 ) );
			nodeVar927 = nodeConst172.x;

		} else {

			let nodeConst172 = ( nodeVar247 - float3( 1.0, 1.0, 1.0 ) );
			nodeVar927 = nodeConst172.y;

		}

		nodeVar925 = ( - nodeVar927 );

	}


	if (( ( ( nodeVar280 & 2u ) == 0u ) )) {


		if (( ( nodeVar280 < 4u ) )) {

			let nodeConst172 = ( nodeVar247 - float3( 1.0, 1.0, 1.0 ) );
			nodeVar929 = nodeConst172.y;

		} else {


			if (( ( ( nodeVar280 == 12u ) || ( nodeVar280 == 14u ) ) )) {

				let nodeConst172 = ( nodeVar247 - float3( 1.0, 1.0, 1.0 ) );
				nodeVar930 = nodeConst172.x;

			} else {

				let nodeConst172 = ( nodeVar247 - float3( 1.0, 1.0, 1.0 ) );
				nodeVar930 = nodeConst172.z;

			}

			nodeVar929 = nodeVar930;

		}

		nodeVar928 = nodeVar929;

	} else {


		if (( ( nodeVar280 < 4u ) )) {

			let nodeConst172 = ( nodeVar247 - float3( 1.0, 1.0, 1.0 ) );
			nodeVar931 = nodeConst172.y;

		} else {


			if (( ( ( nodeVar280 == 12u ) || ( nodeVar280 == 14u ) ) )) {

				let nodeConst172 = ( nodeVar247 - float3( 1.0, 1.0, 1.0 ) );
				nodeVar932 = nodeConst172.x;

			} else {

				let nodeConst172 = ( nodeVar247 - float3( 1.0, 1.0, 1.0 ) );
				nodeVar932 = nodeConst172.z;

			}

			nodeVar931 = nodeVar932;

		}

		nodeVar928 = ( - nodeVar931 );

	}


	if (( ( ( nodeVar287 & 1u ) == 0u ) )) {


		if (( ( nodeVar287 < 8u ) )) {

			let nodeConst173 = ( nodeVar282 - float3( 0.0, 0.0, 0.0 ) );
			nodeVar934 = nodeConst173.x;

		} else {

			let nodeConst173 = ( nodeVar282 - float3( 0.0, 0.0, 0.0 ) );
			nodeVar934 = nodeConst173.y;

		}

		nodeVar933 = nodeVar934;

	} else {


		if (( ( nodeVar287 < 8u ) )) {

			let nodeConst173 = ( nodeVar282 - float3( 0.0, 0.0, 0.0 ) );
			nodeVar935 = nodeConst173.x;

		} else {

			let nodeConst173 = ( nodeVar282 - float3( 0.0, 0.0, 0.0 ) );
			nodeVar935 = nodeConst173.y;

		}

		nodeVar933 = ( - nodeVar935 );

	}


	if (( ( ( nodeVar287 & 2u ) == 0u ) )) {


		if (( ( nodeVar287 < 4u ) )) {

			let nodeConst173 = ( nodeVar282 - float3( 0.0, 0.0, 0.0 ) );
			nodeVar937 = nodeConst173.y;

		} else {


			if (( ( ( nodeVar287 == 12u ) || ( nodeVar287 == 14u ) ) )) {

				let nodeConst173 = ( nodeVar282 - float3( 0.0, 0.0, 0.0 ) );
				nodeVar938 = nodeConst173.x;

			} else {

				let nodeConst173 = ( nodeVar282 - float3( 0.0, 0.0, 0.0 ) );
				nodeVar938 = nodeConst173.z;

			}

			nodeVar937 = nodeVar938;

		}

		nodeVar936 = nodeVar937;

	} else {


		if (( ( nodeVar287 < 4u ) )) {

			let nodeConst173 = ( nodeVar282 - float3( 0.0, 0.0, 0.0 ) );
			nodeVar939 = nodeConst173.y;

		} else {


			if (( ( ( nodeVar287 == 12u ) || ( nodeVar287 == 14u ) ) )) {

				let nodeConst173 = ( nodeVar282 - float3( 0.0, 0.0, 0.0 ) );
				nodeVar940 = nodeConst173.x;

			} else {

				let nodeConst173 = ( nodeVar282 - float3( 0.0, 0.0, 0.0 ) );
				nodeVar940 = nodeConst173.z;

			}

			nodeVar939 = nodeVar940;

		}

		nodeVar936 = ( - nodeVar939 );

	}


	if (( ( ( nodeVar291 & 1u ) == 0u ) )) {


		if (( ( nodeVar291 < 8u ) )) {

			let nodeConst174 = ( nodeVar282 - float3( 1.0, 0.0, 0.0 ) );
			nodeVar942 = nodeConst174.x;

		} else {

			let nodeConst174 = ( nodeVar282 - float3( 1.0, 0.0, 0.0 ) );
			nodeVar942 = nodeConst174.y;

		}

		nodeVar941 = nodeVar942;

	} else {


		if (( ( nodeVar291 < 8u ) )) {

			let nodeConst174 = ( nodeVar282 - float3( 1.0, 0.0, 0.0 ) );
			nodeVar943 = nodeConst174.x;

		} else {

			let nodeConst174 = ( nodeVar282 - float3( 1.0, 0.0, 0.0 ) );
			nodeVar943 = nodeConst174.y;

		}

		nodeVar941 = ( - nodeVar943 );

	}


	if (( ( ( nodeVar291 & 2u ) == 0u ) )) {


		if (( ( nodeVar291 < 4u ) )) {

			let nodeConst174 = ( nodeVar282 - float3( 1.0, 0.0, 0.0 ) );
			nodeVar945 = nodeConst174.y;

		} else {


			if (( ( ( nodeVar291 == 12u ) || ( nodeVar291 == 14u ) ) )) {

				let nodeConst174 = ( nodeVar282 - float3( 1.0, 0.0, 0.0 ) );
				nodeVar946 = nodeConst174.x;

			} else {

				let nodeConst174 = ( nodeVar282 - float3( 1.0, 0.0, 0.0 ) );
				nodeVar946 = nodeConst174.z;

			}

			nodeVar945 = nodeVar946;

		}

		nodeVar944 = nodeVar945;

	} else {


		if (( ( nodeVar291 < 4u ) )) {

			let nodeConst174 = ( nodeVar282 - float3( 1.0, 0.0, 0.0 ) );
			nodeVar947 = nodeConst174.y;

		} else {


			if (( ( ( nodeVar291 == 12u ) || ( nodeVar291 == 14u ) ) )) {

				let nodeConst174 = ( nodeVar282 - float3( 1.0, 0.0, 0.0 ) );
				nodeVar948 = nodeConst174.x;

			} else {

				let nodeConst174 = ( nodeVar282 - float3( 1.0, 0.0, 0.0 ) );
				nodeVar948 = nodeConst174.z;

			}

			nodeVar947 = nodeVar948;

		}

		nodeVar944 = ( - nodeVar947 );

	}


	if (( ( ( nodeVar295 & 1u ) == 0u ) )) {


		if (( ( nodeVar295 < 8u ) )) {

			let nodeConst175 = ( nodeVar282 - float3( 0.0, 1.0, 0.0 ) );
			nodeVar950 = nodeConst175.x;

		} else {

			let nodeConst175 = ( nodeVar282 - float3( 0.0, 1.0, 0.0 ) );
			nodeVar950 = nodeConst175.y;

		}

		nodeVar949 = nodeVar950;

	} else {


		if (( ( nodeVar295 < 8u ) )) {

			let nodeConst175 = ( nodeVar282 - float3( 0.0, 1.0, 0.0 ) );
			nodeVar951 = nodeConst175.x;

		} else {

			let nodeConst175 = ( nodeVar282 - float3( 0.0, 1.0, 0.0 ) );
			nodeVar951 = nodeConst175.y;

		}

		nodeVar949 = ( - nodeVar951 );

	}


	if (( ( ( nodeVar295 & 2u ) == 0u ) )) {


		if (( ( nodeVar295 < 4u ) )) {

			let nodeConst175 = ( nodeVar282 - float3( 0.0, 1.0, 0.0 ) );
			nodeVar953 = nodeConst175.y;

		} else {


			if (( ( ( nodeVar295 == 12u ) || ( nodeVar295 == 14u ) ) )) {

				let nodeConst175 = ( nodeVar282 - float3( 0.0, 1.0, 0.0 ) );
				nodeVar954 = nodeConst175.x;

			} else {

				let nodeConst175 = ( nodeVar282 - float3( 0.0, 1.0, 0.0 ) );
				nodeVar954 = nodeConst175.z;

			}

			nodeVar953 = nodeVar954;

		}

		nodeVar952 = nodeVar953;

	} else {


		if (( ( nodeVar295 < 4u ) )) {

			let nodeConst175 = ( nodeVar282 - float3( 0.0, 1.0, 0.0 ) );
			nodeVar955 = nodeConst175.y;

		} else {


			if (( ( ( nodeVar295 == 12u ) || ( nodeVar295 == 14u ) ) )) {

				let nodeConst175 = ( nodeVar282 - float3( 0.0, 1.0, 0.0 ) );
				nodeVar956 = nodeConst175.x;

			} else {

				let nodeConst175 = ( nodeVar282 - float3( 0.0, 1.0, 0.0 ) );
				nodeVar956 = nodeConst175.z;

			}

			nodeVar955 = nodeVar956;

		}

		nodeVar952 = ( - nodeVar955 );

	}


	if (( ( ( nodeVar299 & 1u ) == 0u ) )) {


		if (( ( nodeVar299 < 8u ) )) {

			let nodeConst176 = ( nodeVar282 - float3( 1.0, 1.0, 0.0 ) );
			nodeVar958 = nodeConst176.x;

		} else {

			let nodeConst176 = ( nodeVar282 - float3( 1.0, 1.0, 0.0 ) );
			nodeVar958 = nodeConst176.y;

		}

		nodeVar957 = nodeVar958;

	} else {


		if (( ( nodeVar299 < 8u ) )) {

			let nodeConst176 = ( nodeVar282 - float3( 1.0, 1.0, 0.0 ) );
			nodeVar959 = nodeConst176.x;

		} else {

			let nodeConst176 = ( nodeVar282 - float3( 1.0, 1.0, 0.0 ) );
			nodeVar959 = nodeConst176.y;

		}

		nodeVar957 = ( - nodeVar959 );

	}


	if (( ( ( nodeVar299 & 2u ) == 0u ) )) {


		if (( ( nodeVar299 < 4u ) )) {

			let nodeConst176 = ( nodeVar282 - float3( 1.0, 1.0, 0.0 ) );
			nodeVar961 = nodeConst176.y;

		} else {


			if (( ( ( nodeVar299 == 12u ) || ( nodeVar299 == 14u ) ) )) {

				let nodeConst176 = ( nodeVar282 - float3( 1.0, 1.0, 0.0 ) );
				nodeVar962 = nodeConst176.x;

			} else {

				let nodeConst176 = ( nodeVar282 - float3( 1.0, 1.0, 0.0 ) );
				nodeVar962 = nodeConst176.z;

			}

			nodeVar961 = nodeVar962;

		}

		nodeVar960 = nodeVar961;

	} else {


		if (( ( nodeVar299 < 4u ) )) {

			let nodeConst176 = ( nodeVar282 - float3( 1.0, 1.0, 0.0 ) );
			nodeVar963 = nodeConst176.y;

		} else {


			if (( ( ( nodeVar299 == 12u ) || ( nodeVar299 == 14u ) ) )) {

				let nodeConst176 = ( nodeVar282 - float3( 1.0, 1.0, 0.0 ) );
				nodeVar964 = nodeConst176.x;

			} else {

				let nodeConst176 = ( nodeVar282 - float3( 1.0, 1.0, 0.0 ) );
				nodeVar964 = nodeConst176.z;

			}

			nodeVar963 = nodeVar964;

		}

		nodeVar960 = ( - nodeVar963 );

	}


	if (( ( ( nodeVar303 & 1u ) == 0u ) )) {


		if (( ( nodeVar303 < 8u ) )) {

			let nodeConst177 = ( nodeVar282 - float3( 0.0, 0.0, 1.0 ) );
			nodeVar966 = nodeConst177.x;

		} else {

			let nodeConst177 = ( nodeVar282 - float3( 0.0, 0.0, 1.0 ) );
			nodeVar966 = nodeConst177.y;

		}

		nodeVar965 = nodeVar966;

	} else {


		if (( ( nodeVar303 < 8u ) )) {

			let nodeConst177 = ( nodeVar282 - float3( 0.0, 0.0, 1.0 ) );
			nodeVar967 = nodeConst177.x;

		} else {

			let nodeConst177 = ( nodeVar282 - float3( 0.0, 0.0, 1.0 ) );
			nodeVar967 = nodeConst177.y;

		}

		nodeVar965 = ( - nodeVar967 );

	}


	if (( ( ( nodeVar303 & 2u ) == 0u ) )) {


		if (( ( nodeVar303 < 4u ) )) {

			let nodeConst177 = ( nodeVar282 - float3( 0.0, 0.0, 1.0 ) );
			nodeVar969 = nodeConst177.y;

		} else {


			if (( ( ( nodeVar303 == 12u ) || ( nodeVar303 == 14u ) ) )) {

				let nodeConst177 = ( nodeVar282 - float3( 0.0, 0.0, 1.0 ) );
				nodeVar970 = nodeConst177.x;

			} else {

				let nodeConst177 = ( nodeVar282 - float3( 0.0, 0.0, 1.0 ) );
				nodeVar970 = nodeConst177.z;

			}

			nodeVar969 = nodeVar970;

		}

		nodeVar968 = nodeVar969;

	} else {


		if (( ( nodeVar303 < 4u ) )) {

			let nodeConst177 = ( nodeVar282 - float3( 0.0, 0.0, 1.0 ) );
			nodeVar971 = nodeConst177.y;

		} else {


			if (( ( ( nodeVar303 == 12u ) || ( nodeVar303 == 14u ) ) )) {

				let nodeConst177 = ( nodeVar282 - float3( 0.0, 0.0, 1.0 ) );
				nodeVar972 = nodeConst177.x;

			} else {

				let nodeConst177 = ( nodeVar282 - float3( 0.0, 0.0, 1.0 ) );
				nodeVar972 = nodeConst177.z;

			}

			nodeVar971 = nodeVar972;

		}

		nodeVar968 = ( - nodeVar971 );

	}


	if (( ( ( nodeVar307 & 1u ) == 0u ) )) {


		if (( ( nodeVar307 < 8u ) )) {

			let nodeConst178 = ( nodeVar282 - float3( 1.0, 0.0, 1.0 ) );
			nodeVar974 = nodeConst178.x;

		} else {

			let nodeConst178 = ( nodeVar282 - float3( 1.0, 0.0, 1.0 ) );
			nodeVar974 = nodeConst178.y;

		}

		nodeVar973 = nodeVar974;

	} else {


		if (( ( nodeVar307 < 8u ) )) {

			let nodeConst178 = ( nodeVar282 - float3( 1.0, 0.0, 1.0 ) );
			nodeVar975 = nodeConst178.x;

		} else {

			let nodeConst178 = ( nodeVar282 - float3( 1.0, 0.0, 1.0 ) );
			nodeVar975 = nodeConst178.y;

		}

		nodeVar973 = ( - nodeVar975 );

	}


	if (( ( ( nodeVar307 & 2u ) == 0u ) )) {


		if (( ( nodeVar307 < 4u ) )) {

			let nodeConst178 = ( nodeVar282 - float3( 1.0, 0.0, 1.0 ) );
			nodeVar977 = nodeConst178.y;

		} else {


			if (( ( ( nodeVar307 == 12u ) || ( nodeVar307 == 14u ) ) )) {

				let nodeConst178 = ( nodeVar282 - float3( 1.0, 0.0, 1.0 ) );
				nodeVar978 = nodeConst178.x;

			} else {

				let nodeConst178 = ( nodeVar282 - float3( 1.0, 0.0, 1.0 ) );
				nodeVar978 = nodeConst178.z;

			}

			nodeVar977 = nodeVar978;

		}

		nodeVar976 = nodeVar977;

	} else {


		if (( ( nodeVar307 < 4u ) )) {

			let nodeConst178 = ( nodeVar282 - float3( 1.0, 0.0, 1.0 ) );
			nodeVar979 = nodeConst178.y;

		} else {


			if (( ( ( nodeVar307 == 12u ) || ( nodeVar307 == 14u ) ) )) {

				let nodeConst178 = ( nodeVar282 - float3( 1.0, 0.0, 1.0 ) );
				nodeVar980 = nodeConst178.x;

			} else {

				let nodeConst178 = ( nodeVar282 - float3( 1.0, 0.0, 1.0 ) );
				nodeVar980 = nodeConst178.z;

			}

			nodeVar979 = nodeVar980;

		}

		nodeVar976 = ( - nodeVar979 );

	}


	if (( ( ( nodeVar311 & 1u ) == 0u ) )) {


		if (( ( nodeVar311 < 8u ) )) {

			let nodeConst179 = ( nodeVar282 - float3( 0.0, 1.0, 1.0 ) );
			nodeVar982 = nodeConst179.x;

		} else {

			let nodeConst179 = ( nodeVar282 - float3( 0.0, 1.0, 1.0 ) );
			nodeVar982 = nodeConst179.y;

		}

		nodeVar981 = nodeVar982;

	} else {


		if (( ( nodeVar311 < 8u ) )) {

			let nodeConst179 = ( nodeVar282 - float3( 0.0, 1.0, 1.0 ) );
			nodeVar983 = nodeConst179.x;

		} else {

			let nodeConst179 = ( nodeVar282 - float3( 0.0, 1.0, 1.0 ) );
			nodeVar983 = nodeConst179.y;

		}

		nodeVar981 = ( - nodeVar983 );

	}


	if (( ( ( nodeVar311 & 2u ) == 0u ) )) {


		if (( ( nodeVar311 < 4u ) )) {

			let nodeConst179 = ( nodeVar282 - float3( 0.0, 1.0, 1.0 ) );
			nodeVar985 = nodeConst179.y;

		} else {


			if (( ( ( nodeVar311 == 12u ) || ( nodeVar311 == 14u ) ) )) {

				let nodeConst179 = ( nodeVar282 - float3( 0.0, 1.0, 1.0 ) );
				nodeVar986 = nodeConst179.x;

			} else {

				let nodeConst179 = ( nodeVar282 - float3( 0.0, 1.0, 1.0 ) );
				nodeVar986 = nodeConst179.z;

			}

			nodeVar985 = nodeVar986;

		}

		nodeVar984 = nodeVar985;

	} else {


		if (( ( nodeVar311 < 4u ) )) {

			let nodeConst179 = ( nodeVar282 - float3( 0.0, 1.0, 1.0 ) );
			nodeVar987 = nodeConst179.y;

		} else {


			if (( ( ( nodeVar311 == 12u ) || ( nodeVar311 == 14u ) ) )) {

				let nodeConst179 = ( nodeVar282 - float3( 0.0, 1.0, 1.0 ) );
				nodeVar988 = nodeConst179.x;

			} else {

				let nodeConst179 = ( nodeVar282 - float3( 0.0, 1.0, 1.0 ) );
				nodeVar988 = nodeConst179.z;

			}

			nodeVar987 = nodeVar988;

		}

		nodeVar984 = ( - nodeVar987 );

	}


	if (( ( ( nodeVar315 & 1u ) == 0u ) )) {


		if (( ( nodeVar315 < 8u ) )) {

			let nodeConst180 = ( nodeVar282 - float3( 1.0, 1.0, 1.0 ) );
			nodeVar990 = nodeConst180.x;

		} else {

			let nodeConst180 = ( nodeVar282 - float3( 1.0, 1.0, 1.0 ) );
			nodeVar990 = nodeConst180.y;

		}

		nodeVar989 = nodeVar990;

	} else {


		if (( ( nodeVar315 < 8u ) )) {

			let nodeConst180 = ( nodeVar282 - float3( 1.0, 1.0, 1.0 ) );
			nodeVar991 = nodeConst180.x;

		} else {

			let nodeConst180 = ( nodeVar282 - float3( 1.0, 1.0, 1.0 ) );
			nodeVar991 = nodeConst180.y;

		}

		nodeVar989 = ( - nodeVar991 );

	}


	if (( ( ( nodeVar315 & 2u ) == 0u ) )) {


		if (( ( nodeVar315 < 4u ) )) {

			let nodeConst180 = ( nodeVar282 - float3( 1.0, 1.0, 1.0 ) );
			nodeVar993 = nodeConst180.y;

		} else {


			if (( ( ( nodeVar315 == 12u ) || ( nodeVar315 == 14u ) ) )) {

				let nodeConst180 = ( nodeVar282 - float3( 1.0, 1.0, 1.0 ) );
				nodeVar994 = nodeConst180.x;

			} else {

				let nodeConst180 = ( nodeVar282 - float3( 1.0, 1.0, 1.0 ) );
				nodeVar994 = nodeConst180.z;

			}

			nodeVar993 = nodeVar994;

		}

		nodeVar992 = nodeVar993;

	} else {


		if (( ( nodeVar315 < 4u ) )) {

			let nodeConst180 = ( nodeVar282 - float3( 1.0, 1.0, 1.0 ) );
			nodeVar995 = nodeConst180.y;

		} else {


			if (( ( ( nodeVar315 == 12u ) || ( nodeVar315 == 14u ) ) )) {

				let nodeConst180 = ( nodeVar282 - float3( 1.0, 1.0, 1.0 ) );
				nodeVar996 = nodeConst180.x;

			} else {

				let nodeConst180 = ( nodeVar282 - float3( 1.0, 1.0, 1.0 ) );
				nodeVar996 = nodeConst180.z;

			}

			nodeVar995 = nodeVar996;

		}

		nodeVar992 = ( - nodeVar995 );

	}


	if (( ( ( nodeVar322 & 1u ) == 0u ) )) {


		if (( ( nodeVar322 < 8u ) )) {

			let nodeConst181 = ( nodeVar317 - float3( 0.0, 0.0, 0.0 ) );
			nodeVar998 = nodeConst181.x;

		} else {

			let nodeConst181 = ( nodeVar317 - float3( 0.0, 0.0, 0.0 ) );
			nodeVar998 = nodeConst181.y;

		}

		nodeVar997 = nodeVar998;

	} else {


		if (( ( nodeVar322 < 8u ) )) {

			let nodeConst181 = ( nodeVar317 - float3( 0.0, 0.0, 0.0 ) );
			nodeVar999 = nodeConst181.x;

		} else {

			let nodeConst181 = ( nodeVar317 - float3( 0.0, 0.0, 0.0 ) );
			nodeVar999 = nodeConst181.y;

		}

		nodeVar997 = ( - nodeVar999 );

	}


	if (( ( ( nodeVar322 & 2u ) == 0u ) )) {


		if (( ( nodeVar322 < 4u ) )) {

			let nodeConst181 = ( nodeVar317 - float3( 0.0, 0.0, 0.0 ) );
			nodeVar1001 = nodeConst181.y;

		} else {


			if (( ( ( nodeVar322 == 12u ) || ( nodeVar322 == 14u ) ) )) {

				let nodeConst181 = ( nodeVar317 - float3( 0.0, 0.0, 0.0 ) );
				nodeVar1002 = nodeConst181.x;

			} else {

				let nodeConst181 = ( nodeVar317 - float3( 0.0, 0.0, 0.0 ) );
				nodeVar1002 = nodeConst181.z;

			}

			nodeVar1001 = nodeVar1002;

		}

		nodeVar1000 = nodeVar1001;

	} else {


		if (( ( nodeVar322 < 4u ) )) {

			let nodeConst181 = ( nodeVar317 - float3( 0.0, 0.0, 0.0 ) );
			nodeVar1003 = nodeConst181.y;

		} else {


			if (( ( ( nodeVar322 == 12u ) || ( nodeVar322 == 14u ) ) )) {

				let nodeConst181 = ( nodeVar317 - float3( 0.0, 0.0, 0.0 ) );
				nodeVar1004 = nodeConst181.x;

			} else {

				let nodeConst181 = ( nodeVar317 - float3( 0.0, 0.0, 0.0 ) );
				nodeVar1004 = nodeConst181.z;

			}

			nodeVar1003 = nodeVar1004;

		}

		nodeVar1000 = ( - nodeVar1003 );

	}


	if (( ( ( nodeVar326 & 1u ) == 0u ) )) {


		if (( ( nodeVar326 < 8u ) )) {

			let nodeConst182 = ( nodeVar317 - float3( 1.0, 0.0, 0.0 ) );
			nodeVar1006 = nodeConst182.x;

		} else {

			let nodeConst182 = ( nodeVar317 - float3( 1.0, 0.0, 0.0 ) );
			nodeVar1006 = nodeConst182.y;

		}

		nodeVar1005 = nodeVar1006;

	} else {


		if (( ( nodeVar326 < 8u ) )) {

			let nodeConst182 = ( nodeVar317 - float3( 1.0, 0.0, 0.0 ) );
			nodeVar1007 = nodeConst182.x;

		} else {

			let nodeConst182 = ( nodeVar317 - float3( 1.0, 0.0, 0.0 ) );
			nodeVar1007 = nodeConst182.y;

		}

		nodeVar1005 = ( - nodeVar1007 );

	}


	if (( ( ( nodeVar326 & 2u ) == 0u ) )) {


		if (( ( nodeVar326 < 4u ) )) {

			let nodeConst182 = ( nodeVar317 - float3( 1.0, 0.0, 0.0 ) );
			nodeVar1009 = nodeConst182.y;

		} else {


			if (( ( ( nodeVar326 == 12u ) || ( nodeVar326 == 14u ) ) )) {

				let nodeConst182 = ( nodeVar317 - float3( 1.0, 0.0, 0.0 ) );
				nodeVar1010 = nodeConst182.x;

			} else {

				let nodeConst182 = ( nodeVar317 - float3( 1.0, 0.0, 0.0 ) );
				nodeVar1010 = nodeConst182.z;

			}

			nodeVar1009 = nodeVar1010;

		}

		nodeVar1008 = nodeVar1009;

	} else {


		if (( ( nodeVar326 < 4u ) )) {

			let nodeConst182 = ( nodeVar317 - float3( 1.0, 0.0, 0.0 ) );
			nodeVar1011 = nodeConst182.y;

		} else {


			if (( ( ( nodeVar326 == 12u ) || ( nodeVar326 == 14u ) ) )) {

				let nodeConst182 = ( nodeVar317 - float3( 1.0, 0.0, 0.0 ) );
				nodeVar1012 = nodeConst182.x;

			} else {

				let nodeConst182 = ( nodeVar317 - float3( 1.0, 0.0, 0.0 ) );
				nodeVar1012 = nodeConst182.z;

			}

			nodeVar1011 = nodeVar1012;

		}

		nodeVar1008 = ( - nodeVar1011 );

	}


	if (( ( ( nodeVar330 & 1u ) == 0u ) )) {


		if (( ( nodeVar330 < 8u ) )) {

			let nodeConst183 = ( nodeVar317 - float3( 0.0, 1.0, 0.0 ) );
			nodeVar1014 = nodeConst183.x;

		} else {

			let nodeConst183 = ( nodeVar317 - float3( 0.0, 1.0, 0.0 ) );
			nodeVar1014 = nodeConst183.y;

		}

		nodeVar1013 = nodeVar1014;

	} else {


		if (( ( nodeVar330 < 8u ) )) {

			let nodeConst183 = ( nodeVar317 - float3( 0.0, 1.0, 0.0 ) );
			nodeVar1015 = nodeConst183.x;

		} else {

			let nodeConst183 = ( nodeVar317 - float3( 0.0, 1.0, 0.0 ) );
			nodeVar1015 = nodeConst183.y;

		}

		nodeVar1013 = ( - nodeVar1015 );

	}


	if (( ( ( nodeVar330 & 2u ) == 0u ) )) {


		if (( ( nodeVar330 < 4u ) )) {

			let nodeConst183 = ( nodeVar317 - float3( 0.0, 1.0, 0.0 ) );
			nodeVar1017 = nodeConst183.y;

		} else {


			if (( ( ( nodeVar330 == 12u ) || ( nodeVar330 == 14u ) ) )) {

				let nodeConst183 = ( nodeVar317 - float3( 0.0, 1.0, 0.0 ) );
				nodeVar1018 = nodeConst183.x;

			} else {

				let nodeConst183 = ( nodeVar317 - float3( 0.0, 1.0, 0.0 ) );
				nodeVar1018 = nodeConst183.z;

			}

			nodeVar1017 = nodeVar1018;

		}

		nodeVar1016 = nodeVar1017;

	} else {


		if (( ( nodeVar330 < 4u ) )) {

			let nodeConst183 = ( nodeVar317 - float3( 0.0, 1.0, 0.0 ) );
			nodeVar1019 = nodeConst183.y;

		} else {


			if (( ( ( nodeVar330 == 12u ) || ( nodeVar330 == 14u ) ) )) {

				let nodeConst183 = ( nodeVar317 - float3( 0.0, 1.0, 0.0 ) );
				nodeVar1020 = nodeConst183.x;

			} else {

				let nodeConst183 = ( nodeVar317 - float3( 0.0, 1.0, 0.0 ) );
				nodeVar1020 = nodeConst183.z;

			}

			nodeVar1019 = nodeVar1020;

		}

		nodeVar1016 = ( - nodeVar1019 );

	}


	if (( ( ( nodeVar334 & 1u ) == 0u ) )) {


		if (( ( nodeVar334 < 8u ) )) {

			let nodeConst184 = ( nodeVar317 - float3( 1.0, 1.0, 0.0 ) );
			nodeVar1022 = nodeConst184.x;

		} else {

			let nodeConst184 = ( nodeVar317 - float3( 1.0, 1.0, 0.0 ) );
			nodeVar1022 = nodeConst184.y;

		}

		nodeVar1021 = nodeVar1022;

	} else {


		if (( ( nodeVar334 < 8u ) )) {

			let nodeConst184 = ( nodeVar317 - float3( 1.0, 1.0, 0.0 ) );
			nodeVar1023 = nodeConst184.x;

		} else {

			let nodeConst184 = ( nodeVar317 - float3( 1.0, 1.0, 0.0 ) );
			nodeVar1023 = nodeConst184.y;

		}

		nodeVar1021 = ( - nodeVar1023 );

	}


	if (( ( ( nodeVar334 & 2u ) == 0u ) )) {


		if (( ( nodeVar334 < 4u ) )) {

			let nodeConst184 = ( nodeVar317 - float3( 1.0, 1.0, 0.0 ) );
			nodeVar1025 = nodeConst184.y;

		} else {


			if (( ( ( nodeVar334 == 12u ) || ( nodeVar334 == 14u ) ) )) {

				let nodeConst184 = ( nodeVar317 - float3( 1.0, 1.0, 0.0 ) );
				nodeVar1026 = nodeConst184.x;

			} else {

				let nodeConst184 = ( nodeVar317 - float3( 1.0, 1.0, 0.0 ) );
				nodeVar1026 = nodeConst184.z;

			}

			nodeVar1025 = nodeVar1026;

		}

		nodeVar1024 = nodeVar1025;

	} else {


		if (( ( nodeVar334 < 4u ) )) {

			let nodeConst184 = ( nodeVar317 - float3( 1.0, 1.0, 0.0 ) );
			nodeVar1027 = nodeConst184.y;

		} else {


			if (( ( ( nodeVar334 == 12u ) || ( nodeVar334 == 14u ) ) )) {

				let nodeConst184 = ( nodeVar317 - float3( 1.0, 1.0, 0.0 ) );
				nodeVar1028 = nodeConst184.x;

			} else {

				let nodeConst184 = ( nodeVar317 - float3( 1.0, 1.0, 0.0 ) );
				nodeVar1028 = nodeConst184.z;

			}

			nodeVar1027 = nodeVar1028;

		}

		nodeVar1024 = ( - nodeVar1027 );

	}


	if (( ( ( nodeVar338 & 1u ) == 0u ) )) {


		if (( ( nodeVar338 < 8u ) )) {

			let nodeConst185 = ( nodeVar317 - float3( 0.0, 0.0, 1.0 ) );
			nodeVar1030 = nodeConst185.x;

		} else {

			let nodeConst185 = ( nodeVar317 - float3( 0.0, 0.0, 1.0 ) );
			nodeVar1030 = nodeConst185.y;

		}

		nodeVar1029 = nodeVar1030;

	} else {


		if (( ( nodeVar338 < 8u ) )) {

			let nodeConst185 = ( nodeVar317 - float3( 0.0, 0.0, 1.0 ) );
			nodeVar1031 = nodeConst185.x;

		} else {

			let nodeConst185 = ( nodeVar317 - float3( 0.0, 0.0, 1.0 ) );
			nodeVar1031 = nodeConst185.y;

		}

		nodeVar1029 = ( - nodeVar1031 );

	}


	if (( ( ( nodeVar338 & 2u ) == 0u ) )) {


		if (( ( nodeVar338 < 4u ) )) {

			let nodeConst185 = ( nodeVar317 - float3( 0.0, 0.0, 1.0 ) );
			nodeVar1033 = nodeConst185.y;

		} else {


			if (( ( ( nodeVar338 == 12u ) || ( nodeVar338 == 14u ) ) )) {

				let nodeConst185 = ( nodeVar317 - float3( 0.0, 0.0, 1.0 ) );
				nodeVar1034 = nodeConst185.x;

			} else {

				let nodeConst185 = ( nodeVar317 - float3( 0.0, 0.0, 1.0 ) );
				nodeVar1034 = nodeConst185.z;

			}

			nodeVar1033 = nodeVar1034;

		}

		nodeVar1032 = nodeVar1033;

	} else {


		if (( ( nodeVar338 < 4u ) )) {

			let nodeConst185 = ( nodeVar317 - float3( 0.0, 0.0, 1.0 ) );
			nodeVar1035 = nodeConst185.y;

		} else {


			if (( ( ( nodeVar338 == 12u ) || ( nodeVar338 == 14u ) ) )) {

				let nodeConst185 = ( nodeVar317 - float3( 0.0, 0.0, 1.0 ) );
				nodeVar1036 = nodeConst185.x;

			} else {

				let nodeConst185 = ( nodeVar317 - float3( 0.0, 0.0, 1.0 ) );
				nodeVar1036 = nodeConst185.z;

			}

			nodeVar1035 = nodeVar1036;

		}

		nodeVar1032 = ( - nodeVar1035 );

	}


	if (( ( ( nodeVar342 & 1u ) == 0u ) )) {


		if (( ( nodeVar342 < 8u ) )) {

			let nodeConst186 = ( nodeVar317 - float3( 1.0, 0.0, 1.0 ) );
			nodeVar1038 = nodeConst186.x;

		} else {

			let nodeConst186 = ( nodeVar317 - float3( 1.0, 0.0, 1.0 ) );
			nodeVar1038 = nodeConst186.y;

		}

		nodeVar1037 = nodeVar1038;

	} else {


		if (( ( nodeVar342 < 8u ) )) {

			let nodeConst186 = ( nodeVar317 - float3( 1.0, 0.0, 1.0 ) );
			nodeVar1039 = nodeConst186.x;

		} else {

			let nodeConst186 = ( nodeVar317 - float3( 1.0, 0.0, 1.0 ) );
			nodeVar1039 = nodeConst186.y;

		}

		nodeVar1037 = ( - nodeVar1039 );

	}


	if (( ( ( nodeVar342 & 2u ) == 0u ) )) {


		if (( ( nodeVar342 < 4u ) )) {

			let nodeConst186 = ( nodeVar317 - float3( 1.0, 0.0, 1.0 ) );
			nodeVar1041 = nodeConst186.y;

		} else {


			if (( ( ( nodeVar342 == 12u ) || ( nodeVar342 == 14u ) ) )) {

				let nodeConst186 = ( nodeVar317 - float3( 1.0, 0.0, 1.0 ) );
				nodeVar1042 = nodeConst186.x;

			} else {

				let nodeConst186 = ( nodeVar317 - float3( 1.0, 0.0, 1.0 ) );
				nodeVar1042 = nodeConst186.z;

			}

			nodeVar1041 = nodeVar1042;

		}

		nodeVar1040 = nodeVar1041;

	} else {


		if (( ( nodeVar342 < 4u ) )) {

			let nodeConst186 = ( nodeVar317 - float3( 1.0, 0.0, 1.0 ) );
			nodeVar1043 = nodeConst186.y;

		} else {


			if (( ( ( nodeVar342 == 12u ) || ( nodeVar342 == 14u ) ) )) {

				let nodeConst186 = ( nodeVar317 - float3( 1.0, 0.0, 1.0 ) );
				nodeVar1044 = nodeConst186.x;

			} else {

				let nodeConst186 = ( nodeVar317 - float3( 1.0, 0.0, 1.0 ) );
				nodeVar1044 = nodeConst186.z;

			}

			nodeVar1043 = nodeVar1044;

		}

		nodeVar1040 = ( - nodeVar1043 );

	}


	if (( ( ( nodeVar346 & 1u ) == 0u ) )) {


		if (( ( nodeVar346 < 8u ) )) {

			let nodeConst187 = ( nodeVar317 - float3( 0.0, 1.0, 1.0 ) );
			nodeVar1046 = nodeConst187.x;

		} else {

			let nodeConst187 = ( nodeVar317 - float3( 0.0, 1.0, 1.0 ) );
			nodeVar1046 = nodeConst187.y;

		}

		nodeVar1045 = nodeVar1046;

	} else {


		if (( ( nodeVar346 < 8u ) )) {

			let nodeConst187 = ( nodeVar317 - float3( 0.0, 1.0, 1.0 ) );
			nodeVar1047 = nodeConst187.x;

		} else {

			let nodeConst187 = ( nodeVar317 - float3( 0.0, 1.0, 1.0 ) );
			nodeVar1047 = nodeConst187.y;

		}

		nodeVar1045 = ( - nodeVar1047 );

	}


	if (( ( ( nodeVar346 & 2u ) == 0u ) )) {


		if (( ( nodeVar346 < 4u ) )) {

			let nodeConst187 = ( nodeVar317 - float3( 0.0, 1.0, 1.0 ) );
			nodeVar1049 = nodeConst187.y;

		} else {


			if (( ( ( nodeVar346 == 12u ) || ( nodeVar346 == 14u ) ) )) {

				let nodeConst187 = ( nodeVar317 - float3( 0.0, 1.0, 1.0 ) );
				nodeVar1050 = nodeConst187.x;

			} else {

				let nodeConst187 = ( nodeVar317 - float3( 0.0, 1.0, 1.0 ) );
				nodeVar1050 = nodeConst187.z;

			}

			nodeVar1049 = nodeVar1050;

		}

		nodeVar1048 = nodeVar1049;

	} else {


		if (( ( nodeVar346 < 4u ) )) {

			let nodeConst187 = ( nodeVar317 - float3( 0.0, 1.0, 1.0 ) );
			nodeVar1051 = nodeConst187.y;

		} else {


			if (( ( ( nodeVar346 == 12u ) || ( nodeVar346 == 14u ) ) )) {

				let nodeConst187 = ( nodeVar317 - float3( 0.0, 1.0, 1.0 ) );
				nodeVar1052 = nodeConst187.x;

			} else {

				let nodeConst187 = ( nodeVar317 - float3( 0.0, 1.0, 1.0 ) );
				nodeVar1052 = nodeConst187.z;

			}

			nodeVar1051 = nodeVar1052;

		}

		nodeVar1048 = ( - nodeVar1051 );

	}


	if (( ( ( nodeVar350 & 1u ) == 0u ) )) {


		if (( ( nodeVar350 < 8u ) )) {

			let nodeConst188 = ( nodeVar317 - float3( 1.0, 1.0, 1.0 ) );
			nodeVar1054 = nodeConst188.x;

		} else {

			let nodeConst188 = ( nodeVar317 - float3( 1.0, 1.0, 1.0 ) );
			nodeVar1054 = nodeConst188.y;

		}

		nodeVar1053 = nodeVar1054;

	} else {


		if (( ( nodeVar350 < 8u ) )) {

			let nodeConst188 = ( nodeVar317 - float3( 1.0, 1.0, 1.0 ) );
			nodeVar1055 = nodeConst188.x;

		} else {

			let nodeConst188 = ( nodeVar317 - float3( 1.0, 1.0, 1.0 ) );
			nodeVar1055 = nodeConst188.y;

		}

		nodeVar1053 = ( - nodeVar1055 );

	}


	if (( ( ( nodeVar350 & 2u ) == 0u ) )) {


		if (( ( nodeVar350 < 4u ) )) {

			let nodeConst188 = ( nodeVar317 - float3( 1.0, 1.0, 1.0 ) );
			nodeVar1057 = nodeConst188.y;

		} else {


			if (( ( ( nodeVar350 == 12u ) || ( nodeVar350 == 14u ) ) )) {

				let nodeConst188 = ( nodeVar317 - float3( 1.0, 1.0, 1.0 ) );
				nodeVar1058 = nodeConst188.x;

			} else {

				let nodeConst188 = ( nodeVar317 - float3( 1.0, 1.0, 1.0 ) );
				nodeVar1058 = nodeConst188.z;

			}

			nodeVar1057 = nodeVar1058;

		}

		nodeVar1056 = nodeVar1057;

	} else {


		if (( ( nodeVar350 < 4u ) )) {

			let nodeConst188 = ( nodeVar317 - float3( 1.0, 1.0, 1.0 ) );
			nodeVar1059 = nodeConst188.y;

		} else {


			if (( ( ( nodeVar350 == 12u ) || ( nodeVar350 == 14u ) ) )) {

				let nodeConst188 = ( nodeVar317 - float3( 1.0, 1.0, 1.0 ) );
				nodeVar1060 = nodeConst188.x;

			} else {

				let nodeConst188 = ( nodeVar317 - float3( 1.0, 1.0, 1.0 ) );
				nodeVar1060 = nodeConst188.z;

			}

			nodeVar1059 = nodeVar1060;

		}

		nodeVar1056 = ( - nodeVar1059 );

	}


	if (( ( ( nodeVar357 & 1u ) == 0u ) )) {


		if (( ( nodeVar357 < 8u ) )) {

			let nodeConst189 = ( nodeVar352 - float3( 0.0, 0.0, 0.0 ) );
			nodeVar1062 = nodeConst189.x;

		} else {

			let nodeConst189 = ( nodeVar352 - float3( 0.0, 0.0, 0.0 ) );
			nodeVar1062 = nodeConst189.y;

		}

		nodeVar1061 = nodeVar1062;

	} else {


		if (( ( nodeVar357 < 8u ) )) {

			let nodeConst189 = ( nodeVar352 - float3( 0.0, 0.0, 0.0 ) );
			nodeVar1063 = nodeConst189.x;

		} else {

			let nodeConst189 = ( nodeVar352 - float3( 0.0, 0.0, 0.0 ) );
			nodeVar1063 = nodeConst189.y;

		}

		nodeVar1061 = ( - nodeVar1063 );

	}


	if (( ( ( nodeVar357 & 2u ) == 0u ) )) {


		if (( ( nodeVar357 < 4u ) )) {

			let nodeConst189 = ( nodeVar352 - float3( 0.0, 0.0, 0.0 ) );
			nodeVar1065 = nodeConst189.y;

		} else {


			if (( ( ( nodeVar357 == 12u ) || ( nodeVar357 == 14u ) ) )) {

				let nodeConst189 = ( nodeVar352 - float3( 0.0, 0.0, 0.0 ) );
				nodeVar1066 = nodeConst189.x;

			} else {

				let nodeConst189 = ( nodeVar352 - float3( 0.0, 0.0, 0.0 ) );
				nodeVar1066 = nodeConst189.z;

			}

			nodeVar1065 = nodeVar1066;

		}

		nodeVar1064 = nodeVar1065;

	} else {


		if (( ( nodeVar357 < 4u ) )) {

			let nodeConst189 = ( nodeVar352 - float3( 0.0, 0.0, 0.0 ) );
			nodeVar1067 = nodeConst189.y;

		} else {


			if (( ( ( nodeVar357 == 12u ) || ( nodeVar357 == 14u ) ) )) {

				let nodeConst189 = ( nodeVar352 - float3( 0.0, 0.0, 0.0 ) );
				nodeVar1068 = nodeConst189.x;

			} else {

				let nodeConst189 = ( nodeVar352 - float3( 0.0, 0.0, 0.0 ) );
				nodeVar1068 = nodeConst189.z;

			}

			nodeVar1067 = nodeVar1068;

		}

		nodeVar1064 = ( - nodeVar1067 );

	}


	if (( ( ( nodeVar361 & 1u ) == 0u ) )) {


		if (( ( nodeVar361 < 8u ) )) {

			let nodeConst190 = ( nodeVar352 - float3( 1.0, 0.0, 0.0 ) );
			nodeVar1070 = nodeConst190.x;

		} else {

			let nodeConst190 = ( nodeVar352 - float3( 1.0, 0.0, 0.0 ) );
			nodeVar1070 = nodeConst190.y;

		}

		nodeVar1069 = nodeVar1070;

	} else {


		if (( ( nodeVar361 < 8u ) )) {

			let nodeConst190 = ( nodeVar352 - float3( 1.0, 0.0, 0.0 ) );
			nodeVar1071 = nodeConst190.x;

		} else {

			let nodeConst190 = ( nodeVar352 - float3( 1.0, 0.0, 0.0 ) );
			nodeVar1071 = nodeConst190.y;

		}

		nodeVar1069 = ( - nodeVar1071 );

	}


	if (( ( ( nodeVar361 & 2u ) == 0u ) )) {


		if (( ( nodeVar361 < 4u ) )) {

			let nodeConst190 = ( nodeVar352 - float3( 1.0, 0.0, 0.0 ) );
			nodeVar1073 = nodeConst190.y;

		} else {


			if (( ( ( nodeVar361 == 12u ) || ( nodeVar361 == 14u ) ) )) {

				let nodeConst190 = ( nodeVar352 - float3( 1.0, 0.0, 0.0 ) );
				nodeVar1074 = nodeConst190.x;

			} else {

				let nodeConst190 = ( nodeVar352 - float3( 1.0, 0.0, 0.0 ) );
				nodeVar1074 = nodeConst190.z;

			}

			nodeVar1073 = nodeVar1074;

		}

		nodeVar1072 = nodeVar1073;

	} else {


		if (( ( nodeVar361 < 4u ) )) {

			let nodeConst190 = ( nodeVar352 - float3( 1.0, 0.0, 0.0 ) );
			nodeVar1075 = nodeConst190.y;

		} else {


			if (( ( ( nodeVar361 == 12u ) || ( nodeVar361 == 14u ) ) )) {

				let nodeConst190 = ( nodeVar352 - float3( 1.0, 0.0, 0.0 ) );
				nodeVar1076 = nodeConst190.x;

			} else {

				let nodeConst190 = ( nodeVar352 - float3( 1.0, 0.0, 0.0 ) );
				nodeVar1076 = nodeConst190.z;

			}

			nodeVar1075 = nodeVar1076;

		}

		nodeVar1072 = ( - nodeVar1075 );

	}


	if (( ( ( nodeVar365 & 1u ) == 0u ) )) {


		if (( ( nodeVar365 < 8u ) )) {

			let nodeConst191 = ( nodeVar352 - float3( 0.0, 1.0, 0.0 ) );
			nodeVar1078 = nodeConst191.x;

		} else {

			let nodeConst191 = ( nodeVar352 - float3( 0.0, 1.0, 0.0 ) );
			nodeVar1078 = nodeConst191.y;

		}

		nodeVar1077 = nodeVar1078;

	} else {


		if (( ( nodeVar365 < 8u ) )) {

			let nodeConst191 = ( nodeVar352 - float3( 0.0, 1.0, 0.0 ) );
			nodeVar1079 = nodeConst191.x;

		} else {

			let nodeConst191 = ( nodeVar352 - float3( 0.0, 1.0, 0.0 ) );
			nodeVar1079 = nodeConst191.y;

		}

		nodeVar1077 = ( - nodeVar1079 );

	}


	if (( ( ( nodeVar365 & 2u ) == 0u ) )) {


		if (( ( nodeVar365 < 4u ) )) {

			let nodeConst191 = ( nodeVar352 - float3( 0.0, 1.0, 0.0 ) );
			nodeVar1081 = nodeConst191.y;

		} else {


			if (( ( ( nodeVar365 == 12u ) || ( nodeVar365 == 14u ) ) )) {

				let nodeConst191 = ( nodeVar352 - float3( 0.0, 1.0, 0.0 ) );
				nodeVar1082 = nodeConst191.x;

			} else {

				let nodeConst191 = ( nodeVar352 - float3( 0.0, 1.0, 0.0 ) );
				nodeVar1082 = nodeConst191.z;

			}

			nodeVar1081 = nodeVar1082;

		}

		nodeVar1080 = nodeVar1081;

	} else {


		if (( ( nodeVar365 < 4u ) )) {

			let nodeConst191 = ( nodeVar352 - float3( 0.0, 1.0, 0.0 ) );
			nodeVar1083 = nodeConst191.y;

		} else {


			if (( ( ( nodeVar365 == 12u ) || ( nodeVar365 == 14u ) ) )) {

				let nodeConst191 = ( nodeVar352 - float3( 0.0, 1.0, 0.0 ) );
				nodeVar1084 = nodeConst191.x;

			} else {

				let nodeConst191 = ( nodeVar352 - float3( 0.0, 1.0, 0.0 ) );
				nodeVar1084 = nodeConst191.z;

			}

			nodeVar1083 = nodeVar1084;

		}

		nodeVar1080 = ( - nodeVar1083 );

	}


	if (( ( ( nodeVar369 & 1u ) == 0u ) )) {


		if (( ( nodeVar369 < 8u ) )) {

			let nodeConst192 = ( nodeVar352 - float3( 1.0, 1.0, 0.0 ) );
			nodeVar1086 = nodeConst192.x;

		} else {

			let nodeConst192 = ( nodeVar352 - float3( 1.0, 1.0, 0.0 ) );
			nodeVar1086 = nodeConst192.y;

		}

		nodeVar1085 = nodeVar1086;

	} else {


		if (( ( nodeVar369 < 8u ) )) {

			let nodeConst192 = ( nodeVar352 - float3( 1.0, 1.0, 0.0 ) );
			nodeVar1087 = nodeConst192.x;

		} else {

			let nodeConst192 = ( nodeVar352 - float3( 1.0, 1.0, 0.0 ) );
			nodeVar1087 = nodeConst192.y;

		}

		nodeVar1085 = ( - nodeVar1087 );

	}


	if (( ( ( nodeVar369 & 2u ) == 0u ) )) {


		if (( ( nodeVar369 < 4u ) )) {

			let nodeConst192 = ( nodeVar352 - float3( 1.0, 1.0, 0.0 ) );
			nodeVar1089 = nodeConst192.y;

		} else {


			if (( ( ( nodeVar369 == 12u ) || ( nodeVar369 == 14u ) ) )) {

				let nodeConst192 = ( nodeVar352 - float3( 1.0, 1.0, 0.0 ) );
				nodeVar1090 = nodeConst192.x;

			} else {

				let nodeConst192 = ( nodeVar352 - float3( 1.0, 1.0, 0.0 ) );
				nodeVar1090 = nodeConst192.z;

			}

			nodeVar1089 = nodeVar1090;

		}

		nodeVar1088 = nodeVar1089;

	} else {


		if (( ( nodeVar369 < 4u ) )) {

			let nodeConst192 = ( nodeVar352 - float3( 1.0, 1.0, 0.0 ) );
			nodeVar1091 = nodeConst192.y;

		} else {


			if (( ( ( nodeVar369 == 12u ) || ( nodeVar369 == 14u ) ) )) {

				let nodeConst192 = ( nodeVar352 - float3( 1.0, 1.0, 0.0 ) );
				nodeVar1092 = nodeConst192.x;

			} else {

				let nodeConst192 = ( nodeVar352 - float3( 1.0, 1.0, 0.0 ) );
				nodeVar1092 = nodeConst192.z;

			}

			nodeVar1091 = nodeVar1092;

		}

		nodeVar1088 = ( - nodeVar1091 );

	}


	if (( ( ( nodeVar373 & 1u ) == 0u ) )) {


		if (( ( nodeVar373 < 8u ) )) {

			let nodeConst193 = ( nodeVar352 - float3( 0.0, 0.0, 1.0 ) );
			nodeVar1094 = nodeConst193.x;

		} else {

			let nodeConst193 = ( nodeVar352 - float3( 0.0, 0.0, 1.0 ) );
			nodeVar1094 = nodeConst193.y;

		}

		nodeVar1093 = nodeVar1094;

	} else {


		if (( ( nodeVar373 < 8u ) )) {

			let nodeConst193 = ( nodeVar352 - float3( 0.0, 0.0, 1.0 ) );
			nodeVar1095 = nodeConst193.x;

		} else {

			let nodeConst193 = ( nodeVar352 - float3( 0.0, 0.0, 1.0 ) );
			nodeVar1095 = nodeConst193.y;

		}

		nodeVar1093 = ( - nodeVar1095 );

	}


	if (( ( ( nodeVar373 & 2u ) == 0u ) )) {


		if (( ( nodeVar373 < 4u ) )) {

			let nodeConst193 = ( nodeVar352 - float3( 0.0, 0.0, 1.0 ) );
			nodeVar1097 = nodeConst193.y;

		} else {


			if (( ( ( nodeVar373 == 12u ) || ( nodeVar373 == 14u ) ) )) {

				let nodeConst193 = ( nodeVar352 - float3( 0.0, 0.0, 1.0 ) );
				nodeVar1098 = nodeConst193.x;

			} else {

				let nodeConst193 = ( nodeVar352 - float3( 0.0, 0.0, 1.0 ) );
				nodeVar1098 = nodeConst193.z;

			}

			nodeVar1097 = nodeVar1098;

		}

		nodeVar1096 = nodeVar1097;

	} else {


		if (( ( nodeVar373 < 4u ) )) {

			let nodeConst193 = ( nodeVar352 - float3( 0.0, 0.0, 1.0 ) );
			nodeVar1099 = nodeConst193.y;

		} else {


			if (( ( ( nodeVar373 == 12u ) || ( nodeVar373 == 14u ) ) )) {

				let nodeConst193 = ( nodeVar352 - float3( 0.0, 0.0, 1.0 ) );
				nodeVar1100 = nodeConst193.x;

			} else {

				let nodeConst193 = ( nodeVar352 - float3( 0.0, 0.0, 1.0 ) );
				nodeVar1100 = nodeConst193.z;

			}

			nodeVar1099 = nodeVar1100;

		}

		nodeVar1096 = ( - nodeVar1099 );

	}


	if (( ( ( nodeVar377 & 1u ) == 0u ) )) {


		if (( ( nodeVar377 < 8u ) )) {

			let nodeConst194 = ( nodeVar352 - float3( 1.0, 0.0, 1.0 ) );
			nodeVar1102 = nodeConst194.x;

		} else {

			let nodeConst194 = ( nodeVar352 - float3( 1.0, 0.0, 1.0 ) );
			nodeVar1102 = nodeConst194.y;

		}

		nodeVar1101 = nodeVar1102;

	} else {


		if (( ( nodeVar377 < 8u ) )) {

			let nodeConst194 = ( nodeVar352 - float3( 1.0, 0.0, 1.0 ) );
			nodeVar1103 = nodeConst194.x;

		} else {

			let nodeConst194 = ( nodeVar352 - float3( 1.0, 0.0, 1.0 ) );
			nodeVar1103 = nodeConst194.y;

		}

		nodeVar1101 = ( - nodeVar1103 );

	}


	if (( ( ( nodeVar377 & 2u ) == 0u ) )) {


		if (( ( nodeVar377 < 4u ) )) {

			let nodeConst194 = ( nodeVar352 - float3( 1.0, 0.0, 1.0 ) );
			nodeVar1105 = nodeConst194.y;

		} else {


			if (( ( ( nodeVar377 == 12u ) || ( nodeVar377 == 14u ) ) )) {

				let nodeConst194 = ( nodeVar352 - float3( 1.0, 0.0, 1.0 ) );
				nodeVar1106 = nodeConst194.x;

			} else {

				let nodeConst194 = ( nodeVar352 - float3( 1.0, 0.0, 1.0 ) );
				nodeVar1106 = nodeConst194.z;

			}

			nodeVar1105 = nodeVar1106;

		}

		nodeVar1104 = nodeVar1105;

	} else {


		if (( ( nodeVar377 < 4u ) )) {

			let nodeConst194 = ( nodeVar352 - float3( 1.0, 0.0, 1.0 ) );
			nodeVar1107 = nodeConst194.y;

		} else {


			if (( ( ( nodeVar377 == 12u ) || ( nodeVar377 == 14u ) ) )) {

				let nodeConst194 = ( nodeVar352 - float3( 1.0, 0.0, 1.0 ) );
				nodeVar1108 = nodeConst194.x;

			} else {

				let nodeConst194 = ( nodeVar352 - float3( 1.0, 0.0, 1.0 ) );
				nodeVar1108 = nodeConst194.z;

			}

			nodeVar1107 = nodeVar1108;

		}

		nodeVar1104 = ( - nodeVar1107 );

	}


	if (( ( ( nodeVar381 & 1u ) == 0u ) )) {


		if (( ( nodeVar381 < 8u ) )) {

			let nodeConst195 = ( nodeVar352 - float3( 0.0, 1.0, 1.0 ) );
			nodeVar1110 = nodeConst195.x;

		} else {

			let nodeConst195 = ( nodeVar352 - float3( 0.0, 1.0, 1.0 ) );
			nodeVar1110 = nodeConst195.y;

		}

		nodeVar1109 = nodeVar1110;

	} else {


		if (( ( nodeVar381 < 8u ) )) {

			let nodeConst195 = ( nodeVar352 - float3( 0.0, 1.0, 1.0 ) );
			nodeVar1111 = nodeConst195.x;

		} else {

			let nodeConst195 = ( nodeVar352 - float3( 0.0, 1.0, 1.0 ) );
			nodeVar1111 = nodeConst195.y;

		}

		nodeVar1109 = ( - nodeVar1111 );

	}


	if (( ( ( nodeVar381 & 2u ) == 0u ) )) {


		if (( ( nodeVar381 < 4u ) )) {

			let nodeConst195 = ( nodeVar352 - float3( 0.0, 1.0, 1.0 ) );
			nodeVar1113 = nodeConst195.y;

		} else {


			if (( ( ( nodeVar381 == 12u ) || ( nodeVar381 == 14u ) ) )) {

				let nodeConst195 = ( nodeVar352 - float3( 0.0, 1.0, 1.0 ) );
				nodeVar1114 = nodeConst195.x;

			} else {

				let nodeConst195 = ( nodeVar352 - float3( 0.0, 1.0, 1.0 ) );
				nodeVar1114 = nodeConst195.z;

			}

			nodeVar1113 = nodeVar1114;

		}

		nodeVar1112 = nodeVar1113;

	} else {


		if (( ( nodeVar381 < 4u ) )) {

			let nodeConst195 = ( nodeVar352 - float3( 0.0, 1.0, 1.0 ) );
			nodeVar1115 = nodeConst195.y;

		} else {


			if (( ( ( nodeVar381 == 12u ) || ( nodeVar381 == 14u ) ) )) {

				let nodeConst195 = ( nodeVar352 - float3( 0.0, 1.0, 1.0 ) );
				nodeVar1116 = nodeConst195.x;

			} else {

				let nodeConst195 = ( nodeVar352 - float3( 0.0, 1.0, 1.0 ) );
				nodeVar1116 = nodeConst195.z;

			}

			nodeVar1115 = nodeVar1116;

		}

		nodeVar1112 = ( - nodeVar1115 );

	}


	if (( ( ( nodeVar385 & 1u ) == 0u ) )) {


		if (( ( nodeVar385 < 8u ) )) {

			let nodeConst196 = ( nodeVar352 - float3( 1.0, 1.0, 1.0 ) );
			nodeVar1118 = nodeConst196.x;

		} else {

			let nodeConst196 = ( nodeVar352 - float3( 1.0, 1.0, 1.0 ) );
			nodeVar1118 = nodeConst196.y;

		}

		nodeVar1117 = nodeVar1118;

	} else {


		if (( ( nodeVar385 < 8u ) )) {

			let nodeConst196 = ( nodeVar352 - float3( 1.0, 1.0, 1.0 ) );
			nodeVar1119 = nodeConst196.x;

		} else {

			let nodeConst196 = ( nodeVar352 - float3( 1.0, 1.0, 1.0 ) );
			nodeVar1119 = nodeConst196.y;

		}

		nodeVar1117 = ( - nodeVar1119 );

	}


	if (( ( ( nodeVar385 & 2u ) == 0u ) )) {


		if (( ( nodeVar385 < 4u ) )) {

			let nodeConst196 = ( nodeVar352 - float3( 1.0, 1.0, 1.0 ) );
			nodeVar1121 = nodeConst196.y;

		} else {


			if (( ( ( nodeVar385 == 12u ) || ( nodeVar385 == 14u ) ) )) {

				let nodeConst196 = ( nodeVar352 - float3( 1.0, 1.0, 1.0 ) );
				nodeVar1122 = nodeConst196.x;

			} else {

				let nodeConst196 = ( nodeVar352 - float3( 1.0, 1.0, 1.0 ) );
				nodeVar1122 = nodeConst196.z;

			}

			nodeVar1121 = nodeVar1122;

		}

		nodeVar1120 = nodeVar1121;

	} else {


		if (( ( nodeVar385 < 4u ) )) {

			let nodeConst196 = ( nodeVar352 - float3( 1.0, 1.0, 1.0 ) );
			nodeVar1123 = nodeConst196.y;

		} else {


			if (( ( ( nodeVar385 == 12u ) || ( nodeVar385 == 14u ) ) )) {

				let nodeConst196 = ( nodeVar352 - float3( 1.0, 1.0, 1.0 ) );
				nodeVar1124 = nodeConst196.x;

			} else {

				let nodeConst196 = ( nodeVar352 - float3( 1.0, 1.0, 1.0 ) );
				nodeVar1124 = nodeConst196.z;

			}

			nodeVar1123 = nodeVar1124;

		}

		nodeVar1120 = ( - nodeVar1123 );

	}


	if (( ( ( nodeVar392 & 1u ) == 0u ) )) {


		if (( ( nodeVar392 < 8u ) )) {

			let nodeConst197 = ( nodeVar387 - float3( 0.0, 0.0, 0.0 ) );
			nodeVar1126 = nodeConst197.x;

		} else {

			let nodeConst197 = ( nodeVar387 - float3( 0.0, 0.0, 0.0 ) );
			nodeVar1126 = nodeConst197.y;

		}

		nodeVar1125 = nodeVar1126;

	} else {


		if (( ( nodeVar392 < 8u ) )) {

			let nodeConst197 = ( nodeVar387 - float3( 0.0, 0.0, 0.0 ) );
			nodeVar1127 = nodeConst197.x;

		} else {

			let nodeConst197 = ( nodeVar387 - float3( 0.0, 0.0, 0.0 ) );
			nodeVar1127 = nodeConst197.y;

		}

		nodeVar1125 = ( - nodeVar1127 );

	}


	if (( ( ( nodeVar392 & 2u ) == 0u ) )) {


		if (( ( nodeVar392 < 4u ) )) {

			let nodeConst197 = ( nodeVar387 - float3( 0.0, 0.0, 0.0 ) );
			nodeVar1129 = nodeConst197.y;

		} else {


			if (( ( ( nodeVar392 == 12u ) || ( nodeVar392 == 14u ) ) )) {

				let nodeConst197 = ( nodeVar387 - float3( 0.0, 0.0, 0.0 ) );
				nodeVar1130 = nodeConst197.x;

			} else {

				let nodeConst197 = ( nodeVar387 - float3( 0.0, 0.0, 0.0 ) );
				nodeVar1130 = nodeConst197.z;

			}

			nodeVar1129 = nodeVar1130;

		}

		nodeVar1128 = nodeVar1129;

	} else {


		if (( ( nodeVar392 < 4u ) )) {

			let nodeConst197 = ( nodeVar387 - float3( 0.0, 0.0, 0.0 ) );
			nodeVar1131 = nodeConst197.y;

		} else {


			if (( ( ( nodeVar392 == 12u ) || ( nodeVar392 == 14u ) ) )) {

				let nodeConst197 = ( nodeVar387 - float3( 0.0, 0.0, 0.0 ) );
				nodeVar1132 = nodeConst197.x;

			} else {

				let nodeConst197 = ( nodeVar387 - float3( 0.0, 0.0, 0.0 ) );
				nodeVar1132 = nodeConst197.z;

			}

			nodeVar1131 = nodeVar1132;

		}

		nodeVar1128 = ( - nodeVar1131 );

	}


	if (( ( ( nodeVar396 & 1u ) == 0u ) )) {


		if (( ( nodeVar396 < 8u ) )) {

			let nodeConst198 = ( nodeVar387 - float3( 1.0, 0.0, 0.0 ) );
			nodeVar1134 = nodeConst198.x;

		} else {

			let nodeConst198 = ( nodeVar387 - float3( 1.0, 0.0, 0.0 ) );
			nodeVar1134 = nodeConst198.y;

		}

		nodeVar1133 = nodeVar1134;

	} else {


		if (( ( nodeVar396 < 8u ) )) {

			let nodeConst198 = ( nodeVar387 - float3( 1.0, 0.0, 0.0 ) );
			nodeVar1135 = nodeConst198.x;

		} else {

			let nodeConst198 = ( nodeVar387 - float3( 1.0, 0.0, 0.0 ) );
			nodeVar1135 = nodeConst198.y;

		}

		nodeVar1133 = ( - nodeVar1135 );

	}


	if (( ( ( nodeVar396 & 2u ) == 0u ) )) {


		if (( ( nodeVar396 < 4u ) )) {

			let nodeConst198 = ( nodeVar387 - float3( 1.0, 0.0, 0.0 ) );
			nodeVar1137 = nodeConst198.y;

		} else {


			if (( ( ( nodeVar396 == 12u ) || ( nodeVar396 == 14u ) ) )) {

				let nodeConst198 = ( nodeVar387 - float3( 1.0, 0.0, 0.0 ) );
				nodeVar1138 = nodeConst198.x;

			} else {

				let nodeConst198 = ( nodeVar387 - float3( 1.0, 0.0, 0.0 ) );
				nodeVar1138 = nodeConst198.z;

			}

			nodeVar1137 = nodeVar1138;

		}

		nodeVar1136 = nodeVar1137;

	} else {


		if (( ( nodeVar396 < 4u ) )) {

			let nodeConst198 = ( nodeVar387 - float3( 1.0, 0.0, 0.0 ) );
			nodeVar1139 = nodeConst198.y;

		} else {


			if (( ( ( nodeVar396 == 12u ) || ( nodeVar396 == 14u ) ) )) {

				let nodeConst198 = ( nodeVar387 - float3( 1.0, 0.0, 0.0 ) );
				nodeVar1140 = nodeConst198.x;

			} else {

				let nodeConst198 = ( nodeVar387 - float3( 1.0, 0.0, 0.0 ) );
				nodeVar1140 = nodeConst198.z;

			}

			nodeVar1139 = nodeVar1140;

		}

		nodeVar1136 = ( - nodeVar1139 );

	}


	if (( ( ( nodeVar400 & 1u ) == 0u ) )) {


		if (( ( nodeVar400 < 8u ) )) {

			let nodeConst199 = ( nodeVar387 - float3( 0.0, 1.0, 0.0 ) );
			nodeVar1142 = nodeConst199.x;

		} else {

			let nodeConst199 = ( nodeVar387 - float3( 0.0, 1.0, 0.0 ) );
			nodeVar1142 = nodeConst199.y;

		}

		nodeVar1141 = nodeVar1142;

	} else {


		if (( ( nodeVar400 < 8u ) )) {

			let nodeConst199 = ( nodeVar387 - float3( 0.0, 1.0, 0.0 ) );
			nodeVar1143 = nodeConst199.x;

		} else {

			let nodeConst199 = ( nodeVar387 - float3( 0.0, 1.0, 0.0 ) );
			nodeVar1143 = nodeConst199.y;

		}

		nodeVar1141 = ( - nodeVar1143 );

	}


	if (( ( ( nodeVar400 & 2u ) == 0u ) )) {


		if (( ( nodeVar400 < 4u ) )) {

			let nodeConst199 = ( nodeVar387 - float3( 0.0, 1.0, 0.0 ) );
			nodeVar1145 = nodeConst199.y;

		} else {


			if (( ( ( nodeVar400 == 12u ) || ( nodeVar400 == 14u ) ) )) {

				let nodeConst199 = ( nodeVar387 - float3( 0.0, 1.0, 0.0 ) );
				nodeVar1146 = nodeConst199.x;

			} else {

				let nodeConst199 = ( nodeVar387 - float3( 0.0, 1.0, 0.0 ) );
				nodeVar1146 = nodeConst199.z;

			}

			nodeVar1145 = nodeVar1146;

		}

		nodeVar1144 = nodeVar1145;

	} else {


		if (( ( nodeVar400 < 4u ) )) {

			let nodeConst199 = ( nodeVar387 - float3( 0.0, 1.0, 0.0 ) );
			nodeVar1147 = nodeConst199.y;

		} else {


			if (( ( ( nodeVar400 == 12u ) || ( nodeVar400 == 14u ) ) )) {

				let nodeConst199 = ( nodeVar387 - float3( 0.0, 1.0, 0.0 ) );
				nodeVar1148 = nodeConst199.x;

			} else {

				let nodeConst199 = ( nodeVar387 - float3( 0.0, 1.0, 0.0 ) );
				nodeVar1148 = nodeConst199.z;

			}

			nodeVar1147 = nodeVar1148;

		}

		nodeVar1144 = ( - nodeVar1147 );

	}


	if (( ( ( nodeVar404 & 1u ) == 0u ) )) {


		if (( ( nodeVar404 < 8u ) )) {

			let nodeConst200 = ( nodeVar387 - float3( 1.0, 1.0, 0.0 ) );
			nodeVar1150 = nodeConst200.x;

		} else {

			let nodeConst200 = ( nodeVar387 - float3( 1.0, 1.0, 0.0 ) );
			nodeVar1150 = nodeConst200.y;

		}

		nodeVar1149 = nodeVar1150;

	} else {


		if (( ( nodeVar404 < 8u ) )) {

			let nodeConst200 = ( nodeVar387 - float3( 1.0, 1.0, 0.0 ) );
			nodeVar1151 = nodeConst200.x;

		} else {

			let nodeConst200 = ( nodeVar387 - float3( 1.0, 1.0, 0.0 ) );
			nodeVar1151 = nodeConst200.y;

		}

		nodeVar1149 = ( - nodeVar1151 );

	}


	if (( ( ( nodeVar404 & 2u ) == 0u ) )) {


		if (( ( nodeVar404 < 4u ) )) {

			let nodeConst200 = ( nodeVar387 - float3( 1.0, 1.0, 0.0 ) );
			nodeVar1153 = nodeConst200.y;

		} else {


			if (( ( ( nodeVar404 == 12u ) || ( nodeVar404 == 14u ) ) )) {

				let nodeConst200 = ( nodeVar387 - float3( 1.0, 1.0, 0.0 ) );
				nodeVar1154 = nodeConst200.x;

			} else {

				let nodeConst200 = ( nodeVar387 - float3( 1.0, 1.0, 0.0 ) );
				nodeVar1154 = nodeConst200.z;

			}

			nodeVar1153 = nodeVar1154;

		}

		nodeVar1152 = nodeVar1153;

	} else {


		if (( ( nodeVar404 < 4u ) )) {

			let nodeConst200 = ( nodeVar387 - float3( 1.0, 1.0, 0.0 ) );
			nodeVar1155 = nodeConst200.y;

		} else {


			if (( ( ( nodeVar404 == 12u ) || ( nodeVar404 == 14u ) ) )) {

				let nodeConst200 = ( nodeVar387 - float3( 1.0, 1.0, 0.0 ) );
				nodeVar1156 = nodeConst200.x;

			} else {

				let nodeConst200 = ( nodeVar387 - float3( 1.0, 1.0, 0.0 ) );
				nodeVar1156 = nodeConst200.z;

			}

			nodeVar1155 = nodeVar1156;

		}

		nodeVar1152 = ( - nodeVar1155 );

	}


	if (( ( ( nodeVar408 & 1u ) == 0u ) )) {


		if (( ( nodeVar408 < 8u ) )) {

			let nodeConst201 = ( nodeVar387 - float3( 0.0, 0.0, 1.0 ) );
			nodeVar1158 = nodeConst201.x;

		} else {

			let nodeConst201 = ( nodeVar387 - float3( 0.0, 0.0, 1.0 ) );
			nodeVar1158 = nodeConst201.y;

		}

		nodeVar1157 = nodeVar1158;

	} else {


		if (( ( nodeVar408 < 8u ) )) {

			let nodeConst201 = ( nodeVar387 - float3( 0.0, 0.0, 1.0 ) );
			nodeVar1159 = nodeConst201.x;

		} else {

			let nodeConst201 = ( nodeVar387 - float3( 0.0, 0.0, 1.0 ) );
			nodeVar1159 = nodeConst201.y;

		}

		nodeVar1157 = ( - nodeVar1159 );

	}


	if (( ( ( nodeVar408 & 2u ) == 0u ) )) {


		if (( ( nodeVar408 < 4u ) )) {

			let nodeConst201 = ( nodeVar387 - float3( 0.0, 0.0, 1.0 ) );
			nodeVar1161 = nodeConst201.y;

		} else {


			if (( ( ( nodeVar408 == 12u ) || ( nodeVar408 == 14u ) ) )) {

				let nodeConst201 = ( nodeVar387 - float3( 0.0, 0.0, 1.0 ) );
				nodeVar1162 = nodeConst201.x;

			} else {

				let nodeConst201 = ( nodeVar387 - float3( 0.0, 0.0, 1.0 ) );
				nodeVar1162 = nodeConst201.z;

			}

			nodeVar1161 = nodeVar1162;

		}

		nodeVar1160 = nodeVar1161;

	} else {


		if (( ( nodeVar408 < 4u ) )) {

			let nodeConst201 = ( nodeVar387 - float3( 0.0, 0.0, 1.0 ) );
			nodeVar1163 = nodeConst201.y;

		} else {


			if (( ( ( nodeVar408 == 12u ) || ( nodeVar408 == 14u ) ) )) {

				let nodeConst201 = ( nodeVar387 - float3( 0.0, 0.0, 1.0 ) );
				nodeVar1164 = nodeConst201.x;

			} else {

				let nodeConst201 = ( nodeVar387 - float3( 0.0, 0.0, 1.0 ) );
				nodeVar1164 = nodeConst201.z;

			}

			nodeVar1163 = nodeVar1164;

		}

		nodeVar1160 = ( - nodeVar1163 );

	}


	if (( ( ( nodeVar412 & 1u ) == 0u ) )) {


		if (( ( nodeVar412 < 8u ) )) {

			let nodeConst202 = ( nodeVar387 - float3( 1.0, 0.0, 1.0 ) );
			nodeVar1166 = nodeConst202.x;

		} else {

			let nodeConst202 = ( nodeVar387 - float3( 1.0, 0.0, 1.0 ) );
			nodeVar1166 = nodeConst202.y;

		}

		nodeVar1165 = nodeVar1166;

	} else {


		if (( ( nodeVar412 < 8u ) )) {

			let nodeConst202 = ( nodeVar387 - float3( 1.0, 0.0, 1.0 ) );
			nodeVar1167 = nodeConst202.x;

		} else {

			let nodeConst202 = ( nodeVar387 - float3( 1.0, 0.0, 1.0 ) );
			nodeVar1167 = nodeConst202.y;

		}

		nodeVar1165 = ( - nodeVar1167 );

	}


	if (( ( ( nodeVar412 & 2u ) == 0u ) )) {


		if (( ( nodeVar412 < 4u ) )) {

			let nodeConst202 = ( nodeVar387 - float3( 1.0, 0.0, 1.0 ) );
			nodeVar1169 = nodeConst202.y;

		} else {


			if (( ( ( nodeVar412 == 12u ) || ( nodeVar412 == 14u ) ) )) {

				let nodeConst202 = ( nodeVar387 - float3( 1.0, 0.0, 1.0 ) );
				nodeVar1170 = nodeConst202.x;

			} else {

				let nodeConst202 = ( nodeVar387 - float3( 1.0, 0.0, 1.0 ) );
				nodeVar1170 = nodeConst202.z;

			}

			nodeVar1169 = nodeVar1170;

		}

		nodeVar1168 = nodeVar1169;

	} else {


		if (( ( nodeVar412 < 4u ) )) {

			let nodeConst202 = ( nodeVar387 - float3( 1.0, 0.0, 1.0 ) );
			nodeVar1171 = nodeConst202.y;

		} else {


			if (( ( ( nodeVar412 == 12u ) || ( nodeVar412 == 14u ) ) )) {

				let nodeConst202 = ( nodeVar387 - float3( 1.0, 0.0, 1.0 ) );
				nodeVar1172 = nodeConst202.x;

			} else {

				let nodeConst202 = ( nodeVar387 - float3( 1.0, 0.0, 1.0 ) );
				nodeVar1172 = nodeConst202.z;

			}

			nodeVar1171 = nodeVar1172;

		}

		nodeVar1168 = ( - nodeVar1171 );

	}


	if (( ( ( nodeVar416 & 1u ) == 0u ) )) {


		if (( ( nodeVar416 < 8u ) )) {

			let nodeConst203 = ( nodeVar387 - float3( 0.0, 1.0, 1.0 ) );
			nodeVar1174 = nodeConst203.x;

		} else {

			let nodeConst203 = ( nodeVar387 - float3( 0.0, 1.0, 1.0 ) );
			nodeVar1174 = nodeConst203.y;

		}

		nodeVar1173 = nodeVar1174;

	} else {


		if (( ( nodeVar416 < 8u ) )) {

			let nodeConst203 = ( nodeVar387 - float3( 0.0, 1.0, 1.0 ) );
			nodeVar1175 = nodeConst203.x;

		} else {

			let nodeConst203 = ( nodeVar387 - float3( 0.0, 1.0, 1.0 ) );
			nodeVar1175 = nodeConst203.y;

		}

		nodeVar1173 = ( - nodeVar1175 );

	}


	if (( ( ( nodeVar416 & 2u ) == 0u ) )) {


		if (( ( nodeVar416 < 4u ) )) {

			let nodeConst203 = ( nodeVar387 - float3( 0.0, 1.0, 1.0 ) );
			nodeVar1177 = nodeConst203.y;

		} else {


			if (( ( ( nodeVar416 == 12u ) || ( nodeVar416 == 14u ) ) )) {

				let nodeConst203 = ( nodeVar387 - float3( 0.0, 1.0, 1.0 ) );
				nodeVar1178 = nodeConst203.x;

			} else {

				let nodeConst203 = ( nodeVar387 - float3( 0.0, 1.0, 1.0 ) );
				nodeVar1178 = nodeConst203.z;

			}

			nodeVar1177 = nodeVar1178;

		}

		nodeVar1176 = nodeVar1177;

	} else {


		if (( ( nodeVar416 < 4u ) )) {

			let nodeConst203 = ( nodeVar387 - float3( 0.0, 1.0, 1.0 ) );
			nodeVar1179 = nodeConst203.y;

		} else {


			if (( ( ( nodeVar416 == 12u ) || ( nodeVar416 == 14u ) ) )) {

				let nodeConst203 = ( nodeVar387 - float3( 0.0, 1.0, 1.0 ) );
				nodeVar1180 = nodeConst203.x;

			} else {

				let nodeConst203 = ( nodeVar387 - float3( 0.0, 1.0, 1.0 ) );
				nodeVar1180 = nodeConst203.z;

			}

			nodeVar1179 = nodeVar1180;

		}

		nodeVar1176 = ( - nodeVar1179 );

	}


	if (( ( ( nodeVar420 & 1u ) == 0u ) )) {


		if (( ( nodeVar420 < 8u ) )) {

			let nodeConst204 = ( nodeVar387 - float3( 1.0, 1.0, 1.0 ) );
			nodeVar1182 = nodeConst204.x;

		} else {

			let nodeConst204 = ( nodeVar387 - float3( 1.0, 1.0, 1.0 ) );
			nodeVar1182 = nodeConst204.y;

		}

		nodeVar1181 = nodeVar1182;

	} else {


		if (( ( nodeVar420 < 8u ) )) {

			let nodeConst204 = ( nodeVar387 - float3( 1.0, 1.0, 1.0 ) );
			nodeVar1183 = nodeConst204.x;

		} else {

			let nodeConst204 = ( nodeVar387 - float3( 1.0, 1.0, 1.0 ) );
			nodeVar1183 = nodeConst204.y;

		}

		nodeVar1181 = ( - nodeVar1183 );

	}


	if (( ( ( nodeVar420 & 2u ) == 0u ) )) {


		if (( ( nodeVar420 < 4u ) )) {

			let nodeConst204 = ( nodeVar387 - float3( 1.0, 1.0, 1.0 ) );
			nodeVar1185 = nodeConst204.y;

		} else {


			if (( ( ( nodeVar420 == 12u ) || ( nodeVar420 == 14u ) ) )) {

				let nodeConst204 = ( nodeVar387 - float3( 1.0, 1.0, 1.0 ) );
				nodeVar1186 = nodeConst204.x;

			} else {

				let nodeConst204 = ( nodeVar387 - float3( 1.0, 1.0, 1.0 ) );
				nodeVar1186 = nodeConst204.z;

			}

			nodeVar1185 = nodeVar1186;

		}

		nodeVar1184 = nodeVar1185;

	} else {


		if (( ( nodeVar420 < 4u ) )) {

			let nodeConst204 = ( nodeVar387 - float3( 1.0, 1.0, 1.0 ) );
			nodeVar1187 = nodeConst204.y;

		} else {


			if (( ( ( nodeVar420 == 12u ) || ( nodeVar420 == 14u ) ) )) {

				let nodeConst204 = ( nodeVar387 - float3( 1.0, 1.0, 1.0 ) );
				nodeVar1188 = nodeConst204.x;

			} else {

				let nodeConst204 = ( nodeVar387 - float3( 1.0, 1.0, 1.0 ) );
				nodeVar1188 = nodeConst204.z;

			}

			nodeVar1187 = nodeVar1188;

		}

		nodeVar1184 = ( - nodeVar1187 );

	}

	textureStore( nodeUniform0, uint2( nodeConst0 ), float4( clamp( ( ( clamp( ( ( ( ( ( ( ( ( ( ( ( 0.0 + ( lerp( lerp( lerp( ( nodeVar421 + nodeVar424 ), ( nodeVar429 + nodeVar432 ), nodeVar3.x ), lerp( ( nodeVar437 + nodeVar440 ), ( nodeVar445 + nodeVar448 ), nodeVar3.x ), nodeVar3.y ), lerp( lerp( ( nodeVar453 + nodeVar456 ), ( nodeVar461 + nodeVar464 ), nodeVar3.x ), lerp( ( nodeVar469 + nodeVar472 ), ( nodeVar477 + nodeVar480 ), nodeVar3.x ), nodeVar3.y ), nodeVar3.z ) * 0.5 ) ) + ( lerp( lerp( lerp( ( nodeVar485 + nodeVar488 ), ( nodeVar493 + nodeVar496 ), nodeVar38.x ), lerp( ( nodeVar501 + nodeVar504 ), ( nodeVar509 + nodeVar512 ), nodeVar38.x ), nodeVar38.y ), lerp( lerp( ( nodeVar517 + nodeVar520 ), ( nodeVar525 + nodeVar528 ), nodeVar38.x ), lerp( ( nodeVar533 + nodeVar536 ), ( nodeVar541 + nodeVar544 ), nodeVar38.x ), nodeVar38.y ), nodeVar38.z ) * 0.25 ) ) + ( lerp( lerp( lerp( ( nodeVar549 + nodeVar552 ), ( nodeVar557 + nodeVar560 ), nodeVar73.x ), lerp( ( nodeVar565 + nodeVar568 ), ( nodeVar573 + nodeVar576 ), nodeVar73.x ), nodeVar73.y ), lerp( lerp( ( nodeVar581 + nodeVar584 ), ( nodeVar589 + nodeVar592 ), nodeVar73.x ), lerp( ( nodeVar597 + nodeVar600 ), ( nodeVar605 + nodeVar608 ), nodeVar73.x ), nodeVar73.y ), nodeVar73.z ) * 0.125 ) ) + ( lerp( lerp( lerp( ( nodeVar613 + nodeVar616 ), ( nodeVar621 + nodeVar624 ), nodeVar108.x ), lerp( ( nodeVar629 + nodeVar632 ), ( nodeVar637 + nodeVar640 ), nodeVar108.x ), nodeVar108.y ), lerp( lerp( ( nodeVar645 + nodeVar648 ), ( nodeVar653 + nodeVar656 ), nodeVar108.x ), lerp( ( nodeVar661 + nodeVar664 ), ( nodeVar669 + nodeVar672 ), nodeVar108.x ), nodeVar108.y ), nodeVar108.z ) * 0.0625 ) ) + ( lerp( lerp( lerp( ( nodeVar677 + nodeVar680 ), ( nodeVar685 + nodeVar688 ), nodeVar143.x ), lerp( ( nodeVar693 + nodeVar696 ), ( nodeVar701 + nodeVar704 ), nodeVar143.x ), nodeVar143.y ), lerp( lerp( ( nodeVar709 + nodeVar712 ), ( nodeVar717 + nodeVar720 ), nodeVar143.x ), lerp( ( nodeVar725 + nodeVar728 ), ( nodeVar733 + nodeVar736 ), nodeVar143.x ), nodeVar143.y ), nodeVar143.z ) * 0.03125 ) ) / 0.96875 ) * 0.5 ) + 0.5 ) - 0.5 ) * 1.32 ) + 0.5 ), 0.0, 1.0 ) + ( ( ( ( ( ( ( ( ( ( ( ( 0.0 + ( lerp( lerp( lerp( ( nodeVar741 + nodeVar744 ), ( nodeVar749 + nodeVar752 ), nodeVar178.x ), lerp( ( nodeVar757 + nodeVar760 ), ( nodeVar765 + nodeVar768 ), nodeVar178.x ), nodeVar178.y ), lerp( lerp( ( nodeVar773 + nodeVar776 ), ( nodeVar781 + nodeVar784 ), nodeVar178.x ), lerp( ( nodeVar789 + nodeVar792 ), ( nodeVar797 + nodeVar800 ), nodeVar178.x ), nodeVar178.y ), nodeVar178.z ) * 0.5 ) ) + ( lerp( lerp( lerp( ( nodeVar805 + nodeVar808 ), ( nodeVar813 + nodeVar816 ), nodeVar213.x ), lerp( ( nodeVar821 + nodeVar824 ), ( nodeVar829 + nodeVar832 ), nodeVar213.x ), nodeVar213.y ), lerp( lerp( ( nodeVar837 + nodeVar840 ), ( nodeVar845 + nodeVar848 ), nodeVar213.x ), lerp( ( nodeVar853 + nodeVar856 ), ( nodeVar861 + nodeVar864 ), nodeVar213.x ), nodeVar213.y ), nodeVar213.z ) * 0.25 ) ) + ( lerp( lerp( lerp( ( nodeVar869 + nodeVar872 ), ( nodeVar877 + nodeVar880 ), nodeVar248.x ), lerp( ( nodeVar885 + nodeVar888 ), ( nodeVar893 + nodeVar896 ), nodeVar248.x ), nodeVar248.y ), lerp( lerp( ( nodeVar901 + nodeVar904 ), ( nodeVar909 + nodeVar912 ), nodeVar248.x ), lerp( ( nodeVar917 + nodeVar920 ), ( nodeVar925 + nodeVar928 ), nodeVar248.x ), nodeVar248.y ), nodeVar248.z ) * 0.125 ) ) + ( lerp( lerp( lerp( ( nodeVar933 + nodeVar936 ), ( nodeVar941 + nodeVar944 ), nodeVar283.x ), lerp( ( nodeVar949 + nodeVar952 ), ( nodeVar957 + nodeVar960 ), nodeVar283.x ), nodeVar283.y ), lerp( lerp( ( nodeVar965 + nodeVar968 ), ( nodeVar973 + nodeVar976 ), nodeVar283.x ), lerp( ( nodeVar981 + nodeVar984 ), ( nodeVar989 + nodeVar992 ), nodeVar283.x ), nodeVar283.y ), nodeVar283.z ) * 0.0625 ) ) + ( lerp( lerp( lerp( ( nodeVar997 + nodeVar1000 ), ( nodeVar1005 + nodeVar1008 ), nodeVar318.x ), lerp( ( nodeVar1013 + nodeVar1016 ), ( nodeVar1021 + nodeVar1024 ), nodeVar318.x ), nodeVar318.y ), lerp( lerp( ( nodeVar1029 + nodeVar1032 ), ( nodeVar1037 + nodeVar1040 ), nodeVar318.x ), lerp( ( nodeVar1045 + nodeVar1048 ), ( nodeVar1053 + nodeVar1056 ), nodeVar318.x ), nodeVar318.y ), nodeVar318.z ) * 0.03125 ) ) + ( lerp( lerp( lerp( ( nodeVar1061 + nodeVar1064 ), ( nodeVar1069 + nodeVar1072 ), nodeVar353.x ), lerp( ( nodeVar1077 + nodeVar1080 ), ( nodeVar1085 + nodeVar1088 ), nodeVar353.x ), nodeVar353.y ), lerp( lerp( ( nodeVar1093 + nodeVar1096 ), ( nodeVar1101 + nodeVar1104 ), nodeVar353.x ), lerp( ( nodeVar1109 + nodeVar1112 ), ( nodeVar1117 + nodeVar1120 ), nodeVar353.x ), nodeVar353.y ), nodeVar353.z ) * 0.015625 ) ) / 0.984375 ) * 0.5 ) + 0.5 ) * 2.0 ) - 1.0 ) * 0.13 ) ) + -0.24 ), 0.0, 1.0 ), clamp( ( ( ( ( 0.0 + ( lerp( lerp( lerp( ( nodeVar1125 + nodeVar1128 ), ( nodeVar1133 + nodeVar1136 ), nodeVar388.x ), lerp( ( nodeVar1141 + nodeVar1144 ), ( nodeVar1149 + nodeVar1152 ), nodeVar388.x ), nodeVar388.y ), lerp( lerp( ( nodeVar1157 + nodeVar1160 ), ( nodeVar1165 + nodeVar1168 ), nodeVar388.x ), lerp( ( nodeVar1173 + nodeVar1176 ), ( nodeVar1181 + nodeVar1184 ), nodeVar388.x ), nodeVar388.y ), nodeVar388.z ) * 0.5 ) ) / 0.5 ) * 0.5 ) + 0.5 ), 0.0, 1.0 ), 0.0, 1.0 ) );
}
