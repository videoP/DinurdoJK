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
    float2 nodeUniform1;
    float3 nodeUniform2;
    float3 nodeUniform3;
    float2 nodeUniform4;
    float3 nodeUniform5;
    float3x3 nodeUniform7;
    float nodeUniform8;
    float nodeUniform9;
    float nodeUniform10;
    float3 nodeUniform11;
    float3 nodeUniform12;
    float3 nodeUniform13;
    float2 nodeUniform14;
    float3 nodeUniform15;
    float nodeUniform16;
    float2 nodeUniform17;
    float2 nodeUniform18;
    float nodeUniform23;
    float nodeUniform24;
    float3 nodeUniform27;
    float3 nodeUniform28;
    float nodeUniform29;
    float nodeUniform30;
    float nodeUniform31;
    float nodeUniform32;
    float nodeUniform33;
    float3 nodeUniform34;
    float nodeUniform35;
    float nodeUniform36;
    float3 nodeUniform37;
    float nodeUniform38;
    float3x3 nodeUniform40;
    float3x3 nodeUniform42;
    float nodeUniform43;
    float nodeUniform44;
    float3x3 nodeUniform46;
    float3x3 nodeUniform47;
    float nodeUniform48;
    float3x3 nodeUniform49;
    uint nodeUniform52;
};

static uint instanceIndex = (uint)0;

[[vk::binding(2, 0)]] Texture2D<float4> nodeUniform6 : register(t2, space0);

[[vk::binding(3, 0)]] SamplerState nodeUniform19_sampler : register(s3, space0);

[[vk::binding(4, 0)]] Texture2D<float4> nodeUniform19 : register(t4, space0);

[[vk::binding(5, 0)]] SamplerState nodeUniform20_sampler : register(s5, space0);

[[vk::binding(6, 0)]] Texture2D<float4> nodeUniform20 : register(t6, space0);

[[vk::binding(7, 0)]] SamplerState nodeUniform21_sampler : register(s7, space0);

[[vk::binding(8, 0)]] Texture2D<float4> nodeUniform21 : register(t8, space0);

[[vk::binding(9, 0)]] SamplerState nodeUniform22_sampler : register(s9, space0);

[[vk::binding(10, 0)]] Texture2D<float4> nodeUniform22 : register(t10, space0);

[[vk::binding(11, 0)]] SamplerState nodeUniform25_sampler : register(s11, space0);

[[vk::binding(12, 0)]] Texture2D<float4> nodeUniform25 : register(t12, space0);

[[vk::binding(13, 0)]] SamplerState nodeUniform26_sampler : register(s13, space0);

[[vk::binding(14, 0)]] Texture2D<float4> nodeUniform26 : register(t14, space0);

[[vk::binding(16, 0)]] Texture2D<float4> nodeUniform39 : register(t16, space0);

[[vk::binding(18, 0)]] Texture2D<float4> nodeUniform41 : register(t18, space0);

[[vk::binding(19, 0)]] SamplerState nodeUniform45_sampler : register(s19, space0);

[[vk::binding(20, 0)]] Texture2D<float4> nodeUniform45 : register(t20, space0);

[[vk::binding(21, 0)]] [[vk::image_format("rgba16f")]] RWTexture2D<float4> nodeUniform50 : register(u21, space0);

[[vk::binding(22, 0)]] [[vk::image_format("rgba16f")]] RWTexture2D<float4> nodeUniform51 : register(u22, space0);

[[vk::binding(0, 0)]] ConstantBuffer<objectStruct> object : register(b0, space0);

static int2 nodeVar0 = (int2)0;

static float2 nodeVar1 = (float2)0;

static float3 nodeVar2 = (float3)0;

static float4 nodeVar3 = (float4)0;

static float3 nodeVar4 = (float3)0;

static int2 nodeVar5 = (int2)0;

static float4 nodeVar6 = (float4)0;

static float4 nodeVar7 = (float4)0;

static float nodeVar8 = (float)0;

static float3 nodeVar9 = (float3)0;

static float2 nodeVar10 = (float2)0;

static float3 nodeVar11 = (float3)0;

static bool nodeVar12 = (bool)0;

static float2 nodeVar13 = (float2)0;

static float4 nodeVar14 = (float4)0;

static float4 nodeVar15 = (float4)0;

static float4 nodeVar16 = (float4)0;

static float4 nodeVar17 = (float4)0;

static float4 nodeVar18 = (float4)0;

static float4 nodeVar19 = (float4)0;

static float3 nodeVar20 = (float3)0;

static float2 nodeVar21 = (float2)0;

static float2 nodeVar22 = (float2)0;

static float2 nodeVar23 = (float2)0;

static float2 nodeVar24 = (float2)0;

static float2 nodeVar25 = (float2)0;

static float4 nodeVar26 = (float4)0;

static float4 nodeVar27 = (float4)0;

static float4 nodeVar28 = (float4)0;

static float4 nodeVar29 = (float4)0;

static float4 nodeVar30 = (float4)0;

static float4 nodeVar31 = (float4)0;

static float4 nodeVar32 = (float4)0;

static float3 nodeVar33 = (float3)0;

static float3 nodeVar34 = (float3)0;

static float nodeVar35 = (float)0;

static float nodeVar36 = (float)0;

static float4 nodeVar37 = (float4)0;

static float4 nodeVar38 = (float4)0;

static float4 nodeVar39 = (float4)0;

static float2 nodeVar40 = (float2)0;

static float2 nodeVar41 = (float2)0;

static float2 nodeVar42 = (float2)0;

static float nodeVar43 = (float)0;

static float3 nodeVar44 = (float3)0;

static float3 nodeVar45 = (float3)0;

static float nodeVar46 = (float)0;

static float nodeVar47 = (float)0;

static float4 nodeVar48 = (float4)0;

static float4 nodeVar49 = (float4)0;

static float4 nodeVar50 = (float4)0;

static float2 nodeVar51 = (float2)0;

static float2 nodeVar52 = (float2)0;

static float2 nodeVar53 = (float2)0;

static float nodeVar54 = (float)0;

static float3 nodeVar55 = (float3)0;

static float4 nodeVar56 = (float4)0;

static float4 nodeVar57 = (float4)0;

static float4 nodeVar58 = (float4)0;

static float4 nodeVar59 = (float4)0;

static float4 nodeVar60 = (float4)0;

static float4 nodeVar61 = (float4)0;

static float4 nodeVar62 = (float4)0;

static float4 nodeVar63 = (float4)0;

static float4 nodeVar64 = (float4)0;

static float4 nodeVar65 = (float4)0;

static float3 nodeVar66 = (float3)0;

static float4 nodeVar67 = (float4)0;

float cloudLayerDistance(float h, float mu, float a);

float3 atmoMuTexel(float mu, float r, float n);

float3 atmoBsplineTaps(float c);

float atmoSkyRayleighPhase(float nu, float k);

float atmoPolariser(float nu, float p);

float atmoCornetteShanks(float nu, float g);

float atmoSkyShadow(float3 dir, float3 light, float depth, float softness);

float tsl_mod_float(float x, float y);


float cloudLayerDistance(float h, float mu, float a) {
float nodeVar0 = (float)0;
	float nodeVar1 = (float)0;
	float nodeVar2 = (float)0;
	float nodeVar3 = (float)0;
	float nodeVar4 = (float)0;

	nodeVar0 = ( h + 6360000.0 );
	nodeVar1 = ( nodeVar0 * mu );
	nodeVar2 = ( ( a - h ) * ( ( h + a ) + 12720000.0 ) );
	nodeVar3 = sqrt( max( ( ( nodeVar1 * nodeVar1 ) + nodeVar2 ), 0.0 ) );

	if (( ( nodeVar1 > 0.0 ) )) {

		nodeVar4 = ( nodeVar2 / ( nodeVar3 + nodeVar1 ) );

	} else {

		nodeVar4 = ( nodeVar3 - nodeVar1 );

	}


	return nodeVar4;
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


float tsl_mod_float(float x, float y) {
return x - y * floor( x / y );
}


[shader("compute")]
[numthreads(64, 1, 1)]
void main(uint3 globalId : SV_DispatchThreadID, uint3 workgroupId : SV_GroupID, uint3 localId : SV_GroupThreadID) {
let numWorkgroups = WorkgroupCount();

	
	

	
	instanceIndex = globalId.x
		+ globalId.y * ( 64 * numWorkgroups.x )
		+ globalId.z * ( 64 * numWorkgroups.x ) * ( 1 * numWorkgroups.y );

	
	


	
	if (( instanceIndex >= object.nodeUniform52 )) { return; }

	nodeVar0 = int2( int( ( instanceIndex % object.nodeUniform0 ) ), int( ( instanceIndex / object.nodeUniform0 ) ) );
	nodeVar1 = ( ( float2( nodeVar0 ) + float2( 0.5 ) ) / object.nodeUniform1 );
	let nodeConst0 = ( float2( ( ( nodeVar1.x * 2.0 ) - 1.0 ), ( 1.0 - ( nodeVar1.y * 2.0 ) ) ) * object.nodeUniform4 );
	nodeVar2 = normalize( ( ( object.nodeUniform2 + ( object.nodeUniform3 * float3( nodeConst0.x ) ) ) + ( object.nodeUniform5 * float3( nodeConst0.y ) ) ) );
	nodeVar3 = float4( 0.0, 0.0, 0.0, 1.0 );
	nodeVar4 = float3( 0.0, 0.0, 0.0 );

	if (( ( nodeVar2.y > -0.035 ) )) {

		nodeVar5 = ( nodeVar0 / int2( int( 4.0 ) ) );
		nodeVar6 = textureLoad( nodeUniform6, int2( ( mul(float3( float2( nodeVar5 ), 1.0 ), object.nodeUniform7) ).xy ), uint( 0u ) );
		nodeVar7 = nodeVar6;

		if (( ( object.nodeUniform9 > 0.01 ) )) {

			nodeVar8 = object.nodeUniform10;

		} else {

			nodeVar8 = 10000.0;

		}

		nodeVar9 = normalize( ( ( nodeVar2 * float3( cloudLayerDistance( object.nodeUniform8, nodeVar2.y, nodeVar8 ) ) ) + object.nodeUniform11 ) );
		let nodeConst1 = ( float2( dot( nodeVar9, object.nodeUniform12 ), dot( nodeVar9, object.nodeUniform13 ) ) / ( object.nodeUniform14 * float2( max( dot( nodeVar9, object.nodeUniform15 ), 0.0001 ) ) ) );
		let nodeConst2 = normalize( ( ( nodeVar2 * float3( nodeVar7.x ) ) + object.nodeUniform11 ) );
		let nodeConst3 = ( float2( dot( nodeConst2, object.nodeUniform12 ), dot( nodeConst2, object.nodeUniform13 ) ) / ( object.nodeUniform14 * float2( max( dot( nodeConst2, object.nodeUniform15 ), 0.0001 ) ) ) );
		nodeVar10 = lerp( float2( ( ( nodeConst1.x * 0.5 ) + 0.5 ), ( 0.5 - ( nodeConst1.y * 0.5 ) ) ), float2( ( ( nodeConst3.x * 0.5 ) + 0.5 ), ( 0.5 - ( nodeConst3.y * 0.5 ) ) ), smoothstep( 0.1, 0.5, nodeVar7.y ) );

		if (( ( nodeVar7.y > 0.3 ) )) {

			nodeVar11 = nodeConst2;

		} else {

			nodeVar11 = nodeVar9;

		}

		nodeVar12 = ( ( ( ( ( ( ( object.nodeUniform16 > 0.5 ) && ( dot( nodeVar11, object.nodeUniform15 ) > 0.01 ) ) && ( nodeVar10.x > 0.0 ) ) && ( nodeVar10.x < 1.0 ) ) && ( nodeVar10.y > 0.0 ) ) && ( nodeVar10.y < 1.0 ) ) && ( nodeVar11.y > -0.05 ) );
		nodeVar13 = ( ( ( ( float2( nodeVar0 ) - object.nodeUniform17 ) / float2( 4.0 ) ) + float2( 0.5 ) ) / object.nodeUniform18 );
		nodeVar14 = textureSampleLevel( nodeUniform19, nodeUniform19_sampler, nodeVar13, 0.0 );
		nodeVar15 = nodeVar14;
		nodeVar16 = textureSampleLevel( nodeUniform20, nodeUniform20_sampler, nodeVar13, 0.0 );
		nodeVar17 = nodeVar16;
		nodeVar18 = float4( ( nodeVar15.xyz + ( nodeVar17.xyz * float3( nodeVar15.w ) ) ), ( nodeVar15.w * nodeVar17.w ) );
		nodeVar19 = textureSampleLevel( nodeUniform21, nodeUniform21_sampler, nodeVar13, 0.0 );
		nodeVar20 = float3( nodeVar19.z, nodeVar19.y, clamp( ( nodeVar15.w * ( 1.0 - nodeVar17.w ) ), 0.0, 1.0 ) );

		if (( nodeVar12 )) {

			let nodeConst4 = ( nodeVar10 * object.nodeUniform1 );
			nodeVar21 = ( floor( ( nodeConst4 - float2( 0.5 ) ) ) + float2( 0.5 ) );
			nodeVar22 = ( nodeConst4 - nodeVar21 );
			nodeVar23 = ( nodeVar22 * ( ( nodeVar22 * ( ( nodeVar22 * float2( -1.5 ) ) + float2( 2.0 ) ) ) + float2( 0.5 ) ) );
			nodeVar24 = ( ( ( ( nodeVar22 * nodeVar22 ) * ( ( nodeVar22 * float2( 1.5 ) ) - float2( 2.5 ) ) ) + float2( 1.0 ) ) + nodeVar23 );
			nodeVar25 = ( ( nodeVar21 + ( nodeVar23 / nodeVar24 ) ) / object.nodeUniform1 );
			let nodeConst5 = ( ( nodeVar21 - float2( 1.0 ) ) / object.nodeUniform1 );
			nodeVar26 = textureSampleLevel( nodeUniform22, nodeUniform22_sampler, float2( nodeVar25.x, nodeConst5.y ), 0.0 );
			let nodeConst6 = ( nodeVar22 * ( ( nodeVar22 * ( ( nodeVar22 * float2( -0.5 ) ) + float2( 1.0 ) ) ) - float2( 0.5 ) ) );
			let nodeConst7 = ( nodeVar24.x * nodeConst6.y );
			nodeVar27 = textureSampleLevel( nodeUniform22, nodeUniform22_sampler, float2( nodeConst5.x, nodeVar25.y ), 0.0 );
			let nodeConst8 = ( nodeConst6.x * nodeVar24.y );
			nodeVar28 = textureSampleLevel( nodeUniform22, nodeUniform22_sampler, nodeVar25, 0.0 );
			let nodeConst9 = ( nodeVar24.x * nodeVar24.y );
			let nodeConst10 = ( ( nodeVar21 + float2( 2.0 ) ) / object.nodeUniform1 );
			nodeVar29 = textureSampleLevel( nodeUniform22, nodeUniform22_sampler, float2( nodeConst10.x, nodeVar25.y ), 0.0 );
			let nodeConst11 = ( ( nodeVar22 * nodeVar22 ) * ( ( nodeVar22 * float2( 0.5 ) ) - float2( 0.5 ) ) );
			let nodeConst12 = ( nodeConst11.x * nodeVar24.y );
			nodeVar30 = textureSampleLevel( nodeUniform22, nodeUniform22_sampler, float2( nodeVar25.x, nodeConst10.y ), 0.0 );
			let nodeConst13 = ( nodeVar24.x * nodeConst11.y );
			nodeVar31 = max( ( ( ( ( ( ( nodeVar26 * float4( nodeConst7 ) ) + ( nodeVar27 * float4( nodeConst8 ) ) ) + ( nodeVar28 * float4( nodeConst9 ) ) ) + ( nodeVar29 * float4( nodeConst12 ) ) ) + ( nodeVar30 * float4( nodeConst13 ) ) ) / float4( ( ( ( ( nodeConst7 + nodeConst8 ) + nodeConst9 ) + nodeConst12 ) + nodeConst13 ) ) ), float4( 0.0, 0.0, 0.0, 0.0 ) );
			nodeVar32 = float4( ( nodeVar31.xyz * float3( object.nodeUniform23 ) ), nodeVar31.w );
			nodeVar33 = atmoMuTexel( nodeVar2.y, object.nodeUniform24, 512.0 );
			nodeVar34 = atmoBsplineTaps( nodeVar33.x );
			nodeVar35 = ( clamp( nodeVar34.x, nodeVar33.y, nodeVar33.z ) / 512.0 );
			nodeVar36 = ( clamp( nodeVar34.y, nodeVar33.y, nodeVar33.z ) / 512.0 );
			let nodeConst14 = float2( nodeVar36, 0.25 );
			nodeVar37 = textureSampleLevel( nodeUniform25, nodeUniform25_sampler, nodeConst14, 0.0 );
			let nodeConst15 = float2( nodeVar35, 0.25 );
			nodeVar38 = textureSampleLevel( nodeUniform25, nodeUniform25_sampler, nodeConst15, 0.0 );
			nodeVar39 = lerp( nodeVar37, nodeVar38, nodeVar34.z );
			let nodeConst16 = float2( nodeVar36, 0.25 );
			nodeVar40 = textureSampleLevel( nodeUniform26, nodeUniform26_sampler, nodeConst16, 0.0 ).xy;
			let nodeConst17 = float2( nodeVar35, 0.25 );
			nodeVar41 = textureSampleLevel( nodeUniform26, nodeUniform26_sampler, nodeConst17, 0.0 ).xy;
			nodeVar42 = lerp( nodeVar40, nodeVar41, nodeVar34.z );
			nodeVar43 = dot( nodeVar2, object.nodeUniform27 );
			nodeVar44 = atmoMuTexel( nodeVar2.y, object.nodeUniform24, 512.0 );
			nodeVar45 = atmoBsplineTaps( nodeVar44.x );
			nodeVar46 = ( clamp( nodeVar45.x, nodeVar44.y, nodeVar44.z ) / 512.0 );
			nodeVar47 = ( clamp( nodeVar45.y, nodeVar44.y, nodeVar44.z ) / 512.0 );
			let nodeConst18 = float2( nodeVar47, 0.75 );
			nodeVar48 = textureSampleLevel( nodeUniform25, nodeUniform25_sampler, nodeConst18, 0.0 );
			let nodeConst19 = float2( nodeVar46, 0.75 );
			nodeVar49 = textureSampleLevel( nodeUniform25, nodeUniform25_sampler, nodeConst19, 0.0 );
			nodeVar50 = lerp( nodeVar48, nodeVar49, nodeVar45.z );
			let nodeConst20 = float2( nodeVar47, 0.75 );
			nodeVar51 = textureSampleLevel( nodeUniform26, nodeUniform26_sampler, nodeConst20, 0.0 ).xy;
			let nodeConst21 = float2( nodeVar46, 0.75 );
			nodeVar52 = textureSampleLevel( nodeUniform26, nodeUniform26_sampler, nodeConst21, 0.0 ).xy;
			nodeVar53 = lerp( nodeVar51, nodeVar52, nodeVar45.z );
			nodeVar54 = dot( nodeVar2, object.nodeUniform28 );
			nodeVar55 = ( ( ( ( ( ( nodeVar39.xyz * float3( ( atmoSkyRayleighPhase( nodeVar43, object.nodeUniform29 ) * atmoPolariser( nodeVar43, object.nodeUniform30 ) ) ) ) + ( float3( nodeVar39.w, nodeVar42.x, nodeVar42.y ) * float3( atmoCornetteShanks( nodeVar43, object.nodeUniform31 ) ) ) ) * float3( atmoSkyShadow( nodeVar2, object.nodeUniform27, object.nodeUniform32, ( object.nodeUniform33 * 0.017453292519943295 ) ) ) ) * object.nodeUniform34 ) + ( ( ( ( ( nodeVar50.xyz * float3( object.nodeUniform35 ) ) * float3( ( atmoSkyRayleighPhase( nodeVar54, object.nodeUniform29 ) * atmoPolariser( nodeVar54, object.nodeUniform30 ) ) ) ) + ( ( float3( nodeVar50.w, nodeVar53.x, nodeVar53.y ) * float3( object.nodeUniform36 ) ) * float3( atmoCornetteShanks( nodeVar54, object.nodeUniform31 ) ) ) ) * float3( atmoSkyShadow( nodeVar2, object.nodeUniform28, object.nodeUniform32, ( object.nodeUniform33 * 0.017453292519943295 ) ) ) ) * object.nodeUniform37 ) ) * float3( object.nodeUniform38 ) );
			nodeVar56 = textureLoad( nodeUniform39, int2( ( mul(float3( float2( nodeVar5 ), 1.0 ), object.nodeUniform40) ).xy ), uint( 0u ) );
			nodeVar57 = textureLoad( nodeUniform41, int2( ( mul(float3( float2( nodeVar5 ), 1.0 ), object.nodeUniform42) ).xy ), uint( 0u ) );
			let nodeConst22 = ( ( ( nodeVar57 - nodeVar56 ) * float4( 0.25 ) ) + float4( ( float3( 0.01, 0.01, 0.01 ) * float3( object.nodeUniform38 ) ), 0.01 ) );
			nodeVar58 = clamp( float4( ( nodeVar32.xyz + ( nodeVar55 * float3( nodeVar32.w ) ) ), nodeVar32.w ), ( nodeVar56 - nodeConst22 ), ( nodeVar57 + nodeConst22 ) );

			if (( ( ( object.nodeUniform43 < 0.0 ) && ( object.nodeUniform44 > 0.5 ) ) )) {

				nodeVar59 = float4( max( ( nodeVar58.xyz - ( nodeVar55 * float3( nodeVar58.w ) ) ), float3( 0.0, 0.0, 0.0 ) ), nodeVar58.w );

			} else {

				nodeVar59 = nodeVar32;

			}

			nodeVar3 = nodeVar59;
			nodeVar60 = textureSampleLevel( nodeUniform45, nodeUniform45_sampler, nodeVar10, 0.0 );
			nodeVar4 = nodeVar60.xyz;
			

		} else {

			nodeVar3 = nodeVar18;
			nodeVar4 = nodeVar20;
			

		}


		if (( ( ( ( nodeVar0.x % 4 ) == int( object.nodeUniform17.x ) ) && ( ( nodeVar0.y % 4 ) == int( object.nodeUniform17.y ) ) ) )) {

			nodeVar61 = textureLoad( nodeUniform19, int2( ( mul(float3( float2( nodeVar5 ), 1.0 ), object.nodeUniform46) ).xy ), uint( 0u ) );
			nodeVar62 = nodeVar61;
			nodeVar63 = textureLoad( nodeUniform20, int2( ( mul(float3( float2( nodeVar5 ), 1.0 ), object.nodeUniform47) ).xy ), uint( 0u ) );
			nodeVar64 = nodeVar63;

			if (( ( nodeVar12 && ( object.nodeUniform43 < 0.0 ) ) )) {

				let nodeConst23 = float4( ( nodeVar62.xyz + ( nodeVar64.xyz * float3( nodeVar62.w ) ) ), ( nodeVar62.w * nodeVar64.w ) );
				let nodeConst24 = clamp( ( ( length( ( ( nodeVar10 - nodeVar1 ) * object.nodeUniform1 ) ) * 0.1 ) + object.nodeUniform48 ), object.nodeUniform48, 0.35 );
				nodeVar65 = lerp( nodeVar3, nodeConst23, nodeConst24 );

			} else {

				let nodeConst23 = float4( ( nodeVar62.xyz + ( nodeVar64.xyz * float3( nodeVar62.w ) ) ), ( nodeVar62.w * nodeVar64.w ) );
				nodeVar65 = nodeConst23;

			}

			nodeVar3 = nodeVar65;

			if (( ( nodeVar12 && ( object.nodeUniform43 < 0.0 ) ) )) {

				nodeVar67 = textureLoad( nodeUniform21, int2( ( mul(float3( float2( nodeVar5 ), 1.0 ), object.nodeUniform49) ).xy ), uint( 0u ) );
				let nodeConst25 = float3( nodeVar67.z, nodeVar67.y, clamp( ( nodeVar62.w * ( 1.0 - nodeVar64.w ) ), 0.0, 1.0 ) );
				let nodeConst24 = clamp( ( ( length( ( ( nodeVar10 - nodeVar1 ) * object.nodeUniform1 ) ) * 0.1 ) + object.nodeUniform48 ), object.nodeUniform48, 0.35 );
				nodeVar66 = lerp( nodeVar4, nodeConst25, nodeConst24 );

			} else {

				nodeVar67 = textureLoad( nodeUniform21, int2( ( mul(float3( float2( nodeVar5 ), 1.0 ), object.nodeUniform49) ).xy ), uint( 0u ) );
				let nodeConst25 = float3( nodeVar67.z, nodeVar67.y, clamp( ( nodeVar62.w * ( 1.0 - nodeVar64.w ) ), 0.0, 1.0 ) );
				nodeVar66 = nodeConst25;

			}

			nodeVar4 = nodeVar66;
			

		} else {


			if (( ( ( object.nodeUniform43 >= 0.0 ) && nodeVar12 ) )) {

				let nodeConst26 = float( ( nodeVar0.x % 4 ) );
				let nodeConst27 = float( ( nodeVar0.y % 4 ) );
				let nodeConst28 = tsl_mod_float( nodeConst27, 2.0 );
				let nodeConst29 = floor( ( nodeConst27 / 2.0 ) );

				if (( ( ( ( ( ( abs( ( tsl_mod_float( nodeConst26, 2.0 ) - nodeConst28 ) ) * 2.0 ) + nodeConst28 ) * 4.0 ) + ( ( abs( ( floor( ( nodeConst26 / 2.0 ) ) - nodeConst29 ) ) * 2.0 ) + nodeConst29 ) ) > object.nodeUniform43 ) )) {

					nodeVar3 = lerp( nodeVar3, nodeVar18, ( 1.0 / ( object.nodeUniform43 + 1.0 ) ) );
					nodeVar4 = lerp( nodeVar4, nodeVar20, ( 1.0 / ( object.nodeUniform43 + 1.0 ) ) );
					

				}

				

			}

			

		}

		

	}

	textureStore( nodeUniform50, uint2( nodeVar0 ), float4( min( nodeVar3.xyz, float3( 65504.0, 65504.0, 65504.0 ) ), clamp( nodeVar3.w, 0.0, 1.0 ) ) );
	textureStore( nodeUniform51, uint2( nodeVar0 ), float4( nodeVar4, 1.0 ) );
}
