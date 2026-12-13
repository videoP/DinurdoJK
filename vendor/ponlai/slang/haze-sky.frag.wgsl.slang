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
    float4 nodeUniform0;
    float4x4 nodeUniform2;
    float4x4 nodeUniform3;
    float3 nodeUniform4;
    float nodeUniform5;
    float4 nodeUniform6;
    float3 nodeUniform7;
    float nodeUniform8;
    float nodeUniform9;
    float3 nodeUniform10;
    float3 nodeUniform11;
    float3 nodeUniform12;
    float nodeUniform13;
    float4x4 nodeUniform16;
};

static OutputStruct output = (OutputStruct)0;

[[vk::binding(1, 1)]] SamplerState nodeUniform1_sampler : register(s1, space1);

[[vk::binding(2, 1)]] Texture3D<float4> nodeUniform1 : register(t2, space1);

[[vk::binding(0, 1)]] ConstantBuffer<objectStruct> object : register(b0, space1);

static float3 nodeVar0 = (float3)0;

static float3 nodeVar1 = (float3)0;

static float3 nodeVar2 = (float3)0;

static float4 nodeVar3 = (float4)0;

static float3 nodeVar4 = (float3)0;

static float4 nodeVar5 = (float4)0;

static float nodeVar6 = (float)0;

static bool nodeVar7 = (bool)0;

static float nodeVar8 = (float)0;

static float nodeVar9 = (float)0;

static float nodeVar10 = (float)0;

static float nodeVar11 = (float)0;

static float nodeVar12 = (float)0;

static float3 nodeVar13 = (float3)0;

static float3 nodeVar14 = (float3)0;

static float3 nodeVar15 = (float3)0;

static float3 nodeVar16 = (float3)0;

static float3 nodeVar17 = (float3)0;

static float4 nodeVar18 = (float4)0;

static float3 nodeVar19 = (float3)0;

static float3 nodeVar20 = (float3)0;

static float4 nodeVar21 = (float4)0;

static float4 nodeVar22 = (float4)0;

static float4 nodeVar23 = (float4)0;

static float4 nodeVar24 = (float4)0;

static float4 nodeVar25 = (float4)0;

static float4 nodeVar26 = (float4)0;

static float4 nodeVar27 = (float4)0;

static float nodeVar28 = (float)0;

static float4 nodeVar29 = (float4)0;

static float4 nodeVar30 = (float4)0;

static float3 nodeVar31 = (float3)0;

static float3 nodeVar32 = (float3)0;

static float nodeVar33 = (float)0;

static float3 nodeVar34 = (float3)0;

static float3 nodeVar35 = (float3)0;

static float3 nodeVar36 = (float3)0;

static float3 nodeVar37 = (float3)0;

static float3 nodeVar38 = (float3)0;

float hazeExpShare(float x);

float hazeMeanExtinction(float a0, float b0, float3 layer, float3 ground);

float3 bandToDisplay(float3 t, float s);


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


float3 bandToDisplay(float3 t, float s) {
return clamp( ( ( t * float3( ( s + 1.0 ) ) ) - float3( ( dot( t, float3( 0.2126, 0.7152, 0.0722 ) ) * s ) ) ), float3( 0.0 ), float3( 1.0 ) );
}


[shader("fragment")]
OutputStruct main() {
nodeVar2 = djk_select( float3( 0.0, 0.0, 0.0 ), float3( 0.0, 0.0, 0.0 ), bool3( ( object.nodeUniform0.w == 3.0 ) ) );


	if (( ( object.nodeUniform0.y > 0.5 ) )) {

		let nodeConst0 = normalize( float3( 0.3, 0.1, -1.0 ) );
		nodeVar4 = ( mul(float4( nodeConst0, 0.0 ), object.nodeUniform3) ).xyz;
		nodeVar5 = ( mul(float4( nodeVar4, 1.0 ), object.nodeUniform2) );
		nodeVar7 = ( nodeConst0.y < 0.0 );

		if (( nodeVar7 )) {

			nodeVar6 = ( object.nodeUniform4.y / max( ( - nodeConst0.y ), 0.000001 ) );

		} else {

			nodeVar8 = ( object.nodeUniform4.y + 6360000.0 );
			nodeVar6 = ( ( - ( nodeVar8 * nodeConst0.y ) ) + sqrt( ( ( ( nodeVar8 * nodeVar8 ) * ( nodeConst0.y * nodeConst0.y ) ) + ( ( 6460000.0 - nodeVar8 ) * ( nodeVar8 + 6460000.0 ) ) ) ) );

		}

		nodeVar9 = nodeVar6;
		nodeVar10 = nodeVar9;
		nodeVar11 = max( ( - nodeVar4.z ), 0.0001 );
		nodeVar12 = min( ( nodeVar10 * nodeVar11 ), object.nodeUniform5 );
		let nodeConst1 = float3( float2( ( ( ( nodeVar5.x / nodeVar5.w ) * 0.5 ) + 0.5 ), ( 0.5 - ( ( nodeVar5.y / nodeVar5.w ) * 0.5 ) ) ), ( ( ( log2( ( ( ( max( ( nodeVar12 - object.nodeUniform6.x ), 0.0 ) * ( object.nodeUniform6.z - 1.0 ) ) / object.nodeUniform6.y ) + 1.0 ) ) / object.nodeUniform6.w ) - 0.5 ) / 64.0 ) );
		nodeVar13 = ( ( nodeConst1 * object.nodeUniform7 ) - float3( 0.5 ) );
		nodeVar14 = floor( nodeVar13 );
		nodeVar15 = ( nodeVar13 - nodeVar14 );
		let nodeConst2 = ( nodeVar15 * nodeVar15 );
		let nodeConst3 = ( nodeConst2 * nodeVar15 );
		let nodeConst4 = ( nodeConst3 / float3( 6.0 ) );
		nodeVar16 = ( ( ( ( ( ( nodeConst3 * float3( -3.0 ) ) + ( nodeConst2 * float3( 3.0 ) ) ) + ( nodeVar15 * float3( 3.0 ) ) ) + float3( 1.0 ) ) / float3( 6.0 ) ) + nodeConst4 );
		nodeVar17 = ( ( ( nodeVar14 + float3( 1.5 ) ) + ( nodeConst4 / nodeVar16 ) ) / object.nodeUniform7 );
		nodeVar18 = textureSampleLevel( nodeUniform1, nodeUniform1_sampler, float3( nodeVar17.x, nodeVar17.y, nodeVar17.z ), 0.0 );
		let nodeConst5 = ( ( ( ( nodeConst3 * float3( 3.0 ) ) - ( nodeConst2 * float3( 6.0 ) ) ) + float3( 4.0 ) ) / float3( 6.0 ) );
		nodeVar19 = ( ( ( ( ( ( - nodeConst3 ) + ( nodeConst2 * float3( 3.0 ) ) ) - ( nodeVar15 * float3( 3.0 ) ) ) + float3( 1.0 ) ) / float3( 6.0 ) ) + nodeConst5 );
		nodeVar20 = ( ( ( nodeVar14 - float3( 0.5 ) ) + ( nodeConst5 / nodeVar19 ) ) / object.nodeUniform7 );
		nodeVar21 = textureSampleLevel( nodeUniform1, nodeUniform1_sampler, float3( nodeVar20.x, nodeVar17.y, nodeVar17.z ), 0.0 );
		nodeVar22 = textureSampleLevel( nodeUniform1, nodeUniform1_sampler, float3( nodeVar17.x, nodeVar20.y, nodeVar17.z ), 0.0 );
		nodeVar23 = textureSampleLevel( nodeUniform1, nodeUniform1_sampler, float3( nodeVar20.x, nodeVar20.y, nodeVar17.z ), 0.0 );
		nodeVar24 = textureSampleLevel( nodeUniform1, nodeUniform1_sampler, float3( nodeVar17.x, nodeVar17.y, nodeVar20.z ), 0.0 );
		nodeVar25 = textureSampleLevel( nodeUniform1, nodeUniform1_sampler, float3( nodeVar20.x, nodeVar17.y, nodeVar20.z ), 0.0 );
		nodeVar26 = textureSampleLevel( nodeUniform1, nodeUniform1_sampler, float3( nodeVar17.x, nodeVar20.y, nodeVar20.z ), 0.0 );
		nodeVar27 = textureSampleLevel( nodeUniform1, nodeUniform1_sampler, float3( nodeVar20.x, nodeVar20.y, nodeVar20.z ), 0.0 );
		nodeVar3 = lerp( lerp( lerp( nodeVar18, nodeVar21, nodeVar19.x ), lerp( nodeVar22, nodeVar23, nodeVar19.x ), nodeVar19.y ), lerp( lerp( nodeVar24, nodeVar25, nodeVar19.x ), lerp( nodeVar26, nodeVar27, nodeVar19.x ), nodeVar19.y ), nodeVar19.z );

	} else {

		let nodeConst0 = normalize( float3( 0.3, 0.1, -1.0 ) );
		nodeVar4 = ( mul(float4( nodeConst0, 0.0 ), object.nodeUniform3) ).xyz;
		nodeVar5 = ( mul(float4( nodeVar4, 1.0 ), object.nodeUniform2) );
		nodeVar7 = ( nodeConst0.y < 0.0 );

		if (( nodeVar7 )) {

			nodeVar28 = ( object.nodeUniform4.y / max( ( - nodeConst0.y ), 0.000001 ) );

		} else {

			nodeVar8 = ( object.nodeUniform4.y + 6360000.0 );
			nodeVar28 = ( ( - ( nodeVar8 * nodeConst0.y ) ) + sqrt( ( ( ( nodeVar8 * nodeVar8 ) * ( nodeConst0.y * nodeConst0.y ) ) + ( ( 6460000.0 - nodeVar8 ) * ( nodeVar8 + 6460000.0 ) ) ) ) );

		}

		nodeVar9 = nodeVar28;
		nodeVar10 = nodeVar9;
		nodeVar11 = max( ( - nodeVar4.z ), 0.0001 );
		nodeVar12 = min( ( nodeVar10 * nodeVar11 ), object.nodeUniform5 );
		let nodeConst1 = float3( float2( ( ( ( nodeVar5.x / nodeVar5.w ) * 0.5 ) + 0.5 ), ( 0.5 - ( ( nodeVar5.y / nodeVar5.w ) * 0.5 ) ) ), ( ( ( log2( ( ( ( max( ( nodeVar12 - object.nodeUniform6.x ), 0.0 ) * ( object.nodeUniform6.z - 1.0 ) ) / object.nodeUniform6.y ) + 1.0 ) ) / object.nodeUniform6.w ) - 0.5 ) / 64.0 ) );
		nodeVar29 = textureSampleLevel( nodeUniform1, nodeUniform1_sampler, nodeConst1, 0.0 );
		nodeVar3 = nodeVar29;

	}

	nodeVar30 = nodeVar3;
	nodeVar31 = ( ( nodeVar30.xyz * float3( object.nodeUniform8 ) ) * float3( object.nodeUniform9 ) );
	let nodeConst0 = normalize( float3( 0.3, 0.1, -1.0 ) );
	nodeVar7 = ( nodeConst0.y < 0.0 );

	if (( nodeVar7 )) {

		nodeVar33 = ( object.nodeUniform4.y / max( ( - nodeConst0.y ), 0.000001 ) );

	} else {

		nodeVar8 = ( object.nodeUniform4.y + 6360000.0 );
		nodeVar33 = ( ( - ( nodeVar8 * nodeConst0.y ) ) + sqrt( ( ( ( nodeVar8 * nodeVar8 ) * ( nodeConst0.y * nodeConst0.y ) ) + ( ( 6460000.0 - nodeVar8 ) * ( nodeVar8 + 6460000.0 ) ) ) ) );

	}

	nodeVar9 = nodeVar33;
	nodeVar10 = nodeVar9;
	let nodeConst6 = ( nodeVar10 * hazeMeanExtinction( object.nodeUniform4.y, ( object.nodeUniform4.y + ( nodeConst0.y * nodeVar10 ) ), object.nodeUniform11, object.nodeUniform12 ) );
	nodeVar4 = ( mul(float4( nodeConst0, 0.0 ), object.nodeUniform3) ).xyz;
	nodeVar11 = max( ( - nodeVar4.z ), 0.0001 );
	nodeVar12 = min( ( nodeVar10 * nodeVar11 ), object.nodeUniform5 );
	nodeVar34 = ( object.nodeUniform10 * float3( ( nodeConst6 * ( ( object.nodeUniform6.x + ( ( object.nodeUniform6.y * ( exp2( ( ceil( ( log2( ( ( ( max( ( nodeVar12 - object.nodeUniform6.x ), 0.0 ) * ( object.nodeUniform6.z - 1.0 ) ) / object.nodeUniform6.y ) + 1.0 ) ) / object.nodeUniform6.w ) ) * object.nodeUniform6.w ) ) - 1.0 ) ) / ( object.nodeUniform6.z - 1.0 ) ) ) / max( nodeVar12, 0.000001 ) ) ) ) );
	nodeVar35 = bandToDisplay( ( nodeVar34 * float3( hazeExpShare( nodeVar34.x ), hazeExpShare( nodeVar34.y ), hazeExpShare( nodeVar34.z ) ) ), object.nodeUniform13 );
	nodeVar36 = ( object.nodeUniform10 * float3( nodeConst6 ) );
	nodeVar37 = bandToDisplay( ( nodeVar36 * float3( hazeExpShare( nodeVar36.x ), hazeExpShare( nodeVar36.y ), hazeExpShare( nodeVar36.z ) ) ), object.nodeUniform13 );

	nodeVar32 = djk_select( nodeVar35, nodeVar37, bool3( ( object.nodeUniform0.z > 0.5 ) ) );

	nodeVar38 = nodeVar32;

	nodeVar1 = djk_select( lerp( nodeVar2, nodeVar31, nodeVar38 ), nodeVar31, bool3( ( object.nodeUniform0.w == 1.0 ) ) );


	nodeVar0 = djk_select( float3( 0.0, 0.0, 0.0 ), nodeVar1, bool3( ( object.nodeUniform0.x > 0.5 ) ) );


	

	output.color = float4( nodeVar0, 1.0 );

	return output;
}
