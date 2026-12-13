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
    float3 nodeUniform0;
    float nodeUniform1;
    float nodeUniform2;
    float nodeUniform3;
    float2 nodeUniform5;
    float2 nodeUniform6;
    float nodeUniform7;
    float nodeUniform8;
    float2 nodeUniform9;
    float nodeUniform10;
    float nodeUniform12;
    float nodeUniform13;
    float nodeUniform14;
    float nodeUniform15;
    int nodeUniform16;
    float nodeUniform17;
    float nodeUniform18;
    float nodeUniform19;
    uint nodeUniform22;
};

static uint instanceIndex = (uint)0;

[[vk::binding(1, 0)]] SamplerState nodeUniform4_sampler : register(s1, space0);

[[vk::binding(2, 0)]] Texture2D<float4> nodeUniform4 : register(t2, space0);

[[vk::binding(3, 0)]] SamplerState nodeUniform11_sampler : register(s3, space0);

[[vk::binding(4, 0)]] Texture3D<float4> nodeUniform11 : register(t4, space0);

[[vk::binding(6, 0)]] [[vk::image_format("rgba8")]] RWTexture2D<float4> nodeUniform21 : register(u6, space0);

[[vk::binding(5, 0)]] StructuredBuffer<float2> cloudDeckMeanRead : register(t5, space0);

uint djk_length_cloudDeckMeanRead() { uint n, stride; cloudDeckMeanRead.GetDimensions(n,stride); return n; }

[[vk::binding(0, 0)]] ConstantBuffer<objectStruct> object : register(b0, space0);

static float2 nodeVar0 = (float2)0;

static float nodeVar1 = (float)0;

static float nodeVar2 = (float)0;

static float nodeVar3 = (float)0;

static float nodeVar4 = (float)0;

static float nodeVar5 = (float)0;

static float nodeVar6 = (float)0;

static float nodeVar7 = (float)0;

static float nodeVar8 = (float)0;

static float nodeVar9 = (float)0;

static float nodeVar10 = (float)0;

static float nodeVar11 = (float)0;

static float2 nodeVar12 = (float2)0;

static float nodeVar13 = (float)0;

static float nodeVar14 = (float)0;

static float2 nodeVar15 = (float2)0;

float2 cloudCastRay(float2 ground, float ly);


float2 cloudCastRay(float2 ground, float ly) {
float3 nodeVar0 = (float3)0;
	float nodeVar1 = (float)0;
	float nodeVar2 = (float)0;
	float nodeVar3 = (float)0;
	float nodeVar4 = (float)0;
	float nodeVar5 = (float)0;
	float nodeVar6 = (float)0;
	float3 nodeVar7 = (float3)0;
	float nodeVar8 = (float)0;
	float nodeVar9 = (float)0;
	float nodeVar10 = (float)0;
	float nodeVar11 = (float)0;
	float nodeVar12 = (float)0;
	float nodeVar13 = (float)0;
	float3 nodeVar14 = (float3)0;
	float4 nodeVar15 = (float4)0;
	float2 nodeVar16 = (float2)0;
	float nodeVar17 = (float)0;
	float4 nodeVar18 = (float4)0;
	float nodeVar19 = (float)0;
	float nodeVar20 = (float)0;
	float4 nodeVar21 = (float4)0;
	float nodeVar22 = (float)0;
	float nodeVar23 = (float)0;

	nodeVar0 = float3( object.nodeUniform0.x, ly, object.nodeUniform0.z );
	nodeVar1 = ( object.nodeUniform1 / ly );
	nodeVar2 = ( ( object.nodeUniform2 / 16.0 ) / ly );
	nodeVar3 = 0.0;

	if (( ( object.nodeUniform3 < 0.32 ) )) {

		nodeVar4 = ( object.nodeUniform3 * 1.53125 );

	} else {


		if (( ( object.nodeUniform3 < 0.8 ) )) {

			nodeVar5 = ( ( ( object.nodeUniform3 - 0.32 ) * 0.3541666666666667 ) + 0.49 );

		} else {

			nodeVar5 = ( ( ( object.nodeUniform3 - 0.8 ) * 1.7 ) + 0.66 );

		}

		nodeVar4 = nodeVar5;

	}

	nodeVar6 = nodeVar4;

	for ( int i = 0; i < 16; i ++ ) {

		nodeVar7 = ( float3( ground.x, 0.0, ground.y ) + ( nodeVar0 * float3( ( nodeVar1 + ( ( float( i ) + 0.5 ) * nodeVar2 ) ) ) ) );
		nodeVar8 = ( ( ( nodeVar7.y + ( dot( nodeVar7.xz, nodeVar7.xz ) / 12720000.0 ) ) - object.nodeUniform1 ) / object.nodeUniform2 );
		nodeVar9 = 0.0;
		nodeVar10 = 0.0;
		nodeVar11 = 0.0;
		nodeVar12 = 0.0;
		nodeVar13 = 0.095;
		nodeVar14 = float3( 0.0, 0.0, 0.0 );

		if (( ( ( ( nodeVar8 > -0.1 ) && ( nodeVar8 < 1.3 ) ) && ( nodeVar6 > 0.0 ) ) )) {

			nodeVar15 = textureSampleLevel( nodeUniform4, nodeUniform4_sampler, ( ( ( nodeVar7.xz + object.nodeUniform5 ) + object.nodeUniform6 ) / float2( 28672.0 ) ), 0.0 );
			nodeVar16 = nodeVar15.xy;
			nodeVar12 = clamp( ( object.nodeUniform7 + ( ( nodeVar16.y - 0.5 ) * object.nodeUniform8 ) ), 0.0, 1.0 );
			nodeVar13 = lerp( 0.2, 0.095, nodeVar12 );
			nodeVar17 = ( ( 1.0 - smoothstep( 0.0, 0.13, nodeVar8 ) ) * lerp( 0.0, 0.54, nodeVar12 ) );
			nodeVar11 = smoothstep( ( nodeVar17 - 0.1 ), nodeVar17, nodeVar16.x );
			let nodeConst0 = ( ( ( nodeVar16.x + nodeVar6 ) - 1.0 ) + ( nodeVar6 * 0.9246 ) );

			if (( ( ( lerp( ( ( smoothstep( 0.0, 0.15, nodeConst0 ) * ( ( smoothstep( 0.45, 0.95, nodeConst0 ) * 0.92 ) + 0.07999999999999996 ) ) * 0.6 ), nodeConst0, nodeVar12 ) >= ( nodeVar8 - nodeVar13 ) ) && ( nodeVar11 > 0.0 ) ) )) {

				let nodeConst1 = ( ( nodeVar7.xz + object.nodeUniform5 ) + object.nodeUniform6 );
				let nodeConst2 = ( object.nodeUniform9 * float2( ( max( nodeVar8, 0.0 ) * 1750.0 ) ) );
				nodeVar14 = float3( ( nodeConst1.x - nodeConst2.x ), ( ( nodeVar8 * object.nodeUniform2 ) - object.nodeUniform10 ), ( nodeConst1.y - nodeConst2.y ) );
				nodeVar18 = textureSampleLevel( nodeUniform11, nodeUniform11_sampler, ( nodeVar14 / float3( 7168.0 ) ), float2( 2.0, 2.0 ).x );
				let nodeConst3 = ( ( ( nodeVar16.x + nodeVar6 ) - 1.0 ) + ( ( dot( nodeVar18.xyz, float3( 0.7, 0.41, 0.23 ) ) * 0.69 ) * nodeVar6 ) );
				nodeVar10 = lerp( ( ( smoothstep( 0.0, 0.15, nodeConst3 ) * ( ( smoothstep( 0.45, 0.95, nodeConst3 ) * 0.92 ) + 0.07999999999999996 ) ) * 0.6 ), nodeConst3, nodeVar12 );
				nodeVar9 = ( ( smoothstep( ( - nodeVar13 ), nodeVar13, ( nodeVar10 - nodeVar8 ) ) * smoothstep( ( - nodeVar13 ), nodeVar13, nodeVar8 ) ) * nodeVar11 );
				

			}

			

		}

		nodeVar19 = 0.0;

		if (( ( nodeVar9 > 0.0 ) )) {

			nodeVar20 = lerp( lerp( 0.6, 0.24, nodeVar12 ), lerp( 1.0, 2.15, nodeVar12 ), clamp( ( nodeVar8 / max( nodeVar10, 0.001 ) ), 0.0, 1.0 ) );
			nodeVar19 = nodeVar9;

			if (( ( min( ( nodeVar10 - nodeVar8 ), nodeVar8 ) < ( ( ( nodeVar20 * nodeVar6 ) * 0.173 ) + nodeVar13 ) ) )) {

				nodeVar21 = textureSampleLevel( nodeUniform11, nodeUniform11_sampler, ( nodeVar14 / float3( 896.0 ) ), float2( 2.0, 2.0 ).y );
				nodeVar22 = ( ( dot( nodeVar21.xyz, float3( 0.113, 0.04, 0.02 ) ) * nodeVar20 ) * nodeVar6 );
				nodeVar19 = ( ( smoothstep( ( - nodeVar13 ), nodeVar13, ( ( nodeVar10 - nodeVar22 ) - nodeVar8 ) ) * smoothstep( ( - nodeVar13 ), nodeVar13, ( nodeVar8 - nodeVar22 ) ) ) * nodeVar11 );
				

			}

			

		}

		nodeVar3 = ( nodeVar3 + ( ( ( ( nodeVar19 * object.nodeUniform12 ) * 0.021111111111111112 ) * object.nodeUniform13 ) * nodeVar2 ) );

		if (( ( nodeVar3 > 12.0 ) )) {

			break;
			

		}


	}

	nodeVar23 = exp( ( - nodeVar3 ) );

	return float2( nodeVar23, ( ( nodeVar23 * 0.8 ) + ( exp( ( nodeVar3 * -0.25 ) ) * 0.2 ) ) );
}


[shader("compute")]
[numthreads(64, 1, 1)]
void main(uint3 globalId : SV_DispatchThreadID, uint3 workgroupId : SV_GroupID, uint3 localId : SV_GroupThreadID) {
let numWorkgroups = WorkgroupCount();

	
	

	
	instanceIndex = globalId.x
		+ globalId.y * ( 64 * numWorkgroups.x )
		+ globalId.z * ( 64 * numWorkgroups.x ) * ( 1 * numWorkgroups.y );

	
	


	
	if (( instanceIndex >= object.nodeUniform22 )) { return; }

	let nodeConst0 = ( instanceIndex % 256u );
	let nodeConst1 = ( ( ( instanceIndex / 256u ) * 8u ) + uint( object.nodeUniform14 ) );
	nodeVar0 = ( ( ( ( ( float2( float( nodeConst0 ), float( nodeConst1 ) ) + float2( 0.5 ) ) / float2( 256.0 ) ) - float2( 0.5 ) ) * float2( 12000.0 ) ) - object.nodeUniform5 );
	nodeVar1 = 1.0;
	nodeVar2 = 1.0;
	nodeVar3 = 1.0;

	if (( ( object.nodeUniform15 > 0.0 ) )) {

		nodeVar4 = float( object.nodeUniform16 );
		nodeVar5 = 0.0;
		nodeVar6 = 0.0;
		nodeVar7 = 0.0;
		nodeVar8 = 0.0;
		nodeVar9 = 0.0;

		for ( int i = 0; i < object.nodeUniform16; i ++ ) {

			nodeVar10 = ( ( ( ( float( i ) + 0.5 ) / nodeVar4 ) * 2.0 ) - 1.0 );
			nodeVar11 = sqrt( ( 1.0 - ( nodeVar10 * nodeVar10 ) ) );
			nodeVar12 = cloudCastRay( nodeVar0, max( ( object.nodeUniform0.y + ( nodeVar10 * object.nodeUniform17 ) ), 0.08 ) );
			nodeVar5 = ( nodeVar5 + ( nodeVar12.y * nodeVar11 ) );
			nodeVar6 = ( nodeVar6 + ( nodeVar12.x * nodeVar11 ) );
			nodeVar7 = ( nodeVar7 + nodeVar11 );

			if (( ( ( abs( nodeVar10 ) * nodeVar4 ) < 2.0 ) )) {

				nodeVar8 = ( nodeVar8 + nodeVar12.y );
				nodeVar9 = ( nodeVar9 + 1.0 );
				

			}


		}

		nodeVar13 = ( nodeVar5 / nodeVar7 );
		nodeVar1 = lerp( 1.0, nodeVar13, object.nodeUniform15 );
		nodeVar2 = lerp( 1.0, lerp( nodeVar13, ( nodeVar8 / nodeVar9 ), object.nodeUniform18 ), object.nodeUniform15 );
		nodeVar3 = lerp( 1.0, ( nodeVar6 / nodeVar7 ), object.nodeUniform15 );
		

	}

	nodeVar14 = ( ( 1.0 - object.nodeUniform15 ) * object.nodeUniform19 );
	nodeVar15 = cloudDeckMeanRead[ 64u ];
	nodeVar1 = ( nodeVar1 + ( nodeVar14 * ( nodeVar15.x - 1.0 ) ) );
	nodeVar2 = ( nodeVar2 + ( nodeVar14 * ( nodeVar15.x - 1.0 ) ) );
	nodeVar3 = ( nodeVar3 + ( nodeVar14 * ( nodeVar15.y - 1.0 ) ) );
	textureStore( nodeUniform21, uint2( int2( int( nodeConst0 ), int( nodeConst1 ) ) ), float4( nodeVar1, nodeVar2, nodeVar3, 1.0 ) );
}
