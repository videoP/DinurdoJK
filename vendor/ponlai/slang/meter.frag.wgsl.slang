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
    float nodeUniform1;
    float nodeUniform2;
    float nodeUniform3;
    float nodeUniform4;
    float nodeUniform5;
    float nodeUniform6;
    float nodeUniform7;
    float3 nodeUniform8;
    float3 nodeUniform9;
    float nodeUniform10;
    float nodeUniform11;
    float3 nodeUniform12;
    float nodeUniform13;
    float nodeUniform14;
    float3x3 nodeUniform16;
    float nodeUniform17;
    float nodeUniform18;
    float nodeUniform19;
    float nodeUniform20;
    float4x4 nodeUniform23;
};

static OutputStruct output = (OutputStruct)0;

[[vk::binding(3, 1)]] Texture2D<float4> nodeUniform15 : register(t3, space1);

[[vk::binding(0, 1)]] StructuredBuffer<uint> nodeUniform0 : register(t0, space1);

uint djk_length_nodeUniform0() { uint n, stride; nodeUniform0.GetDimensions(n,stride); return n; }

[[vk::binding(1, 1)]] ConstantBuffer<objectStruct> object : register(b1, space1);

static float2 nodeVar0 = (float2)0;

static float2 nodeVar1 = (float2)0;

static float nodeVar2 = (float)0;

static float nodeVar3 = (float)0;

static float4 nodeVar4 = (float4)0;

float2 meterTrimmed(uint base, float low, float high);

float3 exposureTarget(float meter, float hasMeter, float high, float hasHigh, float sky, float key, float highlight, float skyShare, float offset, float card, float incident);

float4 exposureAdapt(float3 aim, float4 previous, float dt, float up, float down, float snap);


float2 meterTrimmed(uint base, float low, float high) {
float nodeVar0 = (float)0;
	float nodeVar1 = (float)0;
	float nodeVar2 = (float)0;
	float nodeVar3 = (float)0;
	float nodeVar4 = (float)0;
	float nodeVar5 = (float)0;
	float nodeVar6 = (float)0;
	float nodeVar7 = (float)0;

	nodeVar0 = 0.0;

	for ( int i = 0; i < 128; i ++ ) {

		nodeVar0 = ( nodeVar0 + float( nodeUniform0[ ( base + uint( i ) ) ] ) );

	}

	nodeVar1 = ( nodeVar0 * low );
	nodeVar2 = ( nodeVar0 * high );
	nodeVar3 = 0.0;
	nodeVar4 = 0.0;
	nodeVar5 = 0.0;

	for ( int i = 0; i < 128; i ++ ) {

		nodeVar6 = float( nodeUniform0[ ( base + uint( i ) ) ] );
		nodeVar7 = max( ( min( ( nodeVar3 + nodeVar6 ), nodeVar2 ) - max( nodeVar3, nodeVar1 ) ), 0.0 );
		nodeVar4 = ( nodeVar4 + nodeVar7 );
		nodeVar5 = ( nodeVar5 + ( nodeVar7 * ( ( ( float( i ) + 0.5 ) / 4.0 ) + -16.0 ) ) );
		nodeVar3 = ( nodeVar3 + nodeVar6 );

	}


	return float2( ( nodeVar5 / max( nodeVar4, 0.000001 ) ), nodeVar0 );
}


float3 exposureTarget(float meter, float hasMeter, float high, float hasHigh, float sky, float key, float highlight, float skyShare, float offset, float card, float incident) {
float nodeVar0 = (float)0;
	float nodeVar1 = (float)0;
	float nodeVar2 = (float)0;
	float nodeVar3 = (float)0;
	float nodeVar4 = (float)0;
	float nodeVar5 = (float)0;
	float nodeVar6 = (float)0;

	nodeVar0 = ( key - sky );

	if (( ( hasMeter > 0.5 ) )) {

		nodeVar1 = ( key - meter );

	} else {

		nodeVar1 = nodeVar0;

	}

	nodeVar2 = nodeVar1;
	nodeVar3 = ( highlight - high );
	nodeVar4 = ( min( nodeVar2, nodeVar3 ) - ( log2( ( exp2( ( abs( ( nodeVar2 - nodeVar3 ) ) / -0.25 ) ) + 1.0 ) ) * 0.25 ) );

	if (( ( incident > 0.5 ) )) {

		nodeVar5 = ( key - card );

	} else {


		if (( ( hasHigh > 0.5 ) )) {

			nodeVar6 = nodeVar4;

		} else {

			nodeVar6 = nodeVar2;

		}

		nodeVar5 = nodeVar6;

	}

	let nodeConst0 = ( ( nodeVar0 - 4.0 ) + offset );
	let nodeConst1 = ( ( nodeVar0 + 5.0 ) + offset );

	return float3( clamp( ( lerp( nodeVar5, nodeVar0, skyShare ) + offset ), nodeConst0, nodeConst1 ), nodeConst0, nodeConst1 );
}


float4 exposureAdapt(float3 aim, float4 previous, float dt, float up, float down, float snap) {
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

	nodeVar0 = aim.x;
	nodeVar1 = aim.y;
	nodeVar2 = aim.z;
	nodeVar3 = ( previous.x - nodeVar0 );
	nodeVar4 = previous.y;

	if (( ( nodeVar3 < 0.0 ) )) {

		nodeVar5 = up;

	} else {

		nodeVar5 = down;

	}

	nodeVar6 = nodeVar5;
	nodeVar7 = ( 1.0 / max( nodeVar6, 0.0001 ) );
	nodeVar8 = exp( ( - ( nodeVar7 * dt ) ) );
	nodeVar9 = ( ( nodeVar4 + ( nodeVar7 * nodeVar3 ) ) * dt );
	nodeVar10 = ( nodeVar0 + ( ( nodeVar3 + nodeVar9 ) * nodeVar8 ) );
	nodeVar11 = ( ( nodeVar4 - ( nodeVar7 * nodeVar9 ) ) * nodeVar8 );

	if (( ( ( nodeVar10 < nodeVar1 ) || ( nodeVar10 > nodeVar2 ) ) )) {

		nodeVar10 = clamp( nodeVar10, nodeVar1, nodeVar2 );
		nodeVar11 = 0.0;
		

	}


	if (( ( snap > 0.5 ) )) {

		nodeVar10 = nodeVar0;
		nodeVar11 = 0.0;
		

	}


	if (( ( nodeVar10 != previous.x ) )) {

		nodeVar12 = 1.0;

	} else {

		nodeVar12 = 0.0;

	}


	return float4( nodeVar10, nodeVar11, nodeVar0, nodeVar12 );
}


[shader("fragment")]
OutputStruct main() {
nodeVar0 = meterTrimmed( 0u, 0.1, 0.9 );
	nodeVar1 = meterTrimmed( 128u, 0.9, 0.97 );

	if (( ( nodeVar0.y >= 256.0 ) )) {

		nodeVar2 = 1.0;

	} else {

		nodeVar2 = 0.0;

	}


	if (( ( nodeVar1.y >= 256.0 ) )) {

		nodeVar3 = 1.0;

	} else {

		nodeVar3 = 0.0;

	}

	nodeVar4 = textureLoad( nodeUniform15, int2( ( mul(float3( float2( int2( 0, 0 ) ), 1.0 ), object.nodeUniform16) ).xy ), uint( 0u ) );

	

	output.color = exposureAdapt( exposureTarget( ( nodeVar0.x - object.nodeUniform1 ), nodeVar2, ( nodeVar1.x - object.nodeUniform1 ), nodeVar3, object.nodeUniform2, object.nodeUniform3, object.nodeUniform4, object.nodeUniform5, object.nodeUniform6, log2( max( ( dot( ( float3( 0.0, 0.0, 0.0 ) / float3( max( object.nodeUniform7, 0.000001 ) ) ), float3( 0.2126, 0.7152, 0.0722 ) ) + ( ( dot( object.nodeUniform8, float3( 0.2126, 0.7152, 0.0722 ) ) * max( ( ( ( object.nodeUniform9 * float3( object.nodeUniform10 ) ) + float3( 0.0, object.nodeUniform11, 0.0 ) ) + ( object.nodeUniform12 * float3( object.nodeUniform13 ) ) ).y, 0.0 ) ) * 0.3183098861837907 ) ), 1e-30 ) ), object.nodeUniform14 ), nodeVar4, object.nodeUniform17, object.nodeUniform18, object.nodeUniform19, object.nodeUniform20 );

	return output;
}
