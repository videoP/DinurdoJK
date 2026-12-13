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
    float nodeUniform1;
    float nodeUniform2;
    float3 nodeUniform5;
    float3 nodeUniform6;
    float nodeUniform7;
    float nodeUniform8;
    float nodeUniform9;
    float nodeUniform10;
    float nodeUniform11;
    float3 nodeUniform12;
    float nodeUniform13;
    float nodeUniform14;
    float nodeUniform15;
    float3 nodeUniform16;
    float nodeUniform17;
    float3x3 nodeUniform19;
    float nodeUniform20;
    float nodeUniform21;
    float3 nodeUniform22;
    float nodeUniform24;
    float nodeUniform25;
    float nodeUniform26;
    float nodeUniform27;
    float nodeUniform28;
    float nodeUniform29;
    float nodeUniform30;
    float nodeUniform31;
    float nodeUniform32;
    float nodeUniform33;
    float nodeUniform34;
    float nodeUniform35;
    float nodeUniform36;
    float nodeUniform37;
    float4 nodeUniform38;
    float nodeUniform39;
    float3 nodeUniform40;
    float nodeUniform41;
    float nodeUniform42;
    float3 nodeUniform43;
    float nodeUniform44;
    float nodeUniform45;
    float4x4 nodeUniform48;
};

static OutputStruct output = (OutputStruct)0;

[[vk::binding(0, 1)]] SamplerState nodeUniform0_sampler : register(s0, space1);

[[vk::binding(1, 1)]] Texture2D<float4> nodeUniform0 : register(t1, space1);

[[vk::binding(3, 1)]] SamplerState nodeUniform3_sampler : register(s3, space1);

[[vk::binding(4, 1)]] Texture2D<float4> nodeUniform3 : register(t4, space1);

[[vk::binding(5, 1)]] SamplerState nodeUniform4_sampler : register(s5, space1);

[[vk::binding(6, 1)]] Texture2D<float4> nodeUniform4 : register(t6, space1);

[[vk::binding(7, 1)]] Texture2D<float4> nodeUniform18 : register(t7, space1);

[[vk::binding(8, 1)]] StructuredBuffer<float4> cloudColumnTopRead : register(t8, space1);

uint djk_length_cloudColumnTopRead() { uint n, stride; cloudColumnTopRead.GetDimensions(n,stride); return n; }

[[vk::binding(2, 1)]] ConstantBuffer<objectStruct> object : register(b2, space1);

static float3 nodeVar0 = (float3)0;

static float4 nodeVar1 = (float4)0;

static float4 nodeVar2 = (float4)0;

static float4 nodeVar3 = (float4)0;

static float3 nodeVar4 = (float3)0;

static float3 nodeVar5 = (float3)0;

static float nodeVar6 = (float)0;

static float nodeVar7 = (float)0;

static float4 nodeVar8 = (float4)0;

static float4 nodeVar9 = (float4)0;

static float4 nodeVar10 = (float4)0;

static float2 nodeVar11 = (float2)0;

static float2 nodeVar12 = (float2)0;

static float2 nodeVar13 = (float2)0;

static float nodeVar14 = (float)0;

static float3 nodeVar15 = (float3)0;

static float3 nodeVar16 = (float3)0;

static float nodeVar17 = (float)0;

static float nodeVar18 = (float)0;

static float4 nodeVar19 = (float4)0;

static float4 nodeVar20 = (float4)0;

static float4 nodeVar21 = (float4)0;

static float2 nodeVar22 = (float2)0;

static float2 nodeVar23 = (float2)0;

static float2 nodeVar24 = (float2)0;

static float nodeVar25 = (float)0;

static float3 nodeVar26 = (float3)0;

static float4 nodeVar27 = (float4)0;

static float3 nodeVar28 = (float3)0;

static float nodeVar29 = (float)0;

static float3 nodeVar30 = (float3)0;

static float3 nodeVar31 = (float3)0;

float3 equirectToDir(float2 q);

float3 atmoMuTexel(float mu, float r, float n);

float3 atmoBsplineTaps(float c);

float atmoSkyRayleighPhase(float nu, float k);

float atmoPolariser(float nu, float p);

float atmoCornetteShanks(float nu, float g);

float atmoSkyShadow(float3 dir, float3 light, float depth, float softness);

float deckPattern(float3 d, float3 local, float3 deck, float djk_flat);

float3 deckGlow(float3 d, float3 deck, float opacity, float3 sunDir, float3 moonDir, float3 tint, float4 shares, float4 form, float pattern);

float3 lendLand(float3 light, float4 tint, float gain);

float3 skySeaPanorama(float3 d, float3 clearSky, float3 sea);


float3 equirectToDir(float2 q) {
float nodeVar0 = (float)0;
	float nodeVar1 = (float)0;

	nodeVar0 = ( ( q.x - 0.5 ) * 6.283185307179586 );
	nodeVar1 = ( ( q.y - 0.5 ) * 3.141592653589793 );

	return float3( ( cos( nodeVar1 ) * cos( nodeVar0 ) ), sin( nodeVar1 ), ( cos( nodeVar1 ) * sin( nodeVar0 ) ) );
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


float deckPattern(float3 d, float3 local, float3 deck, float djk_flat) {
float nodeVar0 = (float)0;

	nodeVar0 = ( ( max( d.y, 0.0 ) * 0.8571428571428571 ) + 0.42857142857142855 );

	return clamp( ( dot( local, float3( 0.2126, 0.7152, 0.0722 ) ) / max( ( dot( deck, float3( 0.2126, 0.7152, 0.0722 ) ) * ( nodeVar0 + ( ( 1.0 - nodeVar0 ) * djk_flat ) ) ), 1e-20 ) ), 0.000001, 4.0 );
}


float3 deckGlow(float3 d, float3 deck, float opacity, float3 sunDir, float3 moonDir, float3 tint, float4 shares, float4 form, float pattern) {
let nodeConst0 = dot( d, moonDir );
	let nodeConst1 = dot( d, sunDir );

	return ( ( deck * lerp( float3( ( ( ( ( 1.0 - ( form.x * form.x ) ) / pow( max( ( ( 1.0 + ( form.x * form.x ) ) - ( ( nodeConst0 * form.x ) * 2.0 ) ), 0.0001 ), 1.5 ) ) * form.y ) + ( ( ( 1.0 - ( form.z * form.z ) ) / pow( max( ( ( 1.0 + ( form.z * form.z ) ) - ( ( nodeConst0 * form.z ) * 2.0 ) ), 0.0001 ), 1.5 ) ) * form.w ) ) ), ( tint * float3( ( ( ( ( 1.0 - ( form.x * form.x ) ) / pow( max( ( ( 1.0 + ( form.x * form.x ) ) - ( ( nodeConst1 * form.x ) * 2.0 ) ), 0.0001 ), 1.5 ) ) * form.y ) + ( ( ( 1.0 - ( form.z * form.z ) ) / pow( max( ( ( 1.0 + ( form.z * form.z ) ) - ( ( nodeConst1 * form.z ) * 2.0 ) ), 0.0001 ), 1.5 ) ) * form.w ) ) ) ), shares.y ) ) * float3( ( ( ( shares.x * shares.z ) * opacity ) * pow( pattern, shares.w ) ) ) );
}


float3 lendLand(float3 light, float4 tint, float gain) {
return ( lerp( light, ( tint.xyz * float3( dot( light, float3( 0.2126, 0.7152, 0.0722 ) ) ) ), tint.w ) * float3( gain ) );
}


float3 skySeaPanorama(float3 d, float3 clearSky, float3 sea) {
float nodeVar0 = (float)0;
	float nodeVar1 = (float)0;
	float nodeVar2 = (float)0;

	nodeVar0 = clamp( abs( d.y ), 0.0, 1.0 );
	nodeVar1 = sqrt( ( ( nodeVar0 * nodeVar0 ) + 0.7768889999999999 ) );

	if (( ( d.y >= 0.0 ) )) {

		nodeVar2 = 1.0;

	} else {

		let nodeConst0 = ( ( nodeVar1 - nodeVar0 ) / ( nodeVar1 + nodeVar0 ) );
		let nodeConst1 = ( ( ( nodeVar0 * ( nodeVar1 + nodeVar0 ) ) - 1.0 ) / ( ( nodeVar0 * ( nodeVar1 - nodeVar0 ) ) + 1.0 ) );
		nodeVar2 = ( ( ( nodeConst0 * nodeConst0 ) * ( ( nodeConst1 * nodeConst1 ) + 1.0 ) ) * 0.5 );

	}


	return lerp( sea, clearSky, nodeVar2 );
}


[shader("fragment")]
OutputStruct main([[vk::location(0)]] float2 nodeVarying4 : TEXCOORD0) {
nodeVar0 = equirectToDir( nodeVarying4 );
	nodeVar1 = textureSampleLevel( nodeUniform0, nodeUniform0_sampler, float2( nodeVarying4.x, ( abs( ( nodeVarying4.y - 0.5 ) ) * 2.0 ) ), 0.0 );
	nodeVar2 = nodeVar1;
	nodeVar3 = float4( ( nodeVar2.xyz * float3( object.nodeUniform1 ) ), nodeVar2.w );
	let nodeConst0 = float3( nodeVar0.x, abs( nodeVar0.y ), nodeVar0.z );
	nodeVar4 = atmoMuTexel( nodeConst0.y, object.nodeUniform2, 512.0 );
	nodeVar5 = atmoBsplineTaps( nodeVar4.x );
	nodeVar6 = ( clamp( nodeVar5.x, nodeVar4.y, nodeVar4.z ) / 512.0 );
	nodeVar7 = ( clamp( nodeVar5.y, nodeVar4.y, nodeVar4.z ) / 512.0 );
	let nodeConst1 = float2( nodeVar7, 0.25 );
	nodeVar8 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst1, 0.0 );
	let nodeConst2 = float2( nodeVar6, 0.25 );
	nodeVar9 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst2, 0.0 );
	nodeVar10 = lerp( nodeVar8, nodeVar9, nodeVar5.z );
	let nodeConst3 = float2( nodeVar7, 0.25 );
	nodeVar11 = textureSampleLevel( nodeUniform4, nodeUniform4_sampler, nodeConst3, 0.0 ).xy;
	let nodeConst4 = float2( nodeVar6, 0.25 );
	nodeVar12 = textureSampleLevel( nodeUniform4, nodeUniform4_sampler, nodeConst4, 0.0 ).xy;
	nodeVar13 = lerp( nodeVar11, nodeVar12, nodeVar5.z );
	nodeVar14 = dot( nodeConst0, object.nodeUniform5 );
	nodeVar15 = atmoMuTexel( nodeConst0.y, object.nodeUniform2, 512.0 );
	nodeVar16 = atmoBsplineTaps( nodeVar15.x );
	nodeVar17 = ( clamp( nodeVar16.x, nodeVar15.y, nodeVar15.z ) / 512.0 );
	nodeVar18 = ( clamp( nodeVar16.y, nodeVar15.y, nodeVar15.z ) / 512.0 );
	let nodeConst5 = float2( nodeVar18, 0.75 );
	nodeVar19 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst5, 0.0 );
	let nodeConst6 = float2( nodeVar17, 0.75 );
	nodeVar20 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst6, 0.0 );
	nodeVar21 = lerp( nodeVar19, nodeVar20, nodeVar16.z );
	let nodeConst7 = float2( nodeVar18, 0.75 );
	nodeVar22 = textureSampleLevel( nodeUniform4, nodeUniform4_sampler, nodeConst7, 0.0 ).xy;
	let nodeConst8 = float2( nodeVar17, 0.75 );
	nodeVar23 = textureSampleLevel( nodeUniform4, nodeUniform4_sampler, nodeConst8, 0.0 ).xy;
	nodeVar24 = lerp( nodeVar22, nodeVar23, nodeVar16.z );
	nodeVar25 = dot( nodeConst0, object.nodeUniform6 );
	nodeVar26 = ( ( ( ( ( ( nodeVar10.xyz * float3( ( atmoSkyRayleighPhase( nodeVar14, object.nodeUniform7 ) * atmoPolariser( nodeVar14, object.nodeUniform8 ) ) ) ) + ( float3( nodeVar10.w, nodeVar13.x, nodeVar13.y ) * float3( atmoCornetteShanks( nodeVar14, object.nodeUniform9 ) ) ) ) * float3( atmoSkyShadow( nodeConst0, object.nodeUniform5, object.nodeUniform10, ( object.nodeUniform11 * 0.017453292519943295 ) ) ) ) * object.nodeUniform12 ) * float3( object.nodeUniform13 ) ) + ( ( ( ( ( ( nodeVar21.xyz * float3( object.nodeUniform14 ) ) * float3( ( atmoSkyRayleighPhase( nodeVar25, object.nodeUniform7 ) * atmoPolariser( nodeVar25, object.nodeUniform8 ) ) ) ) + ( ( float3( nodeVar21.w, nodeVar24.x, nodeVar24.y ) * float3( object.nodeUniform15 ) ) * float3( atmoCornetteShanks( nodeVar25, object.nodeUniform9 ) ) ) ) * float3( atmoSkyShadow( nodeConst0, object.nodeUniform6, object.nodeUniform10, ( object.nodeUniform11 * 0.017453292519943295 ) ) ) ) * object.nodeUniform16 ) * float3( object.nodeUniform17 ) ) );
	nodeVar27 = textureLoad( nodeUniform18, int2( ( mul(float3( float2( int2( 0, 0 ) ), 1.0 ), object.nodeUniform19) ).xy ), uint( 0u ) );
	nodeVar28 = ( nodeVar27.xyz / float3( max( object.nodeUniform20, 0.000001 ) ) );
	nodeVar29 = deckPattern( nodeConst0, nodeVar3.xyz, nodeVar28, object.nodeUniform21 );
	nodeVar30 = ( nodeVar3.xyz + ( ( ( deckGlow( nodeConst0, nodeVar28, ( 1.0 - nodeVar3.w ), object.nodeUniform5, object.nodeUniform6, object.nodeUniform22, float4( cloudColumnTopRead[ 2u ].x, 1.0, object.nodeUniform24, 0.0 ), float4( object.nodeUniform25, object.nodeUniform26, 0.0, 0.0 ), nodeVar29 ) * float3( object.nodeUniform27 ) ) * float3( ( 1.0 - object.nodeUniform28 ) ) ) + ( deckGlow( nodeConst0, nodeVar28, ( 1.0 - nodeVar3.w ), object.nodeUniform5, object.nodeUniform6, object.nodeUniform22, float4( cloudColumnTopRead[ 2u ].x, cloudColumnTopRead[ 2u ].y, object.nodeUniform24, lerp( object.nodeUniform29, lerp( object.nodeUniform29, object.nodeUniform30, smoothstep( object.nodeUniform31, object.nodeUniform32, ( acos( clamp( dot( nodeConst0, object.nodeUniform5 ), -1.0, 1.0 ) ) * 57.29577951308232 ) ) ), ( object.nodeUniform33 * object.nodeUniform27 ) ) ), ( ( float4( 0.85, 0.45, 0.3, 0.48 ) * float4( ( 1.0 - object.nodeUniform27 ) ) ) + ( float4( object.nodeUniform34, object.nodeUniform35, object.nodeUniform36, object.nodeUniform37 ) * float4( object.nodeUniform27 ) ) ), nodeVar29 ) * float3( object.nodeUniform28 ) ) ) );
	nodeVar31 = ( ( nodeVar26 * float3( nodeVar3.w ) ) + nodeVar30 );

	

	output.color = float4( min( ( skySeaPanorama( nodeVar0, lendLand( ( nodeVar31 * float3( object.nodeUniform20 ) ), object.nodeUniform38, object.nodeUniform39 ), ( ( object.nodeUniform40 * float3( min( ( ( dot( nodeVar27.xyz, float3( 0.2126, 0.7152, 0.0722 ) ) + object.nodeUniform41 ) / object.nodeUniform42 ), 1.0 ) ) ) + object.nodeUniform43 ) ) * float3( object.nodeUniform44 ) ), float3( 32768.0, 32768.0, 32768.0 ) ), lerp( nodeVar3.w, nodeVar0.y, object.nodeUniform45 ) );

	return output;
}
