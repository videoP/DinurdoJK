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
    uint nodeUniform0;
    float3 nodeUniform1;
    float3 nodeUniform2;
    float2 nodeUniform3;
    float2 nodeUniform4;
    float2 nodeUniform5;
    float2 nodeUniform6;
    float3 nodeUniform7;
    float nodeUniform8;
    float3 nodeUniform11;
    float3 nodeUniform12;
    float nodeUniform13;
    float nodeUniform14;
    float nodeUniform15;
    float nodeUniform16;
    float nodeUniform17;
    float3 nodeUniform18;
    float nodeUniform19;
    float nodeUniform20;
    float3 nodeUniform21;
    float nodeUniform22;
    float3x3 nodeUniform24;
    float2 nodeUniform25;
    float3x3 nodeUniform27;
    uint nodeUniform30;
};

static uint instanceIndex = (uint)0;

[[vk::binding(1, 0)]] SamplerState nodeUniform9_sampler : register(s1, space0);

[[vk::binding(2, 0)]] Texture2D<float4> nodeUniform9 : register(t2, space0);

[[vk::binding(3, 0)]] SamplerState nodeUniform10_sampler : register(s3, space0);

[[vk::binding(4, 0)]] Texture2D<float4> nodeUniform10 : register(t4, space0);

[[vk::binding(6, 0)]] Texture2D<float4> nodeUniform23 : register(t6, space0);

[[vk::binding(8, 0)]] Texture2D<float4> nodeUniform26 : register(t8, space0);

[[vk::binding(9, 0)]] [[vk::image_format("rgba16f")]] RWTexture2D<float4> nodeUniform28 : register(u9, space0);

[[vk::binding(10, 0)]] [[vk::image_format("rgba16f")]] RWTexture2D<float4> nodeUniform29 : register(u10, space0);

[[vk::binding(0, 0)]] ConstantBuffer<objectStruct> object : register(b0, space0);

static int2 nodeVar0 = (int2)0;

static float3 nodeVar1 = (float3)0;

static float3 nodeVar2 = (float3)0;

static float nodeVar3 = (float)0;

static float nodeVar4 = (float)0;

static float4 nodeVar5 = (float4)0;

static float4 nodeVar6 = (float4)0;

static float4 nodeVar7 = (float4)0;

static float2 nodeVar8 = (float2)0;

static float2 nodeVar9 = (float2)0;

static float2 nodeVar10 = (float2)0;

static float nodeVar11 = (float)0;

static float3 nodeVar12 = (float3)0;

static float3 nodeVar13 = (float3)0;

static float nodeVar14 = (float)0;

static float nodeVar15 = (float)0;

static float4 nodeVar16 = (float4)0;

static float4 nodeVar17 = (float4)0;

static float4 nodeVar18 = (float4)0;

static float2 nodeVar19 = (float2)0;

static float2 nodeVar20 = (float2)0;

static float2 nodeVar21 = (float2)0;

static float nodeVar22 = (float)0;

static float3 nodeVar23 = (float3)0;

static float4 nodeVar24 = (float4)0;

static float4 nodeVar25 = (float4)0;

static float4 nodeVar26 = (float4)0;

static float4 nodeVar27 = (float4)0;

static float4 nodeVar28 = (float4)0;

static float4 nodeVar29 = (float4)0;

static float4 nodeVar30 = (float4)0;

static float4 nodeVar31 = (float4)0;

static float4 nodeVar32 = (float4)0;

static float4 nodeVar33 = (float4)0;

static float4 nodeVar34 = (float4)0;

static float4 nodeVar35 = (float4)0;

static float4 nodeVar36 = (float4)0;

static float4 nodeVar37 = (float4)0;

static float4 nodeVar38 = (float4)0;

static float4 nodeVar39 = (float4)0;

static float4 nodeVar40 = (float4)0;

static float4 nodeVar41 = (float4)0;

static float4 nodeVar42 = (float4)0;

static float4 nodeVar43 = (float4)0;

static float4 nodeVar44 = (float4)0;

static float4 nodeVar45 = (float4)0;

static float4 nodeVar46 = (float4)0;

static float4 nodeVar47 = (float4)0;

static float4 nodeVar48 = (float4)0;

static float4 nodeVar49 = (float4)0;

static float4 nodeVar50 = (float4)0;

static float4 nodeVar51 = (float4)0;

static float4 nodeVar52 = (float4)0;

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
[numthreads(64, 1, 1)]
void main(uint3 globalId : SV_DispatchThreadID, uint3 workgroupId : SV_GroupID, uint3 localId : SV_GroupThreadID) {
let numWorkgroups = WorkgroupCount();

	
	

	
	instanceIndex = globalId.x
		+ globalId.y * ( 64 * numWorkgroups.x )
		+ globalId.z * ( 64 * numWorkgroups.x ) * ( 1 * numWorkgroups.y );

	
	


	
	if (( instanceIndex >= object.nodeUniform30 )) { return; }

	nodeVar0 = int2( int( ( instanceIndex % object.nodeUniform0 ) ), int( ( instanceIndex / object.nodeUniform0 ) ) );
	let nodeConst0 = ( ( ( ( ( float2( nodeVar0 ) * float2( 4.0 ) ) + object.nodeUniform3 ) + float2( 0.5 ) ) + object.nodeUniform4 ) / object.nodeUniform5 );
	let nodeConst1 = ( float2( ( ( nodeConst0.x * 2.0 ) - 1.0 ), ( 1.0 - ( nodeConst0.y * 2.0 ) ) ) * object.nodeUniform6 );
	let nodeConst2 = normalize( ( ( object.nodeUniform1 + ( object.nodeUniform2 * float3( nodeConst1.x ) ) ) + ( object.nodeUniform7 * float3( nodeConst1.y ) ) ) );
	nodeVar1 = atmoMuTexel( nodeConst2.y, object.nodeUniform8, 512.0 );
	nodeVar2 = atmoBsplineTaps( nodeVar1.x );
	nodeVar3 = ( clamp( nodeVar2.x, nodeVar1.y, nodeVar1.z ) / 512.0 );
	nodeVar4 = ( clamp( nodeVar2.y, nodeVar1.y, nodeVar1.z ) / 512.0 );
	let nodeConst3 = float2( nodeVar4, 0.25 );
	nodeVar5 = textureSampleLevel( nodeUniform9, nodeUniform9_sampler, nodeConst3, 0.0 );
	let nodeConst4 = float2( nodeVar3, 0.25 );
	nodeVar6 = textureSampleLevel( nodeUniform9, nodeUniform9_sampler, nodeConst4, 0.0 );
	nodeVar7 = lerp( nodeVar5, nodeVar6, nodeVar2.z );
	let nodeConst5 = float2( nodeVar4, 0.25 );
	nodeVar8 = textureSampleLevel( nodeUniform10, nodeUniform10_sampler, nodeConst5, 0.0 ).xy;
	let nodeConst6 = float2( nodeVar3, 0.25 );
	nodeVar9 = textureSampleLevel( nodeUniform10, nodeUniform10_sampler, nodeConst6, 0.0 ).xy;
	nodeVar10 = lerp( nodeVar8, nodeVar9, nodeVar2.z );
	nodeVar11 = dot( nodeConst2, object.nodeUniform11 );
	nodeVar12 = atmoMuTexel( nodeConst2.y, object.nodeUniform8, 512.0 );
	nodeVar13 = atmoBsplineTaps( nodeVar12.x );
	nodeVar14 = ( clamp( nodeVar13.x, nodeVar12.y, nodeVar12.z ) / 512.0 );
	nodeVar15 = ( clamp( nodeVar13.y, nodeVar12.y, nodeVar12.z ) / 512.0 );
	let nodeConst7 = float2( nodeVar15, 0.75 );
	nodeVar16 = textureSampleLevel( nodeUniform9, nodeUniform9_sampler, nodeConst7, 0.0 );
	let nodeConst8 = float2( nodeVar14, 0.75 );
	nodeVar17 = textureSampleLevel( nodeUniform9, nodeUniform9_sampler, nodeConst8, 0.0 );
	nodeVar18 = lerp( nodeVar16, nodeVar17, nodeVar13.z );
	let nodeConst9 = float2( nodeVar15, 0.75 );
	nodeVar19 = textureSampleLevel( nodeUniform10, nodeUniform10_sampler, nodeConst9, 0.0 ).xy;
	let nodeConst10 = float2( nodeVar14, 0.75 );
	nodeVar20 = textureSampleLevel( nodeUniform10, nodeUniform10_sampler, nodeConst10, 0.0 ).xy;
	nodeVar21 = lerp( nodeVar19, nodeVar20, nodeVar13.z );
	nodeVar22 = dot( nodeConst2, object.nodeUniform12 );
	nodeVar23 = ( ( ( ( ( ( nodeVar7.xyz * float3( ( atmoSkyRayleighPhase( nodeVar11, object.nodeUniform13 ) * atmoPolariser( nodeVar11, object.nodeUniform14 ) ) ) ) + ( float3( nodeVar7.w, nodeVar10.x, nodeVar10.y ) * float3( atmoCornetteShanks( nodeVar11, object.nodeUniform15 ) ) ) ) * float3( atmoSkyShadow( nodeConst2, object.nodeUniform11, object.nodeUniform16, ( object.nodeUniform17 * 0.017453292519943295 ) ) ) ) * object.nodeUniform18 ) + ( ( ( ( ( nodeVar18.xyz * float3( object.nodeUniform19 ) ) * float3( ( atmoSkyRayleighPhase( nodeVar22, object.nodeUniform13 ) * atmoPolariser( nodeVar22, object.nodeUniform14 ) ) ) ) + ( ( float3( nodeVar18.w, nodeVar21.x, nodeVar21.y ) * float3( object.nodeUniform20 ) ) * float3( atmoCornetteShanks( nodeVar22, object.nodeUniform15 ) ) ) ) * float3( atmoSkyShadow( nodeConst2, object.nodeUniform12, object.nodeUniform16, ( object.nodeUniform17 * 0.017453292519943295 ) ) ) ) * object.nodeUniform21 ) ) * float3( object.nodeUniform22 ) );
	nodeVar24 = float4( 0.0, 0.0, 0.0, 0.0 );
	nodeVar25 = float4( 0.0, 0.0, 0.0, 0.0 );
	let nodeConst11 = ( object.nodeUniform25 - float2( 1.0 ) );
	let nodeConst12 = int2( clamp( ( float2( nodeVar0 ) + float2( -1.0, -1.0 ) ), float2( 0.0, 0.0 ), nodeConst11 ) );
	nodeVar26 = textureLoad( nodeUniform23, int2( ( mul(float3( float2( nodeConst12 ), 1.0 ), object.nodeUniform24) ).xy ), uint( 0u ) );
	nodeVar27 = textureLoad( nodeUniform26, int2( ( mul(float3( float2( nodeConst12 ), 1.0 ), object.nodeUniform27) ).xy ), uint( 0u ) );
	nodeVar28 = float4( ( nodeVar26.xyz + ( nodeVar27.xyz * float3( nodeVar26.w ) ) ), ( nodeVar26.w * nodeVar27.w ) );
	let nodeConst13 = float4( ( nodeVar28.xyz + ( nodeVar23 * float3( nodeVar28.w ) ) ), nodeVar28.w );
	nodeVar24 = nodeConst13;
	nodeVar25 = nodeConst13;
	let nodeConst14 = int2( clamp( ( float2( nodeVar0 ) + float2( 0.0, -1.0 ) ), float2( 0.0, 0.0 ), nodeConst11 ) );
	nodeVar29 = textureLoad( nodeUniform23, int2( ( mul(float3( float2( nodeConst14 ), 1.0 ), object.nodeUniform24) ).xy ), uint( 0u ) );
	nodeVar30 = textureLoad( nodeUniform26, int2( ( mul(float3( float2( nodeConst14 ), 1.0 ), object.nodeUniform27) ).xy ), uint( 0u ) );
	nodeVar31 = float4( ( nodeVar29.xyz + ( nodeVar30.xyz * float3( nodeVar29.w ) ) ), ( nodeVar29.w * nodeVar30.w ) );
	let nodeConst15 = float4( ( nodeVar31.xyz + ( nodeVar23 * float3( nodeVar31.w ) ) ), nodeVar31.w );
	nodeVar24 = min( nodeVar24, nodeConst15 );
	nodeVar25 = max( nodeVar25, nodeConst15 );
	let nodeConst16 = int2( clamp( ( float2( nodeVar0 ) + float2( 1.0, -1.0 ) ), float2( 0.0, 0.0 ), nodeConst11 ) );
	nodeVar32 = textureLoad( nodeUniform23, int2( ( mul(float3( float2( nodeConst16 ), 1.0 ), object.nodeUniform24) ).xy ), uint( 0u ) );
	nodeVar33 = textureLoad( nodeUniform26, int2( ( mul(float3( float2( nodeConst16 ), 1.0 ), object.nodeUniform27) ).xy ), uint( 0u ) );
	nodeVar34 = float4( ( nodeVar32.xyz + ( nodeVar33.xyz * float3( nodeVar32.w ) ) ), ( nodeVar32.w * nodeVar33.w ) );
	let nodeConst17 = float4( ( nodeVar34.xyz + ( nodeVar23 * float3( nodeVar34.w ) ) ), nodeVar34.w );
	nodeVar24 = min( nodeVar24, nodeConst17 );
	nodeVar25 = max( nodeVar25, nodeConst17 );
	let nodeConst18 = int2( clamp( ( float2( nodeVar0 ) + float2( -1.0, 0.0 ) ), float2( 0.0, 0.0 ), nodeConst11 ) );
	nodeVar35 = textureLoad( nodeUniform23, int2( ( mul(float3( float2( nodeConst18 ), 1.0 ), object.nodeUniform24) ).xy ), uint( 0u ) );
	nodeVar36 = textureLoad( nodeUniform26, int2( ( mul(float3( float2( nodeConst18 ), 1.0 ), object.nodeUniform27) ).xy ), uint( 0u ) );
	nodeVar37 = float4( ( nodeVar35.xyz + ( nodeVar36.xyz * float3( nodeVar35.w ) ) ), ( nodeVar35.w * nodeVar36.w ) );
	let nodeConst19 = float4( ( nodeVar37.xyz + ( nodeVar23 * float3( nodeVar37.w ) ) ), nodeVar37.w );
	nodeVar24 = min( nodeVar24, nodeConst19 );
	nodeVar25 = max( nodeVar25, nodeConst19 );
	let nodeConst20 = int2( clamp( ( float2( nodeVar0 ) + float2( 0.0, 0.0 ) ), float2( 0.0, 0.0 ), nodeConst11 ) );
	nodeVar38 = textureLoad( nodeUniform23, int2( ( mul(float3( float2( nodeConst20 ), 1.0 ), object.nodeUniform24) ).xy ), uint( 0u ) );
	nodeVar39 = textureLoad( nodeUniform26, int2( ( mul(float3( float2( nodeConst20 ), 1.0 ), object.nodeUniform27) ).xy ), uint( 0u ) );
	nodeVar40 = float4( ( nodeVar38.xyz + ( nodeVar39.xyz * float3( nodeVar38.w ) ) ), ( nodeVar38.w * nodeVar39.w ) );
	let nodeConst21 = float4( ( nodeVar40.xyz + ( nodeVar23 * float3( nodeVar40.w ) ) ), nodeVar40.w );
	nodeVar24 = min( nodeVar24, nodeConst21 );
	nodeVar25 = max( nodeVar25, nodeConst21 );
	let nodeConst22 = int2( clamp( ( float2( nodeVar0 ) + float2( 1.0, 0.0 ) ), float2( 0.0, 0.0 ), nodeConst11 ) );
	nodeVar41 = textureLoad( nodeUniform23, int2( ( mul(float3( float2( nodeConst22 ), 1.0 ), object.nodeUniform24) ).xy ), uint( 0u ) );
	nodeVar42 = textureLoad( nodeUniform26, int2( ( mul(float3( float2( nodeConst22 ), 1.0 ), object.nodeUniform27) ).xy ), uint( 0u ) );
	nodeVar43 = float4( ( nodeVar41.xyz + ( nodeVar42.xyz * float3( nodeVar41.w ) ) ), ( nodeVar41.w * nodeVar42.w ) );
	let nodeConst23 = float4( ( nodeVar43.xyz + ( nodeVar23 * float3( nodeVar43.w ) ) ), nodeVar43.w );
	nodeVar24 = min( nodeVar24, nodeConst23 );
	nodeVar25 = max( nodeVar25, nodeConst23 );
	let nodeConst24 = int2( clamp( ( float2( nodeVar0 ) + float2( -1.0, 1.0 ) ), float2( 0.0, 0.0 ), nodeConst11 ) );
	nodeVar44 = textureLoad( nodeUniform23, int2( ( mul(float3( float2( nodeConst24 ), 1.0 ), object.nodeUniform24) ).xy ), uint( 0u ) );
	nodeVar45 = textureLoad( nodeUniform26, int2( ( mul(float3( float2( nodeConst24 ), 1.0 ), object.nodeUniform27) ).xy ), uint( 0u ) );
	nodeVar46 = float4( ( nodeVar44.xyz + ( nodeVar45.xyz * float3( nodeVar44.w ) ) ), ( nodeVar44.w * nodeVar45.w ) );
	let nodeConst25 = float4( ( nodeVar46.xyz + ( nodeVar23 * float3( nodeVar46.w ) ) ), nodeVar46.w );
	nodeVar24 = min( nodeVar24, nodeConst25 );
	nodeVar25 = max( nodeVar25, nodeConst25 );
	let nodeConst26 = int2( clamp( ( float2( nodeVar0 ) + float2( 0.0, 1.0 ) ), float2( 0.0, 0.0 ), nodeConst11 ) );
	nodeVar47 = textureLoad( nodeUniform23, int2( ( mul(float3( float2( nodeConst26 ), 1.0 ), object.nodeUniform24) ).xy ), uint( 0u ) );
	nodeVar48 = textureLoad( nodeUniform26, int2( ( mul(float3( float2( nodeConst26 ), 1.0 ), object.nodeUniform27) ).xy ), uint( 0u ) );
	nodeVar49 = float4( ( nodeVar47.xyz + ( nodeVar48.xyz * float3( nodeVar47.w ) ) ), ( nodeVar47.w * nodeVar48.w ) );
	let nodeConst27 = float4( ( nodeVar49.xyz + ( nodeVar23 * float3( nodeVar49.w ) ) ), nodeVar49.w );
	nodeVar24 = min( nodeVar24, nodeConst27 );
	nodeVar25 = max( nodeVar25, nodeConst27 );
	let nodeConst28 = int2( clamp( ( float2( nodeVar0 ) + float2( 1.0, 1.0 ) ), float2( 0.0, 0.0 ), nodeConst11 ) );
	nodeVar50 = textureLoad( nodeUniform23, int2( ( mul(float3( float2( nodeConst28 ), 1.0 ), object.nodeUniform24) ).xy ), uint( 0u ) );
	nodeVar51 = textureLoad( nodeUniform26, int2( ( mul(float3( float2( nodeConst28 ), 1.0 ), object.nodeUniform27) ).xy ), uint( 0u ) );
	nodeVar52 = float4( ( nodeVar50.xyz + ( nodeVar51.xyz * float3( nodeVar50.w ) ) ), ( nodeVar50.w * nodeVar51.w ) );
	let nodeConst29 = float4( ( nodeVar52.xyz + ( nodeVar23 * float3( nodeVar52.w ) ) ), nodeVar52.w );
	nodeVar24 = min( nodeVar24, nodeConst29 );
	nodeVar25 = max( nodeVar25, nodeConst29 );
	textureStore( nodeUniform28, uint2( nodeVar0 ), float4( min( nodeVar24.xyz, float3( 65504.0, 65504.0, 65504.0 ) ), nodeVar24.w ) );
	textureStore( nodeUniform29, uint2( nodeVar0 ), float4( min( nodeVar25.xyz, float3( 65504.0, 65504.0, 65504.0 ) ), nodeVar25.w ) );
}
