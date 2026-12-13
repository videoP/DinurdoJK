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
    float3 nodeUniform6;
    float4x4 nodeUniform9;
};

static OutputStruct output = (OutputStruct)0;

[[vk::binding(1, 1)]] SamplerState nodeUniform5_sampler : register(s1, space1);

[[vk::binding(2, 1)]] Texture2D<float4> nodeUniform5 : register(t2, space1);

[[vk::binding(0, 1)]] ConstantBuffer<objectStruct> object : register(b0, space1);

static float2 nodeVar0 = (float2)0;

static float nodeVar1 = (float)0;

static float nodeVar2 = (float)0;

static float3 nodeVar3 = (float3)0;

static float3 nodeVar4 = (float3)0;

static float3 nodeVar5 = (float3)0;

static float3 nodeVar6 = (float3)0;

static float3 nodeVar7 = (float3)0;

static float3 nodeVar8 = (float3)0;

static float3 nodeVar9 = (float3)0;

static float nodeVar10 = (float)0;

static float nodeVar11 = (float)0;

static float3 nodeVar12 = (float3)0;

static float nodeVar13 = (float)0;

static float nodeVar14 = (float)0;

static float nodeVar15 = (float)0;

static float nodeVar16 = (float)0;

static float3 nodeVar17 = (float3)0;

static float nodeVar18 = (float)0;

static float nodeVar19 = (float)0;

static float4 nodeVar20 = (float4)0;

static float3 nodeVar21 = (float3)0;

static float3 nodeVar22 = (float3)0;

static float nodeVar23 = (float)0;

static float4 nodeVar24 = (float4)0;

static float3 nodeVar25 = (float3)0;

static float nodeVar26 = (float)0;

static float3 nodeVar27 = (float3)0;

static float3 nodeVar28 = (float3)0;

static float3 nodeVar29 = (float3)0;

static float nodeVar30 = (float)0;

static float4 nodeVar31 = (float4)0;

float atmoRaySphereNearest(float3 ro, float3 rd, float radius);

float4 atmoMediumScattering(float h, float rayleighScale, float mieScale);

float3 atmoExtinction(float h, float3 ray, float mie, float3 ozoneBands, float ozoneScale);

float2 atmoTransmittanceUV(float r, float mu);

float3 atmoStepShare(float3 x);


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
nodeVar0 = ( ( nodeVarying4 - float2( 0.0026041666666666665, 0.015625 ) ) * float2( 1.0052356020942408, 1.032258064516129 ) );
	nodeVar1 = ( ( nodeVar0.x * 2.0 ) - 1.0 );
	nodeVar2 = ( nodeVar1 * abs( nodeVar1 ) );
	nodeVar3 = float3( 0.0, nodeVar2, ( - sqrt( max( ( 1.0 - ( nodeVar2 * nodeVar2 ) ), 0.0 ) ) ) );
	nodeVar4 = float3( 0.0, ( ( clamp( nodeVar0.y, 0.001, 0.999 ) * 100.0 ) + 6360.0 ), 0.0 );
	nodeVar5 = float3( 0.0, 0.0, 0.0 );
	nodeVar6 = float3( 0.0, 0.0, 0.0 );
	nodeVar7 = float3( 1.0, 1.0, 1.0 );
	nodeVar8 = float3( 0.0, 0.0, 0.0 );
	nodeVar9 = float3( 0.0, 0.0, 0.0 );

	for ( int i = 0; i < 64; i ++ ) {

		for ( int j = 0; j < 20; j ++ ) {

			nodeVar10 = ( ( ( float( ( i % 8 ) ) + 0.5 ) / 8.0 ) * 6.283185307179586 );
			nodeVar11 = acos( ( 1.0 - ( ( ( float( ( i / 8 ) ) + 0.5 ) / 8.0 ) * 2.0 ) ) );
			nodeVar12 = float3( ( cos( nodeVar10 ) * sin( nodeVar11 ) ), cos( nodeVar11 ), ( sin( nodeVar10 ) * sin( nodeVar11 ) ) );
			nodeVar13 = atmoRaySphereNearest( nodeVar4, nodeVar12, 6360.0 );

			if (( ( nodeVar13 > 0.0 ) )) {

				nodeVar14 = nodeVar13;

			} else {

				nodeVar14 = atmoRaySphereNearest( nodeVar4, nodeVar12, 6460.0 );

			}

			nodeVar15 = nodeVar14;
			nodeVar16 = ( nodeVar15 / 20.0 );

			if (( ( j == 0 ) )) {

				nodeVar7 = float3( 1.0, 1.0, 1.0 );
				nodeVar8 = float3( 0.0, 0.0, 0.0 );
				nodeVar9 = float3( 0.0, 0.0, 0.0 );
				

			}

			nodeVar17 = ( nodeVar4 + ( nodeVar12 * float3( ( ( float( j ) + 0.3 ) * nodeVar16 ) ) ) );
			nodeVar18 = length( nodeVar17 );
			nodeVar19 = ( nodeVar18 - 6360.0 );
			nodeVar20 = atmoMediumScattering( nodeVar19, object.nodeUniform0, ( object.nodeUniform1 * object.nodeUniform2 ) );
			nodeVar21 = atmoExtinction( nodeVar19, nodeVar20.xyz, nodeVar20.w, object.nodeUniform3, object.nodeUniform4 );
			nodeVar22 = ( nodeVar20.xyz + float3( nodeVar20.w ) );
			nodeVar23 = dot( ( nodeVar17 / float3( nodeVar18 ) ), nodeVar3 );
			let nodeConst0 = atmoTransmittanceUV( nodeVar18, nodeVar23 );
			nodeVar24 = textureSampleLevel( nodeUniform5, nodeUniform5_sampler, nodeConst0, 0.0 );
			nodeVar25 = nodeVar24.xyz;

			if (( ( atmoRaySphereNearest( nodeVar17, nodeVar3, 6360.0 ) > 0.0 ) )) {

				nodeVar26 = 0.0;

			} else {

				nodeVar26 = 1.0;

			}

			nodeVar27 = ( ( ( nodeVar25 * float3( nodeVar26 ) ) * nodeVar22 ) * float3( 0.07957747154594767 ) );
			nodeVar28 = exp( ( - ( nodeVar21 * float3( nodeVar16 ) ) ) );
			nodeVar29 = ( ( nodeVar7 * float3( nodeVar16 ) ) * atmoStepShare( ( nodeVar21 * float3( nodeVar16 ) ) ) );
			nodeVar8 = ( nodeVar8 + ( nodeVar27 * nodeVar29 ) );
			nodeVar9 = ( nodeVar9 + ( nodeVar22 * nodeVar29 ) );
			nodeVar7 = ( nodeVar7 * nodeVar28 );

			if (( ( j == 19 ) )) {


				if (( ( nodeVar13 > 0.0 ) )) {

					nodeVar30 = dot( normalize( ( nodeVar4 + ( nodeVar12 * float3( nodeVar15 ) ) ) ), nodeVar3 );
					let nodeConst1 = atmoTransmittanceUV( 6360.0, nodeVar30 );
					nodeVar31 = textureSampleLevel( nodeUniform5, nodeUniform5_sampler, nodeConst1, 0.0 );
					nodeVar8 = ( nodeVar8 + ( ( ( ( nodeVar31.xyz * nodeVar7 ) * float3( max( nodeVar30, 0.0 ) ) ) * object.nodeUniform6 ) / float3( 3.141592653589793 ) ) );
					

				}

				nodeVar5 = ( nodeVar5 + nodeVar8 );
				nodeVar6 = ( nodeVar6 + nodeVar9 );
				

			}


		}

	}


	

	output.color = float4( ( ( nodeVar5 / float3( 64.0 ) ) / max( ( float3( 1.0, 1.0, 1.0 ) - ( nodeVar6 / float3( 64.0 ) ) ), float3( 0.0001, 0.0001, 0.0001 ) ) ), 1.0 );

	return output;
}
