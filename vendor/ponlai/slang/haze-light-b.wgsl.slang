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
    float4x4 nodeUniform0;
    float4x4 nodeUniform1;
    float4 nodeUniform2;
    float3 nodeUniform3;
    float3 nodeUniform5;
    float nodeUniform6;
    float nodeUniform7;
    float3 nodeUniform8;
    float3 nodeUniform9;
    float3 nodeUniform10;
    float3 nodeUniform11;
    float nodeUniform12;
    float3 nodeUniform13;
    float nodeUniform14;
    float nodeUniform15;
    float nodeUniform16;
    float3 nodeUniform17;
    float nodeUniform18;
    float3x3 nodeUniform20;
    float4 nodeUniform21;
    float4 nodeUniform22;
    float2 nodeUniform23;
    float nodeUniform24;
    float4 nodeUniform25;
    float nodeUniform27;
    float nodeUniform28;
    float nodeUniform31;
    float3 nodeUniform32;
    float3 nodeUniform33;
    float2 nodeUniform34;
    float3 nodeUniform35;
    float nodeUniform36;
    float3 nodeUniform37;
    float3 nodeUniform38;
    float3 nodeUniform39;
    float nodeUniform40;
    float3 nodeUniform41;
    float nodeUniform42;
    float nodeUniform43;
    float3 nodeUniform44;
    float3 nodeUniform45;
    float nodeUniform46;
    float nodeUniform47;
    float4 nodeUniform49;
    float3 nodeUniform50;
    float nodeUniform51;
    float nodeUniform52;
    uint nodeUniform53;
    float3 engineFogSun;
};

static uint instanceIndex = (uint)0;

[[vk::binding(2, 0)]] Texture2D<float4> nodeUniform19 : register(t2, space0);

[[vk::binding(4, 0)]] Texture3D<float4> nodeUniform26 : register(t4, space0);

[[vk::binding(5, 0)]] SamplerState nodeUniform29_sampler : register(s5, space0);

[[vk::binding(6, 0)]] Texture2D<float4> nodeUniform29 : register(t6, space0);

[[vk::binding(7, 0)]] SamplerState nodeUniform30_sampler : register(s7, space0);

[[vk::binding(8, 0)]] Texture2D<float4> nodeUniform30 : register(t8, space0);

[[vk::binding(9, 0)]] [[vk::image_format("rgba16f")]] RWTexture3D<float4> nodeUniform48 : register(u9, space0);

[[vk::binding(1, 0)]] StructuredBuffer<float4> cloudColumnTopRead : register(t1, space0);

uint djk_length_cloudColumnTopRead() { uint n, stride; cloudColumnTopRead.GetDimensions(n,stride); return n; }

[[vk::binding(0, 0)]] ConstantBuffer<objectStruct> object : register(b0, space0);

static int nodeVar0 = (int)0;

static int nodeVar1 = (int)0;

static float3 nodeVar2 = (float3)0;

static float3 nodeVar3 = (float3)0;

static float nodeVar4 = (float)0;

static float nodeVar5 = (float)0;

static float nodeVar6 = (float)0;

static float nodeVar7 = (float)0;

static float nodeVar8 = (float)0;

static float nodeVar9 = (float)0;

static float nodeVar10 = (float)0;

static float2 nodeVar11 = (float2)0;

static float2 nodeVar12 = (float2)0;

static float3 nodeVar13 = (float3)0;

static float3 nodeVar14 = (float3)0;

static float nodeVar15 = (float)0;

static float nodeVar16 = (float)0;

static float nodeVar17 = (float)0;

static float nodeVar18 = (float)0;

static float nodeVar19 = (float)0;

static float nodeVar20 = (float)0;

static float2 nodeVar21 = (float2)0;

static float2 nodeVar22 = (float2)0;

static float3 nodeVar23 = (float3)0;

static float3 nodeVar24 = (float3)0;

static float nodeVar25 = (float)0;

static float nodeVar26 = (float)0;

static float nodeVar27 = (float)0;

static float nodeVar28 = (float)0;

static float4 nodeVar29 = (float4)0;

static float3 nodeVar30 = (float3)0;

static float nodeVar31 = (float)0;

static float nodeVar32 = (float)0;

static float nodeVar33 = (float)0;

static float3 nodeVar34 = (float3)0;

static float3 nodeVar35 = (float3)0;

static float nodeVar36 = (float)0;

static float nodeVar37 = (float)0;

static float3 nodeVar38 = (float3)0;

static float3 nodeVar39 = (float3)0;

static float3 nodeVar40 = (float3)0;

static float nodeVar41 = (float)0;

static float nodeVar42 = (float)0;

static float nodeVar43 = (float)0;

static float nodeVar44 = (float)0;

static float nodeVar45 = (float)0;

static float nodeVar46 = (float)0;

static float nodeVar47 = (float)0;

static float nodeVar48 = (float)0;

static float nodeVar49 = (float)0;

static float nodeVar50 = (float)0;

static float3 nodeVar51 = (float3)0;

static float nodeVar52 = (float)0;

static float nodeVar53 = (float)0;

static float nodeVar54 = (float)0;

static float3 nodeVar55 = (float3)0;

static float nodeVar56 = (float)0;

static float nodeVar57 = (float)0;

static float3 nodeVar58 = (float3)0;

static float3 nodeVar59 = (float3)0;

static float4 nodeVar60 = (float4)0;

static float4 nodeVar61 = (float4)0;

static float nodeVar62 = (float)0;

static float nodeVar63 = (float)0;

static float nodeVar64 = (float)0;

static float3 nodeVar65 = (float3)0;

static float nodeVar66 = (float)0;

static float3 nodeVar67 = (float3)0;

static float3 nodeVar68 = (float3)0;

static float nodeVar69 = (float)0;

static float nodeVar70 = (float)0;

static float3 nodeVar71 = (float3)0;

static float nodeVar72 = (float)0;

static float nodeVar73 = (float)0;

static float4 nodeVar74 = (float4)0;

static float4 nodeVar75 = (float4)0;

static float4 nodeVar76 = (float4)0;

static float4 nodeVar77 = (float4)0;

static float4 nodeVar78 = (float4)0;

static float2 nodeVar79 = (float2)0;

static float2 nodeVar80 = (float2)0;

static float2 nodeVar81 = (float2)0;

static float2 nodeVar82 = (float2)0;

static float2 nodeVar83 = (float2)0;

static float3 nodeVar84 = (float3)0;

static float nodeVar85 = (float)0;

static float3 nodeVar86 = (float3)0;

static float3 nodeVar87 = (float3)0;

static float nodeVar88 = (float)0;

static float nodeVar89 = (float)0;

static float3 nodeVar90 = (float3)0;

static float nodeVar91 = (float)0;

static float nodeVar92 = (float)0;

static float4 nodeVar93 = (float4)0;

static float4 nodeVar94 = (float4)0;

static float4 nodeVar95 = (float4)0;

static float4 nodeVar96 = (float4)0;

static float4 nodeVar97 = (float4)0;

static float2 nodeVar98 = (float2)0;

static float2 nodeVar99 = (float2)0;

static float2 nodeVar100 = (float2)0;

static float2 nodeVar101 = (float2)0;

static float2 nodeVar102 = (float2)0;

static float3 nodeVar103 = (float3)0;

static float nodeVar104 = (float)0;

static float3 nodeVar105 = (float3)0;

static float nodeVar106 = (float)0;

static float nodeVar107 = (float)0;

static float nodeVar108 = (float)0;

static float3 nodeVar109 = (float3)0;

static float nodeVar110 = (float)0;

static float3 nodeVar111 = (float3)0;

static float nodeVar112 = (float)0;

static float nodeVar113 = (float)0;

static float nodeVar114 = (float)0;

static float3 nodeVar115 = (float3)0;

static float nodeVar116 = (float)0;

static float3 nodeVar117 = (float3)0;

static float3 nodeVar118 = (float3)0;

static float3 nodeVar119 = (float3)0;

static float3 nodeVar120 = (float3)0;

static float nodeVar121 = (float)0;

float hazeExpShare(float x);

float hazeMeanExtinction(float a0, float b0, float3 layer, float3 ground);

float hazeFormKeep(float depth, float g);

float atmoSkyShadow(float3 dir, float3 light, float depth, float softness);

float atmoCornetteShanks(float nu, float g);

float atmoSkyRayleighPhase(float nu, float k);

float2 tsl_mod_vec2(float2 x, float2 y);

float3 cloudHash33(float3 p);

float3 tsl_mod_vec3(float3 x, float3 y);

float cloudPerlin3(float3 p, float period);

float fogField(float3 p, float period, float rough);

float3 atmoMuTexel(float mu, float r, float n);

float3 atmoBsplineTaps(float c);

float hazeDropletPhase(float nu, float tau, float3 lobes, float3 octaves);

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


float hazeFormKeep(float depth, float g) {
return ( hazeExpShare( ( ( 2.0 - g ) * depth ) ) / max( hazeExpShare( depth ), 1e-30 ) );
}


float atmoSkyShadow(float3 dir, float3 light, float depth, float softness) {
float3 nodeVar0 = (float3)0;

	nodeVar0 = ( float3( 0.0, 1.0, 0.0 ) - ( light * float3( light.y ) ) );

	return ( 1.0 - ( ( depth * max( ( - dot( dir, light ) ), 0.0 ) ) * exp( ( - ( max( dot( dir, ( nodeVar0 / float3( max( length( nodeVar0 ), 0.000001 ) ) ) ), 0.0 ) / softness ) ) ) ) );
}


float atmoCornetteShanks(float nu, float g) {
float nodeVar0 = (float)0;

	nodeVar0 = ( g * g );

	return ( ( ( ( 1.0 - nodeVar0 ) * ( ( nu * nu ) + 1.0 ) ) * 0.1193662073189215 ) / ( ( nodeVar0 + 2.0 ) * pow( max( ( ( nodeVar0 + 1.0 ) - ( ( g * nu ) * 2.0 ) ), 0.0001 ), 1.5 ) ) );
}


float atmoSkyRayleighPhase(float nu, float k) {
return ( ( ( ( nu * nu ) + 1.0 ) * 0.029841551829730376 ) + ( ( ( k * nu ) + 1.0 ) * 0.039788735772973836 ) );
}


float2 tsl_mod_vec2(float2 x, float2 y) {
return x - y * floor( x / y );
}


float3 cloudHash33(float3 p) {
float3 nodeVar0 = (float3)0;

	nodeVar0 = frac( ( p * float3( 0.1031, 0.103, 0.0973 ) ) );
	nodeVar0 = ( nodeVar0 + float3( dot( nodeVar0, ( nodeVar0.yxz + float3( 33.33 ) ) ) ) );

	return frac( ( ( nodeVar0.xxy + nodeVar0.yxx ) * nodeVar0.zyx ) );
}


float3 tsl_mod_vec3(float3 x, float3 y) {
return x - y * floor( x / y );
}


float cloudPerlin3(float3 p, float period) {
float3 nodeVar0 = (float3)0;
	float3 nodeVar1 = (float3)0;
	float3 nodeVar2 = (float3)0;

	nodeVar0 = floor( p );
	nodeVar1 = frac( p );
	nodeVar2 = ( ( ( nodeVar1 * nodeVar1 ) * nodeVar1 ) * ( ( nodeVar1 * ( ( nodeVar1 * float3( 6.0 ) ) - float3( 15.0 ) ) ) + float3( 10.0 ) ) );

	return ( lerp( lerp( lerp( dot( ( ( cloudHash33( tsl_mod_vec3( ( nodeVar0 + float3( 0.0, 0.0, 0.0 ) ), float3( period ) ) ) * float3( 2.0 ) ) - float3( 1.0 ) ), ( nodeVar1 - float3( 0.0, 0.0, 0.0 ) ) ), dot( ( ( cloudHash33( tsl_mod_vec3( ( nodeVar0 + float3( 1.0, 0.0, 0.0 ) ), float3( period ) ) ) * float3( 2.0 ) ) - float3( 1.0 ) ), ( nodeVar1 - float3( 1.0, 0.0, 0.0 ) ) ), nodeVar2.x ), lerp( dot( ( ( cloudHash33( tsl_mod_vec3( ( nodeVar0 + float3( 0.0, 1.0, 0.0 ) ), float3( period ) ) ) * float3( 2.0 ) ) - float3( 1.0 ) ), ( nodeVar1 - float3( 0.0, 1.0, 0.0 ) ) ), dot( ( ( cloudHash33( tsl_mod_vec3( ( nodeVar0 + float3( 1.0, 1.0, 0.0 ) ), float3( period ) ) ) * float3( 2.0 ) ) - float3( 1.0 ) ), ( nodeVar1 - float3( 1.0, 1.0, 0.0 ) ) ), nodeVar2.x ), nodeVar2.y ), lerp( lerp( dot( ( ( cloudHash33( tsl_mod_vec3( ( nodeVar0 + float3( 0.0, 0.0, 1.0 ) ), float3( period ) ) ) * float3( 2.0 ) ) - float3( 1.0 ) ), ( nodeVar1 - float3( 0.0, 0.0, 1.0 ) ) ), dot( ( ( cloudHash33( tsl_mod_vec3( ( nodeVar0 + float3( 1.0, 0.0, 1.0 ) ), float3( period ) ) ) * float3( 2.0 ) ) - float3( 1.0 ) ), ( nodeVar1 - float3( 1.0, 0.0, 1.0 ) ) ), nodeVar2.x ), lerp( dot( ( ( cloudHash33( tsl_mod_vec3( ( nodeVar0 + float3( 0.0, 1.0, 1.0 ) ), float3( period ) ) ) * float3( 2.0 ) ) - float3( 1.0 ) ), ( nodeVar1 - float3( 0.0, 1.0, 1.0 ) ) ), dot( ( ( cloudHash33( tsl_mod_vec3( ( nodeVar0 + float3( 1.0, 1.0, 1.0 ) ), float3( period ) ) ) * float3( 2.0 ) ) - float3( 1.0 ) ), ( nodeVar1 - float3( 1.0, 1.0, 1.0 ) ) ), nodeVar2.x ), nodeVar2.y ), nodeVar2.z ) * 1.15 );
}


float fogField(float3 p, float period, float rough) {
let nodeConst0 = ( rough * rough );
	let nodeConst1 = ( nodeConst0 * rough );

	return ( ( ( ( cloudPerlin3( p, period ) + ( cloudPerlin3( ( ( p * float3( 2.0 ) ) + float3( 17.0, 5.0, 9.0 ) ), ( period * 2.0 ) ) * rough ) ) + ( cloudPerlin3( ( ( p * float3( 4.0 ) ) + float3( 3.0, 11.0, 23.0 ) ), ( period * 4.0 ) ) * nodeConst0 ) ) + ( cloudPerlin3( ( ( p * float3( 8.0 ) ) + float3( 13.0, 19.0, 2.0 ) ), ( period * 8.0 ) ) * nodeConst1 ) ) / ( sqrt( ( ( ( nodeConst0 + ( nodeConst0 * nodeConst0 ) ) + ( nodeConst1 * nodeConst1 ) ) + 1.0 ) ) * 0.22 ) );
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


float hazeDropletPhase(float nu, float tau, float3 lobes, float3 octaves) {
let nodeConst0 = ( lobes.x * 1.0 );
	let nodeConst1 = ( nodeConst0 * nodeConst0 );
	let nodeConst2 = ( lobes.y * 1.0 );
	let nodeConst3 = ( nodeConst2 * nodeConst2 );
	let nodeConst4 = ( 1.0 * octaves.x );
	let nodeConst5 = ( 1.0 * octaves.z );
	let nodeConst6 = ( lobes.x * nodeConst5 );
	let nodeConst7 = ( nodeConst6 * nodeConst6 );
	let nodeConst8 = ( lobes.y * nodeConst5 );
	let nodeConst9 = ( nodeConst8 * nodeConst8 );
	let nodeConst10 = ( 1.0 * octaves.y );
	let nodeConst11 = ( nodeConst4 * octaves.x );
	let nodeConst12 = ( nodeConst5 * octaves.z );
	let nodeConst13 = ( lobes.x * nodeConst12 );
	let nodeConst14 = ( nodeConst13 * nodeConst13 );
	let nodeConst15 = ( lobes.y * nodeConst12 );
	let nodeConst16 = ( nodeConst15 * nodeConst15 );
	let nodeConst17 = ( nodeConst10 * octaves.y );
	let nodeConst18 = ( nodeConst12 * octaves.z );
	let nodeConst19 = ( lobes.x * nodeConst18 );
	let nodeConst20 = ( nodeConst19 * nodeConst19 );
	let nodeConst21 = ( lobes.y * nodeConst18 );
	let nodeConst22 = ( nodeConst21 * nodeConst21 );

	return ( ( ( ( 0.0 + ( ( 1.0 * lerp( ( ( 1.0 - nodeConst1 ) / ( pow( max( ( ( 1.0 + nodeConst1 ) - ( ( nodeConst0 * nu ) * 2.0 ) ), 0.0001 ), 1.5 ) * 12.566370614359172 ) ), ( ( 1.0 - nodeConst3 ) / ( pow( max( ( ( 1.0 + nodeConst3 ) - ( ( nodeConst2 * nu ) * 2.0 ) ), 0.0001 ), 1.5 ) * 12.566370614359172 ) ), lobes.z ) ) * exp( ( - ( tau * 1.0 ) ) ) ) ) + ( ( nodeConst4 * lerp( ( ( 1.0 - nodeConst7 ) / ( pow( max( ( ( 1.0 + nodeConst7 ) - ( ( nodeConst6 * nu ) * 2.0 ) ), 0.0001 ), 1.5 ) * 12.566370614359172 ) ), ( ( 1.0 - nodeConst9 ) / ( pow( max( ( ( 1.0 + nodeConst9 ) - ( ( nodeConst8 * nu ) * 2.0 ) ), 0.0001 ), 1.5 ) * 12.566370614359172 ) ), lobes.z ) ) * exp( ( - ( tau * nodeConst10 ) ) ) ) ) + ( ( nodeConst11 * lerp( ( ( 1.0 - nodeConst14 ) / ( pow( max( ( ( 1.0 + nodeConst14 ) - ( ( nodeConst13 * nu ) * 2.0 ) ), 0.0001 ), 1.5 ) * 12.566370614359172 ) ), ( ( 1.0 - nodeConst16 ) / ( pow( max( ( ( 1.0 + nodeConst16 ) - ( ( nodeConst15 * nu ) * 2.0 ) ), 0.0001 ), 1.5 ) * 12.566370614359172 ) ), lobes.z ) ) * exp( ( - ( tau * nodeConst17 ) ) ) ) ) + ( ( ( nodeConst11 * octaves.x ) * lerp( ( ( 1.0 - nodeConst20 ) / ( pow( max( ( ( 1.0 + nodeConst20 ) - ( ( nodeConst19 * nu ) * 2.0 ) ), 0.0001 ), 1.5 ) * 12.566370614359172 ) ), ( ( 1.0 - nodeConst22 ) / ( pow( max( ( ( 1.0 + nodeConst22 ) - ( ( nodeConst21 * nu ) * 2.0 ) ), 0.0001 ), 1.5 ) * 12.566370614359172 ) ), lobes.z ) ) * exp( ( - ( tau * ( nodeConst17 * octaves.y ) ) ) ) ) );
}


float3 bandToDisplay(float3 t, float s) {
return clamp( ( ( t * float3( ( s + 1.0 ) ) ) - float3( ( dot( t, float3( 0.2126, 0.7152, 0.0722 ) ) * s ) ) ), float3( 0.0 ), float3( 1.0 ) );
}


[shader("compute")]
[numthreads(64, 1, 1)]
void main(uint3 globalId : SV_DispatchThreadID, uint3 workgroupId : SV_GroupID, uint3 localId : SV_GroupThreadID) {
let numWorkgroups = WorkgroupCount();

	
	

	
	instanceIndex = globalId.x
		+ globalId.y * ( 64 * numWorkgroups.x )
		+ globalId.z * ( 64 * numWorkgroups.x ) * ( 1 * numWorkgroups.y );

	
	


	
	if (( instanceIndex >= object.nodeUniform53 )) { return; }


	if (( ( instanceIndex < 14400u ) )) {

		nodeVar0 = int( ( instanceIndex % 160u ) );
		nodeVar1 = int( ( instanceIndex / 160u ) );
		let nodeConst0 = ( float2( ( float( nodeVar0 ) + 0.5 ), ( float( nodeVar1 ) + 0.5 ) ) / float2( 160.0, 90.0 ) );
		let nodeConst1 = ( mul(float4( ( ( nodeConst0.x * 2.0 ) - 1.0 ), ( ( ( 1.0 - nodeConst0.y ) * 2.0 ) - 1.0 ), 1.0, 1.0 ), object.nodeUniform0) );
		nodeVar2 = normalize( ( nodeConst1.xyz / float3( nodeConst1.w ) ) );
		nodeVar3 = normalize( ( mul(float4( nodeVar2, 0.0 ), object.nodeUniform1) ).xyz );
		nodeVar4 = ( - nodeVar2.z );
		nodeVar5 = ( ( object.nodeUniform2.x + ( ( object.nodeUniform2.y * ( exp2( ( 64.0 * object.nodeUniform2.w ) ) - 1.0 ) ) / ( object.nodeUniform2.z - 1.0 ) ) ) / nodeVar4 );
		nodeVar6 = dot( nodeVar3, object.nodeUniform3 );
		nodeVar7 = cloudColumnTopRead[ 0u ].w;
		nodeVar8 = cloudColumnTopRead[ 1u ].w;
		let nodeConst2 = clamp( nodeVar3.y, -1.0, 1.0 );
		let nodeConst3 = ( ( 1.0 - ( object.nodeUniform6 * object.nodeUniform6 ) ) / pow( max( ( ( 1.0 + ( object.nodeUniform6 * object.nodeUniform6 ) ) - ( ( nodeVar6 * object.nodeUniform6 ) * 2.0 ) ), 0.0001 ), 1.5 ) );
		nodeVar9 = lerp( 1.0, ( ( ( ( ( ( ( ( ( ( ( ( ( ( object.nodeUniform5.y * -1.5456 ) + 1.3378 ) * object.nodeUniform5.y ) + -0.3245 ) * nodeConst2 ) + ( ( ( ( object.nodeUniform5.y * 0.327 ) + -0.2387 ) * object.nodeUniform5.y ) + 0.0476 ) ) * nodeConst2 ) + ( ( ( ( object.nodeUniform5.y * 1.7246 ) + -1.0249 ) * object.nodeUniform5.y ) + 0.3233 ) ) * nodeConst2 ) + ( ( ( ( object.nodeUniform5.y * -0.2483 ) + 0.3896 ) * object.nodeUniform5.y ) + -0.0331 ) ) * nodeConst2 ) + ( ( ( ( object.nodeUniform5.y * -0.2595 ) + -0.0508 ) * object.nodeUniform5.y ) + 0.8457 ) ) * nodeVar8 ) + ( nodeConst3 * nodeVar7 ) ), lerp( ( object.nodeUniform7 * hazeFormKeep( ( object.nodeUniform8.y * ( nodeVar5 * hazeMeanExtinction( object.nodeUniform9.y, ( object.nodeUniform9.y + ( nodeVar3.y * nodeVar5 ) ), object.nodeUniform10, object.nodeUniform11 ) ) ), object.nodeUniform5.y ) ), object.nodeUniform7, object.nodeUniform12 ) );
		nodeVar10 = dot( nodeVar3, object.nodeUniform13 );
		nodeVar11 = float2( nodeVar3.x, nodeVar3.z );
		nodeVar12 = ( ( nodeVar11 / float2( max( length( nodeVar11 ), 0.000001 ) ) ) * float2( 0.9563047559630354 ) );
		nodeVar13 = float3( nodeVar12.x, 0.29237170472273677, nodeVar12.y );

		if (( ( nodeVar3.y < 0.29237170472273677 ) )) {

			nodeVar14 = nodeVar13;

		} else {

			nodeVar14 = nodeVar3;

		}

		nodeVar15 = atmoSkyShadow( nodeVar14, object.nodeUniform13, object.nodeUniform14, ( object.nodeUniform15 * 0.017453292519943295 ) );
		nodeVar16 = lerp( 1.0, ( ( ( ( ( max( nodeVar3.y, 0.0 ) * 6.0 ) + 3.0 ) / 7.0 ) * nodeVar8 ) + ( nodeConst3 * nodeVar7 ) ), object.nodeUniform12 );
		nodeVar17 = ( 1.0 - object.nodeUniform7 );
		nodeVar18 = atmoCornetteShanks( nodeVar10, object.nodeUniform5.y );
		nodeVar19 = atmoSkyRayleighPhase( nodeVar10, object.nodeUniform16 );
		nodeVar20 = dot( nodeVar3, object.nodeUniform17 );
		nodeVar21 = float2( nodeVar3.x, nodeVar3.z );
		nodeVar22 = ( ( nodeVar21 / float2( max( length( nodeVar21 ), 0.000001 ) ) ) * float2( 0.9563047559630354 ) );
		nodeVar23 = float3( nodeVar22.x, 0.29237170472273677, nodeVar22.y );

		if (( ( nodeVar3.y < 0.29237170472273677 ) )) {

			nodeVar24 = nodeVar23;

		} else {

			nodeVar24 = nodeVar3;

		}

		nodeVar25 = atmoSkyShadow( nodeVar24, object.nodeUniform17, object.nodeUniform14, ( object.nodeUniform15 * 0.017453292519943295 ) );
		nodeVar26 = ( 1.0 - object.nodeUniform7 );
		nodeVar27 = atmoCornetteShanks( nodeVar20, object.nodeUniform18 );
		nodeVar28 = atmoSkyRayleighPhase( nodeVar20, object.nodeUniform16 );
		nodeVar29 = textureLoad( nodeUniform19, int2( ( mul(float3( float2( int2( 0, 0 ) ), 1.0 ), object.nodeUniform20) ).xy ), uint( 0u ) );
		nodeVar30 = ( nodeVar29.xyz * float3( ( ( nodeVar9 + 0.066 ) * 0.5 ) ) );
		nodeVar31 = dot( nodeVar3, object.nodeUniform13 );
		nodeVar32 = max( object.nodeUniform13.y, 0.05 );
		nodeVar33 = ( object.nodeUniform11.y + ( object.nodeUniform11.z * 20.0 ) );
		nodeVar34 = ( nodeVar29.xyz * float3( 0.533 ) );
		nodeVar35 = object.nodeUniform13;
		nodeVar36 = ( object.nodeUniform11.y + ( object.nodeUniform11.z * 8.0 ) );
		nodeVar37 = ( object.nodeUniform11.y + ( object.nodeUniform11.z * 8.0 ) );
		nodeVar38 = float3( 0.0, 0.0, 0.0 );
		nodeVar39 = float3( 0.0, 0.0, 0.0 );
		nodeVar40 = float3( 0.0, 0.0, 0.0 );
		nodeVar41 = 0.0;
		nodeVar42 = 0.0;
		nodeVar43 = ( object.nodeUniform2.x / nodeVar4 );
		nodeVar44 = ( object.nodeUniform9.y + ( nodeVar3.y * nodeVar43 ) );

		for ( int i = 0; i < 64; i ++ ) {

			nodeVar45 = ( ( object.nodeUniform2.x + ( ( object.nodeUniform2.y * ( exp2( ( ( float( i ) + 1.0 ) * object.nodeUniform2.w ) ) - 1.0 ) ) / ( object.nodeUniform2.z - 1.0 ) ) ) / nodeVar4 );
			nodeVar46 = ( object.nodeUniform9.y + ( nodeVar3.y * nodeVar45 ) );
			nodeVar47 = ( nodeVar45 - nodeVar43 );
			nodeVar48 = hazeMeanExtinction( nodeVar44, nodeVar46, object.nodeUniform10, object.nodeUniform11 );
			nodeVar49 = hazeMeanExtinction( nodeVar44, nodeVar46, float3( 0.0, 1000.0, 1000000000.0 ), object.nodeUniform11 );
			nodeVar50 = 1.0;
			nodeVar51 = ( object.nodeUniform9 + ( nodeVar3 * float3( ( ( nodeVar43 + nodeVar45 ) * 0.5 ) ) ) );

			if (( ( ( object.nodeUniform21.y > 0.0 ) && ( min( nodeVar44, nodeVar46 ) < nodeVar37 ) ) )) {

				nodeVar52 = clamp( ( 1.5 - ( nodeVar47 / object.nodeUniform21.w ) ), 0.0, 1.0 );
				nodeVar53 = ( clamp( ( 1.5 - ( nodeVar47 / object.nodeUniform21.x ) ), 0.0, 1.0 ) * sqrt( ( 1.0 - object.nodeUniform22.w ) ) );
				nodeVar54 = 0.0;

				if (( ( nodeVar52 > 0.0 ) )) {

					let nodeConst4 = tsl_mod_vec2( object.nodeUniform23, ( float2( 20.0, 20.0 ) * float2( object.nodeUniform21.w ) ) );
					let nodeConst5 = ( object.nodeUniform24 * 0.19999999999999998 );
					nodeVar54 = ( ( cloudPerlin3( ( float3( ( ( nodeVar51.x - nodeConst4.x ) / object.nodeUniform21.w ), ( ( nodeVar51.y / ( object.nodeUniform21.w * object.nodeUniform21.z ) ) + nodeConst5 ), ( ( nodeVar51.z - nodeConst4.y ) / object.nodeUniform21.w ) ) + float3( 29.0, 13.0, 7.0 ) ), 20.0 ) / 0.22 ) * sqrt( object.nodeUniform22.w ) );

					if (( ( nodeVar53 > 0.0 ) )) {

						let nodeConst6 = tsl_mod_vec2( object.nodeUniform23, ( float2( 20.0, 20.0 ) * float2( object.nodeUniform21.x ) ) );
						nodeVar55 = float3( ( ( nodeVar51.x - nodeConst6.x ) / object.nodeUniform21.x ), ( ( nodeVar51.y / ( object.nodeUniform21.x * object.nodeUniform21.z ) ) + nodeConst5 ), ( ( nodeVar51.z - nodeConst6.y ) / object.nodeUniform21.x ) );

						if (( ( object.nodeUniform25.y > 0.0 ) )) {

							nodeVar55 = ( nodeVar55 + ( float3( cloudPerlin3( ( nodeVar55 + float3( 5.0, 31.0, 17.0 ) ), 20.0 ), 0.0, cloudPerlin3( ( nodeVar55 + float3( 23.0, 3.0, 41.0 ) ), 20.0 ) ) * float3( ( object.nodeUniform25.y / 0.22 ) ) ) );
							

						}

						nodeVar54 = ( nodeVar54 + ( fogField( nodeVar55, 20.0, object.nodeUniform25.x ) * nodeVar53 ) );
						

					}

					

				}

				nodeVar56 = lerp( object.nodeUniform22.x, object.nodeUniform22.y, smoothstep( 0.0, 1.0, clamp( ( nodeVar51.y / object.nodeUniform22.z ), 0.0, 1.0 ) ) );
				nodeVar50 = lerp( 1.0, ( max( ( ( nodeVar54 / sqrt( ( object.nodeUniform22.w + ( nodeVar53 * nodeVar53 ) ) ) ) - nodeVar56 ), 0.0 ) / ( ( exp( ( ( nodeVar56 * nodeVar56 ) * -0.5 ) ) * 0.3989 ) - ( nodeVar56 / ( exp( ( nodeVar56 * 1.702 ) ) + 1.0 ) ) ) ), ( object.nodeUniform21.y * nodeVar52 ) );
				

			}

			nodeVar57 = max( ( nodeVar48 + ( nodeVar49 * ( nodeVar50 - 1.0 ) ) ), 0.0 );
			nodeVar41 = ( nodeVar41 + ( nodeVar47 * nodeVar48 ) );
			nodeVar42 = ( nodeVar42 + ( nodeVar47 * nodeVar57 ) );
			nodeVar58 = ( object.nodeUniform8 * float3( ( nodeVar47 * nodeVar57 ) ) );
			nodeVar59 = ( ( float3( 1.0, 1.0, 1.0 ) - nodeVar39 ) * ( nodeVar58 * float3( hazeExpShare( nodeVar58.x ), hazeExpShare( nodeVar58.y ), hazeExpShare( nodeVar58.z ) ) ) );
			nodeVar60 = textureLoad( nodeUniform26, int3( nodeVar0, nodeVar1, i ), uint( 0u ) );
			nodeVar61 = nodeVar60;
			nodeVar62 = ( nodeVar61.x * object.nodeUniform27 );
			nodeVar63 = ( ( nodeVar44 + nodeVar46 ) * 0.5 );
			nodeVar64 = ( max( nodeVar63, 0.0 ) / 1000.0 );
			nodeVar65 = float3( 0.0, 0.0, 0.0 );
			nodeVar66 = ( max( nodeVar64, 0.002 ) + 6360.0 );
			nodeVar67 = atmoMuTexel( max( lerp( nodeVar3.y, 0.5, object.nodeUniform7 ), ( ( - sqrt( max( ( 1.0 - ( 40449600.0 / ( nodeVar66 * nodeVar66 ) ) ), 0.0 ) ) ) + 0.000001 ) ), nodeVar66, 128.0 );
			nodeVar68 = atmoBsplineTaps( nodeVar67.x );
			nodeVar69 = ( clamp( nodeVar68.x, nodeVar67.y, nodeVar67.z ) / 128.0 );
			nodeVar70 = ( clamp( nodeVar68.y, nodeVar67.y, nodeVar67.z ) / 128.0 );
			nodeVar71 = atmoBsplineTaps( ( ( sqrt( clamp( ( ( nodeVar64 - 0.002 ) / ( object.nodeUniform28 - 0.002 ) ), 0.0, 1.0 ) ) * 15.0 ) + 0.5 ) );
			nodeVar72 = ( ( clamp( nodeVar71.x, 0.5, 15.5 ) + 0.0 ) / 32.0 );
			nodeVar73 = ( ( clamp( nodeVar71.y, 0.5, 15.5 ) + 0.0 ) / 32.0 );
			let nodeConst7 = float2( nodeVar70, nodeVar73 );
			nodeVar74 = textureSampleLevel( nodeUniform29, nodeUniform29_sampler, nodeConst7, 0.0 );
			let nodeConst8 = float2( nodeVar69, nodeVar73 );
			nodeVar75 = textureSampleLevel( nodeUniform29, nodeUniform29_sampler, nodeConst8, 0.0 );
			let nodeConst9 = float2( nodeVar70, nodeVar72 );
			nodeVar76 = textureSampleLevel( nodeUniform29, nodeUniform29_sampler, nodeConst9, 0.0 );
			let nodeConst10 = float2( nodeVar69, nodeVar72 );
			nodeVar77 = textureSampleLevel( nodeUniform29, nodeUniform29_sampler, nodeConst10, 0.0 );
			nodeVar78 = lerp( lerp( nodeVar74, nodeVar75, nodeVar68.z ), lerp( nodeVar76, nodeVar77, nodeVar68.z ), nodeVar71.z );
			let nodeConst11 = float2( nodeVar70, nodeVar73 );
			nodeVar79 = textureSampleLevel( nodeUniform30, nodeUniform30_sampler, nodeConst11, 0.0 ).xy;
			let nodeConst12 = float2( nodeVar69, nodeVar73 );
			nodeVar80 = textureSampleLevel( nodeUniform30, nodeUniform30_sampler, nodeConst12, 0.0 ).xy;
			let nodeConst13 = float2( nodeVar70, nodeVar72 );
			nodeVar81 = textureSampleLevel( nodeUniform30, nodeUniform30_sampler, nodeConst13, 0.0 ).xy;
			let nodeConst14 = float2( nodeVar69, nodeVar72 );
			nodeVar82 = textureSampleLevel( nodeUniform30, nodeUniform30_sampler, nodeConst14, 0.0 ).xy;
			nodeVar83 = lerp( lerp( nodeVar79, nodeVar80, nodeVar68.z ), lerp( nodeVar81, nodeVar82, nodeVar68.z ), nodeVar71.z );
			nodeVar84 = ( nodeVar78.xyz * float3( nodeVar19 ) );
			let nodeConst15 = ( float3( nodeVar78.w, nodeVar83.x, nodeVar83.y ) * float3( nodeVar18 ) );
			nodeVar65 = ( nodeVar65 + ( ( ( ( lerp( nodeVar84, float3( dot( nodeVar84, float3( 0.2126, 0.7152, 0.0722 ) ) ), object.nodeUniform31 ) * ( ( ( ( object.nodeUniform32 * float3( nodeVar61.y ) ) * float3( nodeVar16 ) ) * float3( nodeVar17 ) ) + ( object.nodeUniform33 * float3( nodeVar62 ) ) ) ) * float3( nodeVar15 ) ) * float3( object.nodeUniform34.x ) ) + ( ( ( lerp( nodeConst15, float3( dot( nodeConst15, float3( 0.2126, 0.7152, 0.0722 ) ) ), object.nodeUniform31 ) * object.nodeUniform35 ) * float3( nodeVar62 ) ) * float3( object.nodeUniform34.y ) ) ) );
			nodeVar85 = ( max( nodeVar64, 0.002 ) + 6360.0 );
			nodeVar86 = atmoMuTexel( max( object.nodeUniform17.y, ( ( - sqrt( max( ( 1.0 - ( 40449600.0 / ( nodeVar85 * nodeVar85 ) ) ), 0.0 ) ) ) + 0.000001 ) ), nodeVar85, 128.0 );
			nodeVar87 = atmoBsplineTaps( nodeVar86.x );
			nodeVar88 = ( clamp( nodeVar87.x, nodeVar86.y, nodeVar86.z ) / 128.0 );
			nodeVar89 = ( clamp( nodeVar87.y, nodeVar86.y, nodeVar86.z ) / 128.0 );
			nodeVar90 = atmoBsplineTaps( ( ( sqrt( clamp( ( ( nodeVar64 - 0.002 ) / ( object.nodeUniform28 - 0.002 ) ), 0.0, 1.0 ) ) * 15.0 ) + 0.5 ) );
			nodeVar91 = ( ( clamp( nodeVar90.x, 0.5, 15.5 ) + 16.0 ) / 32.0 );
			nodeVar92 = ( ( clamp( nodeVar90.y, 0.5, 15.5 ) + 16.0 ) / 32.0 );
			let nodeConst16 = float2( nodeVar89, nodeVar92 );
			nodeVar93 = textureSampleLevel( nodeUniform29, nodeUniform29_sampler, nodeConst16, 0.0 );
			let nodeConst17 = float2( nodeVar88, nodeVar92 );
			nodeVar94 = textureSampleLevel( nodeUniform29, nodeUniform29_sampler, nodeConst17, 0.0 );
			let nodeConst18 = float2( nodeVar89, nodeVar91 );
			nodeVar95 = textureSampleLevel( nodeUniform29, nodeUniform29_sampler, nodeConst18, 0.0 );
			let nodeConst19 = float2( nodeVar88, nodeVar91 );
			nodeVar96 = textureSampleLevel( nodeUniform29, nodeUniform29_sampler, nodeConst19, 0.0 );
			nodeVar97 = lerp( lerp( nodeVar93, nodeVar94, nodeVar87.z ), lerp( nodeVar95, nodeVar96, nodeVar87.z ), nodeVar90.z );
			let nodeConst20 = float2( nodeVar89, nodeVar92 );
			nodeVar98 = textureSampleLevel( nodeUniform30, nodeUniform30_sampler, nodeConst20, 0.0 ).xy;
			let nodeConst21 = float2( nodeVar88, nodeVar92 );
			nodeVar99 = textureSampleLevel( nodeUniform30, nodeUniform30_sampler, nodeConst21, 0.0 ).xy;
			let nodeConst22 = float2( nodeVar89, nodeVar91 );
			nodeVar100 = textureSampleLevel( nodeUniform30, nodeUniform30_sampler, nodeConst22, 0.0 ).xy;
			let nodeConst23 = float2( nodeVar88, nodeVar91 );
			nodeVar101 = textureSampleLevel( nodeUniform30, nodeUniform30_sampler, nodeConst23, 0.0 ).xy;
			nodeVar102 = lerp( lerp( nodeVar98, nodeVar99, nodeVar87.z ), lerp( nodeVar100, nodeVar101, nodeVar87.z ), nodeVar90.z );
			nodeVar103 = ( ( nodeVar97.xyz * float3( object.nodeUniform36 ) ) * float3( nodeVar28 ) );
			let nodeConst24 = smoothstep( 200.0, 2000.0, ( ( nodeVar43 + nodeVar45 ) * 0.5 ) );
			let nodeConst25 = ( ( float3( nodeVar97.w, nodeVar102.x, nodeVar102.y ) * float3( object.nodeUniform40 ) ) * float3( nodeVar27 ) );
			nodeVar65 = ( nodeVar65 + ( ( ( ( lerp( nodeVar103, float3( dot( nodeVar103, float3( 0.2126, 0.7152, 0.0722 ) ) ), object.nodeUniform31 ) * ( ( ( ( ( object.nodeUniform37 + ( ( object.nodeUniform38 - object.nodeUniform37 ) * float3( nodeConst24 ) ) ) * float3( nodeVar61.y ) ) * float3( 1.0 ) ) * float3( nodeVar26 ) ) + ( object.nodeUniform39 * float3( nodeVar62 ) ) ) ) * float3( nodeVar25 ) ) * float3( object.nodeUniform34.x ) ) + ( ( ( lerp( nodeConst25, float3( dot( nodeConst25, float3( 0.2126, 0.7152, 0.0722 ) ) ), object.nodeUniform31 ) * object.nodeUniform41 ) * float3( nodeVar62 ) ) * float3( object.nodeUniform34.y ) ) ) );
			nodeVar104 = 0.0;

			if (( ( ( object.nodeUniform21.y > 0.0 ) && ( nodeVar51.y < nodeVar36 ) ) )) {

				nodeVar105 = ( nodeVar51 + ( nodeVar35 * float3( 4.0 ) ) );
				nodeVar106 = clamp( ( 1.5 - ( 0.0 / object.nodeUniform21.w ) ), 0.0, 1.0 );
				nodeVar107 = ( clamp( ( 1.5 - ( 0.0 / object.nodeUniform21.x ) ), 0.0, 1.0 ) * sqrt( ( 1.0 - object.nodeUniform22.w ) ) );
				nodeVar108 = 0.0;

				if (( ( nodeVar106 > 0.0 ) )) {

					let nodeConst26 = tsl_mod_vec2( object.nodeUniform23, ( float2( 20.0, 20.0 ) * float2( object.nodeUniform21.w ) ) );
					let nodeConst27 = ( object.nodeUniform24 * 0.19999999999999998 );
					nodeVar108 = ( ( cloudPerlin3( ( float3( ( ( nodeVar105.x - nodeConst26.x ) / object.nodeUniform21.w ), ( ( nodeVar105.y / ( object.nodeUniform21.w * object.nodeUniform21.z ) ) + nodeConst27 ), ( ( nodeVar105.z - nodeConst26.y ) / object.nodeUniform21.w ) ) + float3( 29.0, 13.0, 7.0 ) ), 20.0 ) / 0.22 ) * sqrt( object.nodeUniform22.w ) );

					if (( ( nodeVar107 > 0.0 ) )) {

						let nodeConst28 = tsl_mod_vec2( object.nodeUniform23, ( float2( 20.0, 20.0 ) * float2( object.nodeUniform21.x ) ) );
						nodeVar109 = float3( ( ( nodeVar105.x - nodeConst28.x ) / object.nodeUniform21.x ), ( ( nodeVar105.y / ( object.nodeUniform21.x * object.nodeUniform21.z ) ) + nodeConst27 ), ( ( nodeVar105.z - nodeConst28.y ) / object.nodeUniform21.x ) );

						if (( ( object.nodeUniform25.y > 0.0 ) )) {

							nodeVar109 = ( nodeVar109 + ( float3( cloudPerlin3( ( nodeVar109 + float3( 5.0, 31.0, 17.0 ) ), 20.0 ), 0.0, cloudPerlin3( ( nodeVar109 + float3( 23.0, 3.0, 41.0 ) ), 20.0 ) ) * float3( ( object.nodeUniform25.y / 0.22 ) ) ) );
							

						}

						nodeVar108 = ( nodeVar108 + ( fogField( nodeVar109, 20.0, object.nodeUniform25.x ) * nodeVar107 ) );
						

					}

					

				}

				nodeVar110 = lerp( object.nodeUniform22.x, object.nodeUniform22.y, smoothstep( 0.0, 1.0, clamp( ( nodeVar105.y / object.nodeUniform22.z ), 0.0, 1.0 ) ) );
				nodeVar104 = ( nodeVar104 + ( ( hazeMeanExtinction( nodeVar105.y, nodeVar105.y, float3( 0.0, 1000.0, 1000000000.0 ), object.nodeUniform11 ) * ( lerp( 1.0, ( max( ( ( nodeVar108 / sqrt( ( object.nodeUniform22.w + ( nodeVar107 * nodeVar107 ) ) ) ) - nodeVar110 ), 0.0 ) / ( ( exp( ( ( nodeVar110 * nodeVar110 ) * -0.5 ) ) * 0.3989 ) - ( nodeVar110 / ( exp( ( nodeVar110 * 1.702 ) ) + 1.0 ) ) ) ), ( object.nodeUniform21.y * nodeVar106 ) ) - 1.0 ) ) * 8.0 ) );
				nodeVar111 = ( nodeVar51 + ( nodeVar35 * float3( 14.0 ) ) );
				nodeVar112 = clamp( ( 1.5 - ( 0.0 / object.nodeUniform21.w ) ), 0.0, 1.0 );
				nodeVar113 = ( clamp( ( 1.5 - ( 0.0 / object.nodeUniform21.x ) ), 0.0, 1.0 ) * sqrt( ( 1.0 - object.nodeUniform22.w ) ) );
				nodeVar114 = 0.0;

				if (( ( nodeVar112 > 0.0 ) )) {

					let nodeConst29 = tsl_mod_vec2( object.nodeUniform23, ( float2( 20.0, 20.0 ) * float2( object.nodeUniform21.w ) ) );
					let nodeConst30 = ( object.nodeUniform24 * 0.19999999999999998 );
					nodeVar114 = ( ( cloudPerlin3( ( float3( ( ( nodeVar111.x - nodeConst29.x ) / object.nodeUniform21.w ), ( ( nodeVar111.y / ( object.nodeUniform21.w * object.nodeUniform21.z ) ) + nodeConst30 ), ( ( nodeVar111.z - nodeConst29.y ) / object.nodeUniform21.w ) ) + float3( 29.0, 13.0, 7.0 ) ), 20.0 ) / 0.22 ) * sqrt( object.nodeUniform22.w ) );

					if (( ( nodeVar113 > 0.0 ) )) {

						let nodeConst31 = tsl_mod_vec2( object.nodeUniform23, ( float2( 20.0, 20.0 ) * float2( object.nodeUniform21.x ) ) );
						nodeVar115 = float3( ( ( nodeVar111.x - nodeConst31.x ) / object.nodeUniform21.x ), ( ( nodeVar111.y / ( object.nodeUniform21.x * object.nodeUniform21.z ) ) + nodeConst30 ), ( ( nodeVar111.z - nodeConst31.y ) / object.nodeUniform21.x ) );

						if (( ( object.nodeUniform25.y > 0.0 ) )) {

							nodeVar115 = ( nodeVar115 + ( float3( cloudPerlin3( ( nodeVar115 + float3( 5.0, 31.0, 17.0 ) ), 20.0 ), 0.0, cloudPerlin3( ( nodeVar115 + float3( 23.0, 3.0, 41.0 ) ), 20.0 ) ) * float3( ( object.nodeUniform25.y / 0.22 ) ) ) );
							

						}

						nodeVar114 = ( nodeVar114 + ( fogField( nodeVar115, 20.0, object.nodeUniform25.x ) * nodeVar113 ) );
						

					}

					

				}

				nodeVar116 = lerp( object.nodeUniform22.x, object.nodeUniform22.y, smoothstep( 0.0, 1.0, clamp( ( nodeVar111.y / object.nodeUniform22.z ), 0.0, 1.0 ) ) );
				nodeVar104 = ( nodeVar104 + ( ( hazeMeanExtinction( nodeVar111.y, nodeVar111.y, float3( 0.0, 1000.0, 1000000000.0 ), object.nodeUniform11 ) * ( lerp( 1.0, ( max( ( ( nodeVar114 / sqrt( ( object.nodeUniform22.w + ( nodeVar113 * nodeVar113 ) ) ) ) - nodeVar116 ), 0.0 ) / ( ( exp( ( ( nodeVar116 * nodeVar116 ) * -0.5 ) ) * 0.3989 ) - ( nodeVar116 / ( exp( ( nodeVar116 * 1.702 ) ) + 1.0 ) ) ) ), ( object.nodeUniform21.y * nodeVar112 ) ) - 1.0 ) ) * 12.0 ) );
				

			}

			let nodeConst32 = ( nodeVar30 * float3( ( object.nodeUniform7 + ( ( object.nodeUniform42 - object.nodeUniform7 ) * nodeConst24 ) ) ) );
			let nodeConst33 = ( nodeVar84 * object.nodeUniform32 );
			nodeVar117 = lerp( ( ( nodeVar65 * float3( ( object.nodeUniform5.z * object.nodeUniform5.x ) ) ) + ( ( lerp( nodeConst32, ( lerp( ( nodeConst33 / float3( max( dot( nodeConst33, float3( 0.2126, 0.7152, 0.0722 ) ), 1e-12 ) ) ), float3( 1.0, 1.0, 1.0 ), object.nodeUniform43 ) * float3( dot( nodeConst32, float3( 0.2126, 0.7152, 0.0722 ) ) ) ), object.nodeUniform12 ) * float3( nodeVar61.y ) ) * float3( object.nodeUniform5.x ) ) ), ( ( ( object.nodeUniform35 * object.engineFogSun * float3( ( nodeVar62 * hazeDropletPhase( nodeVar31, max( ( ( ( ( object.nodeUniform8.y * max( ( nodeVar33 - nodeVar51.y ), 1.0 ) ) * hazeMeanExtinction( nodeVar51.y, nodeVar33, float3( 0.0, 1000.0, 1000000000.0 ), object.nodeUniform11 ) ) / nodeVar32 ) + ( object.nodeUniform8.y * nodeVar104 ) ), 0.0 ), object.nodeUniform44, object.nodeUniform45 ) ) ) ) + ( nodeVar34 * float3( nodeVar61.y ) ) ) * float3( object.nodeUniform5.x ) ), ( object.nodeUniform46 * clamp( ( ( nodeVar49 * nodeVar50 ) / max( nodeVar57, 1e-30 ) ), 0.0, 1.0 ) ) );
			nodeVar39 = ( nodeVar39 + nodeVar59 );
			nodeVar118 = bandToDisplay( nodeVar39, object.nodeUniform47 );
			nodeVar38 = ( nodeVar38 + ( nodeVar117 * ( nodeVar118 - nodeVar40 ) ) );
			nodeVar40 = nodeVar118;

			if (( ( object.nodeUniform49.w == 1.0 ) )) {

				nodeVar119 = float3( ( ( nodeVar61.x * dot( object.nodeUniform50, float3( 0.2126, 0.7152, 0.0722 ) ) ) * 0.05729577951308232 ) );

			} else {


				if (( ( nodeVar40.y > 1e-20 ) )) {

					nodeVar120 = ( nodeVar38 / max( nodeVar40, float3( 1e-20, 1e-20, 1e-20 ) ) );

				} else {

					nodeVar120 = nodeVar117;

				}

				nodeVar119 = nodeVar120;

			}


			if (( ( nodeVar41 > 1e-30 ) )) {

				nodeVar121 = ( nodeVar42 / max( nodeVar41, 1e-30 ) );

			} else {

				nodeVar121 = 1.0;

			}

			textureStore( nodeUniform48, uint3( int3( nodeVar0, nodeVar1, i ) ), float4( min( ( ( nodeVar119 * float3( object.nodeUniform51 ) ) * float3( object.nodeUniform52 ) ), float3( 65504.0, 65504.0, 65504.0 ) ), nodeVar121 ) );
			nodeVar43 = nodeVar45;
			nodeVar44 = nodeVar46;

		}

		

	}
}
