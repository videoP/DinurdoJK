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
    float nodeUniform0;
    float nodeUniform1;
    float nodeUniform2;
    float3 nodeUniform3;
    float nodeUniform4;
    float4x4 nodeUniform9;
};

static OutputStruct output = (OutputStruct)0;

[[vk::binding(1, 1)]] SamplerState nodeUniform5_sampler : register(s1, space1);

[[vk::binding(2, 1)]] Texture2D<float4> nodeUniform5 : register(t2, space1);

[[vk::binding(3, 1)]] SamplerState nodeUniform6_sampler : register(s3, space1);

[[vk::binding(4, 1)]] Texture2D<float4> nodeUniform6 : register(t4, space1);

[[vk::binding(0, 1)]] ConstantBuffer<objectStruct> object : register(b0, space1);

static float2 nodeVar0 = (float2)0;

static float nodeVar1 = (float)0;

static float nodeVar2 = (float)0;

static float nodeVar3 = (float)0;

static float nodeVar4 = (float)0;

static float nodeVar5 = (float)0;

static float3 nodeVar6 = (float3)0;

static float3 nodeVar7 = (float3)0;

static float nodeVar8 = (float)0;

static float nodeVar9 = (float)0;

static float3 nodeVar10 = (float3)0;

static float3 nodeVar11 = (float3)0;

static float3 nodeVar12 = (float3)0;

static float nodeVar13 = (float)0;

static float3 nodeVar14 = (float3)0;

static float nodeVar15 = (float)0;

static float nodeVar16 = (float)0;

static float4 nodeVar17 = (float4)0;

static float3 nodeVar18 = (float3)0;

static float3 nodeVar19 = (float3)0;

static float nodeVar20 = (float)0;

static float4 nodeVar21 = (float4)0;

static float nodeVar22 = (float)0;

static float3 nodeVar23 = (float3)0;

static float3 nodeVar24 = (float3)0;

static float3 nodeVar25 = (float3)0;

static float4 nodeVar26 = (float4)0;

float atmoUnitMuS(float u);

float atmoTexelMu(float t, float r, float n);

float atmoRaySphereNearest(float3 ro, float3 rd, float radius);

float4 atmoMediumScattering(float h, float rayleighScale, float mieScale);

float3 atmoExtinction(float h, float3 ray, float mie, float3 ozoneBands, float ozoneScale);

float2 atmoTransmittanceUV(float r, float mu);

float3 atmoStepShare(float3 x);


float atmoUnitMuS(float u) {
return ( ( ( - log( ( 1.0 - ( u * 0.980298312423489 ) ) ) ) - 0.9270509831248421 ) / 3.0 );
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


float atmoRaySphereNearest(float3 ro, float3 rd, float radius) {
float nodeVar0 = (float)0;
	float nodeVar1 = (float)0;
	float nodeVar2 = (float)0;
	float nodeVar3 = (float)0;
	float nodeVar4 = (float)0;
	float nodeVar5 = (float)0;
	float nodeVar6 = (float)0;
	float nodeVar7 = (float)0;
	float nodeVar8 = (float)0;

	nodeVar0 = dot( ro, rd );
	nodeVar1 = length( ro );
	nodeVar2 = ( ( nodeVar1 - radius ) * ( nodeVar1 + radius ) );
	nodeVar3 = ( ( nodeVar0 * nodeVar0 ) - nodeVar2 );
	let nodeConst0 = sqrt( max( nodeVar3, 0.0 ) );
	nodeVar4 = ( ( - nodeVar0 ) - nodeConst0 );
	nodeVar5 = ( ( - nodeVar0 ) + nodeConst0 );

	if (( ( nodeVar3 < 0.0 ) )) {

		nodeVar6 = -1.0;

	} else {


		if (( ( nodeVar4 > 0.0 ) )) {

			nodeVar7 = nodeVar4;

		} else {


			if (( ( nodeVar5 > 0.0 ) )) {

				nodeVar8 = nodeVar5;

			} else {

				nodeVar8 = -1.0;

			}

			nodeVar7 = nodeVar8;

		}

		nodeVar6 = nodeVar7;

	}


	return nodeVar6;
}


float4 atmoMediumScattering(float h, float rayleighScale, float mieScale) {
return float4( ( ( float3( 0.005802, 0.013558, 0.0331 ) * float3( exp( ( ( - h ) / 8.0 ) ) ) ) * float3( rayleighScale ) ), ( ( exp( ( ( - h ) / 1.2 ) ) * 0.003996 ) * mieScale ) );
}


float3 atmoExtinction(float h, float3 ray, float mie, float3 ozoneBands, float ozoneScale) {
return ( ( ray + float3( ( mie * 1.1111111111111112 ) ) ) + ( ( ozoneBands * float3( max( ( 1.0 - ( abs( ( h - 25.0 ) ) / 15.0 ) ), 0.0 ) ) ) * float3( ozoneScale ) ) );
}


float2 atmoTransmittanceUV(float r, float mu) {
float nodeVar0 = (float)0;

	nodeVar0 = sqrt( max( ( ( r * r ) - 40449600.0 ), 0.0 ) );
	let nodeConst0 = ( 6460.0 - r );

	return float2( ( ( ( ( max( ( ( - ( r * mu ) ) + sqrt( max( ( ( ( r * r ) * ( ( mu * mu ) - 1.0 ) ) + 41731600.0 ), 0.0 ) ) ), 0.0 ) - nodeConst0 ) / max( ( ( nodeVar0 + 1132.2543883774529 ) - nodeConst0 ), 0.000001 ) ) * 0.99609375 ) + 0.001953125 ), ( ( ( nodeVar0 / 1132.2543883774529 ) * 0.984375 ) + 0.0078125 ) );
}


float3 atmoStepShare(float3 x) {
return lerp( ( ( float3( 1.0, 1.0, 1.0 ) - ( x * float3( 0.5 ) ) ) + ( ( x * x ) / float3( 6.0 ) ) ), ( ( float3( 1.0, 1.0, 1.0 ) - exp( ( - x ) ) ) / max( x, float3( 1e-30, 1e-30, 1e-30 ) ) ), step( float3( 0.01, 0.01, 0.01 ), x ) );
}


[shader("fragment")]
OutputStruct main([[vk::location(0)]] float2 nodeVarying4 : TEXCOORD0) {
nodeVar0 = floor( ( nodeVarying4 * float2( 1869.0, 96.0 ) ) );
	nodeVar1 = floor( ( nodeVar0.x / 89.0 ) );
	nodeVar2 = atmoUnitMuS( ( ( nodeVar0.x - ( nodeVar1 * 89.0 ) ) / 88.0 ) );
	let nodeConst0 = ( nodeVar1 / 20.0 );
	nodeVar3 = ( ( ( nodeConst0 * nodeConst0 ) * 100.0 ) + 6360.0 );
	nodeVar4 = atmoTexelMu( ( nodeVar0.y + 0.5 ), nodeVar3, 96.0 );
	nodeVar5 = sqrt( max( ( 1.0 - ( nodeVar2 * nodeVar2 ) ), 0.0 ) );
	nodeVar6 = float3( 0.0, nodeVar3, 0.0 );
	nodeVar7 = float3( sqrt( max( ( 1.0 - ( nodeVar4 * nodeVar4 ) ), 0.0 ) ), nodeVar4, 0.0 );

	if (( ( nodeVar4 < ( - sqrt( max( ( 1.0 - ( 40449600.0 / ( nodeVar3 * nodeVar3 ) ) ), 0.0 ) ) ) ) )) {

		nodeVar8 = max( ( ( - ( nodeVar3 * nodeVar4 ) ) - sqrt( max( ( ( ( nodeVar3 * nodeVar3 ) * ( ( nodeVar4 * nodeVar4 ) - 1.0 ) ) + 40449600.0 ), 0.0 ) ) ), 0.0 );

	} else {

		nodeVar8 = max( atmoRaySphereNearest( nodeVar6, nodeVar7, 6460.0 ), 0.0 );

	}

	nodeVar9 = nodeVar8;
	nodeVar10 = float3( 1.0, 1.0, 1.0 );
	nodeVar11 = float3( 0.0, 0.0, 0.0 );
	nodeVar12 = float3( 0.0, 0.0, 0.0 );

	for ( int i = 0; i < 32; i ++ ) {

		for ( int j = 0; j < 8; j ++ ) {

			let nodeConst1 = ( ( float( i ) + 1.0 ) / 32.0 );
			let nodeConst2 = ( ( nodeConst1 * nodeConst1 ) * nodeVar9 );
			let nodeConst3 = ( float( i ) / 32.0 );
			let nodeConst4 = ( ( nodeConst3 * nodeConst3 ) * nodeVar9 );
			nodeVar13 = ( nodeConst2 - nodeConst4 );
			nodeVar14 = ( nodeVar6 + ( nodeVar7 * float3( lerp( nodeConst4, nodeConst2, 0.3 ) ) ) );
			nodeVar15 = length( nodeVar14 );
			nodeVar16 = max( ( nodeVar15 - 6360.0 ), 0.0 );
			nodeVar17 = atmoMediumScattering( nodeVar16, object.nodeUniform0, ( object.nodeUniform1 * object.nodeUniform2 ) );
			nodeVar18 = atmoExtinction( nodeVar16, nodeVar17.xyz, nodeVar17.w, object.nodeUniform3, object.nodeUniform4 );
			let nodeConst5 = ( ( float( j ) + 0.5 ) * 0.39269908169872414 );
			nodeVar19 = float3( ( nodeVar5 * cos( nodeConst5 ) ), nodeVar2, ( nodeVar5 * sin( nodeConst5 ) ) );
			nodeVar20 = dot( ( nodeVar14 / float3( nodeVar15 ) ), nodeVar19 );
			let nodeConst6 = atmoTransmittanceUV( nodeVar15, nodeVar20 );
			nodeVar21 = textureSampleLevel( nodeUniform5, nodeUniform5_sampler, nodeConst6, 0.0 );

			if (( ( atmoRaySphereNearest( nodeVar14, nodeVar19, 6360.0 ) > 0.0 ) )) {

				nodeVar22 = 0.0;

			} else {

				nodeVar22 = 1.0;

			}

			nodeVar23 = ( nodeVar21.xyz * float3( nodeVar22 ) );
			nodeVar24 = exp( ( - ( nodeVar18 * float3( nodeVar13 ) ) ) );
			nodeVar25 = ( ( ( nodeVar10 * float3( nodeVar13 ) ) * atmoStepShare( ( nodeVar18 * float3( nodeVar13 ) ) ) ) * float3( 0.125 ) );
			let nodeConst7 = ( ( float2( ( ( ( sign( nodeVar20 ) * sqrt( abs( nodeVar20 ) ) ) * 0.5 ) + 0.5 ), ( ( nodeVar15 - 6360.0 ) / 100.0 ) ) * float2( 0.9947916666666666, 0.96875 ) ) + float2( 0.0026041666666666665, 0.015625 ) );
			nodeVar26 = textureSampleLevel( nodeUniform6, nodeUniform6_sampler, nodeConst7, 0.0 );
			nodeVar11 = ( nodeVar11 + ( ( ( nodeVar23 * nodeVar17.xyz ) + ( ( nodeVar26.xyz * float3( 12.566370614359172 ) ) * ( nodeVar17.xyz + float3( nodeVar17.w ) ) ) ) * nodeVar25 ) );
			nodeVar12 = ( nodeVar12 + ( ( nodeVar23 * float3( nodeVar17.w ) ) * nodeVar25 ) );

			if (( ( j == 7 ) )) {

				nodeVar10 = ( nodeVar10 * nodeVar24 );
				

			}


		}

	}


	

	output.color = float4( nodeVar12.y, nodeVar12.z, 0.0, 1.0 );

	return output;
}
