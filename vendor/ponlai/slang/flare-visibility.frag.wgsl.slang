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
    float3x3 nodeUniform2;
    float2 nodeUniform3;
    float2 nodeUniform4;
    float nodeUniform5;
    float2 nodeUniform6;
    float4x4 nodeUniform9;
};

static OutputStruct output = (OutputStruct)0;

[[vk::binding(2, 1)]] Texture2D<float4> nodeUniform1 : register(t2, space1);

[[vk::binding(0, 1)]] ConstantBuffer<objectStruct> object : register(b0, space1);

static float nodeVar0 = (float)0;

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

static float nodeVar12 = (float)0;

static float nodeVar13 = (float)0;

static float nodeVar14 = (float)0;

static float nodeVar15 = (float)0;

static float nodeVar16 = (float)0;

static float nodeVar17 = (float)0;

static float nodeVar18 = (float)0;

static float nodeVar19 = (float)0;

static float nodeVar20 = (float)0;

static float nodeVar21 = (float)0;

static float nodeVar22 = (float)0;

static float nodeVar23 = (float)0;

static float nodeVar24 = (float)0;

static float nodeVar25 = (float)0;

static float nodeVar26 = (float)0;

static float nodeVar27 = (float)0;

static float nodeVar28 = (float)0;

static float nodeVar29 = (float)0;

static float nodeVar30 = (float)0;

static float nodeVar31 = (float)0;

static float nodeVar32 = (float)0;


[shader("fragment")]
OutputStruct main() {
nodeVar1 = textureLoad( nodeUniform1, int2( ( mul(float3( float2( int2( clamp( ( ( object.nodeUniform3 + ( object.nodeUniform4 * float2( 0.1767766952966369, 0.0 ) ) ) * float2( 4.0, 4.0 ) ), float2( 0.0, 0.0 ), ( float2( 4.0, 4.0 ) - float2( 1.0 ) ) ) ) ), 1.0 ), object.nodeUniform2) ).xy ), uint( 0u ) ).x;

	if (( ( nodeVar1 < -90000.0 ) )) {

		nodeVar0 = 1.0;

	} else {

		nodeVar0 = 0.0;

	}

	nodeVar3 = textureLoad( nodeUniform1, int2( ( mul(float3( float2( int2( clamp( ( ( object.nodeUniform3 + ( object.nodeUniform4 * float2( -0.225772187937548, 0.20682581839289915 ) ) ) * float2( 4.0, 4.0 ) ), float2( 0.0, 0.0 ), ( float2( 4.0, 4.0 ) - float2( 1.0 ) ) ) ) ), 1.0 ), object.nodeUniform2) ).xy ), uint( 0u ) ).x;

	if (( ( nodeVar3 < -90000.0 ) )) {

		nodeVar2 = 1.0;

	} else {

		nodeVar2 = 0.0;

	}

	nodeVar5 = textureLoad( nodeUniform1, int2( ( mul(float3( float2( int2( clamp( ( ( object.nodeUniform3 + ( object.nodeUniform4 * float2( 0.03455805202455909, -0.39377117852919086 ) ) ) * float2( 4.0, 4.0 ) ), float2( 0.0, 0.0 ), ( float2( 4.0, 4.0 ) - float2( 1.0 ) ) ) ) ), 1.0 ), object.nodeUniform2) ).xy ), uint( 0u ) ).x;

	if (( ( nodeVar5 < -90000.0 ) )) {

		nodeVar4 = 1.0;

	} else {

		nodeVar4 = 0.0;

	}

	nodeVar7 = textureLoad( nodeUniform1, int2( ( mul(float3( float2( int2( clamp( ( ( object.nodeUniform3 + ( object.nodeUniform4 * float2( 0.28457121982273553, 0.37117276415249045 ) ) ) * float2( 4.0, 4.0 ) ), float2( 0.0, 0.0 ), ( float2( 4.0, 4.0 ) - float2( 1.0 ) ) ) ) ), 1.0 ), object.nodeUniform2) ).xy ), uint( 0u ) ).x;

	if (( ( nodeVar7 < -90000.0 ) )) {

		nodeVar6 = 1.0;

	} else {

		nodeVar6 = 0.0;

	}

	nodeVar9 = textureLoad( nodeUniform1, int2( ( mul(float3( float2( int2( clamp( ( ( object.nodeUniform3 + ( object.nodeUniform4 * float2( -0.5222231872442845, -0.09237392870513249 ) ) ) * float2( 4.0, 4.0 ) ), float2( 0.0, 0.0 ), ( float2( 4.0, 4.0 ) - float2( 1.0 ) ) ) ) ), 1.0 ), object.nodeUniform2) ).xy ), uint( 0u ) ).x;

	if (( ( nodeVar9 < -90000.0 ) )) {

		nodeVar8 = 1.0;

	} else {

		nodeVar8 = 0.0;

	}

	nodeVar11 = textureLoad( nodeUniform1, int2( ( mul(float3( float2( int2( clamp( ( ( object.nodeUniform3 + ( object.nodeUniform4 * float2( 0.4946953915278165, -0.3146847145972304 ) ) ) * float2( 4.0, 4.0 ) ), float2( 0.0, 0.0 ), ( float2( 4.0, 4.0 ) - float2( 1.0 ) ) ) ) ), 1.0 ), object.nodeUniform2) ).xy ), uint( 0u ) ).x;

	if (( ( nodeVar11 < -90000.0 ) )) {

		nodeVar10 = 1.0;

	} else {

		nodeVar10 = 0.0;

	}

	nodeVar13 = textureLoad( nodeUniform1, int2( ( mul(float3( float2( int2( clamp( ( ( object.nodeUniform3 + ( object.nodeUniform4 * float2( -0.16546592706317265, 0.6155250011016001 ) ) ) * float2( 4.0, 4.0 ) ), float2( 0.0, 0.0 ), ( float2( 4.0, 4.0 ) - float2( 1.0 ) ) ) ) ), 1.0 ), object.nodeUniform2) ).xy ), uint( 0u ) ).x;

	if (( ( nodeVar13 < -90000.0 ) )) {

		nodeVar12 = 1.0;

	} else {

		nodeVar12 = 0.0;

	}

	nodeVar15 = textureLoad( nodeUniform1, int2( ( mul(float3( float2( int2( clamp( ( ( object.nodeUniform3 + ( object.nodeUniform4 * float2( -0.31556146793512924, -0.6075944041501916 ) ) ) * float2( 4.0, 4.0 ) ), float2( 0.0, 0.0 ), ( float2( 4.0, 4.0 ) - float2( 1.0 ) ) ) ) ), 1.0 ), object.nodeUniform2) ).xy ), uint( 0u ) ).x;

	if (( ( nodeVar15 < -90000.0 ) )) {

		nodeVar14 = 1.0;

	} else {

		nodeVar14 = 0.0;

	}

	nodeVar17 = textureLoad( nodeUniform1, int2( ( mul(float3( float2( int2( clamp( ( ( object.nodeUniform3 + ( object.nodeUniform4 * float2( 0.6846421615837076, 0.25003021933756037 ) ) ) * float2( 4.0, 4.0 ) ), float2( 0.0, 0.0 ), ( float2( 4.0, 4.0 ) - float2( 1.0 ) ) ) ) ), 1.0 ), object.nodeUniform2) ).xy ), uint( 0u ) ).x;

	if (( ( nodeVar17 < -90000.0 ) )) {

		nodeVar16 = 1.0;

	} else {

		nodeVar16 = 0.0;

	}

	nodeVar19 = textureLoad( nodeUniform1, int2( ( mul(float3( float2( int2( clamp( ( ( object.nodeUniform3 + ( object.nodeUniform4 * float2( -0.7122560862297537, 0.294008958415681 ) ) ) * float2( 4.0, 4.0 ) ), float2( 0.0, 0.0 ), ( float2( 4.0, 4.0 ) - float2( 1.0 ) ) ) ) ), 1.0 ), object.nodeUniform2) ).xy ), uint( 0u ) ).x;

	if (( ( nodeVar19 < -90000.0 ) )) {

		nodeVar18 = 1.0;

	} else {

		nodeVar18 = 0.0;

	}

	nodeVar21 = textureLoad( nodeUniform1, int2( ( mul(float3( float2( int2( clamp( ( ( object.nodeUniform3 + ( object.nodeUniform4 * float2( 0.34335449874552143, -0.7337286202617503 ) ) ) * float2( 4.0, 4.0 ) ), float2( 0.0, 0.0 ), ( float2( 4.0, 4.0 ) - float2( 1.0 ) ) ) ) ), 1.0 ), object.nodeUniform2) ).xy ), uint( 0u ) ).x;

	if (( ( nodeVar21 < -90000.0 ) )) {

		nodeVar20 = 1.0;

	} else {

		nodeVar20 = 0.0;

	}

	nodeVar23 = textureLoad( nodeUniform1, int2( ( mul(float3( float2( int2( clamp( ( ( object.nodeUniform3 + ( object.nodeUniform4 * float2( 0.2537302409112575, 0.8089319902483244 ) ) ) * float2( 4.0, 4.0 ) ), float2( 0.0, 0.0 ), ( float2( 4.0, 4.0 ) - float2( 1.0 ) ) ) ) ), 1.0 ), object.nodeUniform2) ).xy ), uint( 0u ) ).x;

	if (( ( nodeVar23 < -90000.0 ) )) {

		nodeVar22 = 1.0;

	} else {

		nodeVar22 = 0.0;

	}

	nodeVar25 = textureLoad( nodeUniform1, int2( ( mul(float3( float2( int2( clamp( ( ( object.nodeUniform3 + ( object.nodeUniform4 * float2( -0.7647458919689066, -0.4431858760347419 ) ) ) * float2( 4.0, 4.0 ) ), float2( 0.0, 0.0 ), ( float2( 4.0, 4.0 ) - float2( 1.0 ) ) ) ) ), 1.0 ), object.nodeUniform2) ).xy ), uint( 0u ) ).x;

	if (( ( nodeVar25 < -90000.0 ) )) {

		nodeVar24 = 1.0;

	} else {

		nodeVar24 = 0.0;

	}

	nodeVar27 = textureLoad( nodeUniform1, int2( ( mul(float3( float2( int2( clamp( ( ( object.nodeUniform3 + ( object.nodeUniform4 * float2( 0.897133983572641, -0.19723238962980807 ) ) ) * float2( 4.0, 4.0 ) ), float2( 0.0, 0.0 ), ( float2( 4.0, 4.0 ) - float2( 1.0 ) ) ) ) ), 1.0 ), object.nodeUniform2) ).xy ), uint( 0u ) ).x;

	if (( ( nodeVar27 < -90000.0 ) )) {

		nodeVar26 = 1.0;

	} else {

		nodeVar26 = 0.0;

	}

	nodeVar29 = textureLoad( nodeUniform1, int2( ( mul(float3( float2( int2( clamp( ( ( object.nodeUniform3 + ( object.nodeUniform4 * float2( -0.5475069048541611, 0.7787722318733614 ) ) ) * float2( 4.0, 4.0 ) ), float2( 0.0, 0.0 ), ( float2( 4.0, 4.0 ) - float2( 1.0 ) ) ) ) ), 1.0 ), object.nodeUniform2) ).xy ), uint( 0u ) ).x;

	if (( ( nodeVar29 < -90000.0 ) )) {

		nodeVar28 = 1.0;

	} else {

		nodeVar28 = 0.0;

	}

	nodeVar31 = textureLoad( nodeUniform1, int2( ( mul(float3( float2( int2( clamp( ( ( object.nodeUniform3 + ( object.nodeUniform4 * float2( -0.12648677292149527, -0.9760896968393356 ) ) ) * float2( 4.0, 4.0 ) ), float2( 0.0, 0.0 ), ( float2( 4.0, 4.0 ) - float2( 1.0 ) ) ) ) ), 1.0 ), object.nodeUniform2) ).xy ), uint( 0u ) ).x;

	if (( ( nodeVar31 < -90000.0 ) )) {

		nodeVar30 = 1.0;

	} else {

		nodeVar30 = 0.0;

	}


	if (( ( object.nodeUniform5 > 0.5 ) )) {

		nodeVar32 = object.nodeUniform6.y;

	} else {

		nodeVar32 = object.nodeUniform6.x;

	}


	

	output.color = float4( ( 250.0 / max( object.nodeUniform0, 1e-12 ) ), 0.0, 0.0, ( ( ( ( ( ( ( ( ( ( ( ( ( ( ( ( ( ( 0.0 + nodeVar0 ) + nodeVar2 ) + nodeVar4 ) + nodeVar6 ) + nodeVar8 ) + nodeVar10 ) + nodeVar12 ) + nodeVar14 ) + nodeVar16 ) + nodeVar18 ) + nodeVar20 ) + nodeVar22 ) + nodeVar24 ) + nodeVar26 ) + nodeVar28 ) + nodeVar30 ) * 0.0625 ) * nodeVar32 ) );

	return output;
}
