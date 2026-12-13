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
    float2 nodeUniform0;
    float4x4 nodeUniform4;
};

static OutputStruct output = (OutputStruct)0;

[[vk::binding(2, 1)]] Texture2D<float4> nodeUniform1 : register(t2, space1);

[[vk::binding(0, 1)]] ConstantBuffer<objectStruct> object : register(b0, space1);

static int2 nodeVar0 = (int2)0;

static int nodeVar1 = (int)0;

static int nodeVar2 = (int)0;

static int nodeVar3 = (int)0;

static int nodeVar4 = (int)0;

static bool nodeVar5 = (bool)0;

static int nodeVar6 = (int)0;

static float2 nodeVar7 = (float2)0;

static float nodeVar8 = (float)0;

static float nodeVar9 = (float)0;

static float nodeVar10 = (float)0;

static float nodeVar11 = (float)0;

static float2 nodeVar12 = (float2)0;

static float nodeVar13 = (float)0;

static float nodeVar14 = (float)0;

static float nodeVar15 = (float)0;

static float2 nodeVar16 = (float2)0;

static float nodeVar17 = (float)0;

static float nodeVar18 = (float)0;

static float nodeVar19 = (float)0;

static float2 nodeVar20 = (float2)0;

static float nodeVar21 = (float)0;

static float nodeVar22 = (float)0;

static float nodeVar23 = (float)0;

static float2 nodeVar24 = (float2)0;

static float nodeVar25 = (float)0;

static float nodeVar26 = (float)0;

static float nodeVar27 = (float)0;

static float2 nodeVar28 = (float2)0;

static float nodeVar29 = (float)0;

static float nodeVar30 = (float)0;

static float nodeVar31 = (float)0;

static float2 nodeVar32 = (float2)0;

static float nodeVar33 = (float)0;

static float nodeVar34 = (float)0;

static float nodeVar35 = (float)0;

static float2 nodeVar36 = (float2)0;

static float nodeVar37 = (float)0;

static float nodeVar38 = (float)0;

static float nodeVar39 = (float)0;

static float2 nodeVar40 = (float2)0;

static float nodeVar41 = (float)0;

static float nodeVar42 = (float)0;

static float nodeVar43 = (float)0;

static float2 nodeVar44 = (float2)0;

static float nodeVar45 = (float)0;

static float nodeVar46 = (float)0;

static float nodeVar47 = (float)0;

static float2 nodeVar48 = (float2)0;

static float nodeVar49 = (float)0;

static float nodeVar50 = (float)0;

static float nodeVar51 = (float)0;

static float2 nodeVar52 = (float2)0;

static float nodeVar53 = (float)0;

static float nodeVar54 = (float)0;

static float nodeVar55 = (float)0;

static float2 nodeVar56 = (float2)0;

static float nodeVar57 = (float)0;

static float nodeVar58 = (float)0;

static float nodeVar59 = (float)0;

static float2 nodeVar60 = (float2)0;

static float nodeVar61 = (float)0;

static float nodeVar62 = (float)0;

static float nodeVar63 = (float)0;

static float2 nodeVar64 = (float2)0;

static float nodeVar65 = (float)0;

static float nodeVar66 = (float)0;

static float nodeVar67 = (float)0;

static float2 nodeVar68 = (float2)0;

static float nodeVar69 = (float)0;

static float nodeVar70 = (float)0;

static float nodeVar71 = (float)0;

static float2 nodeVar72 = (float2)0;

static float nodeVar73 = (float)0;

static float nodeVar74 = (float)0;

static float nodeVar75 = (float)0;

static float2 nodeVar76 = (float2)0;

static float nodeVar77 = (float)0;

static float nodeVar78 = (float)0;

static float nodeVar79 = (float)0;

static float2 nodeVar80 = (float2)0;

static float nodeVar81 = (float)0;

static float nodeVar82 = (float)0;

static float nodeVar83 = (float)0;

static float2 nodeVar84 = (float2)0;

static float nodeVar85 = (float)0;

static float nodeVar86 = (float)0;

static float nodeVar87 = (float)0;

static float2 nodeVar88 = (float2)0;

static float nodeVar89 = (float)0;

static float nodeVar90 = (float)0;

static float nodeVar91 = (float)0;

static float2 nodeVar92 = (float2)0;

static float nodeVar93 = (float)0;

static float nodeVar94 = (float)0;

static float nodeVar95 = (float)0;

static float2 nodeVar96 = (float2)0;

static float nodeVar97 = (float)0;

static float nodeVar98 = (float)0;

static float nodeVar99 = (float)0;

static float2 nodeVar100 = (float2)0;

static float nodeVar101 = (float)0;

static float nodeVar102 = (float)0;

static float nodeVar103 = (float)0;

static float2 nodeVar104 = (float2)0;

static float nodeVar105 = (float)0;

static float nodeVar106 = (float)0;

static float nodeVar107 = (float)0;

static float2 nodeVar108 = (float2)0;

static float nodeVar109 = (float)0;

static float nodeVar110 = (float)0;

static float nodeVar111 = (float)0;

static float2 nodeVar112 = (float2)0;

static float nodeVar113 = (float)0;

static float nodeVar114 = (float)0;

static float nodeVar115 = (float)0;

static float2 nodeVar116 = (float2)0;

static float nodeVar117 = (float)0;

static float2 nodeVar118 = (float2)0;

static float2 nodeVar119 = (float2)0;

static float2 nodeVar120 = (float2)0;


[shader("fragment")]
OutputStruct main(float4 fragCoord : SV_Position) {
nodeVar0 = int2( fragCoord.xy );

	if (( ( nodeVar0.y == 2080 ) )) {

		nodeVar1 = 2079;

	} else {

		nodeVar1 = nodeVar0.y;

	}

	nodeVar2 = nodeVar1;
	nodeVar3 = ( nodeVar2 / 32 );
	nodeVar4 = ( nodeVar2 - ( nodeVar3 * 32 ) );
	nodeVar5 = ( nodeVar3 == 64 );
	nodeVar6 = nodeVar4;
	nodeVar7 = float2( 0.0, 0.0 );
	nodeVar8 = 0.0;
	let nodeConst0 = ( ( object.nodeUniform0.x / object.nodeUniform0.y ) * 0.75 );
	nodeVar9 = ( -0.5 / ( nodeConst0 * nodeConst0 ) );

	if (( nodeVar5 )) {

		nodeVar10 = 0.0010245727853352745;

	} else {

		nodeVar10 = exp( ( nodeVar9 * 169.0 ) );

	}

	nodeVar11 = nodeVar10;
	nodeVar8 = ( nodeVar8 + nodeVar11 );
	let nodeConst1 = ( nodeVar6 + -13 );
	nodeVar12 = textureLoad( nodeUniform1, int2( nodeVar0.x, ( clamp( nodeConst1, 0, 31 ) + ( nodeVar3 * 32 ) ) ), uint( 0u ) ).xy;

	if (( ( ( nodeConst1 >= 0 ) && ( nodeConst1 < 32 ) ) )) {

		nodeVar13 = nodeVar11;

	} else {

		nodeVar13 = 0.0;

	}

	nodeVar7 = ( nodeVar7 + ( nodeVar12 * float2( nodeVar13 ) ) );

	if (( nodeVar5 )) {

		nodeVar14 = 0.0019936282189582147;

	} else {

		nodeVar14 = exp( ( nodeVar9 * 144.0 ) );

	}

	nodeVar15 = nodeVar14;
	nodeVar8 = ( nodeVar8 + nodeVar15 );
	let nodeConst2 = ( nodeVar6 + -12 );
	nodeVar16 = textureLoad( nodeUniform1, int2( nodeVar0.x, ( clamp( nodeConst2, 0, 31 ) + ( nodeVar3 * 32 ) ) ), uint( 0u ) ).xy;

	if (( ( ( nodeConst2 >= 0 ) && ( nodeConst2 < 32 ) ) )) {

		nodeVar17 = nodeVar15;

	} else {

		nodeVar17 = 0.0;

	}

	nodeVar7 = ( nodeVar7 + ( nodeVar16 * float2( nodeVar17 ) ) );

	if (( nodeVar5 )) {

		nodeVar18 = 0.0036780482321592417;

	} else {

		nodeVar18 = exp( ( nodeVar9 * 121.0 ) );

	}

	nodeVar19 = nodeVar18;
	nodeVar8 = ( nodeVar8 + nodeVar19 );
	let nodeConst3 = ( nodeVar6 + -11 );
	nodeVar20 = textureLoad( nodeUniform1, int2( nodeVar0.x, ( clamp( nodeConst3, 0, 31 ) + ( nodeVar3 * 32 ) ) ), uint( 0u ) ).xy;

	if (( ( ( nodeConst3 >= 0 ) && ( nodeConst3 < 32 ) ) )) {

		nodeVar21 = nodeVar19;

	} else {

		nodeVar21 = 0.0;

	}

	nodeVar7 = ( nodeVar7 + ( nodeVar20 * float2( nodeVar21 ) ) );

	if (( nodeVar5 )) {

		nodeVar22 = 0.006433725972796768;

	} else {

		nodeVar22 = exp( ( nodeVar9 * 100.0 ) );

	}

	nodeVar23 = nodeVar22;
	nodeVar8 = ( nodeVar8 + nodeVar23 );
	let nodeConst4 = ( nodeVar6 + -10 );
	nodeVar24 = textureLoad( nodeUniform1, int2( nodeVar0.x, ( clamp( nodeConst4, 0, 31 ) + ( nodeVar3 * 32 ) ) ), uint( 0u ) ).xy;

	if (( ( ( nodeConst4 >= 0 ) && ( nodeConst4 < 32 ) ) )) {

		nodeVar25 = nodeVar23;

	} else {

		nodeVar25 = 0.0;

	}

	nodeVar7 = ( nodeVar7 + ( nodeVar24 * float2( nodeVar25 ) ) );

	if (( nodeVar5 )) {

		nodeVar26 = 0.010670372729573083;

	} else {

		nodeVar26 = exp( ( nodeVar9 * 81.0 ) );

	}

	nodeVar27 = nodeVar26;
	nodeVar8 = ( nodeVar8 + nodeVar27 );
	let nodeConst5 = ( nodeVar6 + -9 );
	nodeVar28 = textureLoad( nodeUniform1, int2( nodeVar0.x, ( clamp( nodeConst5, 0, 31 ) + ( nodeVar3 * 32 ) ) ), uint( 0u ) ).xy;

	if (( ( ( nodeConst5 >= 0 ) && ( nodeConst5 < 32 ) ) )) {

		nodeVar29 = nodeVar27;

	} else {

		nodeVar29 = 0.0;

	}

	nodeVar7 = ( nodeVar7 + ( nodeVar28 * float2( nodeVar29 ) ) );

	if (( nodeVar5 )) {

		nodeVar30 = 0.016779094207143623;

	} else {

		nodeVar30 = exp( ( nodeVar9 * 64.0 ) );

	}

	nodeVar31 = nodeVar30;
	nodeVar8 = ( nodeVar8 + nodeVar31 );
	let nodeConst6 = ( nodeVar6 + -8 );
	nodeVar32 = textureLoad( nodeUniform1, int2( nodeVar0.x, ( clamp( nodeConst6, 0, 31 ) + ( nodeVar3 * 32 ) ) ), uint( 0u ) ).xy;

	if (( ( ( nodeConst6 >= 0 ) && ( nodeConst6 < 32 ) ) )) {

		nodeVar33 = nodeVar31;

	} else {

		nodeVar33 = 0.0;

	}

	nodeVar7 = ( nodeVar7 + ( nodeVar32 * float2( nodeVar33 ) ) );

	if (( nodeVar5 )) {

		nodeVar34 = 0.025016660004489367;

	} else {

		nodeVar34 = exp( ( nodeVar9 * 49.0 ) );

	}

	nodeVar35 = nodeVar34;
	nodeVar8 = ( nodeVar8 + nodeVar35 );
	let nodeConst7 = ( nodeVar6 + -7 );
	nodeVar36 = textureLoad( nodeUniform1, int2( nodeVar0.x, ( clamp( nodeConst7, 0, 31 ) + ( nodeVar3 * 32 ) ) ), uint( 0u ) ).xy;

	if (( ( ( nodeConst7 >= 0 ) && ( nodeConst7 < 32 ) ) )) {

		nodeVar37 = nodeVar35;

	} else {

		nodeVar37 = 0.0;

	}

	nodeVar7 = ( nodeVar7 + ( nodeVar36 * float2( nodeVar37 ) ) );

	if (( nodeVar5 )) {

		nodeVar38 = 0.0353640528944009;

	} else {

		nodeVar38 = exp( ( nodeVar9 * 36.0 ) );

	}

	nodeVar39 = nodeVar38;
	nodeVar8 = ( nodeVar8 + nodeVar39 );
	let nodeConst8 = ( nodeVar6 + -6 );
	nodeVar40 = textureLoad( nodeUniform1, int2( nodeVar0.x, ( clamp( nodeConst8, 0, 31 ) + ( nodeVar3 * 32 ) ) ), uint( 0u ) ).xy;

	if (( ( ( nodeConst8 >= 0 ) && ( nodeConst8 < 32 ) ) )) {

		nodeVar41 = nodeVar39;

	} else {

		nodeVar41 = 0.0;

	}

	nodeVar7 = ( nodeVar7 + ( nodeVar40 * float2( nodeVar41 ) ) );

	if (( nodeVar5 )) {

		nodeVar42 = 0.04739872158419048;

	} else {

		nodeVar42 = exp( ( nodeVar9 * 25.0 ) );

	}

	nodeVar43 = nodeVar42;
	nodeVar8 = ( nodeVar8 + nodeVar43 );
	let nodeConst9 = ( nodeVar6 + -5 );
	nodeVar44 = textureLoad( nodeUniform1, int2( nodeVar0.x, ( clamp( nodeConst9, 0, 31 ) + ( nodeVar3 * 32 ) ) ), uint( 0u ) ).xy;

	if (( ( ( nodeConst9 >= 0 ) && ( nodeConst9 < 32 ) ) )) {

		nodeVar45 = nodeVar43;

	} else {

		nodeVar45 = 0.0;

	}

	nodeVar7 = ( nodeVar7 + ( nodeVar44 * float2( nodeVar45 ) ) );

	if (( nodeVar5 )) {

		nodeVar46 = 0.06023419582204014;

	} else {

		nodeVar46 = exp( ( nodeVar9 * 16.0 ) );

	}

	nodeVar47 = nodeVar46;
	nodeVar8 = ( nodeVar8 + nodeVar47 );
	let nodeConst10 = ( nodeVar6 + -4 );
	nodeVar48 = textureLoad( nodeUniform1, int2( nodeVar0.x, ( clamp( nodeConst10, 0, 31 ) + ( nodeVar3 * 32 ) ) ), uint( 0u ) ).xy;

	if (( ( ( nodeConst10 >= 0 ) && ( nodeConst10 < 32 ) ) )) {

		nodeVar49 = nodeVar47;

	} else {

		nodeVar49 = 0.0;

	}

	nodeVar7 = ( nodeVar7 + ( nodeVar48 * float2( nodeVar49 ) ) );

	if (( nodeVar5 )) {

		nodeVar50 = 0.07257574394020286;

	} else {

		nodeVar50 = exp( ( nodeVar9 * 9.0 ) );

	}

	nodeVar51 = nodeVar50;
	nodeVar8 = ( nodeVar8 + nodeVar51 );
	let nodeConst11 = ( nodeVar6 + -3 );
	nodeVar52 = textureLoad( nodeUniform1, int2( nodeVar0.x, ( clamp( nodeConst11, 0, 31 ) + ( nodeVar3 * 32 ) ) ), uint( 0u ) ).xy;

	if (( ( ( nodeConst11 >= 0 ) && ( nodeConst11 < 32 ) ) )) {

		nodeVar53 = nodeVar51;

	} else {

		nodeVar53 = 0.0;

	}

	nodeVar7 = ( nodeVar7 + ( nodeVar52 * float2( nodeVar53 ) ) );

	if (( nodeVar5 )) {

		nodeVar54 = 0.08291092636230724;

	} else {

		nodeVar54 = exp( ( nodeVar9 * 4.0 ) );

	}

	nodeVar55 = nodeVar54;
	nodeVar8 = ( nodeVar8 + nodeVar55 );
	let nodeConst12 = ( nodeVar6 + -2 );
	nodeVar56 = textureLoad( nodeUniform1, int2( nodeVar0.x, ( clamp( nodeConst12, 0, 31 ) + ( nodeVar3 * 32 ) ) ), uint( 0u ) ).xy;

	if (( ( ( nodeConst12 >= 0 ) && ( nodeConst12 < 32 ) ) )) {

		nodeVar57 = nodeVar55;

	} else {

		nodeVar57 = 0.0;

	}

	nodeVar7 = ( nodeVar7 + ( nodeVar56 * float2( nodeVar57 ) ) );

	if (( nodeVar5 )) {

		nodeVar58 = 0.08980570577416948;

	} else {

		nodeVar58 = exp( ( nodeVar9 * 1.0 ) );

	}

	nodeVar59 = nodeVar58;
	nodeVar8 = ( nodeVar8 + nodeVar59 );
	let nodeConst13 = ( nodeVar6 + -1 );
	nodeVar60 = textureLoad( nodeUniform1, int2( nodeVar0.x, ( clamp( nodeConst13, 0, 31 ) + ( nodeVar3 * 32 ) ) ), uint( 0u ) ).xy;

	if (( ( ( nodeConst13 >= 0 ) && ( nodeConst13 < 32 ) ) )) {

		nodeVar61 = nodeVar59;

	} else {

		nodeVar61 = 0.0;

	}

	nodeVar7 = ( nodeVar7 + ( nodeVar60 * float2( nodeVar61 ) ) );

	if (( nodeVar5 )) {

		nodeVar62 = 0.09222910294446676;

	} else {

		nodeVar62 = exp( ( nodeVar9 * 0.0 ) );

	}

	nodeVar63 = nodeVar62;
	nodeVar8 = ( nodeVar8 + nodeVar63 );
	let nodeConst14 = ( nodeVar6 + 0 );
	nodeVar64 = textureLoad( nodeUniform1, int2( nodeVar0.x, ( clamp( nodeConst14, 0, 31 ) + ( nodeVar3 * 32 ) ) ), uint( 0u ) ).xy;

	if (( ( ( nodeConst14 >= 0 ) && ( nodeConst14 < 32 ) ) )) {

		nodeVar65 = nodeVar63;

	} else {

		nodeVar65 = 0.0;

	}

	nodeVar7 = ( nodeVar7 + ( nodeVar64 * float2( nodeVar65 ) ) );

	if (( nodeVar5 )) {

		nodeVar66 = 0.08980570577416948;

	} else {

		nodeVar66 = exp( ( nodeVar9 * 1.0 ) );

	}

	nodeVar67 = nodeVar66;
	nodeVar8 = ( nodeVar8 + nodeVar67 );
	let nodeConst15 = ( nodeVar6 + 1 );
	nodeVar68 = textureLoad( nodeUniform1, int2( nodeVar0.x, ( clamp( nodeConst15, 0, 31 ) + ( nodeVar3 * 32 ) ) ), uint( 0u ) ).xy;

	if (( ( ( nodeConst15 >= 0 ) && ( nodeConst15 < 32 ) ) )) {

		nodeVar69 = nodeVar67;

	} else {

		nodeVar69 = 0.0;

	}

	nodeVar7 = ( nodeVar7 + ( nodeVar68 * float2( nodeVar69 ) ) );

	if (( nodeVar5 )) {

		nodeVar70 = 0.08291092636230724;

	} else {

		nodeVar70 = exp( ( nodeVar9 * 4.0 ) );

	}

	nodeVar71 = nodeVar70;
	nodeVar8 = ( nodeVar8 + nodeVar71 );
	let nodeConst16 = ( nodeVar6 + 2 );
	nodeVar72 = textureLoad( nodeUniform1, int2( nodeVar0.x, ( clamp( nodeConst16, 0, 31 ) + ( nodeVar3 * 32 ) ) ), uint( 0u ) ).xy;

	if (( ( ( nodeConst16 >= 0 ) && ( nodeConst16 < 32 ) ) )) {

		nodeVar73 = nodeVar71;

	} else {

		nodeVar73 = 0.0;

	}

	nodeVar7 = ( nodeVar7 + ( nodeVar72 * float2( nodeVar73 ) ) );

	if (( nodeVar5 )) {

		nodeVar74 = 0.07257574394020286;

	} else {

		nodeVar74 = exp( ( nodeVar9 * 9.0 ) );

	}

	nodeVar75 = nodeVar74;
	nodeVar8 = ( nodeVar8 + nodeVar75 );
	let nodeConst17 = ( nodeVar6 + 3 );
	nodeVar76 = textureLoad( nodeUniform1, int2( nodeVar0.x, ( clamp( nodeConst17, 0, 31 ) + ( nodeVar3 * 32 ) ) ), uint( 0u ) ).xy;

	if (( ( ( nodeConst17 >= 0 ) && ( nodeConst17 < 32 ) ) )) {

		nodeVar77 = nodeVar75;

	} else {

		nodeVar77 = 0.0;

	}

	nodeVar7 = ( nodeVar7 + ( nodeVar76 * float2( nodeVar77 ) ) );

	if (( nodeVar5 )) {

		nodeVar78 = 0.06023419582204014;

	} else {

		nodeVar78 = exp( ( nodeVar9 * 16.0 ) );

	}

	nodeVar79 = nodeVar78;
	nodeVar8 = ( nodeVar8 + nodeVar79 );
	let nodeConst18 = ( nodeVar6 + 4 );
	nodeVar80 = textureLoad( nodeUniform1, int2( nodeVar0.x, ( clamp( nodeConst18, 0, 31 ) + ( nodeVar3 * 32 ) ) ), uint( 0u ) ).xy;

	if (( ( ( nodeConst18 >= 0 ) && ( nodeConst18 < 32 ) ) )) {

		nodeVar81 = nodeVar79;

	} else {

		nodeVar81 = 0.0;

	}

	nodeVar7 = ( nodeVar7 + ( nodeVar80 * float2( nodeVar81 ) ) );

	if (( nodeVar5 )) {

		nodeVar82 = 0.04739872158419048;

	} else {

		nodeVar82 = exp( ( nodeVar9 * 25.0 ) );

	}

	nodeVar83 = nodeVar82;
	nodeVar8 = ( nodeVar8 + nodeVar83 );
	let nodeConst19 = ( nodeVar6 + 5 );
	nodeVar84 = textureLoad( nodeUniform1, int2( nodeVar0.x, ( clamp( nodeConst19, 0, 31 ) + ( nodeVar3 * 32 ) ) ), uint( 0u ) ).xy;

	if (( ( ( nodeConst19 >= 0 ) && ( nodeConst19 < 32 ) ) )) {

		nodeVar85 = nodeVar83;

	} else {

		nodeVar85 = 0.0;

	}

	nodeVar7 = ( nodeVar7 + ( nodeVar84 * float2( nodeVar85 ) ) );

	if (( nodeVar5 )) {

		nodeVar86 = 0.0353640528944009;

	} else {

		nodeVar86 = exp( ( nodeVar9 * 36.0 ) );

	}

	nodeVar87 = nodeVar86;
	nodeVar8 = ( nodeVar8 + nodeVar87 );
	let nodeConst20 = ( nodeVar6 + 6 );
	nodeVar88 = textureLoad( nodeUniform1, int2( nodeVar0.x, ( clamp( nodeConst20, 0, 31 ) + ( nodeVar3 * 32 ) ) ), uint( 0u ) ).xy;

	if (( ( ( nodeConst20 >= 0 ) && ( nodeConst20 < 32 ) ) )) {

		nodeVar89 = nodeVar87;

	} else {

		nodeVar89 = 0.0;

	}

	nodeVar7 = ( nodeVar7 + ( nodeVar88 * float2( nodeVar89 ) ) );

	if (( nodeVar5 )) {

		nodeVar90 = 0.025016660004489367;

	} else {

		nodeVar90 = exp( ( nodeVar9 * 49.0 ) );

	}

	nodeVar91 = nodeVar90;
	nodeVar8 = ( nodeVar8 + nodeVar91 );
	let nodeConst21 = ( nodeVar6 + 7 );
	nodeVar92 = textureLoad( nodeUniform1, int2( nodeVar0.x, ( clamp( nodeConst21, 0, 31 ) + ( nodeVar3 * 32 ) ) ), uint( 0u ) ).xy;

	if (( ( ( nodeConst21 >= 0 ) && ( nodeConst21 < 32 ) ) )) {

		nodeVar93 = nodeVar91;

	} else {

		nodeVar93 = 0.0;

	}

	nodeVar7 = ( nodeVar7 + ( nodeVar92 * float2( nodeVar93 ) ) );

	if (( nodeVar5 )) {

		nodeVar94 = 0.016779094207143623;

	} else {

		nodeVar94 = exp( ( nodeVar9 * 64.0 ) );

	}

	nodeVar95 = nodeVar94;
	nodeVar8 = ( nodeVar8 + nodeVar95 );
	let nodeConst22 = ( nodeVar6 + 8 );
	nodeVar96 = textureLoad( nodeUniform1, int2( nodeVar0.x, ( clamp( nodeConst22, 0, 31 ) + ( nodeVar3 * 32 ) ) ), uint( 0u ) ).xy;

	if (( ( ( nodeConst22 >= 0 ) && ( nodeConst22 < 32 ) ) )) {

		nodeVar97 = nodeVar95;

	} else {

		nodeVar97 = 0.0;

	}

	nodeVar7 = ( nodeVar7 + ( nodeVar96 * float2( nodeVar97 ) ) );

	if (( nodeVar5 )) {

		nodeVar98 = 0.010670372729573083;

	} else {

		nodeVar98 = exp( ( nodeVar9 * 81.0 ) );

	}

	nodeVar99 = nodeVar98;
	nodeVar8 = ( nodeVar8 + nodeVar99 );
	let nodeConst23 = ( nodeVar6 + 9 );
	nodeVar100 = textureLoad( nodeUniform1, int2( nodeVar0.x, ( clamp( nodeConst23, 0, 31 ) + ( nodeVar3 * 32 ) ) ), uint( 0u ) ).xy;

	if (( ( ( nodeConst23 >= 0 ) && ( nodeConst23 < 32 ) ) )) {

		nodeVar101 = nodeVar99;

	} else {

		nodeVar101 = 0.0;

	}

	nodeVar7 = ( nodeVar7 + ( nodeVar100 * float2( nodeVar101 ) ) );

	if (( nodeVar5 )) {

		nodeVar102 = 0.006433725972796768;

	} else {

		nodeVar102 = exp( ( nodeVar9 * 100.0 ) );

	}

	nodeVar103 = nodeVar102;
	nodeVar8 = ( nodeVar8 + nodeVar103 );
	let nodeConst24 = ( nodeVar6 + 10 );
	nodeVar104 = textureLoad( nodeUniform1, int2( nodeVar0.x, ( clamp( nodeConst24, 0, 31 ) + ( nodeVar3 * 32 ) ) ), uint( 0u ) ).xy;

	if (( ( ( nodeConst24 >= 0 ) && ( nodeConst24 < 32 ) ) )) {

		nodeVar105 = nodeVar103;

	} else {

		nodeVar105 = 0.0;

	}

	nodeVar7 = ( nodeVar7 + ( nodeVar104 * float2( nodeVar105 ) ) );

	if (( nodeVar5 )) {

		nodeVar106 = 0.0036780482321592417;

	} else {

		nodeVar106 = exp( ( nodeVar9 * 121.0 ) );

	}

	nodeVar107 = nodeVar106;
	nodeVar8 = ( nodeVar8 + nodeVar107 );
	let nodeConst25 = ( nodeVar6 + 11 );
	nodeVar108 = textureLoad( nodeUniform1, int2( nodeVar0.x, ( clamp( nodeConst25, 0, 31 ) + ( nodeVar3 * 32 ) ) ), uint( 0u ) ).xy;

	if (( ( ( nodeConst25 >= 0 ) && ( nodeConst25 < 32 ) ) )) {

		nodeVar109 = nodeVar107;

	} else {

		nodeVar109 = 0.0;

	}

	nodeVar7 = ( nodeVar7 + ( nodeVar108 * float2( nodeVar109 ) ) );

	if (( nodeVar5 )) {

		nodeVar110 = 0.0019936282189582147;

	} else {

		nodeVar110 = exp( ( nodeVar9 * 144.0 ) );

	}

	nodeVar111 = nodeVar110;
	nodeVar8 = ( nodeVar8 + nodeVar111 );
	let nodeConst26 = ( nodeVar6 + 12 );
	nodeVar112 = textureLoad( nodeUniform1, int2( nodeVar0.x, ( clamp( nodeConst26, 0, 31 ) + ( nodeVar3 * 32 ) ) ), uint( 0u ) ).xy;

	if (( ( ( nodeConst26 >= 0 ) && ( nodeConst26 < 32 ) ) )) {

		nodeVar113 = nodeVar111;

	} else {

		nodeVar113 = 0.0;

	}

	nodeVar7 = ( nodeVar7 + ( nodeVar112 * float2( nodeVar113 ) ) );

	if (( nodeVar5 )) {

		nodeVar114 = 0.0010245727853352745;

	} else {

		nodeVar114 = exp( ( nodeVar9 * 169.0 ) );

	}

	nodeVar115 = nodeVar114;
	nodeVar8 = ( nodeVar8 + nodeVar115 );
	let nodeConst27 = ( nodeVar6 + 13 );
	nodeVar116 = textureLoad( nodeUniform1, int2( nodeVar0.x, ( clamp( nodeConst27, 0, 31 ) + ( nodeVar3 * 32 ) ) ), uint( 0u ) ).xy;

	if (( ( ( nodeConst27 >= 0 ) && ( nodeConst27 < 32 ) ) )) {

		nodeVar117 = nodeVar115;

	} else {

		nodeVar117 = 0.0;

	}

	nodeVar7 = ( nodeVar7 + ( nodeVar116 * float2( nodeVar117 ) ) );
	nodeVar118 = ( nodeVar7 / float2( nodeVar8 ) );

	if (( ( nodeVar0.y == 2080 ) )) {

		nodeVar119 = float2( 0.0, 0.0 );

		for ( int i = 0; i < 64; i ++ ) {

			nodeVar120 = textureLoad( nodeUniform1, int2( i, 2080 ), uint( 0u ) ).xy;
			nodeVar119 = ( nodeVar119 + nodeVar120 );

		}

		nodeVar118 = ( nodeVar119 / float2( 64.0 ) );
		

	}


	

	output.color = float4( nodeVar118, 0.0, 1.0 );

	return output;
}
