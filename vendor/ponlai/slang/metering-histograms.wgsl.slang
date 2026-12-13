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


struct objectStruct {
    float2 nodeUniform0;
    float3x3 nodeUniform2;
    float4x4 nodeUniform3;
    float4x4 nodeUniform4;
    float nodeUniform5;
    float3 nodeUniform8;
    float3 nodeUniform9;
    float nodeUniform10;
    float nodeUniform11;
    float nodeUniform12;
    float nodeUniform13;
    float nodeUniform14;
    float3 nodeUniform15;
    float nodeUniform16;
    float nodeUniform17;
    float nodeUniform18;
    float3 nodeUniform19;
    float nodeUniform20;
    float nodeUniform21;
    float3x3 nodeUniform23;
    float3x3 nodeUniform25;
};

static uint instanceIndex = (uint)0;

groupshared uint WorkgroupArray_2501[256];

[[vk::binding(2, 0)]] Texture2D<float4> nodeUniform1 : register(t2, space0);

[[vk::binding(3, 0)]] SamplerState nodeUniform6_sampler : register(s3, space0);

[[vk::binding(4, 0)]] Texture2D<float4> nodeUniform6 : register(t4, space0);

[[vk::binding(5, 0)]] SamplerState nodeUniform7_sampler : register(s5, space0);

[[vk::binding(6, 0)]] Texture2D<float4> nodeUniform7 : register(t6, space0);

[[vk::binding(8, 0)]] Texture2D<float4> nodeUniform22 : register(t8, space0);

[[vk::binding(10, 0)]] Texture2D<float4> nodeUniform24 : register(t10, space0);

[[vk::binding(11, 0)]] RWStructuredBuffer<uint> nodeUniform26 : register(u11, space0);

uint djk_length_nodeUniform26() { uint n, stride; nodeUniform26.GetDimensions(n,stride); return n; }

[[vk::binding(0, 0)]] ConstantBuffer<objectStruct> object : register(b0, space0);

float3 atmoMuTexel(float mu, float r, float n);

float3 atmoBsplineTaps(float c);

float atmoSkyRayleighPhase(float nu, float k);

float atmoPolariser(float nu, float p);

float atmoCornetteShanks(float nu, float g);

float atmoSkyShadow(float3 dir, float3 light, float depth, float softness);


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


[shader("compute")]
[numthreads(16, 16, 1)]
void main(uint3 globalId : SV_DispatchThreadID, uint3 workgroupId : SV_GroupID, uint3 localId : SV_GroupThreadID) {
let numWorkgroups = WorkgroupCount();

	
	
	int2 nodeVar0 = (int2)0;
	float4 nodeVar1 = (float4)0;
	float nodeVar2 = (float)0;
	float4 nodeVar3 = (float4)0;
	float3 nodeVar4 = (float3)0;
	float3 nodeVar5 = (float3)0;
	float3 nodeVar6 = (float3)0;
	float nodeVar7 = (float)0;
	float nodeVar8 = (float)0;
	float4 nodeVar9 = (float4)0;
	float4 nodeVar10 = (float4)0;
	float4 nodeVar11 = (float4)0;
	float2 nodeVar12 = (float2)0;
	float2 nodeVar13 = (float2)0;
	float2 nodeVar14 = (float2)0;
	float nodeVar15 = (float)0;
	float3 nodeVar16 = (float3)0;
	float3 nodeVar17 = (float3)0;
	float nodeVar18 = (float)0;
	float nodeVar19 = (float)0;
	float4 nodeVar20 = (float4)0;
	float4 nodeVar21 = (float4)0;
	float4 nodeVar22 = (float4)0;
	float2 nodeVar23 = (float2)0;
	float2 nodeVar24 = (float2)0;
	float2 nodeVar25 = (float2)0;
	float nodeVar26 = (float)0;
	float nodeVar27 = (float)0;
	float nodeVar28 = (float)0;
	float nodeVar29 = (float)0;
	float nodeVar30 = (float)0;
	float nodeVar31 = (float)0;
	float nodeVar32 = (float)0;
	float4 nodeVar33 = (float4)0;
	float nodeVar34 = (float)0;
	float nodeVar35 = (float)0;
	float nodeVar36 = (float)0;
	uint nodeVar37 = (uint)0;
	uint nodeVar38 = (uint)0;
	float nodeVar39 = (float)0;
	float nodeVar40 = (float)0;
	uint nodeVar41 = (uint)0;
	uint nodeVar42 = (uint)0;
	uint nodeVar43 = (uint)0;
	uint nodeVar44 = (uint)0;


	
	instanceIndex = globalId.x
		+ globalId.y * ( 16 * numWorkgroups.x )
		+ globalId.z * ( 16 * numWorkgroups.x ) * ( 16 * numWorkgroups.y );

	
	


	
	let nodeConst0 = ( ( float2( ( ( workgroupId.xy * uint2( uint( 16.0 ) ) ) + localId.xy ) ) + float2( 0.5 ) ) / float2( 512.0, 256.0 ) );
	nodeVar0 = int2( clamp( floor( ( nodeConst0 * object.nodeUniform0 ) ), float2( 0.0, 0.0 ), ( object.nodeUniform0 - float2( 1.0 ) ) ) );
	nodeVar1 = textureLoad( nodeUniform1, int2( ( mul(float3( float2( nodeVar0 ), 1.0 ), object.nodeUniform2) ).xy ), uint( 0u ) );
	nodeVar2 = dot( nodeVar1.xyz, float3( 0.2126, 0.7152, 0.0722 ) );
	nodeVar3 = ( mul(float4( ( ( nodeConst0.x * 2.0 ) - 1.0 ), ( 1.0 - ( nodeConst0.y * 2.0 ) ), 0.5, 1.0 ), object.nodeUniform3) );
	nodeVar4 = normalize( ( mul(float4( ( nodeVar3.xyz / float3( nodeVar3.w ) ), 0.0 ), object.nodeUniform4) ).xyz );
	let nodeConst1 = float3( nodeVar4.x, max( nodeVar4.y, 0.0 ), nodeVar4.z );
	nodeVar5 = atmoMuTexel( nodeConst1.y, object.nodeUniform5, 512.0 );
	nodeVar6 = atmoBsplineTaps( nodeVar5.x );
	nodeVar7 = ( clamp( nodeVar6.x, nodeVar5.y, nodeVar5.z ) / 512.0 );
	nodeVar8 = ( clamp( nodeVar6.y, nodeVar5.y, nodeVar5.z ) / 512.0 );
	let nodeConst2 = float2( nodeVar8, 0.25 );
	nodeVar9 = textureSampleLevel( nodeUniform6, nodeUniform6_sampler, nodeConst2, 0.0 );
	let nodeConst3 = float2( nodeVar7, 0.25 );
	nodeVar10 = textureSampleLevel( nodeUniform6, nodeUniform6_sampler, nodeConst3, 0.0 );
	nodeVar11 = lerp( nodeVar9, nodeVar10, nodeVar6.z );
	let nodeConst4 = float2( nodeVar8, 0.25 );
	nodeVar12 = textureSampleLevel( nodeUniform7, nodeUniform7_sampler, nodeConst4, 0.0 ).xy;
	let nodeConst5 = float2( nodeVar7, 0.25 );
	nodeVar13 = textureSampleLevel( nodeUniform7, nodeUniform7_sampler, nodeConst5, 0.0 ).xy;
	nodeVar14 = lerp( nodeVar12, nodeVar13, nodeVar6.z );
	nodeVar15 = dot( nodeConst1, object.nodeUniform8 );
	nodeVar16 = atmoMuTexel( nodeConst1.y, object.nodeUniform5, 512.0 );
	nodeVar17 = atmoBsplineTaps( nodeVar16.x );
	nodeVar18 = ( clamp( nodeVar17.x, nodeVar16.y, nodeVar16.z ) / 512.0 );
	nodeVar19 = ( clamp( nodeVar17.y, nodeVar16.y, nodeVar16.z ) / 512.0 );
	let nodeConst6 = float2( nodeVar19, 0.75 );
	nodeVar20 = textureSampleLevel( nodeUniform6, nodeUniform6_sampler, nodeConst6, 0.0 );
	let nodeConst7 = float2( nodeVar18, 0.75 );
	nodeVar21 = textureSampleLevel( nodeUniform6, nodeUniform6_sampler, nodeConst7, 0.0 );
	nodeVar22 = lerp( nodeVar20, nodeVar21, nodeVar17.z );
	let nodeConst8 = float2( nodeVar19, 0.75 );
	nodeVar23 = textureSampleLevel( nodeUniform7, nodeUniform7_sampler, nodeConst8, 0.0 ).xy;
	let nodeConst9 = float2( nodeVar18, 0.75 );
	nodeVar24 = textureSampleLevel( nodeUniform7, nodeUniform7_sampler, nodeConst9, 0.0 ).xy;
	nodeVar25 = lerp( nodeVar23, nodeVar24, nodeVar17.z );
	nodeVar26 = dot( nodeConst1, object.nodeUniform9 );
	nodeVar27 = dot( ( ( ( ( ( nodeVar11.xyz * float3( ( atmoSkyRayleighPhase( nodeVar15, object.nodeUniform10 ) * atmoPolariser( nodeVar15, object.nodeUniform11 ) ) ) ) + ( float3( nodeVar11.w, nodeVar14.x, nodeVar14.y ) * float3( atmoCornetteShanks( nodeVar15, object.nodeUniform12 ) ) ) ) * float3( atmoSkyShadow( nodeConst1, object.nodeUniform8, object.nodeUniform13, ( object.nodeUniform14 * 0.017453292519943295 ) ) ) ) * object.nodeUniform15 ) * float3( object.nodeUniform16 ) ), float3( 0.2126, 0.7152, 0.0722 ) );
	nodeVar28 = dot( ( ( ( ( ( ( nodeVar22.xyz * float3( object.nodeUniform17 ) ) * float3( ( atmoSkyRayleighPhase( nodeVar26, object.nodeUniform10 ) * atmoPolariser( nodeVar26, object.nodeUniform11 ) ) ) ) + ( ( float3( nodeVar22.w, nodeVar25.x, nodeVar25.y ) * float3( object.nodeUniform18 ) ) * float3( atmoCornetteShanks( nodeVar26, object.nodeUniform12 ) ) ) ) * float3( atmoSkyShadow( nodeConst1, object.nodeUniform9, object.nodeUniform13, ( object.nodeUniform14 * 0.017453292519943295 ) ) ) ) * object.nodeUniform19 ) * float3( object.nodeUniform20 ) ), float3( 0.2126, 0.7152, 0.0722 ) );
	nodeVar29 = ( ( nodeVar27 + ( nodeVar28 * object.nodeUniform21 ) ) / max( ( nodeVar27 + nodeVar28 ), 1e-30 ) );
	nodeVar31 = textureLoad( nodeUniform22, int2( ( mul(float3( float2( nodeVar0 ), 1.0 ), object.nodeUniform23) ).xy ), uint( 0u ) ).x;

	if (( ( ( nodeVar31 < -90000.0 ) && ( object.nodeUniform21 < 1.0 ) ) )) {

		nodeVar30 = ( nodeVar2 / max( nodeVar29, 0.000001 ) );

	} else {

		nodeVar30 = nodeVar2;

	}

	nodeVar32 = nodeVar30;
	nodeVar33 = textureLoad( nodeUniform24, int2( ( mul(float3( float2( nodeVar0 ), 1.0 ), object.nodeUniform25) ).xy ), uint( 0u ) );
	nodeVar34 = nodeVar33.x;

	if (( ( nodeVar34 > 0.0 ) )) {

		nodeVar35 = clamp( ( ( ( log2( nodeVar34 ) - -16.0 ) * 4.0 ) - 0.5 ), 0.0, 127.0 );
		nodeVar36 = clamp( floor( nodeVar35 ), 0.0, 126.0 );
		nodeVar37 = uint( round( ( ( nodeVar35 - nodeVar36 ) * 256.0 ) ) );
		nodeVar38 = ( uint( int( nodeVar36 ) ) + 0u );
		uint nodeConst10 = (uint)0; InterlockedAdd(WorkgroupArray_2501[ nodeVar38 ], ( 256u - nodeVar37 ), nodeConst10);
		uint nodeConst11 = (uint)0; InterlockedAdd(WorkgroupArray_2501[ ( nodeVar38 + 1u ) ], nodeVar37, nodeConst11);
		

	}


	if (( ( nodeVar32 > 0.0 ) )) {

		nodeVar39 = clamp( ( ( ( log2( nodeVar32 ) - -16.0 ) * 4.0 ) - 0.5 ), 0.0, 127.0 );
		nodeVar40 = clamp( floor( nodeVar39 ), 0.0, 126.0 );
		nodeVar41 = uint( round( ( ( nodeVar39 - nodeVar40 ) * 256.0 ) ) );
		nodeVar42 = ( uint( int( nodeVar40 ) ) + 128u );
		uint nodeConst12 = (uint)0; InterlockedAdd(WorkgroupArray_2501[ nodeVar42 ], ( 256u - nodeVar41 ), nodeConst12);
		uint nodeConst13 = (uint)0; InterlockedAdd(WorkgroupArray_2501[ ( nodeVar42 + 1u ) ], nodeVar41, nodeConst13);
		

	}

	GroupMemoryBarrierWithGroupSync();
	nodeVar43 = ( ( localId.y * 16u ) + localId.x );
	let nodeConst14 = WorkgroupArray_2501[ nodeVar43 ];
	nodeVar44 = nodeConst14;

	if (( ( nodeVar44 > 0u ) )) {

		uint nodeConst15 = (uint)0; InterlockedAdd(nodeUniform26[ nodeVar43 ], nodeVar44, nodeConst15);
		

	}
}
