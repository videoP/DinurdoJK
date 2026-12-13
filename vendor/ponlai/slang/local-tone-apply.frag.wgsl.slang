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
    float3x3 nodeUniform1;
    float3x3 nodeUniform3;
    float nodeUniform4;
    float nodeUniform5;
    float nodeUniform7;
    float nodeUniform8;
    float nodeUniform9;
    float4x4 nodeUniform12;
};

static OutputStruct output = (OutputStruct)0;

[[vk::binding(0, 1)]] SamplerState nodeUniform0_sampler : register(s0, space1);

[[vk::binding(1, 1)]] Texture2D<float4> nodeUniform0 : register(t1, space1);

[[vk::binding(4, 1)]] Texture2D<float4> nodeUniform2 : register(t4, space1);

[[vk::binding(5, 1)]] SamplerState nodeUniform6_sampler : register(s5, space1);

[[vk::binding(6, 1)]] Texture2D<float4> nodeUniform6 : register(t6, space1);

[[vk::binding(2, 1)]] ConstantBuffer<objectStruct> object : register(b2, space1);

static float4 nodeVar0 = (float4)0;

static float4 nodeVar1 = (float4)0;

static float2 nodeVar2 = (float2)0;

static float2 nodeVar3 = (float2)0;

static float2 nodeVar4 = (float2)0;

static float2 nodeVar5 = (float2)0;

static float2 nodeVar6 = (float2)0;

static float2 nodeVar7 = (float2)0;

static float2 nodeVar8 = (float2)0;

static float2 nodeVar9 = (float2)0;

static float2 nodeVar10 = (float2)0;

static float2 nodeVar11 = (float2)0;

static float2 nodeVar12 = (float2)0;

static float2 nodeVar13 = (float2)0;

static float2 nodeVar14 = (float2)0;

static float2 nodeVar15 = (float2)0;

static int2 nodeVar16 = (int2)0;

static float nodeVar17 = (float)0;

static float nodeVar18 = (float)0;

static float nodeVar19 = (float)0;

static float2 nodeVar20 = (float2)0;

static float2 nodeVar21 = (float2)0;

static float nodeVar22 = (float)0;

static float nodeVar23 = (float)0;

static float nodeVar24 = (float)0;

static float2 nodeVar25 = (float2)0;

static float2 nodeVar26 = (float2)0;

static int2 nodeVar27 = (int2)0;

static float2 nodeVar28 = (float2)0;

static float2 nodeVar29 = (float2)0;

static float nodeVar30 = (float)0;

static float nodeVar31 = (float)0;

static float2 nodeVar32 = (float2)0;

static float2 nodeVar33 = (float2)0;

static float nodeVar34 = (float)0;

static float nodeVar35 = (float)0;

static float2 nodeVar36 = (float2)0;

static float2 nodeVar37 = (float2)0;

static float nodeVar38 = (float)0;

static float nodeVar39 = (float)0;

static float2 nodeVar40 = (float2)0;

static float2 nodeVar41 = (float2)0;

static float nodeVar42 = (float)0;

static float nodeVar43 = (float)0;

static float2 nodeVar44 = (float2)0;

static float2 nodeVar45 = (float2)0;

static float nodeVar46 = (float)0;

static float nodeVar47 = (float)0;

static float2 nodeVar48 = (float2)0;

static float2 nodeVar49 = (float2)0;

static float nodeVar50 = (float)0;

static float nodeVar51 = (float)0;

static float2 nodeVar52 = (float2)0;

static float2 nodeVar53 = (float2)0;

static float nodeVar54 = (float)0;

static float nodeVar55 = (float)0;

static float nodeVar56 = (float)0;

static float nodeVar57 = (float)0;

static float nodeVar58 = (float)0;

static float nodeVar59 = (float)0;

static float nodeVar60 = (float)0;

static float nodeVar61 = (float)0;

static float nodeVar62 = (float)0;

static float nodeVar63 = (float)0;

static float2 nodeVar64 = (float2)0;

static float nodeVar65 = (float)0;

static float nodeVar66 = (float)0;


[shader("fragment")]
OutputStruct main([[vk::location(0)]] float2 nodeVarying4 : TEXCOORD0) {
nodeVar0 = textureSample( nodeUniform0, nodeUniform0_sampler, ( mul(float3( nodeVarying4, 1.0 ), object.nodeUniform1) ).xy );
	nodeVar1 = textureLoad( nodeUniform2, int2( ( mul(float3( float2( int2( 0, 0 ) ), 1.0 ), object.nodeUniform3) ).xy ), uint( 0u ) );
	let nodeConst0 = ( nodeVar0.xyz * float3( ( exp2( nodeVar1.x ) * object.nodeUniform4 ) ) );
	nodeVar2 = ( ( nodeVarying4 * float2( 64.0, 32.0 ) ) - float2( 0.5 ) );
	nodeVar3 = floor( nodeVar2 );
	nodeVar4 = ( nodeVar2 - nodeVar3 );
	let nodeConst1 = ( nodeVar4 * nodeVar4 );
	let nodeConst2 = ( nodeConst1 * nodeVar4 );
	let nodeConst3 = ( ( ( ( nodeConst2 * float2( 3.0 ) ) - ( nodeConst1 * float2( 6.0 ) ) ) + float2( 4.0 ) ) / float2( 6.0 ) );
	nodeVar5 = ( ( pow( ( float2( 1.0 ) - nodeVar4 ), float2( 3.0 ) ) / float2( 6.0 ) ) + nodeConst3 );
	nodeVar6 = ( ( nodeVar3 - float2( 0.5 ) ) + ( nodeConst3 / nodeVar5 ) );
	nodeVar7 = textureSampleLevel( nodeUniform6, nodeUniform6_sampler, float2( ( clamp( nodeVar6.x, 0.5, 63.5 ) / 64.0 ), ( ( clamp( nodeVar6.y, 0.5, 31.5 ) + 2048.0 ) / 2081.0 ) ), 0.0 ).xy;
	let nodeConst4 = ( nodeConst2 / float2( 6.0 ) );
	nodeVar8 = ( ( ( ( ( ( nodeConst2 * float2( -3.0 ) ) + ( nodeConst1 * float2( 3.0 ) ) ) + ( nodeVar4 * float2( 3.0 ) ) ) + float2( 1.0 ) ) / float2( 6.0 ) ) + nodeConst4 );
	nodeVar9 = ( ( nodeVar3 + float2( 1.5 ) ) + ( nodeConst4 / nodeVar8 ) );
	nodeVar10 = textureSampleLevel( nodeUniform6, nodeUniform6_sampler, float2( ( clamp( nodeVar9.x, 0.5, 63.5 ) / 64.0 ), ( ( clamp( nodeVar6.y, 0.5, 31.5 ) + 2048.0 ) / 2081.0 ) ), 0.0 ).xy;
	nodeVar11 = textureSampleLevel( nodeUniform6, nodeUniform6_sampler, float2( ( clamp( nodeVar6.x, 0.5, 63.5 ) / 64.0 ), ( ( clamp( nodeVar9.y, 0.5, 31.5 ) + 2048.0 ) / 2081.0 ) ), 0.0 ).xy;
	nodeVar12 = textureSampleLevel( nodeUniform6, nodeUniform6_sampler, float2( ( clamp( nodeVar9.x, 0.5, 63.5 ) / 64.0 ), ( ( clamp( nodeVar9.y, 0.5, 31.5 ) + 2048.0 ) / 2081.0 ) ), 0.0 ).xy;
	nodeVar13 = ( ( ( ( nodeVar7 * float2( ( nodeVar5.x * nodeVar5.y ) ) ) + ( nodeVar10 * float2( ( nodeVar8.x * nodeVar5.y ) ) ) ) + ( nodeVar11 * float2( ( nodeVar5.x * nodeVar8.y ) ) ) ) + ( nodeVar12 * float2( ( nodeVar8.x * nodeVar8.y ) ) ) );
	nodeVar14 = clamp( ( ( nodeVarying4 * float2( 64.0, 32.0 ) ) - float2( 0.5 ) ), float2( 0.0, 0.0 ), float2( 63.0, 31.0 ) );
	nodeVar15 = floor( nodeVar14 );
	nodeVar16 = int2( nodeVar15 );
	nodeVar17 = ( log2( max( dot( nodeConst0, float3( 0.2126, 0.7152, 0.0722 ) ), 5.960464477539063e-8 ) ) - -2.473931188332412 );
	nodeVar18 = ( ( clamp( nodeVar17, -10.0, 6.0 ) - -10.0 ) / 0.25396825396825395 );
	nodeVar19 = min( floor( nodeVar18 ), 62.0 );
	nodeVar20 = textureLoad( nodeUniform6, int2( nodeVar16.x, ( nodeVar16.y + ( int( ( nodeVar19 + 0.0 ) ) * 32 ) ) ), uint( 0u ) ).xy;
	nodeVar21 = nodeVar20;
	nodeVar22 = ( nodeVar21.y + 0.001 );
	nodeVar23 = ( nodeVar21.x / nodeVar22 );
	nodeVar24 = ( nodeVar21.y / nodeVar22 );
	nodeVar25 = textureLoad( nodeUniform6, int2( 0, 2080 ), uint( 0u ) ).xy;
	nodeVar26 = nodeVar25;
	nodeVar27 = int2( min( ( nodeVar15 + float2( 1.0 ) ), float2( 63.0, 31.0 ) ) );
	nodeVar28 = textureLoad( nodeUniform6, int2( nodeVar27.x, ( nodeVar16.y + ( int( ( nodeVar19 + 0.0 ) ) * 32 ) ) ), uint( 0u ) ).xy;
	nodeVar29 = nodeVar28;
	nodeVar30 = ( nodeVar29.y + 0.001 );
	nodeVar31 = ( nodeVar29.x / nodeVar30 );
	nodeVar32 = textureLoad( nodeUniform6, int2( nodeVar16.x, ( nodeVar27.y + ( int( ( nodeVar19 + 0.0 ) ) * 32 ) ) ), uint( 0u ) ).xy;
	nodeVar33 = nodeVar32;
	nodeVar34 = ( nodeVar33.y + 0.001 );
	nodeVar35 = ( nodeVar33.x / nodeVar34 );
	nodeVar36 = textureLoad( nodeUniform6, int2( nodeVar27.x, ( nodeVar27.y + ( int( ( nodeVar19 + 0.0 ) ) * 32 ) ) ), uint( 0u ) ).xy;
	nodeVar37 = nodeVar36;
	nodeVar38 = ( nodeVar37.y + 0.001 );
	nodeVar39 = ( nodeVar37.x / nodeVar38 );
	nodeVar40 = textureLoad( nodeUniform6, int2( nodeVar16.x, ( nodeVar16.y + ( int( ( nodeVar19 + 1.0 ) ) * 32 ) ) ), uint( 0u ) ).xy;
	nodeVar41 = nodeVar40;
	nodeVar42 = ( nodeVar41.y + 0.001 );
	nodeVar43 = ( nodeVar41.x / nodeVar42 );
	nodeVar44 = textureLoad( nodeUniform6, int2( nodeVar27.x, ( nodeVar16.y + ( int( ( nodeVar19 + 1.0 ) ) * 32 ) ) ), uint( 0u ) ).xy;
	nodeVar45 = nodeVar44;
	nodeVar46 = ( nodeVar45.y + 0.001 );
	nodeVar47 = ( nodeVar45.x / nodeVar46 );
	nodeVar48 = textureLoad( nodeUniform6, int2( nodeVar16.x, ( nodeVar27.y + ( int( ( nodeVar19 + 1.0 ) ) * 32 ) ) ), uint( 0u ) ).xy;
	nodeVar49 = nodeVar48;
	nodeVar50 = ( nodeVar49.y + 0.001 );
	nodeVar51 = ( nodeVar49.x / nodeVar50 );
	nodeVar52 = textureLoad( nodeUniform6, int2( nodeVar27.x, ( nodeVar27.y + ( int( ( nodeVar19 + 1.0 ) ) * 32 ) ) ), uint( 0u ) ).xy;
	nodeVar53 = nodeVar52;
	nodeVar54 = ( nodeVar53.y + 0.001 );
	nodeVar55 = ( nodeVar53.x / nodeVar54 );
	nodeVar56 = ( nodeVar29.y / nodeVar30 );
	nodeVar57 = ( nodeVar33.y / nodeVar34 );
	nodeVar58 = ( nodeVar37.y / nodeVar38 );
	nodeVar59 = ( nodeVar41.y / nodeVar42 );
	nodeVar60 = ( nodeVar45.y / nodeVar46 );
	nodeVar61 = ( nodeVar49.y / nodeVar50 );
	nodeVar62 = ( nodeVar53.y / nodeVar54 );
	nodeVar63 = ( ( ( ( ( ( ( ( ( ( ( nodeVar26.x / max( nodeVar26.y, 0.000001 ) ) * 0.001 ) + nodeVar23 ) + nodeVar31 ) + nodeVar35 ) + nodeVar39 ) + nodeVar43 ) + nodeVar47 ) + nodeVar51 ) + nodeVar55 ) / ( ( ( ( ( ( ( ( 0.001 + nodeVar24 ) + nodeVar56 ) + nodeVar57 ) + nodeVar58 ) + nodeVar59 ) + nodeVar60 ) + nodeVar61 ) + nodeVar62 ) );
	nodeVar64 = ( nodeVar14 - nodeVar15 );
	nodeVar65 = lerp( ( nodeVar13.x / max( nodeVar13.y, 0.000001 ) ), lerp( lerp( lerp( ( nodeVar23 + ( ( 1.0 - nodeVar24 ) * nodeVar63 ) ), ( nodeVar31 + ( ( 1.0 - nodeVar56 ) * nodeVar63 ) ), nodeVar64.x ), lerp( ( nodeVar35 + ( ( 1.0 - nodeVar57 ) * nodeVar63 ) ), ( nodeVar39 + ( ( 1.0 - nodeVar58 ) * nodeVar63 ) ), nodeVar64.x ), nodeVar64.y ), lerp( lerp( ( nodeVar43 + ( ( 1.0 - nodeVar59 ) * nodeVar63 ) ), ( nodeVar47 + ( ( 1.0 - nodeVar60 ) * nodeVar63 ) ), nodeVar64.x ), lerp( ( nodeVar51 + ( ( 1.0 - nodeVar61 ) * nodeVar63 ) ), ( nodeVar55 + ( ( 1.0 - nodeVar62 ) * nodeVar63 ) ), nodeVar64.x ), nodeVar64.y ), ( nodeVar18 - nodeVar19 ) ), 0.4 );
	nodeVar66 = ( nodeVar65 - object.nodeUniform7 );

	

	output.color = float4( ( nodeConst0 * float3( exp2( ( ( object.nodeUniform5 * nodeVar66 ) + ( ( object.nodeUniform8 - object.nodeUniform5 ) * ( ( nodeVar66 + sqrt( ( ( nodeVar66 * nodeVar66 ) + ( object.nodeUniform9 * object.nodeUniform9 ) ) ) ) * 0.5 ) ) ) ) ) ), 1.0 );

	return output;
}
