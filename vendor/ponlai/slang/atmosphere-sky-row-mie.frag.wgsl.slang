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
    float3 nodeUniform0;
    float3 nodeUniform1;
    float nodeUniform2;
    float4x4 nodeUniform6;
};

static OutputStruct output = (OutputStruct)0;

[[vk::binding(1, 1)]] SamplerState nodeUniform3_sampler : register(s1, space1);

[[vk::binding(2, 1)]] Texture2D<float4> nodeUniform3 : register(t2, space1);

[[vk::binding(0, 1)]] ConstantBuffer<objectStruct> object : register(b0, space1);

static float2 nodeVar0 = (float2)0;

static float nodeVar1 = (float)0;

static float3 nodeVar2 = (float3)0;

static float3 nodeVar3 = (float3)0;

static float3 nodeVar4 = (float3)0;

static float nodeVar5 = (float)0;

static float nodeVar6 = (float)0;

static float nodeVar7 = (float)0;

static float nodeVar8 = (float)0;

static float nodeVar9 = (float)0;

static float nodeVar10 = (float)0;

static float4 nodeVar11 = (float4)0;

static float4 nodeVar12 = (float4)0;

static float nodeVar13 = (float)0;

static float2 nodeVar14 = (float2)0;

static float2 nodeVar15 = (float2)0;

static float2 nodeVar16 = (float2)0;

static float2 nodeVar17 = (float2)0;

static float nodeVar18 = (float)0;

static float2 nodeVar19 = (float2)0;

static float2 nodeVar20 = (float2)0;

static float2 nodeVar21 = (float2)0;

static float2 nodeVar22 = (float2)0;

static float nodeVar23 = (float)0;

static float2 nodeVar24 = (float2)0;

static float2 nodeVar25 = (float2)0;

static float2 nodeVar26 = (float2)0;

static float2 nodeVar27 = (float2)0;

static float nodeVar28 = (float)0;

static float2 nodeVar29 = (float2)0;

static float2 nodeVar30 = (float2)0;

static float2 nodeVar31 = (float2)0;

static float2 nodeVar32 = (float2)0;

float atmoMuSUnit(float muS);

float3 atmoBsplineTaps(float c);

float atmoTexelMu(float t, float r, float n);

float3 atmoMuTexel(float mu, float r, float n);

float4 atmoBsplineWeights(float f);


float atmoMuSUnit(float muS) {
return clamp( ( ( 1.0 - exp( ( ( muS * -3.0 ) - 0.9270509831248421 ) ) ) / 0.980298312423489 ), 0.0, 1.0 );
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


float atmoTexelMu(float t, float r, float n) {
float nodeVar0 = (float)0;
	float nodeVar1 = (float)0;
	float nodeVar2 = (float)0;
	float nodeVar3 = (float)0;

	nodeVar0 = ( - sqrt( max( ( 1.0 - ( 40449600.0 / ( r * r ) ) ), 0.0 ) ) );
	nodeVar1 = ( n * 0.5 );
	nodeVar2 = ( t - 0.5 );

	if (( ( nodeVar2 >= nodeVar1 ) )) {

		let nodeConst0 = ( ( nodeVar2 - nodeVar1 ) / ( nodeVar1 - 1.0 ) );
		nodeVar3 = ( nodeVar0 + ( max( ( nodeConst0 * nodeConst0 ), 0.000001 ) * ( 1.0 - nodeVar0 ) ) );

	} else {

		let nodeConst1 = ( ( ( nodeVar1 - 1.0 ) - nodeVar2 ) / ( nodeVar1 - 1.0 ) );
		nodeVar3 = ( nodeVar0 - ( max( ( nodeConst1 * nodeConst1 ), 0.000001 ) * ( nodeVar0 + 1.0 ) ) );

	}


	return nodeVar3;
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


float4 atmoBsplineWeights(float f) {
let nodeConst0 = ( f * f );
	let nodeConst1 = ( nodeConst0 * f );

	return float4( ( ( ( ( ( - nodeConst1 ) + ( nodeConst0 * 3.0 ) ) - ( f * 3.0 ) ) + 1.0 ) / 6.0 ), ( ( ( ( nodeConst1 * 3.0 ) - ( nodeConst0 * 6.0 ) ) + 4.0 ) / 6.0 ), ( ( ( ( ( nodeConst1 * -3.0 ) + ( nodeConst0 * 3.0 ) ) + ( f * 3.0 ) ) + 1.0 ) / 6.0 ), ( nodeConst1 / 6.0 ) );
}


[shader("fragment")]
OutputStruct main([[vk::location(0)]] float2 nodeVarying4 : TEXCOORD0) {
nodeVar0 = floor( ( nodeVarying4 * float2( 512.0, 2.0 ) ) );

	if (( ( nodeVar0.y < 0.5 ) )) {

		nodeVar1 = object.nodeUniform0.y;

	} else {

		nodeVar1 = object.nodeUniform1.y;

	}

	nodeVar2 = atmoBsplineTaps( ( ( atmoMuSUnit( nodeVar1 ) * 88.0 ) + 0.5 ) );
	nodeVar3 = atmoMuTexel( atmoTexelMu( ( nodeVar0.x + 0.5 ), object.nodeUniform2, 512.0 ), object.nodeUniform2, 96.0 );
	nodeVar4 = atmoBsplineTaps( nodeVar3.x );
	nodeVar5 = clamp( nodeVar2.x, 0.5, 88.5 );
	nodeVar6 = clamp( nodeVar2.y, 0.5, 88.5 );
	nodeVar7 = ( clamp( nodeVar4.x, nodeVar3.y, nodeVar3.z ) / 96.0 );
	nodeVar8 = ( clamp( nodeVar4.y, nodeVar3.y, nodeVar3.z ) / 96.0 );
	nodeVar9 = ( sqrt( clamp( ( ( object.nodeUniform2 - 6360.0 ) / 100.0 ), 0.0, 1.0 ) ) * 20.0 );
	nodeVar10 = floor( nodeVar9 );
	nodeVar11 = atmoBsplineWeights( ( nodeVar9 - nodeVar10 ) );
	nodeVar12 = float4( 0.0, 0.0, 0.0, 0.0 );
	nodeVar13 = ( clamp( ( nodeVar10 + -1.0 ), 0.0, 20.0 ) * 89.0 );
	let nodeConst0 = float2( ( ( nodeVar13 + nodeVar6 ) / 1869.0 ), nodeVar8 );
	nodeVar14 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst0, 0.0 ).xy;
	let nodeConst1 = float2( ( ( nodeVar13 + nodeVar5 ) / 1869.0 ), nodeVar8 );
	nodeVar15 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst1, 0.0 ).xy;
	let nodeConst2 = float2( ( ( nodeVar13 + nodeVar6 ) / 1869.0 ), nodeVar7 );
	nodeVar16 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst2, 0.0 ).xy;
	let nodeConst3 = float2( ( ( nodeVar13 + nodeVar5 ) / 1869.0 ), nodeVar7 );
	nodeVar17 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst3, 0.0 ).xy;
	nodeVar12 = ( nodeVar12 + float4( float3( ( lerp( lerp( nodeVar14, nodeVar15, nodeVar2.z ), lerp( nodeVar16, nodeVar17, nodeVar2.z ), nodeVar4.z ) * float2( nodeVar11.x ) ), 0.0 ), 1.0 ) );
	nodeVar18 = ( clamp( ( nodeVar10 + 0.0 ), 0.0, 20.0 ) * 89.0 );
	let nodeConst4 = float2( ( ( nodeVar18 + nodeVar6 ) / 1869.0 ), nodeVar8 );
	nodeVar19 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst4, 0.0 ).xy;
	let nodeConst5 = float2( ( ( nodeVar18 + nodeVar5 ) / 1869.0 ), nodeVar8 );
	nodeVar20 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst5, 0.0 ).xy;
	let nodeConst6 = float2( ( ( nodeVar18 + nodeVar6 ) / 1869.0 ), nodeVar7 );
	nodeVar21 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst6, 0.0 ).xy;
	let nodeConst7 = float2( ( ( nodeVar18 + nodeVar5 ) / 1869.0 ), nodeVar7 );
	nodeVar22 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst7, 0.0 ).xy;
	nodeVar12 = ( nodeVar12 + float4( float3( ( lerp( lerp( nodeVar19, nodeVar20, nodeVar2.z ), lerp( nodeVar21, nodeVar22, nodeVar2.z ), nodeVar4.z ) * float2( nodeVar11.y ) ), 0.0 ), 1.0 ) );
	nodeVar23 = ( clamp( ( nodeVar10 + 1.0 ), 0.0, 20.0 ) * 89.0 );
	let nodeConst8 = float2( ( ( nodeVar23 + nodeVar6 ) / 1869.0 ), nodeVar8 );
	nodeVar24 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst8, 0.0 ).xy;
	let nodeConst9 = float2( ( ( nodeVar23 + nodeVar5 ) / 1869.0 ), nodeVar8 );
	nodeVar25 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst9, 0.0 ).xy;
	let nodeConst10 = float2( ( ( nodeVar23 + nodeVar6 ) / 1869.0 ), nodeVar7 );
	nodeVar26 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst10, 0.0 ).xy;
	let nodeConst11 = float2( ( ( nodeVar23 + nodeVar5 ) / 1869.0 ), nodeVar7 );
	nodeVar27 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst11, 0.0 ).xy;
	nodeVar12 = ( nodeVar12 + float4( float3( ( lerp( lerp( nodeVar24, nodeVar25, nodeVar2.z ), lerp( nodeVar26, nodeVar27, nodeVar2.z ), nodeVar4.z ) * float2( nodeVar11.z ) ), 0.0 ), 1.0 ) );
	nodeVar28 = ( clamp( ( nodeVar10 + 2.0 ), 0.0, 20.0 ) * 89.0 );
	let nodeConst12 = float2( ( ( nodeVar28 + nodeVar6 ) / 1869.0 ), nodeVar8 );
	nodeVar29 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst12, 0.0 ).xy;
	let nodeConst13 = float2( ( ( nodeVar28 + nodeVar5 ) / 1869.0 ), nodeVar8 );
	nodeVar30 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst13, 0.0 ).xy;
	let nodeConst14 = float2( ( ( nodeVar28 + nodeVar6 ) / 1869.0 ), nodeVar7 );
	nodeVar31 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst14, 0.0 ).xy;
	let nodeConst15 = float2( ( ( nodeVar28 + nodeVar5 ) / 1869.0 ), nodeVar7 );
	nodeVar32 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst15, 0.0 ).xy;
	nodeVar12 = ( nodeVar12 + float4( float3( ( lerp( lerp( nodeVar29, nodeVar30, nodeVar2.z ), lerp( nodeVar31, nodeVar32, nodeVar2.z ), nodeVar4.z ) * float2( nodeVar11.w ) ), 0.0 ), 1.0 ) );

	

	output.color = nodeVar12;

	return output;
}
