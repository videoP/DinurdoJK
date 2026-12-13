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
    float3x3 nodeUniform1;
    float2 nodeUniform2;
    float3x3 nodeUniform4;
    float nodeUniform5;
    float3x3 nodeUniform7;
    float nodeUniform8;
    float nodeUniform9;
    float nodeUniform10;
    float nodeUniform11;
    float nodeUniform12;
    float nodeUniform13;
    float nodeUniform14;
    float nodeUniform15;
    float nodeUniform16;
    float nodeUniform17;
    float nodeUniform18;
    float nodeUniform19;
    float nodeUniform20;
    float nodeUniform21;
    float nodeUniform22;
    float nodeUniform23;
    float4x4 nodeUniform26;
};

static OutputStruct output = (OutputStruct)0;

[[vk::binding(0, 1)]] SamplerState nodeUniform0_sampler : register(s0, space1);

[[vk::binding(1, 1)]] Texture2D<float4> nodeUniform0 : register(t1, space1);

[[vk::binding(4, 1)]] Texture2D<float4> nodeUniform3 : register(t4, space1);

[[vk::binding(5, 1)]] SamplerState nodeUniform6_sampler : register(s5, space1);

[[vk::binding(6, 1)]] Texture2D<float4> nodeUniform6 : register(t6, space1);

[[vk::binding(2, 1)]] ConstantBuffer<objectStruct> object : register(b2, space1);

static float4 nodeVar0 = (float4)0;

static float4 nodeVar1 = (float4)0;

static float3 nodeVar2 = (float3)0;

static float nodeVar3 = (float)0;

static float nodeVar4 = (float)0;

static float nodeVar5 = (float)0;

static float nodeVar6 = (float)0;

static float nodeVar7 = (float)0;

static float nodeVar8 = (float)0;

static float4 nodeVar9 = (float4)0;

static float3 nodeVar10 = (float3)0;

static float nodeVar11 = (float)0;

static float nodeVar12 = (float)0;

static float nodeVar13 = (float)0;

static float nodeVar14 = (float)0;

static float nodeVar15 = (float)0;

static float nodeVar16 = (float)0;

static float4 nodeVar17 = (float4)0;

static float3 nodeVar18 = (float3)0;

static float nodeVar19 = (float)0;

static float nodeVar20 = (float)0;

static float nodeVar21 = (float)0;

static float nodeVar22 = (float)0;

static float nodeVar23 = (float)0;

static float nodeVar24 = (float)0;

static float4 nodeVar25 = (float4)0;

static float3 nodeVar26 = (float3)0;

static float nodeVar27 = (float)0;

static float nodeVar28 = (float)0;

static float nodeVar29 = (float)0;

static float nodeVar30 = (float)0;

static float nodeVar31 = (float)0;

static float nodeVar32 = (float)0;

static float4 nodeVar33 = (float4)0;

static float3 nodeVar34 = (float3)0;

static float nodeVar35 = (float)0;

static float nodeVar36 = (float)0;

static float nodeVar37 = (float)0;

static float nodeVar38 = (float)0;

static float nodeVar39 = (float)0;

static float nodeVar40 = (float)0;

static float4 nodeVar41 = (float4)0;

static float3 nodeVar42 = (float3)0;

static float nodeVar43 = (float)0;

static float nodeVar44 = (float)0;

static float nodeVar45 = (float)0;

static float nodeVar46 = (float)0;

static float nodeVar47 = (float)0;

static float nodeVar48 = (float)0;

static float4 nodeVar49 = (float4)0;

static float3 nodeVar50 = (float3)0;

static float nodeVar51 = (float)0;

static float nodeVar52 = (float)0;

static float nodeVar53 = (float)0;

static float nodeVar54 = (float)0;

static float nodeVar55 = (float)0;

static float nodeVar56 = (float)0;

static float4 nodeVar57 = (float4)0;

static float3 nodeVar58 = (float3)0;

static float nodeVar59 = (float)0;

static float nodeVar60 = (float)0;

static float nodeVar61 = (float)0;

static float nodeVar62 = (float)0;

static float nodeVar63 = (float)0;

static float nodeVar64 = (float)0;

static float4 nodeVar65 = (float4)0;

static float3 nodeVar66 = (float3)0;

static float nodeVar67 = (float)0;

static float nodeVar68 = (float)0;

static float nodeVar69 = (float)0;

static float nodeVar70 = (float)0;

static float nodeVar71 = (float)0;

static float nodeVar72 = (float)0;

static float4 nodeVar73 = (float4)0;

static float3 nodeVar74 = (float3)0;

static float nodeVar75 = (float)0;

static float nodeVar76 = (float)0;

static float nodeVar77 = (float)0;

static float nodeVar78 = (float)0;

static float nodeVar79 = (float)0;

static float nodeVar80 = (float)0;

static float4 nodeVar81 = (float4)0;

static float3 nodeVar82 = (float3)0;

static float nodeVar83 = (float)0;

static float nodeVar84 = (float)0;

static float nodeVar85 = (float)0;

static float nodeVar86 = (float)0;

static float nodeVar87 = (float)0;

static float nodeVar88 = (float)0;

static float4 nodeVar89 = (float4)0;

static float3 nodeVar90 = (float3)0;

static float nodeVar91 = (float)0;

static float nodeVar92 = (float)0;

static float nodeVar93 = (float)0;

static float nodeVar94 = (float)0;

static float nodeVar95 = (float)0;

static float nodeVar96 = (float)0;

static float4 nodeVar97 = (float4)0;

static float3 nodeVar98 = (float3)0;

static float nodeVar99 = (float)0;

static float nodeVar100 = (float)0;

static float nodeVar101 = (float)0;

static float nodeVar102 = (float)0;

static float nodeVar103 = (float)0;

static float nodeVar104 = (float)0;

static float nodeVar105 = (float)0;

static float nodeVar106 = (float)0;

float3 bloomKnee(float3 x, float T, float K, float k, float cap);


float3 bloomKnee(float3 x, float T, float K, float k, float cap) {
float nodeVar0 = (float)0;
	float nodeVar1 = (float)0;
	float3 nodeVar2 = (float3)0;

	nodeVar0 = max( x.x, max( x.y, x.z ) );
	nodeVar1 = clamp( ( nodeVar0 - T ), 0.0, ( K * 2.0 ) );
	nodeVar2 = ( x * float3( ( ( max( ( ( nodeVar1 * nodeVar1 ) / ( K * 4.0 ) ), ( ( nodeVar0 - T ) - K ) ) * k ) / max( nodeVar0, 0.000001 ) ) ) );
	let nodeConst0 = dot( nodeVar2, float3( 0.2126, 0.7152, 0.0722 ) );

	return ( nodeVar2 * float3( ( cap * rsqrt( ( ( cap * cap ) + ( nodeConst0 * nodeConst0 ) ) ) ) ) );
}


[shader("fragment")]
OutputStruct main([[vk::location(0)]] float2 nodeVarying4 : TEXCOORD0) {
let nodeConst0 = ( nodeVarying4 + ( object.nodeUniform2 * float2( 0.0, 0.0 ) ) );
	nodeVar0 = textureSample( nodeUniform0, nodeUniform0_sampler, ( mul(float3( nodeConst0, 1.0 ), object.nodeUniform1) ).xy );
	nodeVar1 = textureLoad( nodeUniform3, int2( ( mul(float3( float2( int2( 0, 0 ) ), 1.0 ), object.nodeUniform4) ).xy ), uint( 0u ) );
	let nodeConst1 = ( exp2( nodeVar1.x ) * object.nodeUniform5 );
	nodeVar2 = ( nodeVar0.xyz * float3( nodeConst1 ) );
	nodeVar4 = textureSample( nodeUniform6, nodeUniform6_sampler, ( mul(float3( nodeConst0, 1.0 ), object.nodeUniform7) ).xy ).x;

	if (( ( nodeVar4 > 0.0 ) )) {

		nodeVar3 = 1.0;

	} else {

		nodeVar3 = 0.0;

	}

	nodeVar5 = nodeVar3;
	nodeVar6 = ( 0.125 / ( dot( nodeVar2, float3( 0.2126, 0.7152, 0.0722 ) ) + 1.0 ) );
	nodeVar7 = ( nodeVar6 * nodeVar5 );
	nodeVar8 = ( nodeVar6 - nodeVar7 );
	let nodeConst2 = ( nodeVarying4 + ( object.nodeUniform2 * float2( -1.0, -1.0 ) ) );
	nodeVar9 = textureSample( nodeUniform0, nodeUniform0_sampler, ( mul(float3( nodeConst2, 1.0 ), object.nodeUniform1) ).xy );
	nodeVar10 = ( nodeVar9.xyz * float3( nodeConst1 ) );
	nodeVar12 = textureSample( nodeUniform6, nodeUniform6_sampler, ( mul(float3( nodeConst2, 1.0 ), object.nodeUniform7) ).xy ).x;

	if (( ( nodeVar12 > 0.0 ) )) {

		nodeVar11 = 1.0;

	} else {

		nodeVar11 = 0.0;

	}

	nodeVar13 = nodeVar11;
	nodeVar14 = ( 0.125 / ( dot( nodeVar10, float3( 0.2126, 0.7152, 0.0722 ) ) + 1.0 ) );
	nodeVar15 = ( nodeVar14 * nodeVar13 );
	nodeVar16 = ( nodeVar14 - nodeVar15 );
	let nodeConst3 = ( nodeVarying4 + ( object.nodeUniform2 * float2( 1.0, -1.0 ) ) );
	nodeVar17 = textureSample( nodeUniform0, nodeUniform0_sampler, ( mul(float3( nodeConst3, 1.0 ), object.nodeUniform1) ).xy );
	nodeVar18 = ( nodeVar17.xyz * float3( nodeConst1 ) );
	nodeVar20 = textureSample( nodeUniform6, nodeUniform6_sampler, ( mul(float3( nodeConst3, 1.0 ), object.nodeUniform7) ).xy ).x;

	if (( ( nodeVar20 > 0.0 ) )) {

		nodeVar19 = 1.0;

	} else {

		nodeVar19 = 0.0;

	}

	nodeVar21 = nodeVar19;
	nodeVar22 = ( 0.125 / ( dot( nodeVar18, float3( 0.2126, 0.7152, 0.0722 ) ) + 1.0 ) );
	nodeVar23 = ( nodeVar22 * nodeVar21 );
	nodeVar24 = ( nodeVar22 - nodeVar23 );
	let nodeConst4 = ( nodeVarying4 + ( object.nodeUniform2 * float2( -1.0, 1.0 ) ) );
	nodeVar25 = textureSample( nodeUniform0, nodeUniform0_sampler, ( mul(float3( nodeConst4, 1.0 ), object.nodeUniform1) ).xy );
	nodeVar26 = ( nodeVar25.xyz * float3( nodeConst1 ) );
	nodeVar28 = textureSample( nodeUniform6, nodeUniform6_sampler, ( mul(float3( nodeConst4, 1.0 ), object.nodeUniform7) ).xy ).x;

	if (( ( nodeVar28 > 0.0 ) )) {

		nodeVar27 = 1.0;

	} else {

		nodeVar27 = 0.0;

	}

	nodeVar29 = nodeVar27;
	nodeVar30 = ( 0.125 / ( dot( nodeVar26, float3( 0.2126, 0.7152, 0.0722 ) ) + 1.0 ) );
	nodeVar31 = ( nodeVar30 * nodeVar29 );
	nodeVar32 = ( nodeVar30 - nodeVar31 );
	let nodeConst5 = ( nodeVarying4 + ( object.nodeUniform2 * float2( 1.0, 1.0 ) ) );
	nodeVar33 = textureSample( nodeUniform0, nodeUniform0_sampler, ( mul(float3( nodeConst5, 1.0 ), object.nodeUniform1) ).xy );
	nodeVar34 = ( nodeVar33.xyz * float3( nodeConst1 ) );
	nodeVar36 = textureSample( nodeUniform6, nodeUniform6_sampler, ( mul(float3( nodeConst5, 1.0 ), object.nodeUniform7) ).xy ).x;

	if (( ( nodeVar36 > 0.0 ) )) {

		nodeVar35 = 1.0;

	} else {

		nodeVar35 = 0.0;

	}

	nodeVar37 = nodeVar35;
	nodeVar38 = ( 0.125 / ( dot( nodeVar34, float3( 0.2126, 0.7152, 0.0722 ) ) + 1.0 ) );
	nodeVar39 = ( nodeVar38 * nodeVar37 );
	nodeVar40 = ( nodeVar38 - nodeVar39 );
	let nodeConst6 = ( nodeVarying4 + ( object.nodeUniform2 * float2( 0.0, -2.0 ) ) );
	nodeVar41 = textureSample( nodeUniform0, nodeUniform0_sampler, ( mul(float3( nodeConst6, 1.0 ), object.nodeUniform1) ).xy );
	nodeVar42 = ( nodeVar41.xyz * float3( nodeConst1 ) );
	nodeVar44 = textureSample( nodeUniform6, nodeUniform6_sampler, ( mul(float3( nodeConst6, 1.0 ), object.nodeUniform7) ).xy ).x;

	if (( ( nodeVar44 > 0.0 ) )) {

		nodeVar43 = 1.0;

	} else {

		nodeVar43 = 0.0;

	}

	nodeVar45 = nodeVar43;
	nodeVar46 = ( 0.0625 / ( dot( nodeVar42, float3( 0.2126, 0.7152, 0.0722 ) ) + 1.0 ) );
	nodeVar47 = ( nodeVar46 * nodeVar45 );
	nodeVar48 = ( nodeVar46 - nodeVar47 );
	let nodeConst7 = ( nodeVarying4 + ( object.nodeUniform2 * float2( -2.0, 0.0 ) ) );
	nodeVar49 = textureSample( nodeUniform0, nodeUniform0_sampler, ( mul(float3( nodeConst7, 1.0 ), object.nodeUniform1) ).xy );
	nodeVar50 = ( nodeVar49.xyz * float3( nodeConst1 ) );
	nodeVar52 = textureSample( nodeUniform6, nodeUniform6_sampler, ( mul(float3( nodeConst7, 1.0 ), object.nodeUniform7) ).xy ).x;

	if (( ( nodeVar52 > 0.0 ) )) {

		nodeVar51 = 1.0;

	} else {

		nodeVar51 = 0.0;

	}

	nodeVar53 = nodeVar51;
	nodeVar54 = ( 0.0625 / ( dot( nodeVar50, float3( 0.2126, 0.7152, 0.0722 ) ) + 1.0 ) );
	nodeVar55 = ( nodeVar54 * nodeVar53 );
	nodeVar56 = ( nodeVar54 - nodeVar55 );
	let nodeConst8 = ( nodeVarying4 + ( object.nodeUniform2 * float2( 2.0, 0.0 ) ) );
	nodeVar57 = textureSample( nodeUniform0, nodeUniform0_sampler, ( mul(float3( nodeConst8, 1.0 ), object.nodeUniform1) ).xy );
	nodeVar58 = ( nodeVar57.xyz * float3( nodeConst1 ) );
	nodeVar60 = textureSample( nodeUniform6, nodeUniform6_sampler, ( mul(float3( nodeConst8, 1.0 ), object.nodeUniform7) ).xy ).x;

	if (( ( nodeVar60 > 0.0 ) )) {

		nodeVar59 = 1.0;

	} else {

		nodeVar59 = 0.0;

	}

	nodeVar61 = nodeVar59;
	nodeVar62 = ( 0.0625 / ( dot( nodeVar58, float3( 0.2126, 0.7152, 0.0722 ) ) + 1.0 ) );
	nodeVar63 = ( nodeVar62 * nodeVar61 );
	nodeVar64 = ( nodeVar62 - nodeVar63 );
	let nodeConst9 = ( nodeVarying4 + ( object.nodeUniform2 * float2( 0.0, 2.0 ) ) );
	nodeVar65 = textureSample( nodeUniform0, nodeUniform0_sampler, ( mul(float3( nodeConst9, 1.0 ), object.nodeUniform1) ).xy );
	nodeVar66 = ( nodeVar65.xyz * float3( nodeConst1 ) );
	nodeVar68 = textureSample( nodeUniform6, nodeUniform6_sampler, ( mul(float3( nodeConst9, 1.0 ), object.nodeUniform7) ).xy ).x;

	if (( ( nodeVar68 > 0.0 ) )) {

		nodeVar67 = 1.0;

	} else {

		nodeVar67 = 0.0;

	}

	nodeVar69 = nodeVar67;
	nodeVar70 = ( 0.0625 / ( dot( nodeVar66, float3( 0.2126, 0.7152, 0.0722 ) ) + 1.0 ) );
	nodeVar71 = ( nodeVar70 * nodeVar69 );
	nodeVar72 = ( nodeVar70 - nodeVar71 );
	let nodeConst10 = ( nodeVarying4 + ( object.nodeUniform2 * float2( -2.0, -2.0 ) ) );
	nodeVar73 = textureSample( nodeUniform0, nodeUniform0_sampler, ( mul(float3( nodeConst10, 1.0 ), object.nodeUniform1) ).xy );
	nodeVar74 = ( nodeVar73.xyz * float3( nodeConst1 ) );
	nodeVar76 = textureSample( nodeUniform6, nodeUniform6_sampler, ( mul(float3( nodeConst10, 1.0 ), object.nodeUniform7) ).xy ).x;

	if (( ( nodeVar76 > 0.0 ) )) {

		nodeVar75 = 1.0;

	} else {

		nodeVar75 = 0.0;

	}

	nodeVar77 = nodeVar75;
	nodeVar78 = ( 0.03125 / ( dot( nodeVar74, float3( 0.2126, 0.7152, 0.0722 ) ) + 1.0 ) );
	nodeVar79 = ( nodeVar78 * nodeVar77 );
	nodeVar80 = ( nodeVar78 - nodeVar79 );
	let nodeConst11 = ( nodeVarying4 + ( object.nodeUniform2 * float2( 2.0, -2.0 ) ) );
	nodeVar81 = textureSample( nodeUniform0, nodeUniform0_sampler, ( mul(float3( nodeConst11, 1.0 ), object.nodeUniform1) ).xy );
	nodeVar82 = ( nodeVar81.xyz * float3( nodeConst1 ) );
	nodeVar84 = textureSample( nodeUniform6, nodeUniform6_sampler, ( mul(float3( nodeConst11, 1.0 ), object.nodeUniform7) ).xy ).x;

	if (( ( nodeVar84 > 0.0 ) )) {

		nodeVar83 = 1.0;

	} else {

		nodeVar83 = 0.0;

	}

	nodeVar85 = nodeVar83;
	nodeVar86 = ( 0.03125 / ( dot( nodeVar82, float3( 0.2126, 0.7152, 0.0722 ) ) + 1.0 ) );
	nodeVar87 = ( nodeVar86 * nodeVar85 );
	nodeVar88 = ( nodeVar86 - nodeVar87 );
	let nodeConst12 = ( nodeVarying4 + ( object.nodeUniform2 * float2( -2.0, 2.0 ) ) );
	nodeVar89 = textureSample( nodeUniform0, nodeUniform0_sampler, ( mul(float3( nodeConst12, 1.0 ), object.nodeUniform1) ).xy );
	nodeVar90 = ( nodeVar89.xyz * float3( nodeConst1 ) );
	nodeVar92 = textureSample( nodeUniform6, nodeUniform6_sampler, ( mul(float3( nodeConst12, 1.0 ), object.nodeUniform7) ).xy ).x;

	if (( ( nodeVar92 > 0.0 ) )) {

		nodeVar91 = 1.0;

	} else {

		nodeVar91 = 0.0;

	}

	nodeVar93 = nodeVar91;
	nodeVar94 = ( 0.03125 / ( dot( nodeVar90, float3( 0.2126, 0.7152, 0.0722 ) ) + 1.0 ) );
	nodeVar95 = ( nodeVar94 * nodeVar93 );
	nodeVar96 = ( nodeVar94 - nodeVar95 );
	let nodeConst13 = ( nodeVarying4 + ( object.nodeUniform2 * float2( 2.0, 2.0 ) ) );
	nodeVar97 = textureSample( nodeUniform0, nodeUniform0_sampler, ( mul(float3( nodeConst13, 1.0 ), object.nodeUniform1) ).xy );
	nodeVar98 = ( nodeVar97.xyz * float3( nodeConst1 ) );
	nodeVar100 = textureSample( nodeUniform6, nodeUniform6_sampler, ( mul(float3( nodeConst13, 1.0 ), object.nodeUniform7) ).xy ).x;

	if (( ( nodeVar100 > 0.0 ) )) {

		nodeVar99 = 1.0;

	} else {

		nodeVar99 = 0.0;

	}

	nodeVar101 = nodeVar99;
	nodeVar102 = ( 0.03125 / ( dot( nodeVar98, float3( 0.2126, 0.7152, 0.0722 ) ) + 1.0 ) );
	nodeVar103 = ( nodeVar102 * nodeVar101 );
	nodeVar104 = ( nodeVar102 - nodeVar103 );
	nodeVar105 = ( ( ( ( ( ( ( ( ( ( ( ( ( 0.0 + nodeVar8 ) + nodeVar16 ) + nodeVar24 ) + nodeVar32 ) + nodeVar40 ) + nodeVar48 ) + nodeVar56 ) + nodeVar64 ) + nodeVar72 ) + nodeVar80 ) + nodeVar88 ) + nodeVar96 ) + nodeVar104 );
	nodeVar106 = ( ( ( ( ( ( ( ( ( ( ( ( ( 0.0 + nodeVar7 ) + nodeVar15 ) + nodeVar23 ) + nodeVar31 ) + nodeVar39 ) + nodeVar47 ) + nodeVar55 ) + nodeVar63 ) + nodeVar71 ) + nodeVar79 ) + nodeVar87 ) + nodeVar95 ) + nodeVar103 );

	

	output.color = float4( ( ( ( ( ( bloomKnee( ( ( ( ( ( ( ( ( ( ( ( ( ( ( float3( 0.0, 0.0, 0.0 ) + ( nodeVar2 * float3( nodeVar8 ) ) ) + ( nodeVar10 * float3( nodeVar16 ) ) ) + ( nodeVar18 * float3( nodeVar24 ) ) ) + ( nodeVar26 * float3( nodeVar32 ) ) ) + ( nodeVar34 * float3( nodeVar40 ) ) ) + ( nodeVar42 * float3( nodeVar48 ) ) ) + ( nodeVar50 * float3( nodeVar56 ) ) ) + ( nodeVar58 * float3( nodeVar64 ) ) ) + ( nodeVar66 * float3( nodeVar72 ) ) ) + ( nodeVar74 * float3( nodeVar80 ) ) ) + ( nodeVar82 * float3( nodeVar88 ) ) ) + ( nodeVar90 * float3( nodeVar96 ) ) ) + ( nodeVar98 * float3( nodeVar104 ) ) ) / float3( max( nodeVar105, 1e-30 ) ) ), object.nodeUniform8, max( object.nodeUniform9, 0.0001 ), object.nodeUniform10, object.nodeUniform11 ) * float3( nodeVar105 ) ) + ( bloomKnee( ( ( ( ( ( ( ( ( ( ( ( ( ( ( float3( 0.0, 0.0, 0.0 ) + ( nodeVar2 * float3( nodeVar7 ) ) ) + ( nodeVar10 * float3( nodeVar15 ) ) ) + ( nodeVar18 * float3( nodeVar23 ) ) ) + ( nodeVar26 * float3( nodeVar31 ) ) ) + ( nodeVar34 * float3( nodeVar39 ) ) ) + ( nodeVar42 * float3( nodeVar47 ) ) ) + ( nodeVar50 * float3( nodeVar55 ) ) ) + ( nodeVar58 * float3( nodeVar63 ) ) ) + ( nodeVar66 * float3( nodeVar71 ) ) ) + ( nodeVar74 * float3( nodeVar79 ) ) ) + ( nodeVar82 * float3( nodeVar87 ) ) ) + ( nodeVar90 * float3( nodeVar95 ) ) ) + ( nodeVar98 * float3( nodeVar103 ) ) ) / float3( max( nodeVar106, 1e-30 ) ) ), object.nodeUniform12, max( object.nodeUniform13, 0.0001 ), object.nodeUniform14, object.nodeUniform15 ) * float3( nodeVar106 ) ) ) / float3( ( nodeVar105 + nodeVar106 ) ) ) / float3( nodeConst1 ) ) + ( float3( nodeVarying4, 0.0 ).xyx / float3( ( ( ( ( ( ( ( ( 0.0 + object.nodeUniform16 ) + object.nodeUniform17 ) + object.nodeUniform18 ) + object.nodeUniform19 ) + object.nodeUniform20 ) + object.nodeUniform21 ) + object.nodeUniform22 ) + object.nodeUniform23 ) ) ) ), 1.0 );

	return output;
}
