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


struct OutputStruct {
    [[vk::location(0)]] float4 color : SV_Target0;
};

struct objectStruct {
    float4x4 nodeUniform0;
    float4 nodeUniform2;
    float3 nodeUniform4;
    float3 nodeUniform5;
    float3 nodeUniform6;
    float2 nodeUniform7;
    float nodeUniform8;
    float2 nodeUniform10;
    float nodeUniform11;
    float nodeUniform12;
    float2 nodeUniform13;
    float nodeUniform15;
    float nodeUniform16;
    float3 nodeUniform19;
    float3 nodeUniform20;
    float nodeUniform21;
    float nodeUniform22;
    float nodeUniform23;
    float nodeUniform24;
    float nodeUniform25;
    float3 nodeUniform26;
    float nodeUniform27;
    float nodeUniform28;
    float nodeUniform29;
    float3 nodeUniform30;
    float nodeUniform31;
    float nodeUniform32;
    float3x3 nodeUniform34;
    float nodeUniform35;
    float3 nodeUniform36;
    float nodeUniform38;
    float nodeUniform39;
    float nodeUniform40;
    float nodeUniform41;
    float nodeUniform42;
    float nodeUniform43;
    float nodeUniform44;
    float nodeUniform45;
    float nodeUniform46;
    float nodeUniform47;
    float nodeUniform48;
    float nodeUniform49;
    float3x3 nodeUniform50;
    float nodeUniform53;
    float nodeUniform54;
    float nodeUniform55;
    float nodeUniform56;
    float nodeUniform57;
    float2 nodeUniform58;
    float3 nodeUniform59;
    float4 nodeUniform60;
    float3 nodeUniform61;
    float4 nodeUniform62;
    float3 nodeUniform63;
    float4 nodeUniform64;
    float3 nodeUniform65;
    float4 nodeUniform66;
    float nodeUniform67;
    float3 nodeUniform68;
    float nodeUniform69;
    float4x4 nodeUniform72;
};

struct renderStruct {
    float4x4 cameraProjectionMatrix;
    float4x4 cameraViewMatrix;
    float2 nodeUniform1;
};

static OutputStruct output = (OutputStruct)0;

[[vk::binding(1, 1)]] SamplerState nodeUniform3_sampler : register(s1, space1);

[[vk::binding(2, 1)]] Texture2D<float4> nodeUniform3 : register(t2, space1);

[[vk::binding(3, 1)]] SamplerState nodeUniform9_sampler : register(s3, space1);

[[vk::binding(4, 1)]] Texture2D<float4> nodeUniform9 : register(t4, space1);

[[vk::binding(5, 1)]] SamplerState nodeUniform14_sampler : register(s5, space1);

[[vk::binding(6, 1)]] Texture2D<float4> nodeUniform14 : register(t6, space1);

[[vk::binding(7, 1)]] SamplerState nodeUniform17_sampler : register(s7, space1);

[[vk::binding(8, 1)]] Texture2D<float4> nodeUniform17 : register(t8, space1);

[[vk::binding(9, 1)]] SamplerState nodeUniform18_sampler : register(s9, space1);

[[vk::binding(10, 1)]] Texture2D<float4> nodeUniform18 : register(t10, space1);

[[vk::binding(11, 1)]] Texture2D<float4> nodeUniform33 : register(t11, space1);

[[vk::binding(12, 1)]] StructuredBuffer<float4> cloudColumnTopRead : register(t12, space1);

uint djk_length_cloudColumnTopRead() { uint n, stride; cloudColumnTopRead.GetDimensions(n,stride); return n; }

[[vk::binding(13, 1)]] StructuredBuffer<uint> nodeUniform51 : register(t13, space1);

uint djk_length_nodeUniform51() { uint n, stride; nodeUniform51.GetDimensions(n,stride); return n; }

[[vk::binding(14, 1)]] StructuredBuffer<float4> nodeUniform52 : register(t14, space1);

uint djk_length_nodeUniform52() { uint n, stride; nodeUniform52.GetDimensions(n,stride); return n; }

[[vk::binding(0, 1)]] ConstantBuffer<objectStruct> object : register(b0, space1);

[[vk::binding(0, 0)]] ConstantBuffer<renderStruct> render : register(b0, space0);

static float3 nodeVar0 = (float3)0;

static float nodeVar1 = (float)0;

static float nodeVar2 = (float)0;

static float4 nodeVar3 = (float4)0;

static float4 nodeVar4 = (float4)0;

static float4 nodeVar5 = (float4)0;

static float4 nodeVar6 = (float4)0;

static float4 nodeVar7 = (float4)0;

static float4 nodeVar8 = (float4)0;

static float4 nodeVar9 = (float4)0;

static float4 nodeVar10 = (float4)0;

static float3 nodeVar11 = (float3)0;

static float nodeVar12 = (float)0;

static float2 nodeVar13 = (float2)0;

static float nodeVar14 = (float)0;

static float nodeVar15 = (float)0;

static float4 nodeVar16 = (float4)0;

static float2 nodeVar17 = (float2)0;

static float4 nodeVar18 = (float4)0;

static float4 nodeVar19 = (float4)0;

static float4 nodeVar20 = (float4)0;

static float4 nodeVar21 = (float4)0;

static float4 nodeVar22 = (float4)0;

static float2 nodeVar23 = (float2)0;

static float2 nodeVar24 = (float2)0;

static float2 nodeVar25 = (float2)0;

static float2 nodeVar26 = (float2)0;

static float2 nodeVar27 = (float2)0;

static float4 nodeVar28 = (float4)0;

static float4 nodeVar29 = (float4)0;

static float4 nodeVar30 = (float4)0;

static float4 nodeVar31 = (float4)0;

static float4 nodeVar32 = (float4)0;

static float4 nodeVar33 = (float4)0;

static float3 nodeVar34 = (float3)0;

static float3 nodeVar35 = (float3)0;

static float nodeVar36 = (float)0;

static float nodeVar37 = (float)0;

static float4 nodeVar38 = (float4)0;

static float4 nodeVar39 = (float4)0;

static float4 nodeVar40 = (float4)0;

static float2 nodeVar41 = (float2)0;

static float2 nodeVar42 = (float2)0;

static float2 nodeVar43 = (float2)0;

static float nodeVar44 = (float)0;

static float3 nodeVar45 = (float3)0;

static float3 nodeVar46 = (float3)0;

static float nodeVar47 = (float)0;

static float nodeVar48 = (float)0;

static float4 nodeVar49 = (float4)0;

static float4 nodeVar50 = (float4)0;

static float4 nodeVar51 = (float4)0;

static float2 nodeVar52 = (float2)0;

static float2 nodeVar53 = (float2)0;

static float2 nodeVar54 = (float2)0;

static float nodeVar55 = (float)0;

static float3 nodeVar56 = (float3)0;

static float3 nodeVar57 = (float3)0;

static float4 nodeVar58 = (float4)0;

static float nodeVar59 = (float)0;

static float3 nodeVar60 = (float3)0;

static float nodeVar61 = (float)0;

static float3 nodeVar62 = (float3)0;

static float nodeVar63 = (float)0;

static float3 nodeVar64 = (float3)0;

static float nodeVar65 = (float)0;

static float nodeVar66 = (float)0;

static float nodeVar67 = (float)0;

static float nodeVar68 = (float)0;

static int nodeVar69 = (int)0;

static int nodeVar70 = (int)0;

static int nodeVar71 = (int)0;

static int nodeVar72 = (int)0;

static int nodeVar73 = (int)0;

static int nodeVar74 = (int)0;

static int nodeVar75 = (int)0;

static int nodeVar76 = (int)0;

static float nodeVar77 = (float)0;

static float3 nodeVar78 = (float3)0;

static float3 nodeVar79 = (float3)0;

static float nodeVar80 = (float)0;

static float nodeVar81 = (float)0;

static float nodeVar82 = (float)0;

static float nodeVar83 = (float)0;

static float nodeVar84 = (float)0;

static float nodeVar85 = (float)0;

static float2 nodeVar86 = (float2)0;

static float2 nodeVar87 = (float2)0;

static float nodeVar88 = (float)0;

static float nodeVar89 = (float)0;

static float2 nodeVar90 = (float2)0;

static float2 nodeVar91 = (float2)0;

static uint nodeVar92 = (uint)0;

static int nodeVar93 = (int)0;

static int nodeVar94 = (int)0;

static int nodeVar95 = (int)0;

static float4 nodeVar96 = (float4)0;

static float nodeVar97 = (float)0;

static float3 nodeVar98 = (float3)0;

static float nodeVar99 = (float)0;

static float4 nodeVar100 = (float4)0;

static float3 nodeVar101 = (float3)0;

static float3 nodeVar102 = (float3)0;

static float nodeVar103 = (float)0;

static float nodeVar104 = (float)0;

static float nodeVar105 = (float)0;

static float nodeVar106 = (float)0;

static float nodeVar107 = (float)0;

static float nodeVar108 = (float)0;

static float2 nodeVar109 = (float2)0;

static float2 nodeVar110 = (float2)0;

static float nodeVar111 = (float)0;

static float nodeVar112 = (float)0;

static float2 nodeVar113 = (float2)0;

static float2 nodeVar114 = (float2)0;

static float2 nodeVar115 = (float2)0;

static float2 nodeVar116 = (float2)0;

static float nodeVar117 = (float)0;

static float nodeVar118 = (float)0;

static float3 nodeVar119 = (float3)0;

static float nodeVar120 = (float)0;

static float3 nodeVar121 = (float3)0;

static float nodeVar122 = (float)0;

static float nodeVar123 = (float)0;

static float3 nodeVar124 = (float3)0;

static float nodeVar125 = (float)0;

static float nodeVar126 = (float)0;

static float3 nodeVar127 = (float3)0;

static float3 nodeVar128 = (float3)0;

static float nodeVar129 = (float)0;

static float nodeVar130 = (float)0;

static float nodeVar131 = (float)0;

static float nodeVar132 = (float)0;

static float nodeVar133 = (float)0;

static float nodeVar134 = (float)0;

static float2 nodeVar135 = (float2)0;

static float2 nodeVar136 = (float2)0;

static float nodeVar137 = (float)0;

static float nodeVar138 = (float)0;

static float2 nodeVar139 = (float2)0;

static float2 nodeVar140 = (float2)0;

static float2 nodeVar141 = (float2)0;

static float2 nodeVar142 = (float2)0;

static float nodeVar143 = (float)0;

static float nodeVar144 = (float)0;

static float3 nodeVar145 = (float3)0;

static float nodeVar146 = (float)0;

static float3 nodeVar147 = (float3)0;

static float nodeVar148 = (float)0;

static float nodeVar149 = (float)0;

static float3 nodeVar150 = (float3)0;

static float nodeVar151 = (float)0;

static float nodeVar152 = (float)0;

static float3 nodeVar153 = (float3)0;

static float nodeVar154 = (float)0;

static float3 nodeVar155 = (float3)0;

static float nodeVar156 = (float)0;

float2 cloudDirectionToDome(float3 d);

float3 atmoMuTexel(float mu, float r, float n);

float3 atmoBsplineTaps(float c);

float atmoSkyRayleighPhase(float nu, float k);

float atmoPolariser(float nu, float p);

float atmoCornetteShanks(float nu, float g);

float atmoSkyShadow(float3 dir, float3 light, float depth, float softness);

float deckPattern(float3 d, float3 local, float3 deck, float djk_flat);

float3 deckGlow(float3 d, float3 deck, float opacity, float3 sunDir, float3 moonDir, float3 tint, float4 shares, float4 form, float pattern);

float ponlaiNightHash3(float3 p);

float ponlaiNightNoise3(float3 p);

float ponlaiMilkyWay(float3 c, float mask, float fine);

float ponlaiNightHash(float2 p);

float ponlaiNightNoise(float2 p);

float cloudLayerDistance(float h, float mu, float a);


float2 cloudDirectionToDome(float3 d) {
return float2( ( ( atan2( d.z, d.x ) * 0.15915494309189535 ) + 0.5 ), sqrt( max( ( asin( clamp( d.y, 0.0, 1.0 ) ) * 0.6366197723675814 ), 0.0 ) ) );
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


float ponlaiMilkyWay(float3 c, float mask, float fine) {
float nodeVar0 = (float)0;

	nodeVar0 = ( pow( ( max( ( ( mask * mask ) - 0.03 ), 0.0 ) / 0.97 ), 0.75 ) * 2.2 );

	if (( ( ( nodeVar0 > 0.01 ) && ( fine > 0.5 ) ) )) {

		nodeVar0 = ( nodeVar0 * ( ( ( ( ponlaiNightNoise3( ( ( c * float3( 61.0 ) ) + float3( 7.7 ) ) ) - 0.5 ) * 0.2 ) + 1.0 ) * ( ( ( ( ponlaiNightNoise3( ( ( c * float3( 170.0 ) ) + float3( 4.4 ) ) ) * 0.55 ) + ( ponlaiNightNoise3( ( ( c * float3( 390.0 ) ) + float3( 8.8 ) ) ) * 0.45 ) ) * 0.5 ) + 0.75 ) ) );
		

	}


	return nodeVar0;
}


float ponlaiNightHash(float2 p) {
return frac( ( sin( dot( p, float2( 153.71, 61.39 ) ) ) * 39241.173 ) );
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


[shader("fragment")]
OutputStruct main(float4 fragCoord : SV_Position) {
let nodeConst0 = float2( ( ( ( fragCoord.xy / render.nodeUniform1 ).x * 2.0 ) - 1.0 ), ( 1.0 - ( ( fragCoord.xy / render.nodeUniform1 ).y * 2.0 ) ) );
	nodeVar0 = normalize( ( mul(float4( float3( ( ( nodeConst0.x + object.nodeUniform2.z ) / object.nodeUniform2.x ), ( ( nodeConst0.y + object.nodeUniform2.w ) / object.nodeUniform2.y ), -1.0 ), 0.0 ), object.nodeUniform0) ).xyz );
	nodeVar1 = clamp( frac( ( ( atan2( nodeVar0.z, nodeVar0.x ) * 0.15915494309189535 ) + 1.0 ) ), 0.00390625, 0.99609375 );
	nodeVar2 = clamp( sqrt( max( nodeVar0.y, 0.0 ) ), 0.015625, 0.984375 );
	nodeVar3 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, float2( ( ( nodeVar1 + 0.0 ) / 4.0 ), nodeVar2 ), 0.0 );
	nodeVar4 = nodeVar3;
	nodeVar5 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, float2( ( ( nodeVar1 + 1.0 ) / 4.0 ), nodeVar2 ), 0.0 );
	nodeVar6 = nodeVar5;
	nodeVar7 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, float2( ( ( nodeVar1 + 2.0 ) / 4.0 ), nodeVar2 ), 0.0 );
	nodeVar8 = nodeVar7;
	nodeVar9 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, float2( ( ( nodeVar1 + 3.0 ) / 4.0 ), nodeVar2 ), 0.0 );
	nodeVar10 = nodeVar9;
	nodeVar11 = normalize( float3( nodeVar0.x, max( nodeVar0.y, 0.0 ), nodeVar0.z ) );
	nodeVar12 = dot( nodeVar11, object.nodeUniform4 );
	let nodeConst1 = ( float2( dot( nodeVar11, object.nodeUniform5 ), dot( nodeVar11, object.nodeUniform6 ) ) / ( object.nodeUniform7 * float2( max( nodeVar12, 0.0001 ) ) ) );
	nodeVar13 = float2( ( ( nodeConst1.x * 0.5 ) + 0.5 ), ( 0.5 - ( nodeConst1.y * 0.5 ) ) );

	if (( ( ( object.nodeUniform8 > 0.5 ) && ( nodeVar12 > 0.01 ) ) )) {

		nodeVar14 = 1.0;

	} else {

		nodeVar14 = 0.0;

	}

	nodeVar15 = ( smoothstep( 0.0, 0.04, min( min( nodeVar13.x, ( 1.0 - nodeVar13.x ) ), min( nodeVar13.y, ( 1.0 - nodeVar13.y ) ) ) ) * nodeVar14 );
	nodeVar16 = float4( 0.0, 0.0, 0.0, 0.0 );

	if (( ( nodeVar15 < 1.0 ) )) {

		nodeVar17 = cloudDirectionToDome( nodeVar11 );
		nodeVar18 = textureSampleLevel( nodeUniform9, nodeUniform9_sampler, ( nodeVar17 + ( object.nodeUniform10 * float2( -1.0, -1.0 ) ) ), 0.0 );
		nodeVar19 = textureSampleLevel( nodeUniform9, nodeUniform9_sampler, ( nodeVar17 + ( object.nodeUniform10 * float2( 1.0, -1.0 ) ) ), 0.0 );
		nodeVar20 = textureSampleLevel( nodeUniform9, nodeUniform9_sampler, ( nodeVar17 + ( object.nodeUniform10 * float2( -1.0, 1.0 ) ) ), 0.0 );
		nodeVar21 = textureSampleLevel( nodeUniform9, nodeUniform9_sampler, ( nodeVar17 + ( object.nodeUniform10 * float2( 1.0, 1.0 ) ) ), 0.0 );
		nodeVar22 = ( ( ( ( nodeVar18 + nodeVar19 ) + nodeVar20 ) + nodeVar21 ) * float4( 0.25 ) );
		let nodeConst2 = smoothstep( -0.04, 0.0, nodeVar11.y );
		nodeVar16 = float4( ( ( ( nodeVar22.xyz * float3( object.nodeUniform11 ) ) * float3( object.nodeUniform12 ) ) * float3( nodeConst2 ) ), lerp( 1.0, nodeVar22.w, nodeConst2 ) );
		

	}


	if (( ( nodeVar15 > 0.0 ) )) {

		let nodeConst3 = ( nodeVar13 * object.nodeUniform13 );
		nodeVar23 = ( floor( ( nodeConst3 - float2( 0.5 ) ) ) + float2( 0.5 ) );
		nodeVar24 = ( nodeConst3 - nodeVar23 );
		nodeVar25 = ( nodeVar24 * ( ( nodeVar24 * ( ( nodeVar24 * float2( -1.5 ) ) + float2( 2.0 ) ) ) + float2( 0.5 ) ) );
		nodeVar26 = ( ( ( ( nodeVar24 * nodeVar24 ) * ( ( nodeVar24 * float2( 1.5 ) ) - float2( 2.5 ) ) ) + float2( 1.0 ) ) + nodeVar25 );
		nodeVar27 = ( ( nodeVar23 + ( nodeVar25 / nodeVar26 ) ) / object.nodeUniform13 );
		let nodeConst4 = ( ( nodeVar23 - float2( 1.0 ) ) / object.nodeUniform13 );
		nodeVar28 = textureSampleLevel( nodeUniform14, nodeUniform14_sampler, float2( nodeVar27.x, nodeConst4.y ), 0.0 );
		let nodeConst5 = ( nodeVar24 * ( ( nodeVar24 * ( ( nodeVar24 * float2( -0.5 ) ) + float2( 1.0 ) ) ) - float2( 0.5 ) ) );
		let nodeConst6 = ( nodeVar26.x * nodeConst5.y );
		nodeVar29 = textureSampleLevel( nodeUniform14, nodeUniform14_sampler, float2( nodeConst4.x, nodeVar27.y ), 0.0 );
		let nodeConst7 = ( nodeConst5.x * nodeVar26.y );
		nodeVar30 = textureSampleLevel( nodeUniform14, nodeUniform14_sampler, nodeVar27, 0.0 );
		let nodeConst8 = ( nodeVar26.x * nodeVar26.y );
		let nodeConst9 = ( ( nodeVar23 + float2( 2.0 ) ) / object.nodeUniform13 );
		nodeVar31 = textureSampleLevel( nodeUniform14, nodeUniform14_sampler, float2( nodeConst9.x, nodeVar27.y ), 0.0 );
		let nodeConst10 = ( ( nodeVar24 * nodeVar24 ) * ( ( nodeVar24 * float2( 0.5 ) ) - float2( 0.5 ) ) );
		let nodeConst11 = ( nodeConst10.x * nodeVar26.y );
		nodeVar32 = textureSampleLevel( nodeUniform14, nodeUniform14_sampler, float2( nodeVar27.x, nodeConst9.y ), 0.0 );
		let nodeConst12 = ( nodeVar26.x * nodeConst10.y );
		let nodeConst13 = max( ( ( ( ( ( ( nodeVar28 * float4( nodeConst6 ) ) + ( nodeVar29 * float4( nodeConst7 ) ) ) + ( nodeVar30 * float4( nodeConst8 ) ) ) + ( nodeVar31 * float4( nodeConst11 ) ) ) + ( nodeVar32 * float4( nodeConst12 ) ) ) / float4( ( ( ( ( nodeConst6 + nodeConst7 ) + nodeConst8 ) + nodeConst11 ) + nodeConst12 ) ) ), float4( 0.0, 0.0, 0.0, 0.0 ) );
		nodeVar16 = lerp( nodeVar16, float4( ( nodeConst13.xyz * float3( object.nodeUniform15 ) ), min( nodeConst13.w, 1.0 ) ), nodeVar15 );
		

	}

	nodeVar33 = nodeVar16;
	nodeVar34 = atmoMuTexel( nodeVar11.y, object.nodeUniform16, 512.0 );
	nodeVar35 = atmoBsplineTaps( nodeVar34.x );
	nodeVar36 = ( clamp( nodeVar35.x, nodeVar34.y, nodeVar34.z ) / 512.0 );
	nodeVar37 = ( clamp( nodeVar35.y, nodeVar34.y, nodeVar34.z ) / 512.0 );
	let nodeConst14 = float2( nodeVar37, 0.25 );
	nodeVar38 = textureSampleLevel( nodeUniform17, nodeUniform17_sampler, nodeConst14, 0.0 );
	let nodeConst15 = float2( nodeVar36, 0.25 );
	nodeVar39 = textureSampleLevel( nodeUniform17, nodeUniform17_sampler, nodeConst15, 0.0 );
	nodeVar40 = lerp( nodeVar38, nodeVar39, nodeVar35.z );
	let nodeConst16 = float2( nodeVar37, 0.25 );
	nodeVar41 = textureSampleLevel( nodeUniform18, nodeUniform18_sampler, nodeConst16, 0.0 ).xy;
	let nodeConst17 = float2( nodeVar36, 0.25 );
	nodeVar42 = textureSampleLevel( nodeUniform18, nodeUniform18_sampler, nodeConst17, 0.0 ).xy;
	nodeVar43 = lerp( nodeVar41, nodeVar42, nodeVar35.z );
	nodeVar44 = dot( nodeVar11, object.nodeUniform19 );
	nodeVar45 = atmoMuTexel( nodeVar11.y, object.nodeUniform16, 512.0 );
	nodeVar46 = atmoBsplineTaps( nodeVar45.x );
	nodeVar47 = ( clamp( nodeVar46.x, nodeVar45.y, nodeVar45.z ) / 512.0 );
	nodeVar48 = ( clamp( nodeVar46.y, nodeVar45.y, nodeVar45.z ) / 512.0 );
	let nodeConst18 = float2( nodeVar48, 0.75 );
	nodeVar49 = textureSampleLevel( nodeUniform17, nodeUniform17_sampler, nodeConst18, 0.0 );
	let nodeConst19 = float2( nodeVar47, 0.75 );
	nodeVar50 = textureSampleLevel( nodeUniform17, nodeUniform17_sampler, nodeConst19, 0.0 );
	nodeVar51 = lerp( nodeVar49, nodeVar50, nodeVar46.z );
	let nodeConst20 = float2( nodeVar48, 0.75 );
	nodeVar52 = textureSampleLevel( nodeUniform18, nodeUniform18_sampler, nodeConst20, 0.0 ).xy;
	let nodeConst21 = float2( nodeVar47, 0.75 );
	nodeVar53 = textureSampleLevel( nodeUniform18, nodeUniform18_sampler, nodeConst21, 0.0 ).xy;
	nodeVar54 = lerp( nodeVar52, nodeVar53, nodeVar46.z );
	nodeVar55 = dot( nodeVar11, object.nodeUniform20 );
	nodeVar56 = ( ( ( ( ( ( ( nodeVar40.xyz * float3( ( atmoSkyRayleighPhase( nodeVar44, object.nodeUniform21 ) * atmoPolariser( nodeVar44, object.nodeUniform22 ) ) ) ) + ( float3( nodeVar40.w, nodeVar43.x, nodeVar43.y ) * float3( atmoCornetteShanks( nodeVar44, object.nodeUniform23 ) ) ) ) * float3( atmoSkyShadow( nodeVar11, object.nodeUniform19, object.nodeUniform24, ( object.nodeUniform25 * 0.017453292519943295 ) ) ) ) * object.nodeUniform26 ) * float3( object.nodeUniform27 ) ) + ( ( ( ( ( ( nodeVar51.xyz * float3( object.nodeUniform28 ) ) * float3( ( atmoSkyRayleighPhase( nodeVar55, object.nodeUniform21 ) * atmoPolariser( nodeVar55, object.nodeUniform22 ) ) ) ) + ( ( float3( nodeVar51.w, nodeVar54.x, nodeVar54.y ) * float3( object.nodeUniform29 ) ) * float3( atmoCornetteShanks( nodeVar55, object.nodeUniform23 ) ) ) ) * float3( atmoSkyShadow( nodeVar11, object.nodeUniform20, object.nodeUniform24, ( object.nodeUniform25 * 0.017453292519943295 ) ) ) ) * object.nodeUniform30 ) * float3( object.nodeUniform31 ) ) ) * float3( object.nodeUniform32 ) );
	nodeVar57 = ( nodeVar33.xyz * float3( object.nodeUniform32 ) );
	nodeVar58 = textureLoad( nodeUniform33, int2( ( mul(float3( float2( int2( 0, 0 ) ), 1.0 ), object.nodeUniform34) ).xy ), uint( 0u ) );
	nodeVar59 = deckPattern( nodeVar11, nodeVar57, nodeVar58.xyz, object.nodeUniform35 );
	nodeVar60 = ( nodeVar57 + deckGlow( nodeVar11, nodeVar58.xyz, ( 1.0 - nodeVar33.w ), object.nodeUniform19, object.nodeUniform20, object.nodeUniform36, float4( cloudColumnTopRead[ 2u ].x, cloudColumnTopRead[ 2u ].y, object.nodeUniform38, lerp( object.nodeUniform39, lerp( object.nodeUniform39, object.nodeUniform40, smoothstep( object.nodeUniform41, object.nodeUniform42, ( acos( clamp( dot( nodeVar11, object.nodeUniform19 ), -1.0, 1.0 ) ) * 57.29577951308232 ) ) ), ( object.nodeUniform43 * object.nodeUniform44 ) ) ), ( ( float4( 0.85, 0.45, 0.3, 0.48 ) * float4( ( 1.0 - object.nodeUniform44 ) ) ) + ( float4( object.nodeUniform45, object.nodeUniform46, object.nodeUniform47, object.nodeUniform48 ) * float4( object.nodeUniform44 ) ) ), nodeVar59 ) );
	nodeVar61 = max( length( fwidth( nodeVar11 ) ), 0.00001 );
	nodeVar62 = float3( 0.0, 0.0, 0.0 );
	nodeVar63 = clamp( object.nodeUniform49, 0.0, 1.0 );

	if (( ( nodeVar63 > 0.0 ) )) {

		nodeVar64 = normalize( ( mul(nodeVar11, object.nodeUniform50) ) );
		nodeVar65 = ( ( frac( ( 0.5 - ( atan2( nodeVar64.y, nodeVar64.x ) / 6.283185307179586 ) ) ) * 1024.0 ) - 0.5 );
		nodeVar66 = ( ( ( acos( clamp( nodeVar64.z, -1.0, 1.0 ) ) / 3.141592653589793 ) * 512.0 ) - 0.5 );
		nodeVar67 = floor( nodeVar65 );
		nodeVar68 = floor( nodeVar66 );
		nodeVar69 = ( int( nodeVar67 ) & 1023 );
		nodeVar70 = ( ( nodeVar69 + 1 ) & 1023 );
		nodeVar71 = int( clamp( nodeVar68, 0.0, 511.0 ) );
		nodeVar72 = int( clamp( ( nodeVar68 + 1.0 ), 0.0, 511.0 ) );
		nodeVar73 = ( ( nodeVar71 * 1024 ) + nodeVar69 );
		nodeVar74 = ( ( nodeVar71 * 1024 ) + nodeVar70 );
		nodeVar75 = ( ( nodeVar72 * 1024 ) + nodeVar69 );
		nodeVar76 = ( ( nodeVar72 * 1024 ) + nodeVar70 );
		let nodeConst22 = ( nodeVar65 - nodeVar67 );
		nodeVar77 = ponlaiMilkyWay( nodeVar64, lerp( lerp( ( float( ( ( nodeUniform51[ ( ( nodeVar73 >> 2u ) + 24576 ) ] >> uint( ( ( nodeVar73 & 3 ) * 8 ) ) ) & 255u ) ) / 255.0 ), ( float( ( ( nodeUniform51[ ( ( nodeVar74 >> 2u ) + 24576 ) ] >> uint( ( ( nodeVar74 & 3 ) * 8 ) ) ) & 255u ) ) / 255.0 ), nodeConst22 ), lerp( ( float( ( ( nodeUniform51[ ( ( nodeVar75 >> 2u ) + 24576 ) ] >> uint( ( ( nodeVar75 & 3 ) * 8 ) ) ) & 255u ) ) / 255.0 ), ( float( ( ( nodeUniform51[ ( ( nodeVar76 >> 2u ) + 24576 ) ] >> uint( ( ( nodeVar76 & 3 ) * 8 ) ) ) & 255u ) ) / 255.0 ), nodeConst22 ), ( nodeVar66 - nodeVar68 ) ), 0.0 );
		nodeVar78 = float3( 0.0, 0.0, 0.0 );
		nodeVar79 = abs( nodeVar64 );
		let nodeConst23 = ( ( nodeVar79.x >= nodeVar79.y ) && ( nodeVar79.x >= nodeVar79.z ) );

		if (( nodeConst23 )) {


			if (( ( nodeVar64.x > 0.0 ) )) {

				nodeVar81 = 0.0;

			} else {

				nodeVar81 = 1.0;

			}

			nodeVar80 = nodeVar81;

		} else {

			let nodeConst24 = ( nodeVar79.y >= nodeVar79.z );

			if (( nodeConst24 )) {


				if (( ( nodeVar64.y > 0.0 ) )) {

					nodeVar83 = 2.0;

				} else {

					nodeVar83 = 3.0;

				}

				nodeVar82 = nodeVar83;

			} else {


				if (( ( nodeVar64.z > 0.0 ) )) {

					nodeVar84 = 4.0;

				} else {

					nodeVar84 = 5.0;

				}

				nodeVar82 = nodeVar84;

			}

			nodeVar80 = nodeVar82;

		}

		nodeVar85 = nodeVar80;

		if (( nodeConst23 )) {

			nodeVar86 = nodeVar64.zy;

		} else {

			let nodeConst24 = ( nodeVar79.y >= nodeVar79.z );

			if (( nodeConst24 )) {

				nodeVar87 = nodeVar64.xz;

			} else {

				nodeVar87 = nodeVar64.xy;

			}

			nodeVar86 = nodeVar87;

		}


		if (( nodeConst23 )) {

			nodeVar88 = nodeVar79.x;

		} else {

			let nodeConst24 = ( nodeVar79.y >= nodeVar79.z );

			if (( nodeConst24 )) {

				nodeVar89 = nodeVar79.y;

			} else {

				nodeVar89 = nodeVar79.z;

			}

			nodeVar88 = nodeVar89;

		}

		nodeVar90 = ( nodeVar86 / float2( nodeVar88 ) );
		nodeVar91 = min( floor( ( ( ( nodeVar90 * float2( 0.5 ) ) + float2( 0.5 ) ) * float2( 64.0 ) ) ), float2( 63.0 ) );
		nodeVar92 = nodeUniform51[ ( ( ( ( int( nodeVar91.y ) * 6 ) + int( nodeVar85 ) ) * 64 ) + int( nodeVar91.x ) ) ];
		nodeVar93 = int( ( nodeVar92 >> 6u ) );
		nodeVar94 = int( ( nodeVar92 & 63u ) );

		for ( int i = 0; i < nodeVar94; i ++ ) {

			nodeVar95 = ( ( nodeVar93 + i ) * 2 );
			nodeVar96 = nodeUniform52[ nodeVar95 ];
			nodeVar97 = ( ( nodeVar61 * nodeVar61 ) * 0.25 );
			nodeVar98 = ( nodeVar64 - nodeVar96.xyz );
			nodeVar99 = exp( ( ( dot( nodeVar98, nodeVar98 ) / nodeVar97 ) * -0.5 ) );
			nodeVar99 = ( nodeVar99 * ( 5.625e-7 / nodeVar97 ) );

			if (( ( nodeVar99 > 0.0001 ) )) {

				nodeVar100 = nodeUniform52[ ( nodeVar95 + 1 ) ];
				nodeVar78 = ( nodeVar78 + ( ( ( nodeVar100.xyz * float3( nodeVar96.w ) ) * float3( nodeVar99 ) ) * float3( ( ( ( ( ponlaiNightNoise( float2( ( ( object.nodeUniform53 * 2.3 ) + ( nodeVar100.w * 57.0 ) ), ( nodeVar96.w * 91.0 ) ) ) - 0.5 ) * ( 1.0 - smoothstep( 0.02, 0.2, nodeVar11.y ) ) ) * 0.4 ) + 1.0 ) ) ) );
				

			}


		}

		nodeVar101 = float3( 0.0, 0.0, 0.0 );
		nodeVar102 = abs( nodeVar64 );
		let nodeConst25 = ( ( nodeVar102.x >= nodeVar102.y ) && ( nodeVar102.x >= nodeVar102.z ) );

		if (( nodeConst25 )) {


			if (( ( nodeVar64.x > 0.0 ) )) {

				nodeVar104 = 0.0;

			} else {

				nodeVar104 = 1.0;

			}

			nodeVar103 = nodeVar104;

		} else {

			let nodeConst26 = ( nodeVar102.y >= nodeVar102.z );

			if (( nodeConst26 )) {


				if (( ( nodeVar64.y > 0.0 ) )) {

					nodeVar106 = 2.0;

				} else {

					nodeVar106 = 3.0;

				}

				nodeVar105 = nodeVar106;

			} else {


				if (( ( nodeVar64.z > 0.0 ) )) {

					nodeVar107 = 4.0;

				} else {

					nodeVar107 = 5.0;

				}

				nodeVar105 = nodeVar107;

			}

			nodeVar103 = nodeVar105;

		}

		nodeVar108 = nodeVar103;

		if (( nodeConst25 )) {

			nodeVar109 = nodeVar64.zy;

		} else {

			let nodeConst26 = ( nodeVar102.y >= nodeVar102.z );

			if (( nodeConst26 )) {

				nodeVar110 = nodeVar64.xz;

			} else {

				nodeVar110 = nodeVar64.xy;

			}

			nodeVar109 = nodeVar110;

		}


		if (( nodeConst25 )) {

			nodeVar111 = nodeVar102.x;

		} else {

			let nodeConst26 = ( nodeVar102.y >= nodeVar102.z );

			if (( nodeConst26 )) {

				nodeVar112 = nodeVar102.y;

			} else {

				nodeVar112 = nodeVar102.z;

			}

			nodeVar111 = nodeVar112;

		}

		nodeVar113 = ( nodeVar109 / float2( nodeVar111 ) );
		nodeVar114 = min( floor( ( ( ( nodeVar113 * float2( 0.5 ) ) + float2( 0.5 ) ) * float2( 180.0 ) ) ), float2( 179.0 ) );
		nodeVar115 = ( nodeVar114 + float2( ( ( nodeVar108 * 1031.0 ) + 17.0 ), ( ( nodeVar108 * 557.0 ) - 17.0 ) ) );

		if (( ( ponlaiNightHash( nodeVar115 ) < ( ( nodeVar77 * 0.4 ) + 0.05 ) ) )) {

			nodeVar116 = ( ( ( ( nodeVar114 + ( ( float2( ponlaiNightHash( ( nodeVar115 + float2( 29.3, 71.7 ) ) ), ponlaiNightHash( ( nodeVar115 + float2( 83.1, 17.6 ) ) ) ) * float2( 0.6 ) ) + float2( 0.2 ) ) ) / float2( 180.0 ) ) * float2( 2.0 ) ) - float2( 1.0 ) );
			nodeVar117 = max( ponlaiNightHash( ( nodeVar115 + float2( 41.7, 113.9 ) ) ), 0.0001 );
			nodeVar118 = ( ( nodeVar61 * nodeVar61 ) * 0.25 );

			if (( nodeConst25 )) {


				if (( ( nodeVar64.x > 0.0 ) )) {

					nodeVar120 = 1.0;

				} else {

					nodeVar120 = -1.0;

				}

				nodeVar119 = float3( nodeVar120, nodeVar116.y, nodeVar116.x );

			} else {

				let nodeConst26 = ( nodeVar102.y >= nodeVar102.z );

				if (( nodeConst26 )) {


					if (( ( nodeVar64.y > 0.0 ) )) {

						nodeVar122 = 1.0;

					} else {

						nodeVar122 = -1.0;

					}

					nodeVar121 = float3( nodeVar116.x, nodeVar122, nodeVar116.y );

				} else {


					if (( ( nodeVar64.z > 0.0 ) )) {

						nodeVar123 = 1.0;

					} else {

						nodeVar123 = -1.0;

					}

					nodeVar121 = float3( nodeVar116.x, nodeVar116.y, nodeVar123 );

				}

				nodeVar119 = nodeVar121;

			}

			nodeVar124 = ( nodeVar64 - normalize( nodeVar119 ) );
			nodeVar125 = exp( ( ( dot( nodeVar124, nodeVar124 ) / nodeVar118 ) * -0.5 ) );
			nodeVar125 = ( nodeVar125 * ( 5.625e-7 / nodeVar118 ) );
			nodeVar126 = ponlaiNightHash( ( nodeVar115 + float2( 197.1, 7.3 ) ) );
			nodeVar101 = ( ( ( lerp( lerp( float3( 1.0, 0.72, 0.5 ), float3( 1.0, 0.95, 0.88 ), smoothstep( 0.0, 0.35, nodeVar126 ) ), float3( 0.7, 0.82, 1.0 ), smoothstep( 0.55, 1.0, nodeVar126 ) ) * float3( ( min( pow( nodeVar117, -0.9 ), 3.0 ) * 0.004 ) ) ) * float3( nodeVar125 ) ) * float3( ( ( ( ( ponlaiNightNoise( float2( ( ( object.nodeUniform53 * 2.3 ) + ( nodeVar126 * 57.0 ) ), ( nodeVar117 * 91.0 ) ) ) - 0.5 ) * ( 1.0 - smoothstep( 0.02, 0.2, nodeVar11.y ) ) ) * 0.4 ) + 1.0 ) ) );
			

		}

		nodeVar127 = float3( 0.0, 0.0, 0.0 );
		nodeVar128 = abs( nodeVar64 );
		let nodeConst27 = ( ( nodeVar128.x >= nodeVar128.y ) && ( nodeVar128.x >= nodeVar128.z ) );

		if (( nodeConst27 )) {


			if (( ( nodeVar64.x > 0.0 ) )) {

				nodeVar130 = 0.0;

			} else {

				nodeVar130 = 1.0;

			}

			nodeVar129 = nodeVar130;

		} else {

			let nodeConst28 = ( nodeVar128.y >= nodeVar128.z );

			if (( nodeConst28 )) {


				if (( ( nodeVar64.y > 0.0 ) )) {

					nodeVar132 = 2.0;

				} else {

					nodeVar132 = 3.0;

				}

				nodeVar131 = nodeVar132;

			} else {


				if (( ( nodeVar64.z > 0.0 ) )) {

					nodeVar133 = 4.0;

				} else {

					nodeVar133 = 5.0;

				}

				nodeVar131 = nodeVar133;

			}

			nodeVar129 = nodeVar131;

		}

		nodeVar134 = nodeVar129;

		if (( nodeConst27 )) {

			nodeVar135 = nodeVar64.zy;

		} else {

			let nodeConst28 = ( nodeVar128.y >= nodeVar128.z );

			if (( nodeConst28 )) {

				nodeVar136 = nodeVar64.xz;

			} else {

				nodeVar136 = nodeVar64.xy;

			}

			nodeVar135 = nodeVar136;

		}


		if (( nodeConst27 )) {

			nodeVar137 = nodeVar128.x;

		} else {

			let nodeConst28 = ( nodeVar128.y >= nodeVar128.z );

			if (( nodeConst28 )) {

				nodeVar138 = nodeVar128.y;

			} else {

				nodeVar138 = nodeVar128.z;

			}

			nodeVar137 = nodeVar138;

		}

		nodeVar139 = ( nodeVar135 / float2( nodeVar137 ) );
		nodeVar140 = min( floor( ( ( ( nodeVar139 * float2( 0.5 ) ) + float2( 0.5 ) ) * float2( 400.0 ) ) ), float2( 399.0 ) );
		nodeVar141 = ( nodeVar140 + float2( ( ( nodeVar134 * 1031.0 ) + 29.0 ), ( ( nodeVar134 * 557.0 ) - 29.0 ) ) );

		if (( ( ponlaiNightHash( nodeVar141 ) < ( nodeVar77 * 0.6 ) ) )) {

			nodeVar142 = ( ( ( ( nodeVar140 + ( ( float2( ponlaiNightHash( ( nodeVar141 + float2( 29.3, 71.7 ) ) ), ponlaiNightHash( ( nodeVar141 + float2( 83.1, 17.6 ) ) ) ) * float2( 0.6 ) ) + float2( 0.2 ) ) ) / float2( 400.0 ) ) * float2( 2.0 ) ) - float2( 1.0 ) );
			nodeVar143 = max( ponlaiNightHash( ( nodeVar141 + float2( 41.7, 113.9 ) ) ), 0.0001 );
			nodeVar144 = ( ( nodeVar61 * nodeVar61 ) * 0.25 );

			if (( nodeConst27 )) {


				if (( ( nodeVar64.x > 0.0 ) )) {

					nodeVar146 = 1.0;

				} else {

					nodeVar146 = -1.0;

				}

				nodeVar145 = float3( nodeVar146, nodeVar142.y, nodeVar142.x );

			} else {

				let nodeConst28 = ( nodeVar128.y >= nodeVar128.z );

				if (( nodeConst28 )) {


					if (( ( nodeVar64.y > 0.0 ) )) {

						nodeVar148 = 1.0;

					} else {

						nodeVar148 = -1.0;

					}

					nodeVar147 = float3( nodeVar142.x, nodeVar148, nodeVar142.y );

				} else {


					if (( ( nodeVar64.z > 0.0 ) )) {

						nodeVar149 = 1.0;

					} else {

						nodeVar149 = -1.0;

					}

					nodeVar147 = float3( nodeVar142.x, nodeVar142.y, nodeVar149 );

				}

				nodeVar145 = nodeVar147;

			}

			nodeVar150 = ( nodeVar64 - normalize( nodeVar145 ) );
			nodeVar151 = exp( ( ( dot( nodeVar150, nodeVar150 ) / nodeVar144 ) * -0.5 ) );
			nodeVar151 = ( nodeVar151 * ( 5.625e-7 / nodeVar144 ) );
			nodeVar152 = ponlaiNightHash( ( nodeVar141 + float2( 197.1, 7.3 ) ) );
			nodeVar127 = ( ( ( lerp( lerp( float3( 1.0, 0.72, 0.5 ), float3( 1.0, 0.95, 0.88 ), smoothstep( 0.0, 0.35, nodeVar152 ) ), float3( 0.7, 0.82, 1.0 ), smoothstep( 0.55, 1.0, nodeVar152 ) ) * float3( ( min( pow( nodeVar143, -0.9 ), 3.0 ) * 0.004 ) ) ) * float3( nodeVar151 ) ) * float3( ( ( ( ( ponlaiNightNoise( float2( ( ( object.nodeUniform53 * 2.3 ) + ( nodeVar152 * 57.0 ) ), ( nodeVar143 * 91.0 ) ) ) - 0.5 ) * ( 1.0 - smoothstep( 0.02, 0.2, nodeVar11.y ) ) ) * 0.4 ) + 1.0 ) ) );
			

		}

		let nodeConst29 = clamp( object.nodeUniform54, 0.0, 1.0 );
		nodeVar62 = ( ( ( ( ( nodeVar78 + ( ( nodeVar101 + nodeVar127 ) * float3( ( 1.0 - ( nodeConst29 * 0.7 ) ) ) ) ) + ( ( ( lerp( float3( 0.66, 0.75, 1.0 ), float3( 1.0, 0.88, 0.74 ), smoothstep( 0.9, 2.0, nodeVar77 ) ) * float3( nodeVar77 ) ) * float3( 0.03 ) ) * float3( ( 1.0 - ( nodeConst29 * 0.88 ) ) ) ) ) * float3( nodeVar63 ) ) * float3( smoothstep( -0.01, 0.12, nodeVar11.y ) ) ) * float3( 0.0625 ) );
		

	}

	nodeVar153 = float3( 0.0, 0.0, 0.0 );

	if (( ( ( object.nodeUniform55 > 0.5 ) && ( nodeVar11.y > 0.0 ) ) )) {

		nodeVar154 = cloudLayerDistance( object.nodeUniform56, nodeVar11.y, ( object.nodeUniform57 + 150.0 ) );
		let nodeConst30 = float3( ( nodeVar11.x * nodeVar154 ), ( object.nodeUniform56 + ( nodeVar11.y * nodeVar154 ) ), ( nodeVar11.z * nodeVar154 ) );
		nodeVar155 = float3( ( nodeConst30.x + object.nodeUniform58.x ), nodeConst30.y, ( nodeConst30.z + object.nodeUniform58.y ) );
		let nodeConst31 = length( ( nodeVar155 - object.nodeUniform60.xyz ) );
		let nodeConst32 = ( object.nodeUniform60.w * 0.2 );
		let nodeConst33 = length( ( nodeVar155 - object.nodeUniform62.xyz ) );
		let nodeConst34 = ( object.nodeUniform62.w * 0.2 );
		let nodeConst35 = length( ( nodeVar155 - object.nodeUniform64.xyz ) );
		let nodeConst36 = ( object.nodeUniform64.w * 0.2 );
		let nodeConst37 = length( ( nodeVar155 - object.nodeUniform66.xyz ) );
		let nodeConst38 = ( object.nodeUniform66.w * 0.2 );
		nodeVar153 = ( ( ( ( ( ( float3( 0.0, 0.0, 0.0 ) + ( object.nodeUniform59 * float3( ( exp( ( - ( nodeConst31 / object.nodeUniform60.w ) ) ) / ( ( ( nodeConst31 * nodeConst31 ) / ( nodeConst32 * nodeConst32 ) ) + 1.0 ) ) ) ) ) + ( object.nodeUniform61 * float3( ( exp( ( - ( nodeConst33 / object.nodeUniform62.w ) ) ) / ( ( ( nodeConst33 * nodeConst33 ) / ( nodeConst34 * nodeConst34 ) ) + 1.0 ) ) ) ) ) + ( object.nodeUniform63 * float3( ( exp( ( - ( nodeConst35 / object.nodeUniform64.w ) ) ) / ( ( ( nodeConst35 * nodeConst35 ) / ( nodeConst36 * nodeConst36 ) ) + 1.0 ) ) ) ) ) + ( object.nodeUniform65 * float3( ( exp( ( - ( nodeConst37 / object.nodeUniform66.w ) ) ) / ( ( ( nodeConst37 * nodeConst37 ) / ( nodeConst38 * nodeConst38 ) ) + 1.0 ) ) ) ) ) * float3( ( 1.0 - nodeVar33.w ) ) ) * float3( smoothstep( 0.0, 0.04, nodeVar11.y ) ) );
		

	}

	let nodeConst39 = dot( nodeVar11, object.nodeUniform68 );

	if (( ( nodeConst39 > 0.0 ) )) {

		nodeVar156 = smoothstep( 0.98, 1.06, ( length( ( nodeVar11 - ( object.nodeUniform68 * float3( nodeConst39 ) ) ) ) / 0.0225 ) );

	} else {

		nodeVar156 = 1.0;

	}


	

	output.color = float4( min( ( ( ( ( ( ( ( nodeVar4.xyz * float3( object.nodeUniform67 ) ) + ( float3( nodeVar4.w, nodeVar6.x, nodeVar6.y ) * ( nodeVar56 + ( nodeVar62 * float3( nodeVar156 ) ) ) ) ) * float3( nodeVar33.w ) ) + ( ( nodeVar8.xyz * float3( object.nodeUniform67 ) ) * float3( ( 1.0 - nodeVar33.w ) ) ) ) + ( float3( nodeVar8.w, nodeVar10.x, nodeVar10.y ) * nodeVar60 ) ) + nodeVar153 ) * float3( object.nodeUniform69 ) ), float3( 65504.0, 65504.0, 65504.0 ) ), 1.0 );

	return output;
}
