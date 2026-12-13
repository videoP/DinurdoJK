// Ponlai original haze graph translation candidate.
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

float4 textureGatherCompare(Texture2DArray<float> tex, SamplerComparisonState samp, float2 uv, int layer, float z) { return tex.GatherCmp(samp, float3(uv, float(layer)), z); }

uint3 textureDimensions(RWTexture3D<float4> tex) { uint w, h, d; tex.GetDimensions(w, h, d); return uint3(w, h, d); }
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
    int nodeUniform1;
    float4x4 nodeUniform2;
    float4x4 nodeUniform3;
    float3 nodeUniform4;
    float4 nodeUniform5;
    float4x4 nodeUniform6;
    float4x4 nodeUniform7;
    float nodeUniform8;
    float2 nodeUniform9;
    float nodeUniform11;
    float3 nodeUniform12;
    float3 nodeUniform13;
    float2 nodeUniform15;
    float4 nodeUniform16;
    float3 nodeUniform17;
    float3 nodeUniform18;
    float nodeUniform19;
    float nodeUniform20;
    float3 nodeUniform21;
    float nodeUniform22;
    float nodeUniform23;
    float2 nodeUniform24;
    float nodeUniform25;
    float nodeUniform27;
    float4x4 nodeUniform28;
    uint nodeUniform30;
};

static uint instanceIndex = (uint)0;

[[vk::binding(1, 0)]] SamplerComparisonState nodeUniform10_sampler : register(s1, space0);

[[vk::binding(2, 0)]] Texture2DArray<float> nodeUniform10 : register(t2, space0);

[[vk::binding(3, 0)]] SamplerState nodeUniform14_sampler : register(s3, space0);

[[vk::binding(4, 0)]] Texture2D<float4> nodeUniform14 : register(t4, space0);

[[vk::binding(5, 0)]] SamplerState nodeUniform26_sampler : register(s5, space0);

[[vk::binding(6, 0)]] Texture3D<float4> nodeUniform26 : register(t6, space0);

[[vk::binding(7, 0)]] [[vk::image_format("rgba16f")]] RWTexture3D<float4> nodeUniform29 : register(u7, space0);

[[vk::binding(0, 0)]] ConstantBuffer<objectStruct> object : register(b0, space0);

static int nodeVar0 = (int)0;

static int nodeVar1 = (int)0;

static int nodeVar2 = (int)0;

static float3 nodeVar3 = (float3)0;

static float3 nodeVar4 = (float3)0;

static float2 nodeVar5 = (float2)0;

static float3 nodeVar6 = (float3)0;

static float3 nodeVar7 = (float3)0;

static float3 nodeVar8 = (float3)0;

static float3 nodeVar9 = (float3)0;

static float3 nodeVar10 = (float3)0;

static float nodeVar11 = (float)0;

static float2 nodeVar12 = (float2)0;

static float2 nodeVar13 = (float2)0;

static float4 nodeVar14 = (float4)0;

static float4 nodeVar15 = (float4)0;

static float3 nodeVar16 = (float3)0;

static float nodeVar17 = (float)0;

static float2 nodeVar18 = (float2)0;

static float2 nodeVar19 = (float2)0;

static float4 nodeVar20 = (float4)0;

static float4 nodeVar21 = (float4)0;

static float nodeVar22 = (float)0;

static float2 nodeVar23 = (float2)0;

static float2 nodeVar24 = (float2)0;

static float2 nodeVar25 = (float2)0;

static float2 nodeVar26 = (float2)0;

static float2 nodeVar27 = (float2)0;

static float2 nodeVar28 = (float2)0;

static float2 nodeVar29 = (float2)0;

static float3 nodeVar30 = (float3)0;

static float4 nodeVar31 = (float4)0;

static float4 nodeVar32 = (float4)0;

static float4 nodeVar33 = (float4)0;

static float4 nodeVar34 = (float4)0;

static float4 nodeVar35 = (float4)0;

static float2 nodeVar36 = (float2)0;

static float2 nodeVar37 = (float2)0;

static float4 nodeVar38 = (float4)0;

static float3 nodeVar39 = (float3)0;

static float3 nodeVar40 = (float3)0;

static float4 nodeVar41 = (float4)0;

static float3 nodeVar42 = (float3)0;

static float4 nodeVar43 = (float4)0;

float hazeGradientNoise(float2 p);


float hazeGradientNoise(float2 p) {
return frac( ( frac( dot( p, float2( 0.06711056, 0.00583715 ) ) ) * 52.9829189 ) );
}


[shader("compute")]
[numthreads(64, 1, 1)]
void main(uint3 globalId : SV_DispatchThreadID, uint3 workgroupId : SV_GroupID, uint3 localId : SV_GroupThreadID) {
let numWorkgroups = WorkgroupCount();

	
	

	
	instanceIndex = globalId.x
		+ globalId.y * ( 64 * numWorkgroups.x )
		+ globalId.z * ( 64 * numWorkgroups.x ) * ( 1 * numWorkgroups.y );

	
	


	
	if (( instanceIndex >= object.nodeUniform30 )) { return; }


	if (( ( instanceIndex < 921600u ) )) {

		nodeVar0 = int( ( instanceIndex % 160u ) );
		nodeVar1 = int( ( ( instanceIndex / 160u ) % 90u ) );
		nodeVar2 = int( ( instanceIndex / 14400u ) );
		nodeVar3 = float3( float( nodeVar0 ), float( nodeVar1 ), float( nodeVar2 ) );
		nodeVar4 = frac( ( object.nodeUniform0 + float3( hazeGradientNoise( ( nodeVar3.xy + float2( ( nodeVar3.z * 5.588238 ) ) ) ), hazeGradientNoise( ( ( nodeVar3.yx + float2( ( nodeVar3.z * 7.123 ) ) ) + float2( 17.3 ) ) ), hazeGradientNoise( float2( ( ( nodeVar3.z * 3.17 ) + nodeVar3.x ), ( ( nodeVar3.y * 1.91 ) + 41.7 ) ) ) ) ) );
		nodeVar5 = float2( 0.0, 0.0 );

		for ( int i = 0; i < object.nodeUniform1; i ++ ) {

			let nodeConst0 = frac( ( nodeVar4 + ( float3( 0.8191725, 0.6710436, 0.5497005 ) * float3( float( i ) ) ) ) );
			let nodeConst1 = ( ( nodeVar3.xy + nodeConst0.xy ) / float2( 160.0, 90.0 ) );
			let nodeConst2 = ( mul(float4( ( ( nodeConst1.x * 2.0 ) - 1.0 ), ( ( ( 1.0 - nodeConst1.y ) * 2.0 ) - 1.0 ), 1.0, 1.0 ), object.nodeUniform2) );
			nodeVar6 = normalize( ( nodeConst2.xyz / float3( nodeConst2.w ) ) );
			nodeVar7 = normalize( ( mul(float4( nodeVar6, 0.0 ), object.nodeUniform3) ).xyz );
			nodeVar8 = ( object.nodeUniform4 + ( nodeVar7 * float3( ( ( object.nodeUniform5.x + ( ( object.nodeUniform5.y * ( exp2( ( ( nodeVar3.z + nodeConst0.z ) * object.nodeUniform5.w ) ) - 1.0 ) ) / ( object.nodeUniform5.z - 1.0 ) ) ) / ( - nodeVar6.z ) ) ) ) );
			nodeVar9 = ( mul(float4( nodeVar8, 1.0 ), object.nodeUniform6) ).xyz;
			let nodeConst3 = float3( nodeVar9.xy, min( nodeVar9.z, 0.99999 ) );
			nodeVar10 = ( mul(float4( nodeConst3, 1.0 ), object.nodeUniform7) ).xyz;
			nodeVar11 = 1.0;

			if (( ( ( ( ( ( ( ( nodeVar10.x >= 0.0 ) && ( nodeVar10.y >= 0.0 ) ) && ( nodeVar10.x <= 1.0 ) ) && ( nodeVar10.y <= 1.0 ) ) && ( nodeVar10.z >= 0.0 ) ) && ( nodeVar10.z <= 1.0 ) ) && ( object.nodeUniform8 < 1.0 ) ) )) {

				nodeVar12 = max( object.nodeUniform9, float2( 1.0, 1.0 ) );
				nodeVar13 = frac( ( ( nodeVar10.xy * nodeVar12 ) - float2( 0.5 ) ) );
				nodeVar14 = float4( textureGatherCompare( nodeUniform10, nodeUniform10_sampler, nodeVar10.xy, 0, nodeVar10.z) );
				nodeVar15 = nodeVar14;
				nodeVar11 = lerp( lerp( nodeVar15.w, nodeVar15.z, nodeVar13.x ), lerp( nodeVar15.x, nodeVar15.y, nodeVar13.x ), nodeVar13.y );
				

			}

			nodeVar16 = nodeConst3;
			nodeVar17 = 1.0;

			if (( ( ( ( ( ( ( ( nodeVar16.x >= 0.0 ) && ( nodeVar16.y >= 0.0 ) ) && ( nodeVar16.x <= 1.0 ) ) && ( nodeVar16.y <= 1.0 ) ) && ( nodeVar16.z >= 0.0 ) ) && ( nodeVar16.z <= 1.0 ) ) && ( object.nodeUniform11 > 0.0 ) ) )) {

				nodeVar18 = max( object.nodeUniform9, float2( 1.0, 1.0 ) );
				nodeVar19 = frac( ( ( nodeVar16.xy * nodeVar18 ) - float2( 0.5 ) ) );
				nodeVar20 = float4( textureGatherCompare( nodeUniform10, nodeUniform10_sampler, nodeVar16.xy, 1, nodeVar16.z) );
				nodeVar21 = nodeVar20;
				nodeVar17 = lerp( lerp( nodeVar21.w, nodeVar21.z, nodeVar19.x ), lerp( nodeVar21.x, nodeVar21.y, nodeVar19.x ), nodeVar19.y );
				

			}

			nodeVar22 = lerp( nodeVar11, nodeVar17, object.nodeUniform8 );
			nodeVar23 = ( ( ( nodeVar8.xz - ( object.nodeUniform12.xz * float2( ( nodeVar8.y / max( object.nodeUniform12.y, 0.08 ) ) ) ) ) / float2( 12000.0 ) ) + float2( 0.5 ) );
			nodeVar24 = ( ( nodeVar23 * float2( 256.0 ) ) - float2( 0.5 ) );
			nodeVar25 = floor( nodeVar24 );
			nodeVar26 = ( nodeVar24 - nodeVar25 );
			let nodeConst4 = ( nodeVar26 * nodeVar26 );
			let nodeConst5 = ( nodeConst4 * nodeVar26 );
			let nodeConst6 = ( ( ( ( nodeConst5 * float2( 3.0 ) ) - ( nodeConst4 * float2( 6.0 ) ) ) + float2( 4.0 ) ) / float2( 6.0 ) );
			nodeVar27 = ( ( ( ( ( ( - nodeConst5 ) + ( nodeConst4 * float2( 3.0 ) ) ) - ( nodeVar26 * float2( 3.0 ) ) ) + float2( 1.0 ) ) / float2( 6.0 ) ) + nodeConst6 );
			nodeVar28 = ( ( ( nodeVar25 - float2( 0.5 ) ) + ( nodeConst6 / nodeVar27 ) ) / float2( 256.0 ) );
			let nodeConst7 = ( nodeConst5 / float2( 6.0 ) );
			nodeVar29 = ( ( ( nodeVar25 + float2( 1.5 ) ) + ( nodeConst7 / ( ( ( ( ( ( nodeConst5 * float2( -3.0 ) ) + ( nodeConst4 * float2( 3.0 ) ) ) + ( nodeVar26 * float2( 3.0 ) ) ) + float2( 1.0 ) ) / float2( 6.0 ) ) + nodeConst7 ) ) ) / float2( 256.0 ) );
			nodeVar30 = ( nodeVar8 - object.nodeUniform13 );
			nodeVar31 = textureSampleLevel( nodeUniform14, nodeUniform14_sampler, nodeVar23, 0.0 );
			let nodeConst8 = float2( nodeVar29.x, nodeVar29.y );
			nodeVar32 = textureSampleLevel( nodeUniform14, nodeUniform14_sampler, nodeConst8, 0.0 );
			let nodeConst9 = float2( nodeVar28.x, nodeVar29.y );
			nodeVar33 = textureSampleLevel( nodeUniform14, nodeUniform14_sampler, nodeConst9, 0.0 );
			let nodeConst10 = float2( nodeVar29.x, nodeVar28.y );
			nodeVar34 = textureSampleLevel( nodeUniform14, nodeUniform14_sampler, nodeConst10, 0.0 );
			let nodeConst11 = float2( nodeVar28.x, nodeVar28.y );
			nodeVar35 = textureSampleLevel( nodeUniform14, nodeUniform14_sampler, nodeConst11, 0.0 );
			let nodeConst12 = abs( ( nodeVar23 - float2( 0.5 ) ) );
			let nodeConst13 = ( nodeVar8.xz - object.nodeUniform15 );
			let nodeConst14 = ( ( nodeVar30 / float3( max( length( nodeVar30 ), 0.000001 ) ) ) - object.nodeUniform17 );
			nodeVar36 = lerp( float2( nodeVar31.y, lerp( lerp( nodeVar32.y, nodeVar33.y, nodeVar27.x ), lerp( nodeVar34.y, nodeVar35.y, nodeVar27.x ), nodeVar27.y ) ), float2( 1.0, 1.0 ), max( smoothstep( 0.42, 0.5, max( nodeConst12.x, nodeConst12.y ) ), max( clamp( ( ( dot( nodeConst13, nodeConst13 ) * object.nodeUniform16.x ) + object.nodeUniform16.y ), 0.0, 1.0 ), clamp( ( ( dot( nodeConst14, nodeConst14 ) * object.nodeUniform16.z ) + object.nodeUniform16.w ), 0.0, 1.0 ) ) ) );
			let nodeConst15 = clamp( ( nodeVar36.x + ( object.nodeUniform18.x * ( nodeVar36.x - nodeVar36.y ) ) ), 0.0, 1.0 );
			let nodeConst16 = ( nodeVar8.xz - object.nodeUniform15 );
			let nodeConst17 = ( clamp( ( ( ( nodeVar8.y + ( dot( nodeConst16, nodeConst16 ) / 12720000.0 ) ) - object.nodeUniform19 ) / object.nodeUniform20 ), 0.0, 1.0 ) * ( 1.0 - nodeConst15 ) );
			nodeVar5 = ( nodeVar5 + float2( lerp( ( nodeVar22 * max( max( object.nodeUniform18.y, ( ( nodeConst15 + nodeConst17 ) - ( ( nodeConst17 * object.nodeUniform18.z ) * clamp( dot( normalize( ( nodeVar8 - object.nodeUniform4 ) ), object.nodeUniform21 ), 0.0, 1.0 ) ) ) ), object.nodeUniform22 ) ), 1.0, object.nodeUniform23 ), max( object.nodeUniform24.x, ( 1.0 * 1.0 ) ) ) );

		}

		nodeVar5 = ( nodeVar5 / float2( float( object.nodeUniform1 ) ) );
		nodeVar37 = nodeVar5;

		if (( ( object.nodeUniform25 >= 0.0 ) )) {

			nodeVar38 = textureLoad( nodeUniform26, int3( nodeVar0, nodeVar1, nodeVar2 ), uint( 0u ) );
			nodeVar37 = ( ( ( nodeVar38.xy * float2( object.nodeUniform25 ) ) + nodeVar5 ) / float2( ( object.nodeUniform25 + 1.0 ) ) );
			

		} else {


			if (( ( object.nodeUniform27 < 1.0 ) )) {

				let nodeConst18 = ( ( nodeVar3.xy + float2( 0.5 ) ) / float2( 160.0, 90.0 ) );
				let nodeConst19 = ( mul(float4( ( ( nodeConst18.x * 2.0 ) - 1.0 ), ( ( ( 1.0 - nodeConst18.y ) * 2.0 ) - 1.0 ), 1.0, 1.0 ), object.nodeUniform2) );
				nodeVar39 = normalize( ( nodeConst19.xyz / float3( nodeConst19.w ) ) );
				nodeVar40 = normalize( ( mul(float4( nodeVar39, 0.0 ), object.nodeUniform3) ).xyz );
				nodeVar41 = ( mul(float4( ( object.nodeUniform4 + ( nodeVar40 * float3( ( ( object.nodeUniform5.x + ( ( object.nodeUniform5.y * ( exp2( ( ( nodeVar3.z + 0.5 ) * object.nodeUniform5.w ) ) - 1.0 ) ) / ( object.nodeUniform5.z - 1.0 ) ) ) / ( - nodeVar39.z ) ) ) ) ), 1.0 ), object.nodeUniform28) );
				let nodeConst20 = ( nodeVar41.xy / float2( nodeVar41.w ) );
				nodeVar42 = float3( ( ( nodeConst20.x * 0.5 ) + 0.5 ), ( 0.5 - ( nodeConst20.y * 0.5 ) ), ( ( log2( ( ( ( max( ( nodeVar41.w - object.nodeUniform5.x ), 0.0 ) * ( object.nodeUniform5.z - 1.0 ) ) / object.nodeUniform5.y ) + 1.0 ) ) / object.nodeUniform5.w ) / 64.0 ) );

				if (( ( ( ( ( ( ( nodeVar41.w > 0.0 ) && ( nodeVar42.x >= 0.0 ) ) && ( nodeVar42.x <= 1.0 ) ) && ( nodeVar42.y >= 0.0 ) ) && ( nodeVar42.y <= 1.0 ) ) && ( nodeVar42.z <= 1.0 ) ) )) {

					nodeVar43 = textureSampleLevel( nodeUniform26, nodeUniform26_sampler, nodeVar42, 0.0 );
					nodeVar37 = lerp( nodeVar43.xy, nodeVar5, object.nodeUniform27 );
					

				}

				

			}

			

		}

		textureStore( nodeUniform29, uint3( int3( nodeVar0, nodeVar1, nodeVar2 ) ), float4( nodeVar37, 0.0, 1.0 ) );
		

	}
}
