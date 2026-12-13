// Ponlai original display graph translation candidate.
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
    float3x3 nodeUniform1;
    float nodeUniform3;
    float nodeUniform4;
    float3x3 nodeUniform5;
    float nodeUniform6;
    float nodeUniform7;
    float nodeUniform8;
    float nodeUniform10;
    float nodeUniform11;
    float nodeUniform12;
    float nodeUniform13;
    float nodeUniform14;
    float nodeUniform15;
    float nodeUniform16;
    float nodeUniform17;
    float nodeUniform18;
    float3x3 nodeUniform19;
    float3x3 nodeUniform20;
    float3 nodeUniform21;
    float3 nodeUniform22;
    float nodeUniform25;
    float nodeUniform26;
    float nodeUniform27;
    float nodeUniform28;
    float nodeUniform29;
    float4x4 nodeUniform32;
};

static OutputStruct output = (OutputStruct)0;

[[vk::binding(0, 1)]] SamplerState nodeUniform0_sampler : register(s0, space1);

[[vk::binding(1, 1)]] Texture2D<float4> nodeUniform0 : register(t1, space1);

[[vk::binding(4, 1)]] Texture2D<float4> nodeUniform2 : register(t4, space1);

[[vk::binding(5, 1)]] SamplerState nodeUniform9_sampler : register(s5, space1);

[[vk::binding(6, 1)]] Texture2D<float4> nodeUniform9 : register(t6, space1);

[[vk::binding(7, 1)]] SamplerState nodeUniform23_sampler : register(s7, space1);

[[vk::binding(8, 1)]] Texture3D<float4> nodeUniform23 : register(t8, space1);

[[vk::binding(9, 1)]] SamplerState nodeUniform24_sampler : register(s9, space1);

[[vk::binding(10, 1)]] Texture3D<float4> nodeUniform24 : register(t10, space1);

[[vk::binding(2, 1)]] ConstantBuffer<objectStruct> object : register(b2, space1);

static float4 nodeVar0 = (float4)0;

static float4 nodeVar1 = (float4)0;

static float3 nodeVar2 = (float3)0;

static float nodeVar3 = (float)0;

static float nodeVar4 = (float)0;

static float nodeVar5 = (float)0;

static float2 nodeVar6 = (float2)0;

static float2 nodeVar7 = (float2)0;

static int2 nodeVar8 = (int2)0;

static int2 nodeVar9 = (int2)0;

static float2 nodeVar10 = (float2)0;

static float2 nodeVar11 = (float2)0;

static float2 nodeVar12 = (float2)0;

static float nodeVar13 = (float)0;

static float nodeVar14 = (float)0;

static float nodeVar15 = (float)0;

static float2 nodeVar16 = (float2)0;

static float2 nodeVar17 = (float2)0;

static float nodeVar18 = (float)0;

static float nodeVar19 = (float)0;

static float nodeVar20 = (float)0;

static float2 nodeVar21 = (float2)0;

static float2 nodeVar22 = (float2)0;

static float nodeVar23 = (float)0;

static float nodeVar24 = (float)0;

static float nodeVar25 = (float)0;

static float2 nodeVar26 = (float2)0;

static float2 nodeVar27 = (float2)0;

static float nodeVar28 = (float)0;

static float nodeVar29 = (float)0;

static float nodeVar30 = (float)0;

static float2 nodeVar31 = (float2)0;

static float2 nodeVar32 = (float2)0;

static float nodeVar33 = (float)0;

static float nodeVar34 = (float)0;

static float nodeVar35 = (float)0;

static float2 nodeVar36 = (float2)0;

static float2 nodeVar37 = (float2)0;

static float nodeVar38 = (float)0;

static float nodeVar39 = (float)0;

static float nodeVar40 = (float)0;

static float2 nodeVar41 = (float2)0;

static float2 nodeVar42 = (float2)0;

static float nodeVar43 = (float)0;

static float nodeVar44 = (float)0;

static float nodeVar45 = (float)0;

static float2 nodeVar46 = (float2)0;

static float2 nodeVar47 = (float2)0;

static float nodeVar48 = (float)0;

static float nodeVar49 = (float)0;

static float nodeVar50 = (float)0;

static float2 nodeVar51 = (float2)0;

static float2 nodeVar52 = (float2)0;

static float nodeVar53 = (float)0;

static float2 nodeVar54 = (float2)0;

static float2 nodeVar55 = (float2)0;

static float2 nodeVar56 = (float2)0;

static float2 nodeVar57 = (float2)0;

static float2 nodeVar58 = (float2)0;

static float2 nodeVar59 = (float2)0;

static float2 nodeVar60 = (float2)0;

static float2 nodeVar61 = (float2)0;

static float2 nodeVar62 = (float2)0;

static float2 nodeVar63 = (float2)0;

static float2 nodeVar64 = (float2)0;

static float2 nodeVar65 = (float2)0;

static float nodeVar66 = (float)0;

static float nodeVar67 = (float)0;

static float3 nodeVar68 = (float3)0;

static float3 nodeVar69 = (float3)0;

static float4 nodeVar70 = (float4)0;

static float4 nodeVar71 = (float4)0;

static float3 nodeVar72 = (float3)0;

static float3 nodeVar73 = (float3)0;

float tsl_mod_float(float x, float y);

float coolShare(float3 c, float coolFrom, float coolTo);

float3 nightGreenTurn(float3 c, float turn);

float3 toneCurve(float3 c, float3x3 input, float3x3 output, float3 num, float3 den);

float3 bt709(float3 l);


float tsl_mod_float(float x, float y) {
return x - y * floor( x / y );
}


float coolShare(float3 c, float coolFrom, float coolTo) {
return smoothstep( coolFrom, coolTo, ( ( c.z - c.x ) / max( ( max( max( c.x, c.y ), c.z ) - min( min( c.x, c.y ), c.z ) ), 0.000001 ) ) );
}


float3 nightGreenTurn(float3 c, float turn) {
float3 nodeVar0 = (float3)0;
	float nodeVar1 = (float)0;
	float nodeVar2 = (float)0;
	float nodeVar3 = (float)0;
	float nodeVar4 = (float)0;
	float nodeVar5 = (float)0;
	float nodeVar6 = (float)0;
	float nodeVar7 = (float)0;

	nodeVar0 = c;
	nodeVar1 = ( nodeVar0.x - ( ( nodeVar0.y + nodeVar0.z ) * 0.5 ) );
	nodeVar2 = ( ( nodeVar0.y - nodeVar0.z ) * 0.8660254037844386 );

	if (( ( ( abs( nodeVar1 ) + abs( nodeVar2 ) ) > 1e-7 ) )) {

		nodeVar3 = nodeVar1;

	} else {

		nodeVar3 = 1.0;

	}

	let nodeConst0 = max( nodeVar0.x, max( nodeVar0.y, nodeVar0.z ) );
	nodeVar4 = ( ( ( 1.0 - smoothstep( 0.0, 0.9599310885968813, abs( ( tsl_mod_float( ( ( atan2( nodeVar2, nodeVar3 ) - 1.8325957145940461 ) + 3.141592653589793 ), 6.283185307179586 ) - 3.141592653589793 ) ) ) ) * smoothstep( 0.04, 0.3, ( ( nodeConst0 - min( nodeVar0.x, min( nodeVar0.y, nodeVar0.z ) ) ) / max( nodeConst0, 0.00001 ) ) ) ) * turn );
	nodeVar5 = ( ( nodeVar1 * cos( nodeVar4 ) ) - ( nodeVar2 * sin( nodeVar4 ) ) );
	nodeVar6 = ( ( nodeVar1 * sin( nodeVar4 ) ) + ( nodeVar2 * cos( nodeVar4 ) ) );
	nodeVar7 = ( ( ( nodeVar0.x + nodeVar0.y ) + nodeVar0.z ) / 3.0 );

	return max( float3( ( nodeVar7 + ( nodeVar5 * 0.6666666666666666 ) ), ( ( nodeVar7 - ( nodeVar5 / 3.0 ) ) + ( nodeVar6 * 0.5773502691896258 ) ), ( ( nodeVar7 - ( nodeVar5 / 3.0 ) ) - ( nodeVar6 * 0.5773502691896258 ) ) ), float3( 0.0, 0.0, 0.0 ) );
}


float3 toneCurve(float3 c, float3x3 input, float3x3 output, float3 num, float3 den) {
float3 nodeVar0 = (float3)0;

	nodeVar0 = max( ( mul(c, input) ), float3( 0.0, 0.0, 0.0 ) );

	return clamp( ( mul(clamp( ( ( ( ( ( ( nodeVar0 * float3( num.x ) ) + float3( num.y ) ) * nodeVar0 ) + float3( num.z ) ) * nodeVar0 ) / ( ( ( ( ( ( nodeVar0 * float3( den.x ) ) + float3( den.y ) ) * nodeVar0 ) + float3( den.z ) ) * nodeVar0 ) + float3( 1.0 ) ) ), float3( 0.0 ), float3( 1.0 ) ), output) ), float3( 0.0 ), float3( 1.0 ) );
}


float3 bt709(float3 l) {
return lerp( ( l * float3( 4.5 ) ), ( ( pow( max( l, float3( 0.018, 0.018, 0.018 ) ), float3( 0.45, 0.45, 0.45 ) ) * float3( 1.099 ) ) - float3( 0.099 ) ), step( float3( 0.018, 0.018, 0.018 ), l ) );
}


[shader("fragment")]
OutputStruct main([[vk::location(0)]] float2 nodeVarying4 : TEXCOORD0) {
nodeVar0 = textureSample( nodeUniform0, nodeUniform0_sampler, ( mul(float3( nodeVarying4, 1.0 ), object.nodeUniform1) ).xy );
	nodeVar1 = textureLoad( nodeUniform2, int2( 0, 0 ), uint( 0u ) );
	nodeVar2 = ( nodeVar0.xyz * float3( ( exp2( nodeVar1.x ) / object.nodeUniform3 ) ) );
	nodeVar2 = ( nodeVar2 + ( ( float3( dot( nodeVar2, float3( 0.2126, 0.7152, 0.0722 ) ) ) - nodeVar2 ) * float3( ( object.nodeUniform4 * lerp( 1.0, coolShare( ( mul(nodeVar2, object.nodeUniform5) ), object.nodeUniform6, object.nodeUniform7 ), object.nodeUniform8 ) ) ) ) );
	nodeVar3 = ( log2( max( dot( nodeVar2, float3( 0.2126, 0.7152, 0.0722 ) ), 5.960464477539063e-8 ) ) - -2.473931188332412 );
	nodeVar4 = ( ( clamp( nodeVar3, -10.0, 6.0 ) - -10.0 ) / 0.25396825396825395 );
	nodeVar5 = min( floor( nodeVar4 ), 62.0 );
	nodeVar6 = clamp( ( ( nodeVarying4 * float2( 64.0, 32.0 ) ) - float2( 0.5 ) ), float2( 0.0, 0.0 ), float2( 63.0, 31.0 ) );
	nodeVar7 = floor( nodeVar6 );
	nodeVar8 = int2( nodeVar7 );
	nodeVar9 = int2( min( ( nodeVar7 + float2( 1.0 ) ), float2( 63.0, 31.0 ) ) );
	nodeVar10 = ( nodeVar6 - nodeVar7 );
	nodeVar11 = textureLoad( nodeUniform9, int2( nodeVar8.x, ( nodeVar8.y + ( int( ( nodeVar5 + 0.0 ) ) * 32 ) ) ), uint( 0u ) ).xy;
	nodeVar12 = nodeVar11;
	nodeVar13 = ( nodeVar12.y + 0.001 );
	nodeVar14 = ( nodeVar12.x / nodeVar13 );
	nodeVar15 = ( nodeVar12.y / nodeVar13 );
	nodeVar16 = textureLoad( nodeUniform9, int2( nodeVar9.x, ( nodeVar8.y + ( int( ( nodeVar5 + 0.0 ) ) * 32 ) ) ), uint( 0u ) ).xy;
	nodeVar17 = nodeVar16;
	nodeVar18 = ( nodeVar17.y + 0.001 );
	nodeVar19 = ( nodeVar17.x / nodeVar18 );
	nodeVar20 = ( nodeVar17.y / nodeVar18 );
	nodeVar21 = textureLoad( nodeUniform9, int2( nodeVar8.x, ( nodeVar9.y + ( int( ( nodeVar5 + 0.0 ) ) * 32 ) ) ), uint( 0u ) ).xy;
	nodeVar22 = nodeVar21;
	nodeVar23 = ( nodeVar22.y + 0.001 );
	nodeVar24 = ( nodeVar22.x / nodeVar23 );
	nodeVar25 = ( nodeVar22.y / nodeVar23 );
	nodeVar26 = textureLoad( nodeUniform9, int2( nodeVar9.x, ( nodeVar9.y + ( int( ( nodeVar5 + 0.0 ) ) * 32 ) ) ), uint( 0u ) ).xy;
	nodeVar27 = nodeVar26;
	nodeVar28 = ( nodeVar27.y + 0.001 );
	nodeVar29 = ( nodeVar27.x / nodeVar28 );
	nodeVar30 = ( nodeVar27.y / nodeVar28 );
	nodeVar31 = textureLoad( nodeUniform9, int2( nodeVar8.x, ( nodeVar8.y + ( int( ( nodeVar5 + 1.0 ) ) * 32 ) ) ), uint( 0u ) ).xy;
	nodeVar32 = nodeVar31;
	nodeVar33 = ( nodeVar32.y + 0.001 );
	nodeVar34 = ( nodeVar32.x / nodeVar33 );
	nodeVar35 = ( nodeVar32.y / nodeVar33 );
	nodeVar36 = textureLoad( nodeUniform9, int2( nodeVar9.x, ( nodeVar8.y + ( int( ( nodeVar5 + 1.0 ) ) * 32 ) ) ), uint( 0u ) ).xy;
	nodeVar37 = nodeVar36;
	nodeVar38 = ( nodeVar37.y + 0.001 );
	nodeVar39 = ( nodeVar37.x / nodeVar38 );
	nodeVar40 = ( nodeVar37.y / nodeVar38 );
	nodeVar41 = textureLoad( nodeUniform9, int2( nodeVar8.x, ( nodeVar9.y + ( int( ( nodeVar5 + 1.0 ) ) * 32 ) ) ), uint( 0u ) ).xy;
	nodeVar42 = nodeVar41;
	nodeVar43 = ( nodeVar42.y + 0.001 );
	nodeVar44 = ( nodeVar42.x / nodeVar43 );
	nodeVar45 = ( nodeVar42.y / nodeVar43 );
	nodeVar46 = textureLoad( nodeUniform9, int2( nodeVar9.x, ( nodeVar9.y + ( int( ( nodeVar5 + 1.0 ) ) * 32 ) ) ), uint( 0u ) ).xy;
	nodeVar47 = nodeVar46;
	nodeVar48 = ( nodeVar47.y + 0.001 );
	nodeVar49 = ( nodeVar47.x / nodeVar48 );
	nodeVar50 = ( nodeVar47.y / nodeVar48 );
	nodeVar51 = textureLoad( nodeUniform9, int2( 0, 2080 ), uint( 0u ) ).xy;
	nodeVar52 = nodeVar51;
	nodeVar53 = ( ( ( ( ( ( ( ( ( ( ( nodeVar52.x / max( nodeVar52.y, 0.000001 ) ) * 0.001 ) + nodeVar14 ) + nodeVar19 ) + nodeVar24 ) + nodeVar29 ) + nodeVar34 ) + nodeVar39 ) + nodeVar44 ) + nodeVar49 ) / ( ( ( ( ( ( ( ( 0.001 + nodeVar15 ) + nodeVar20 ) + nodeVar25 ) + nodeVar30 ) + nodeVar35 ) + nodeVar40 ) + nodeVar45 ) + nodeVar50 ) );
	nodeVar54 = ( ( nodeVarying4 * float2( 64.0, 32.0 ) ) - float2( 0.5 ) );
	nodeVar55 = floor( nodeVar54 );
	nodeVar56 = ( nodeVar54 - nodeVar55 );
	let nodeConst0 = ( nodeVar56 * nodeVar56 );
	let nodeConst1 = ( nodeConst0 * nodeVar56 );
	let nodeConst2 = ( ( ( ( nodeConst1 * float2( 3.0 ) ) - ( nodeConst0 * float2( 6.0 ) ) ) + float2( 4.0 ) ) / float2( 6.0 ) );
	nodeVar57 = ( ( pow( ( float2( 1.0 ) - nodeVar56 ), float2( 3.0 ) ) / float2( 6.0 ) ) + nodeConst2 );
	let nodeConst3 = ( nodeConst1 / float2( 6.0 ) );
	nodeVar58 = ( ( ( ( ( ( nodeConst1 * float2( -3.0 ) ) + ( nodeConst0 * float2( 3.0 ) ) ) + ( nodeVar56 * float2( 3.0 ) ) ) + float2( 1.0 ) ) / float2( 6.0 ) ) + nodeConst3 );
	nodeVar59 = ( ( nodeVar55 - float2( 0.5 ) ) + ( nodeConst2 / nodeVar57 ) );
	nodeVar60 = ( ( nodeVar55 + float2( 1.5 ) ) + ( nodeConst3 / nodeVar58 ) );
	nodeVar61 = textureSampleLevel( nodeUniform9, nodeUniform9_sampler, float2( ( clamp( nodeVar59.x, 0.5, 63.5 ) / 64.0 ), ( ( clamp( nodeVar59.y, 0.5, 31.5 ) + 2048.0 ) / 2081.0 ) ), 0.0 ).xy;
	nodeVar62 = textureSampleLevel( nodeUniform9, nodeUniform9_sampler, float2( ( clamp( nodeVar60.x, 0.5, 63.5 ) / 64.0 ), ( ( clamp( nodeVar59.y, 0.5, 31.5 ) + 2048.0 ) / 2081.0 ) ), 0.0 ).xy;
	nodeVar63 = textureSampleLevel( nodeUniform9, nodeUniform9_sampler, float2( ( clamp( nodeVar59.x, 0.5, 63.5 ) / 64.0 ), ( ( clamp( nodeVar60.y, 0.5, 31.5 ) + 2048.0 ) / 2081.0 ) ), 0.0 ).xy;
	nodeVar64 = textureSampleLevel( nodeUniform9, nodeUniform9_sampler, float2( ( clamp( nodeVar60.x, 0.5, 63.5 ) / 64.0 ), ( ( clamp( nodeVar60.y, 0.5, 31.5 ) + 2048.0 ) / 2081.0 ) ), 0.0 ).xy;
	nodeVar65 = ( ( ( ( nodeVar61 * float2( ( nodeVar57.x * nodeVar57.y ) ) ) + ( nodeVar62 * float2( ( nodeVar58.x * nodeVar57.y ) ) ) ) + ( nodeVar63 * float2( ( nodeVar57.x * nodeVar58.y ) ) ) ) + ( nodeVar64 * float2( ( nodeVar58.x * nodeVar58.y ) ) ) );
	nodeVar66 = lerp( ( nodeVar65.x / max( nodeVar65.y, 0.000001 ) ), lerp( lerp( lerp( ( nodeVar14 + ( ( 1.0 - nodeVar15 ) * nodeVar53 ) ), ( nodeVar19 + ( ( 1.0 - nodeVar20 ) * nodeVar53 ) ), nodeVar10.x ), lerp( ( nodeVar24 + ( ( 1.0 - nodeVar25 ) * nodeVar53 ) ), ( nodeVar29 + ( ( 1.0 - nodeVar30 ) * nodeVar53 ) ), nodeVar10.x ), nodeVar10.y ), lerp( lerp( ( nodeVar34 + ( ( 1.0 - nodeVar35 ) * nodeVar53 ) ), ( nodeVar39 + ( ( 1.0 - nodeVar40 ) * nodeVar53 ) ), nodeVar10.x ), lerp( ( nodeVar44 + ( ( 1.0 - nodeVar45 ) * nodeVar53 ) ), ( nodeVar49 + ( ( 1.0 - nodeVar50 ) * nodeVar53 ) ), nodeVar10.x ), nodeVar10.y ), ( nodeVar4 - nodeVar5 ) ), 0.4 );
	nodeVar67 = ( nodeVar66 - object.nodeUniform10 );
	nodeVar2 = ( nodeVar2 * float3( exp2( ( ( object.nodeUniform11 * nodeVar67 ) + ( ( object.nodeUniform12 - object.nodeUniform11 ) * ( ( nodeVar67 + sqrt( ( ( nodeVar67 * nodeVar67 ) + ( object.nodeUniform13 * object.nodeUniform13 ) ) ) ) * 0.5 ) ) ) ) ) );
	nodeVar2 = ( nodeVar2 * float3( exp2( ( min( ( log2( max( dot( nodeVar2, float3( 0.2126, 0.7152, 0.0722 ) ), 0.000001 ) ) - log2( object.nodeUniform14 ) ), 0.0 ) * object.nodeUniform15 ) ) ) );

	if (( ( object.nodeUniform16 > 0.001 ) )) {

		nodeVar2 = nightGreenTurn( nodeVar2, ( object.nodeUniform16 * 0.0 ) );
		nodeVar2 = ( nodeVar2 * lerp( float3( 1.0, 1.0, 1.0 ), float3( 0.8852094152559522, 1.0116679031496596, 1.222432049639172 ), ( object.nodeUniform16 * 0.0 ) ) );
		

	}

	nodeVar2 = ( nodeVar2 * ( ( ( lerp( float3( 0.95, 1.0, 1.04 ), float3( 1.06, 1.0, 0.9 ), smoothstep( 0.04, 0.9, dot( nodeVar2, float3( 0.2126, 0.7152, 0.0722 ) ) ) ) - float3( 1.0 ) ) * float3( object.nodeUniform17 ) ) + float3( 1.0 ) ) );
	nodeVar2 = ( pow( ( max( nodeVar2, float3( 0.0, 0.0, 0.0 ) ) / float3( 0.18 ) ), float3( ( 1.0 - ( object.nodeUniform17 * 0.2 ) ) ) ) * float3( 0.18 ) );
	nodeVar2 = ( nodeVar2 * float3( lerp( 1.0, ( 1.0 - ( smoothstep( 0.5, 1.0, length( ( nodeVarying4 - float2( 0.5 ) ) ) ) * 0.73 ) ), object.nodeUniform18 ) ) );
	nodeVar68 = toneCurve( nodeVar2, object.nodeUniform19, object.nodeUniform20, object.nodeUniform21, object.nodeUniform22 );
	nodeVar69 = sqrt( max( nodeVar68, float3( 0.0, 0.0, 0.0 ) ) );
	nodeVar70 = textureSampleLevel( nodeUniform23, nodeUniform23_sampler, ( ( nodeVar69 * float3( 0.96875 ) ) + float3( 0.015625 ) ), 0.0 );
	nodeVar71 = textureSampleLevel( nodeUniform24, nodeUniform24_sampler, ( ( nodeVar69 * float3( 0.96875 ) ) + float3( 0.015625 ) ), 0.0 );
	nodeVar72 = lerp( nodeVar70.xyz, nodeVar71.xyz, object.nodeUniform25 );
	nodeVar73 = ( nodeVar72 * nodeVar72 );
	let nodeConst4 = dot( nodeVar73, float3( 0.2126, 0.7152, 0.0722 ) );
	nodeVar73 = ( nodeVar73 + ( ( float3( nodeConst4 ) - nodeVar73 ) * float3( ( ( object.nodeUniform26 * smoothstep( object.nodeUniform27, object.nodeUniform28, nodeConst4 ) ) * object.nodeUniform29 ) ) ) );

	

	output.color = float4( bt709( clamp( nodeVar73, float3( 0.0 ), float3( 1.0 ) ) ), 1.0 );

	return output;
}
