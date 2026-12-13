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

static OutputStruct output = (OutputStruct)0;

[[vk::binding(1, 1)]] Texture2D<float4> nodeUniform0 : register(t1, space1);

static int2 nodeVar0 = (int2)0;

static int nodeVar1 = (int)0;

static int nodeVar2 = (int)0;

static int nodeVar3 = (int)0;

static bool nodeVar4 = (bool)0;

static int nodeVar5 = (int)0;

static float2 nodeVar6 = (float2)0;

static float nodeVar7 = (float)0;

static float nodeVar8 = (float)0;

static float nodeVar9 = (float)0;

static float nodeVar10 = (float)0;

static float2 nodeVar11 = (float2)0;

static float nodeVar12 = (float)0;

static float nodeVar13 = (float)0;

static float nodeVar14 = (float)0;

static float2 nodeVar15 = (float2)0;

static float nodeVar16 = (float)0;

static float nodeVar17 = (float)0;

static float nodeVar18 = (float)0;

static float2 nodeVar19 = (float2)0;

static float nodeVar20 = (float)0;

static float nodeVar21 = (float)0;

static float nodeVar22 = (float)0;

static float2 nodeVar23 = (float2)0;

static float nodeVar24 = (float)0;

static float nodeVar25 = (float)0;

static float nodeVar26 = (float)0;

static float2 nodeVar27 = (float2)0;

static float nodeVar28 = (float)0;

static float nodeVar29 = (float)0;

static float nodeVar30 = (float)0;

static float2 nodeVar31 = (float2)0;

static float nodeVar32 = (float)0;

static float nodeVar33 = (float)0;

static float nodeVar34 = (float)0;

static float2 nodeVar35 = (float2)0;

static float nodeVar36 = (float)0;

static float nodeVar37 = (float)0;

static float nodeVar38 = (float)0;

static float2 nodeVar39 = (float2)0;

static float nodeVar40 = (float)0;

static float nodeVar41 = (float)0;

static float nodeVar42 = (float)0;

static float2 nodeVar43 = (float2)0;

static float nodeVar44 = (float)0;

static float nodeVar45 = (float)0;

static float nodeVar46 = (float)0;

static float2 nodeVar47 = (float2)0;

static float nodeVar48 = (float)0;

static float nodeVar49 = (float)0;

static float nodeVar50 = (float)0;

static float2 nodeVar51 = (float2)0;

static float nodeVar52 = (float)0;

static float nodeVar53 = (float)0;

static float nodeVar54 = (float)0;

static float2 nodeVar55 = (float2)0;

static float nodeVar56 = (float)0;

static float nodeVar57 = (float)0;

static float nodeVar58 = (float)0;

static float2 nodeVar59 = (float2)0;

static float nodeVar60 = (float)0;

static float nodeVar61 = (float)0;

static float nodeVar62 = (float)0;

static float2 nodeVar63 = (float2)0;

static float nodeVar64 = (float)0;

static float nodeVar65 = (float)0;

static float nodeVar66 = (float)0;

static float2 nodeVar67 = (float2)0;

static float nodeVar68 = (float)0;

static float nodeVar69 = (float)0;

static float nodeVar70 = (float)0;

static float2 nodeVar71 = (float2)0;

static float nodeVar72 = (float)0;

static float nodeVar73 = (float)0;

static float nodeVar74 = (float)0;

static float2 nodeVar75 = (float2)0;

static float nodeVar76 = (float)0;

static float nodeVar77 = (float)0;

static float nodeVar78 = (float)0;

static float2 nodeVar79 = (float2)0;

static float nodeVar80 = (float)0;

static float nodeVar81 = (float)0;

static float nodeVar82 = (float)0;

static float2 nodeVar83 = (float2)0;

static float nodeVar84 = (float)0;

static float nodeVar85 = (float)0;

static float nodeVar86 = (float)0;

static float2 nodeVar87 = (float2)0;

static float nodeVar88 = (float)0;

static float nodeVar89 = (float)0;

static float nodeVar90 = (float)0;

static float2 nodeVar91 = (float2)0;

static float nodeVar92 = (float)0;

static float nodeVar93 = (float)0;

static float nodeVar94 = (float)0;

static float2 nodeVar95 = (float2)0;

static float nodeVar96 = (float)0;

static float nodeVar97 = (float)0;

static float nodeVar98 = (float)0;

static float2 nodeVar99 = (float2)0;

static float nodeVar100 = (float)0;

static float nodeVar101 = (float)0;

static float nodeVar102 = (float)0;

static float2 nodeVar103 = (float2)0;

static float nodeVar104 = (float)0;

static float nodeVar105 = (float)0;

static float nodeVar106 = (float)0;

static float2 nodeVar107 = (float2)0;

static float nodeVar108 = (float)0;

static float nodeVar109 = (float)0;

static float nodeVar110 = (float)0;

static float2 nodeVar111 = (float2)0;

static float nodeVar112 = (float)0;

static float nodeVar113 = (float)0;

static float nodeVar114 = (float)0;

static float2 nodeVar115 = (float2)0;

static float nodeVar116 = (float)0;

static float2 nodeVar117 = (float2)0;

static float2 nodeVar118 = (float2)0;

static float2 nodeVar119 = (float2)0;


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
	nodeVar4 = ( nodeVar3 == 64 );
	nodeVar5 = nodeVar0.x;
	nodeVar6 = float2( 0.0, 0.0 );
	nodeVar7 = 0.0;
	nodeVar8 = ( -0.5 / ( 1.5 * 1.5 ) );

	if (( nodeVar4 )) {

		nodeVar9 = 0.0010245727853352745;

	} else {

		nodeVar9 = exp( ( nodeVar8 * 169.0 ) );

	}

	nodeVar10 = nodeVar9;
	nodeVar7 = ( nodeVar7 + nodeVar10 );
	let nodeConst0 = ( nodeVar5 + -13 );
	nodeVar11 = textureLoad( nodeUniform0, int2( clamp( nodeConst0, 0, 63 ), nodeVar2 ), uint( 0u ) ).xy;

	if (( ( ( nodeConst0 >= 0 ) && ( nodeConst0 < 64 ) ) )) {

		nodeVar12 = nodeVar10;

	} else {

		nodeVar12 = 0.0;

	}

	nodeVar6 = ( nodeVar6 + ( nodeVar11 * float2( nodeVar12 ) ) );

	if (( nodeVar4 )) {

		nodeVar13 = 0.0019936282189582147;

	} else {

		nodeVar13 = exp( ( nodeVar8 * 144.0 ) );

	}

	nodeVar14 = nodeVar13;
	nodeVar7 = ( nodeVar7 + nodeVar14 );
	let nodeConst1 = ( nodeVar5 + -12 );
	nodeVar15 = textureLoad( nodeUniform0, int2( clamp( nodeConst1, 0, 63 ), nodeVar2 ), uint( 0u ) ).xy;

	if (( ( ( nodeConst1 >= 0 ) && ( nodeConst1 < 64 ) ) )) {

		nodeVar16 = nodeVar14;

	} else {

		nodeVar16 = 0.0;

	}

	nodeVar6 = ( nodeVar6 + ( nodeVar15 * float2( nodeVar16 ) ) );

	if (( nodeVar4 )) {

		nodeVar17 = 0.0036780482321592417;

	} else {

		nodeVar17 = exp( ( nodeVar8 * 121.0 ) );

	}

	nodeVar18 = nodeVar17;
	nodeVar7 = ( nodeVar7 + nodeVar18 );
	let nodeConst2 = ( nodeVar5 + -11 );
	nodeVar19 = textureLoad( nodeUniform0, int2( clamp( nodeConst2, 0, 63 ), nodeVar2 ), uint( 0u ) ).xy;

	if (( ( ( nodeConst2 >= 0 ) && ( nodeConst2 < 64 ) ) )) {

		nodeVar20 = nodeVar18;

	} else {

		nodeVar20 = 0.0;

	}

	nodeVar6 = ( nodeVar6 + ( nodeVar19 * float2( nodeVar20 ) ) );

	if (( nodeVar4 )) {

		nodeVar21 = 0.006433725972796768;

	} else {

		nodeVar21 = exp( ( nodeVar8 * 100.0 ) );

	}

	nodeVar22 = nodeVar21;
	nodeVar7 = ( nodeVar7 + nodeVar22 );
	let nodeConst3 = ( nodeVar5 + -10 );
	nodeVar23 = textureLoad( nodeUniform0, int2( clamp( nodeConst3, 0, 63 ), nodeVar2 ), uint( 0u ) ).xy;

	if (( ( ( nodeConst3 >= 0 ) && ( nodeConst3 < 64 ) ) )) {

		nodeVar24 = nodeVar22;

	} else {

		nodeVar24 = 0.0;

	}

	nodeVar6 = ( nodeVar6 + ( nodeVar23 * float2( nodeVar24 ) ) );

	if (( nodeVar4 )) {

		nodeVar25 = 0.010670372729573083;

	} else {

		nodeVar25 = exp( ( nodeVar8 * 81.0 ) );

	}

	nodeVar26 = nodeVar25;
	nodeVar7 = ( nodeVar7 + nodeVar26 );
	let nodeConst4 = ( nodeVar5 + -9 );
	nodeVar27 = textureLoad( nodeUniform0, int2( clamp( nodeConst4, 0, 63 ), nodeVar2 ), uint( 0u ) ).xy;

	if (( ( ( nodeConst4 >= 0 ) && ( nodeConst4 < 64 ) ) )) {

		nodeVar28 = nodeVar26;

	} else {

		nodeVar28 = 0.0;

	}

	nodeVar6 = ( nodeVar6 + ( nodeVar27 * float2( nodeVar28 ) ) );

	if (( nodeVar4 )) {

		nodeVar29 = 0.016779094207143623;

	} else {

		nodeVar29 = exp( ( nodeVar8 * 64.0 ) );

	}

	nodeVar30 = nodeVar29;
	nodeVar7 = ( nodeVar7 + nodeVar30 );
	let nodeConst5 = ( nodeVar5 + -8 );
	nodeVar31 = textureLoad( nodeUniform0, int2( clamp( nodeConst5, 0, 63 ), nodeVar2 ), uint( 0u ) ).xy;

	if (( ( ( nodeConst5 >= 0 ) && ( nodeConst5 < 64 ) ) )) {

		nodeVar32 = nodeVar30;

	} else {

		nodeVar32 = 0.0;

	}

	nodeVar6 = ( nodeVar6 + ( nodeVar31 * float2( nodeVar32 ) ) );

	if (( nodeVar4 )) {

		nodeVar33 = 0.025016660004489367;

	} else {

		nodeVar33 = exp( ( nodeVar8 * 49.0 ) );

	}

	nodeVar34 = nodeVar33;
	nodeVar7 = ( nodeVar7 + nodeVar34 );
	let nodeConst6 = ( nodeVar5 + -7 );
	nodeVar35 = textureLoad( nodeUniform0, int2( clamp( nodeConst6, 0, 63 ), nodeVar2 ), uint( 0u ) ).xy;

	if (( ( ( nodeConst6 >= 0 ) && ( nodeConst6 < 64 ) ) )) {

		nodeVar36 = nodeVar34;

	} else {

		nodeVar36 = 0.0;

	}

	nodeVar6 = ( nodeVar6 + ( nodeVar35 * float2( nodeVar36 ) ) );

	if (( nodeVar4 )) {

		nodeVar37 = 0.0353640528944009;

	} else {

		nodeVar37 = exp( ( nodeVar8 * 36.0 ) );

	}

	nodeVar38 = nodeVar37;
	nodeVar7 = ( nodeVar7 + nodeVar38 );
	let nodeConst7 = ( nodeVar5 + -6 );
	nodeVar39 = textureLoad( nodeUniform0, int2( clamp( nodeConst7, 0, 63 ), nodeVar2 ), uint( 0u ) ).xy;

	if (( ( ( nodeConst7 >= 0 ) && ( nodeConst7 < 64 ) ) )) {

		nodeVar40 = nodeVar38;

	} else {

		nodeVar40 = 0.0;

	}

	nodeVar6 = ( nodeVar6 + ( nodeVar39 * float2( nodeVar40 ) ) );

	if (( nodeVar4 )) {

		nodeVar41 = 0.04739872158419048;

	} else {

		nodeVar41 = exp( ( nodeVar8 * 25.0 ) );

	}

	nodeVar42 = nodeVar41;
	nodeVar7 = ( nodeVar7 + nodeVar42 );
	let nodeConst8 = ( nodeVar5 + -5 );
	nodeVar43 = textureLoad( nodeUniform0, int2( clamp( nodeConst8, 0, 63 ), nodeVar2 ), uint( 0u ) ).xy;

	if (( ( ( nodeConst8 >= 0 ) && ( nodeConst8 < 64 ) ) )) {

		nodeVar44 = nodeVar42;

	} else {

		nodeVar44 = 0.0;

	}

	nodeVar6 = ( nodeVar6 + ( nodeVar43 * float2( nodeVar44 ) ) );

	if (( nodeVar4 )) {

		nodeVar45 = 0.06023419582204014;

	} else {

		nodeVar45 = exp( ( nodeVar8 * 16.0 ) );

	}

	nodeVar46 = nodeVar45;
	nodeVar7 = ( nodeVar7 + nodeVar46 );
	let nodeConst9 = ( nodeVar5 + -4 );
	nodeVar47 = textureLoad( nodeUniform0, int2( clamp( nodeConst9, 0, 63 ), nodeVar2 ), uint( 0u ) ).xy;

	if (( ( ( nodeConst9 >= 0 ) && ( nodeConst9 < 64 ) ) )) {

		nodeVar48 = nodeVar46;

	} else {

		nodeVar48 = 0.0;

	}

	nodeVar6 = ( nodeVar6 + ( nodeVar47 * float2( nodeVar48 ) ) );

	if (( nodeVar4 )) {

		nodeVar49 = 0.07257574394020286;

	} else {

		nodeVar49 = exp( ( nodeVar8 * 9.0 ) );

	}

	nodeVar50 = nodeVar49;
	nodeVar7 = ( nodeVar7 + nodeVar50 );
	let nodeConst10 = ( nodeVar5 + -3 );
	nodeVar51 = textureLoad( nodeUniform0, int2( clamp( nodeConst10, 0, 63 ), nodeVar2 ), uint( 0u ) ).xy;

	if (( ( ( nodeConst10 >= 0 ) && ( nodeConst10 < 64 ) ) )) {

		nodeVar52 = nodeVar50;

	} else {

		nodeVar52 = 0.0;

	}

	nodeVar6 = ( nodeVar6 + ( nodeVar51 * float2( nodeVar52 ) ) );

	if (( nodeVar4 )) {

		nodeVar53 = 0.08291092636230724;

	} else {

		nodeVar53 = exp( ( nodeVar8 * 4.0 ) );

	}

	nodeVar54 = nodeVar53;
	nodeVar7 = ( nodeVar7 + nodeVar54 );
	let nodeConst11 = ( nodeVar5 + -2 );
	nodeVar55 = textureLoad( nodeUniform0, int2( clamp( nodeConst11, 0, 63 ), nodeVar2 ), uint( 0u ) ).xy;

	if (( ( ( nodeConst11 >= 0 ) && ( nodeConst11 < 64 ) ) )) {

		nodeVar56 = nodeVar54;

	} else {

		nodeVar56 = 0.0;

	}

	nodeVar6 = ( nodeVar6 + ( nodeVar55 * float2( nodeVar56 ) ) );

	if (( nodeVar4 )) {

		nodeVar57 = 0.08980570577416948;

	} else {

		nodeVar57 = exp( ( nodeVar8 * 1.0 ) );

	}

	nodeVar58 = nodeVar57;
	nodeVar7 = ( nodeVar7 + nodeVar58 );
	let nodeConst12 = ( nodeVar5 + -1 );
	nodeVar59 = textureLoad( nodeUniform0, int2( clamp( nodeConst12, 0, 63 ), nodeVar2 ), uint( 0u ) ).xy;

	if (( ( ( nodeConst12 >= 0 ) && ( nodeConst12 < 64 ) ) )) {

		nodeVar60 = nodeVar58;

	} else {

		nodeVar60 = 0.0;

	}

	nodeVar6 = ( nodeVar6 + ( nodeVar59 * float2( nodeVar60 ) ) );

	if (( nodeVar4 )) {

		nodeVar61 = 0.09222910294446676;

	} else {

		nodeVar61 = exp( ( nodeVar8 * 0.0 ) );

	}

	nodeVar62 = nodeVar61;
	nodeVar7 = ( nodeVar7 + nodeVar62 );
	let nodeConst13 = ( nodeVar5 + 0 );
	nodeVar63 = textureLoad( nodeUniform0, int2( clamp( nodeConst13, 0, 63 ), nodeVar2 ), uint( 0u ) ).xy;

	if (( ( ( nodeConst13 >= 0 ) && ( nodeConst13 < 64 ) ) )) {

		nodeVar64 = nodeVar62;

	} else {

		nodeVar64 = 0.0;

	}

	nodeVar6 = ( nodeVar6 + ( nodeVar63 * float2( nodeVar64 ) ) );

	if (( nodeVar4 )) {

		nodeVar65 = 0.08980570577416948;

	} else {

		nodeVar65 = exp( ( nodeVar8 * 1.0 ) );

	}

	nodeVar66 = nodeVar65;
	nodeVar7 = ( nodeVar7 + nodeVar66 );
	let nodeConst14 = ( nodeVar5 + 1 );
	nodeVar67 = textureLoad( nodeUniform0, int2( clamp( nodeConst14, 0, 63 ), nodeVar2 ), uint( 0u ) ).xy;

	if (( ( ( nodeConst14 >= 0 ) && ( nodeConst14 < 64 ) ) )) {

		nodeVar68 = nodeVar66;

	} else {

		nodeVar68 = 0.0;

	}

	nodeVar6 = ( nodeVar6 + ( nodeVar67 * float2( nodeVar68 ) ) );

	if (( nodeVar4 )) {

		nodeVar69 = 0.08291092636230724;

	} else {

		nodeVar69 = exp( ( nodeVar8 * 4.0 ) );

	}

	nodeVar70 = nodeVar69;
	nodeVar7 = ( nodeVar7 + nodeVar70 );
	let nodeConst15 = ( nodeVar5 + 2 );
	nodeVar71 = textureLoad( nodeUniform0, int2( clamp( nodeConst15, 0, 63 ), nodeVar2 ), uint( 0u ) ).xy;

	if (( ( ( nodeConst15 >= 0 ) && ( nodeConst15 < 64 ) ) )) {

		nodeVar72 = nodeVar70;

	} else {

		nodeVar72 = 0.0;

	}

	nodeVar6 = ( nodeVar6 + ( nodeVar71 * float2( nodeVar72 ) ) );

	if (( nodeVar4 )) {

		nodeVar73 = 0.07257574394020286;

	} else {

		nodeVar73 = exp( ( nodeVar8 * 9.0 ) );

	}

	nodeVar74 = nodeVar73;
	nodeVar7 = ( nodeVar7 + nodeVar74 );
	let nodeConst16 = ( nodeVar5 + 3 );
	nodeVar75 = textureLoad( nodeUniform0, int2( clamp( nodeConst16, 0, 63 ), nodeVar2 ), uint( 0u ) ).xy;

	if (( ( ( nodeConst16 >= 0 ) && ( nodeConst16 < 64 ) ) )) {

		nodeVar76 = nodeVar74;

	} else {

		nodeVar76 = 0.0;

	}

	nodeVar6 = ( nodeVar6 + ( nodeVar75 * float2( nodeVar76 ) ) );

	if (( nodeVar4 )) {

		nodeVar77 = 0.06023419582204014;

	} else {

		nodeVar77 = exp( ( nodeVar8 * 16.0 ) );

	}

	nodeVar78 = nodeVar77;
	nodeVar7 = ( nodeVar7 + nodeVar78 );
	let nodeConst17 = ( nodeVar5 + 4 );
	nodeVar79 = textureLoad( nodeUniform0, int2( clamp( nodeConst17, 0, 63 ), nodeVar2 ), uint( 0u ) ).xy;

	if (( ( ( nodeConst17 >= 0 ) && ( nodeConst17 < 64 ) ) )) {

		nodeVar80 = nodeVar78;

	} else {

		nodeVar80 = 0.0;

	}

	nodeVar6 = ( nodeVar6 + ( nodeVar79 * float2( nodeVar80 ) ) );

	if (( nodeVar4 )) {

		nodeVar81 = 0.04739872158419048;

	} else {

		nodeVar81 = exp( ( nodeVar8 * 25.0 ) );

	}

	nodeVar82 = nodeVar81;
	nodeVar7 = ( nodeVar7 + nodeVar82 );
	let nodeConst18 = ( nodeVar5 + 5 );
	nodeVar83 = textureLoad( nodeUniform0, int2( clamp( nodeConst18, 0, 63 ), nodeVar2 ), uint( 0u ) ).xy;

	if (( ( ( nodeConst18 >= 0 ) && ( nodeConst18 < 64 ) ) )) {

		nodeVar84 = nodeVar82;

	} else {

		nodeVar84 = 0.0;

	}

	nodeVar6 = ( nodeVar6 + ( nodeVar83 * float2( nodeVar84 ) ) );

	if (( nodeVar4 )) {

		nodeVar85 = 0.0353640528944009;

	} else {

		nodeVar85 = exp( ( nodeVar8 * 36.0 ) );

	}

	nodeVar86 = nodeVar85;
	nodeVar7 = ( nodeVar7 + nodeVar86 );
	let nodeConst19 = ( nodeVar5 + 6 );
	nodeVar87 = textureLoad( nodeUniform0, int2( clamp( nodeConst19, 0, 63 ), nodeVar2 ), uint( 0u ) ).xy;

	if (( ( ( nodeConst19 >= 0 ) && ( nodeConst19 < 64 ) ) )) {

		nodeVar88 = nodeVar86;

	} else {

		nodeVar88 = 0.0;

	}

	nodeVar6 = ( nodeVar6 + ( nodeVar87 * float2( nodeVar88 ) ) );

	if (( nodeVar4 )) {

		nodeVar89 = 0.025016660004489367;

	} else {

		nodeVar89 = exp( ( nodeVar8 * 49.0 ) );

	}

	nodeVar90 = nodeVar89;
	nodeVar7 = ( nodeVar7 + nodeVar90 );
	let nodeConst20 = ( nodeVar5 + 7 );
	nodeVar91 = textureLoad( nodeUniform0, int2( clamp( nodeConst20, 0, 63 ), nodeVar2 ), uint( 0u ) ).xy;

	if (( ( ( nodeConst20 >= 0 ) && ( nodeConst20 < 64 ) ) )) {

		nodeVar92 = nodeVar90;

	} else {

		nodeVar92 = 0.0;

	}

	nodeVar6 = ( nodeVar6 + ( nodeVar91 * float2( nodeVar92 ) ) );

	if (( nodeVar4 )) {

		nodeVar93 = 0.016779094207143623;

	} else {

		nodeVar93 = exp( ( nodeVar8 * 64.0 ) );

	}

	nodeVar94 = nodeVar93;
	nodeVar7 = ( nodeVar7 + nodeVar94 );
	let nodeConst21 = ( nodeVar5 + 8 );
	nodeVar95 = textureLoad( nodeUniform0, int2( clamp( nodeConst21, 0, 63 ), nodeVar2 ), uint( 0u ) ).xy;

	if (( ( ( nodeConst21 >= 0 ) && ( nodeConst21 < 64 ) ) )) {

		nodeVar96 = nodeVar94;

	} else {

		nodeVar96 = 0.0;

	}

	nodeVar6 = ( nodeVar6 + ( nodeVar95 * float2( nodeVar96 ) ) );

	if (( nodeVar4 )) {

		nodeVar97 = 0.010670372729573083;

	} else {

		nodeVar97 = exp( ( nodeVar8 * 81.0 ) );

	}

	nodeVar98 = nodeVar97;
	nodeVar7 = ( nodeVar7 + nodeVar98 );
	let nodeConst22 = ( nodeVar5 + 9 );
	nodeVar99 = textureLoad( nodeUniform0, int2( clamp( nodeConst22, 0, 63 ), nodeVar2 ), uint( 0u ) ).xy;

	if (( ( ( nodeConst22 >= 0 ) && ( nodeConst22 < 64 ) ) )) {

		nodeVar100 = nodeVar98;

	} else {

		nodeVar100 = 0.0;

	}

	nodeVar6 = ( nodeVar6 + ( nodeVar99 * float2( nodeVar100 ) ) );

	if (( nodeVar4 )) {

		nodeVar101 = 0.006433725972796768;

	} else {

		nodeVar101 = exp( ( nodeVar8 * 100.0 ) );

	}

	nodeVar102 = nodeVar101;
	nodeVar7 = ( nodeVar7 + nodeVar102 );
	let nodeConst23 = ( nodeVar5 + 10 );
	nodeVar103 = textureLoad( nodeUniform0, int2( clamp( nodeConst23, 0, 63 ), nodeVar2 ), uint( 0u ) ).xy;

	if (( ( ( nodeConst23 >= 0 ) && ( nodeConst23 < 64 ) ) )) {

		nodeVar104 = nodeVar102;

	} else {

		nodeVar104 = 0.0;

	}

	nodeVar6 = ( nodeVar6 + ( nodeVar103 * float2( nodeVar104 ) ) );

	if (( nodeVar4 )) {

		nodeVar105 = 0.0036780482321592417;

	} else {

		nodeVar105 = exp( ( nodeVar8 * 121.0 ) );

	}

	nodeVar106 = nodeVar105;
	nodeVar7 = ( nodeVar7 + nodeVar106 );
	let nodeConst24 = ( nodeVar5 + 11 );
	nodeVar107 = textureLoad( nodeUniform0, int2( clamp( nodeConst24, 0, 63 ), nodeVar2 ), uint( 0u ) ).xy;

	if (( ( ( nodeConst24 >= 0 ) && ( nodeConst24 < 64 ) ) )) {

		nodeVar108 = nodeVar106;

	} else {

		nodeVar108 = 0.0;

	}

	nodeVar6 = ( nodeVar6 + ( nodeVar107 * float2( nodeVar108 ) ) );

	if (( nodeVar4 )) {

		nodeVar109 = 0.0019936282189582147;

	} else {

		nodeVar109 = exp( ( nodeVar8 * 144.0 ) );

	}

	nodeVar110 = nodeVar109;
	nodeVar7 = ( nodeVar7 + nodeVar110 );
	let nodeConst25 = ( nodeVar5 + 12 );
	nodeVar111 = textureLoad( nodeUniform0, int2( clamp( nodeConst25, 0, 63 ), nodeVar2 ), uint( 0u ) ).xy;

	if (( ( ( nodeConst25 >= 0 ) && ( nodeConst25 < 64 ) ) )) {

		nodeVar112 = nodeVar110;

	} else {

		nodeVar112 = 0.0;

	}

	nodeVar6 = ( nodeVar6 + ( nodeVar111 * float2( nodeVar112 ) ) );

	if (( nodeVar4 )) {

		nodeVar113 = 0.0010245727853352745;

	} else {

		nodeVar113 = exp( ( nodeVar8 * 169.0 ) );

	}

	nodeVar114 = nodeVar113;
	nodeVar7 = ( nodeVar7 + nodeVar114 );
	let nodeConst26 = ( nodeVar5 + 13 );
	nodeVar115 = textureLoad( nodeUniform0, int2( clamp( nodeConst26, 0, 63 ), nodeVar2 ), uint( 0u ) ).xy;

	if (( ( ( nodeConst26 >= 0 ) && ( nodeConst26 < 64 ) ) )) {

		nodeVar116 = nodeVar114;

	} else {

		nodeVar116 = 0.0;

	}

	nodeVar6 = ( nodeVar6 + ( nodeVar115 * float2( nodeVar116 ) ) );
	nodeVar117 = ( nodeVar6 / float2( nodeVar7 ) );

	if (( ( nodeVar0.y == 2080 ) )) {

		nodeVar118 = float2( 0.0, 0.0 );

		for ( int i = 0; i < 32; i ++ ) {

			nodeVar119 = textureLoad( nodeUniform0, int2( nodeVar0.x, ( i + 2048 ) ), uint( 0u ) ).xy;
			nodeVar118 = ( nodeVar118 + nodeVar119 );

		}

		nodeVar117 = ( nodeVar118 / float2( 32.0 ) );
		

	}


	

	output.color = float4( nodeVar117, 0.0, 1.0 );

	return output;
}
