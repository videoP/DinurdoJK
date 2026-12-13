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
    float nodeUniform1;
    float nodeUniform2;
    float nodeUniform3;
    float3 nodeUniform4;
    float3 nodeUniform6;
    float nodeUniform7;
    float nodeUniform8;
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
    float nodeUniform22;
    float3 nodeUniform23;
    float2 nodeUniform25;
    float4 nodeUniform26;
    float3 nodeUniform27;
    float nodeUniform28;
    float nodeUniform31;
    float3 nodeUniform32;
    float3 nodeUniform33;
    float3 nodeUniform34;
    float3 nodeUniform35;
    float2 nodeUniform36;
    float3 nodeUniform37;
    float nodeUniform38;
    float3 nodeUniform39;
    float3 nodeUniform40;
    float nodeUniform41;
    float3 nodeUniform42;
    float nodeUniform43;
    float3 nodeUniform44;
    float3 nodeUniform45;
    float nodeUniform46;
    float nodeUniform47;
    float4 nodeUniform48;
    float nodeUniform49;
    float4x4 nodeUniform52;
};

static OutputStruct output = (OutputStruct)0;

[[vk::binding(2, 1)]] Texture2D<float4> nodeUniform19 : register(t2, space1);

[[vk::binding(3, 1)]] SamplerState nodeUniform24_sampler : register(s3, space1);

[[vk::binding(4, 1)]] Texture2D<float4> nodeUniform24 : register(t4, space1);

[[vk::binding(5, 1)]] SamplerState nodeUniform29_sampler : register(s5, space1);

[[vk::binding(6, 1)]] Texture2D<float4> nodeUniform29 : register(t6, space1);

[[vk::binding(7, 1)]] SamplerState nodeUniform30_sampler : register(s7, space1);

[[vk::binding(8, 1)]] Texture2D<float4> nodeUniform30 : register(t8, space1);

[[vk::binding(1, 1)]] StructuredBuffer<float4> cloudColumnTopRead : register(t1, space1);

uint djk_length_cloudColumnTopRead() { uint n, stride; cloudColumnTopRead.GetDimensions(n,stride); return n; }

[[vk::binding(0, 1)]] ConstantBuffer<objectStruct> object : register(b0, space1);

static float2 nodeVar0 = (float2)0;

static float nodeVar1 = (float)0;

static float nodeVar2 = (float)0;

static float3 nodeVar3 = (float3)0;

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

static float2 nodeVar15 = (float2)0;

static float2 nodeVar16 = (float2)0;

static float3 nodeVar17 = (float3)0;

static float3 nodeVar18 = (float3)0;

static float nodeVar19 = (float)0;

static float nodeVar20 = (float)0;

static float nodeVar21 = (float)0;

static float nodeVar22 = (float)0;

static float nodeVar23 = (float)0;

static float nodeVar24 = (float)0;

static float2 nodeVar25 = (float2)0;

static float2 nodeVar26 = (float2)0;

static float3 nodeVar27 = (float3)0;

static float3 nodeVar28 = (float3)0;

static float nodeVar29 = (float)0;

static float nodeVar30 = (float)0;

static float nodeVar31 = (float)0;

static float nodeVar32 = (float)0;

static float4 nodeVar33 = (float4)0;

static float3 nodeVar34 = (float3)0;

static float nodeVar35 = (float)0;

static float nodeVar36 = (float)0;

static float nodeVar37 = (float)0;

static float3 nodeVar38 = (float3)0;

static float3 nodeVar39 = (float3)0;

static float3 nodeVar40 = (float3)0;

static float3 nodeVar41 = (float3)0;

static float nodeVar42 = (float)0;

static float nodeVar43 = (float)0;

static float nodeVar44 = (float)0;

static float2 nodeVar45 = (float2)0;

static float2 nodeVar46 = (float2)0;

static float2 nodeVar47 = (float2)0;

static float2 nodeVar48 = (float2)0;

static float2 nodeVar49 = (float2)0;

static float2 nodeVar50 = (float2)0;

static float2 nodeVar51 = (float2)0;

static float3 nodeVar52 = (float3)0;

static float4 nodeVar53 = (float4)0;

static float4 nodeVar54 = (float4)0;

static float4 nodeVar55 = (float4)0;

static float4 nodeVar56 = (float4)0;

static float4 nodeVar57 = (float4)0;

static float2 nodeVar58 = (float2)0;

static float nodeVar59 = (float)0;

static float nodeVar60 = (float)0;

static float3 nodeVar61 = (float3)0;

static float nodeVar62 = (float)0;

static float3 nodeVar63 = (float3)0;

static float3 nodeVar64 = (float3)0;

static float nodeVar65 = (float)0;

static float nodeVar66 = (float)0;

static float3 nodeVar67 = (float3)0;

static float nodeVar68 = (float)0;

static float nodeVar69 = (float)0;

static float4 nodeVar70 = (float4)0;

static float4 nodeVar71 = (float4)0;

static float4 nodeVar72 = (float4)0;

static float4 nodeVar73 = (float4)0;

static float4 nodeVar74 = (float4)0;

static float2 nodeVar75 = (float2)0;

static float2 nodeVar76 = (float2)0;

static float2 nodeVar77 = (float2)0;

static float2 nodeVar78 = (float2)0;

static float2 nodeVar79 = (float2)0;

static float3 nodeVar80 = (float3)0;

static float nodeVar81 = (float)0;

static float3 nodeVar82 = (float3)0;

static float3 nodeVar83 = (float3)0;

static float nodeVar84 = (float)0;

static float nodeVar85 = (float)0;

static float3 nodeVar86 = (float3)0;

static float nodeVar87 = (float)0;

static float nodeVar88 = (float)0;

static float4 nodeVar89 = (float4)0;

static float4 nodeVar90 = (float4)0;

static float4 nodeVar91 = (float4)0;

static float4 nodeVar92 = (float4)0;

static float4 nodeVar93 = (float4)0;

static float2 nodeVar94 = (float2)0;

static float2 nodeVar95 = (float2)0;

static float2 nodeVar96 = (float2)0;

static float2 nodeVar97 = (float2)0;

static float2 nodeVar98 = (float2)0;

static float3 nodeVar99 = (float3)0;

static float nodeVar100 = (float)0;

static float3 nodeVar101 = (float3)0;

static float nodeVar102 = (float)0;

static float nodeVar103 = (float)0;

static float3 nodeVar104 = (float3)0;

static float3 nodeVar105 = (float3)0;

static float3 nodeVar106 = (float3)0;

static float2 nodeVar107 = (float2)0;

static float2 nodeVar108 = (float2)0;

static float2 nodeVar109 = (float2)0;

static float2 nodeVar110 = (float2)0;

static float2 nodeVar111 = (float2)0;

static float2 nodeVar112 = (float2)0;

static float2 nodeVar113 = (float2)0;

static float3 nodeVar114 = (float3)0;

static float4 nodeVar115 = (float4)0;

static float4 nodeVar116 = (float4)0;

static float4 nodeVar117 = (float4)0;

static float4 nodeVar118 = (float4)0;

static float4 nodeVar119 = (float4)0;

static float2 nodeVar120 = (float2)0;

static float nodeVar121 = (float)0;

static float nodeVar122 = (float)0;

static float3 nodeVar123 = (float3)0;

static float nodeVar124 = (float)0;

static float3 nodeVar125 = (float3)0;

static float3 nodeVar126 = (float3)0;

static float nodeVar127 = (float)0;

static float nodeVar128 = (float)0;

static float3 nodeVar129 = (float3)0;

static float nodeVar130 = (float)0;

static float nodeVar131 = (float)0;

static float4 nodeVar132 = (float4)0;

static float4 nodeVar133 = (float4)0;

static float4 nodeVar134 = (float4)0;

static float4 nodeVar135 = (float4)0;

static float4 nodeVar136 = (float4)0;

static float2 nodeVar137 = (float2)0;

static float2 nodeVar138 = (float2)0;

static float2 nodeVar139 = (float2)0;

static float2 nodeVar140 = (float2)0;

static float2 nodeVar141 = (float2)0;

static float3 nodeVar142 = (float3)0;

static float nodeVar143 = (float)0;

static float3 nodeVar144 = (float3)0;

static float3 nodeVar145 = (float3)0;

static float nodeVar146 = (float)0;

static float nodeVar147 = (float)0;

static float3 nodeVar148 = (float3)0;

static float nodeVar149 = (float)0;

static float nodeVar150 = (float)0;

static float4 nodeVar151 = (float4)0;

static float4 nodeVar152 = (float4)0;

static float4 nodeVar153 = (float4)0;

static float4 nodeVar154 = (float4)0;

static float4 nodeVar155 = (float4)0;

static float2 nodeVar156 = (float2)0;

static float2 nodeVar157 = (float2)0;

static float2 nodeVar158 = (float2)0;

static float2 nodeVar159 = (float2)0;

static float2 nodeVar160 = (float2)0;

static float3 nodeVar161 = (float3)0;

static float nodeVar162 = (float)0;

static float3 nodeVar163 = (float3)0;

static float3 nodeVar164 = (float3)0;

static float3 nodeVar165 = (float3)0;

static float3 nodeVar166 = (float3)0;

static float3 nodeVar167 = (float3)0;

static float3 nodeVar168 = (float3)0;

static float3 nodeVar169 = (float3)0;

static float4 nodeVar170 = (float4)0;

float hazeExpShare(float x);

float hazeMeanExtinction(float a0, float b0, float3 layer, float3 ground);

float hazeFormKeep(float depth, float g);

float atmoSkyShadow(float3 dir, float3 light, float depth, float softness);

float atmoCornetteShanks(float nu, float g);

float atmoSkyRayleighPhase(float nu, float k);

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


[shader("fragment")]
OutputStruct main(float4 fragCoord : SV_Position) {
nodeVar0 = floor( fragCoord.xy );
	nodeVar1 = floor( ( nodeVar0.x / 128.0 ) );
	let nodeConst0 = ( ( nodeVar0.y + 0.5 ) / 32.0 );
	nodeVar2 = ( nodeConst0 * nodeConst0 );
	let nodeConst1 = ( ( ( ( nodeVar0.x - ( nodeVar1 * 128.0 ) ) + 0.5 ) / 128.0 ) * 6.283185307179586 );
	let nodeConst2 = sqrt( max( ( 1.0 - ( nodeVar2 * nodeVar2 ) ), 0.0 ) );
	nodeVar3 = float3( ( cos( nodeConst1 ) * nodeConst2 ), nodeVar2, ( sin( nodeConst1 ) * nodeConst2 ) );
	nodeVar4 = lerp( ( object.nodeUniform0 + ( object.nodeUniform1 * 0.5 ) ), ( object.nodeUniform0 + 150.0 ), object.nodeUniform2 );
	nodeVar5 = ( 0.0 + 6360000.0 );

	if (( ( nodeVar1 > 1.5 ) )) {

		let nodeConst3 = ( nodeVar4 * ( nodeVar4 + 12720000.0 ) );
		let nodeConst4 = ( nodeVar3.y * 6360000.0 );
		nodeVar6 = ( nodeConst3 / ( sqrt( ( ( nodeConst4 * nodeConst4 ) + nodeConst3 ) ) + nodeConst4 ) );

	} else {

		nodeVar6 = 1000000000.0;

	}


	if (( ( nodeVar3.y < 0.0 ) )) {

		nodeVar7 = ( 0.0 / max( ( - nodeVar3.y ), 0.000001 ) );

	} else {

		nodeVar7 = ( ( - ( nodeVar5 * nodeVar3.y ) ) + sqrt( ( ( ( nodeVar5 * nodeVar5 ) * ( nodeVar3.y * nodeVar3.y ) ) + ( ( 6460000.0 - nodeVar5 ) * ( nodeVar5 + 6460000.0 ) ) ) ) );

	}

	nodeVar8 = min( nodeVar6, nodeVar7 );
	nodeVar9 = min( nodeVar8, object.nodeUniform3 );
	nodeVar10 = dot( nodeVar3, object.nodeUniform4 );
	nodeVar11 = cloudColumnTopRead[ 0u ].w;
	nodeVar12 = cloudColumnTopRead[ 1u ].w;
	let nodeConst5 = clamp( nodeVar3.y, -1.0, 1.0 );
	let nodeConst6 = ( ( 1.0 - ( object.nodeUniform7 * object.nodeUniform7 ) ) / pow( max( ( ( 1.0 + ( object.nodeUniform7 * object.nodeUniform7 ) ) - ( ( nodeVar10 * object.nodeUniform7 ) * 2.0 ) ), 0.0001 ), 1.5 ) );
	nodeVar13 = lerp( 1.0, ( ( ( ( ( ( ( ( ( ( ( ( ( ( object.nodeUniform6.y * -1.5456 ) + 1.3378 ) * object.nodeUniform6.y ) + -0.3245 ) * nodeConst5 ) + ( ( ( ( object.nodeUniform6.y * 0.327 ) + -0.2387 ) * object.nodeUniform6.y ) + 0.0476 ) ) * nodeConst5 ) + ( ( ( ( object.nodeUniform6.y * 1.7246 ) + -1.0249 ) * object.nodeUniform6.y ) + 0.3233 ) ) * nodeConst5 ) + ( ( ( ( object.nodeUniform6.y * -0.2483 ) + 0.3896 ) * object.nodeUniform6.y ) + -0.0331 ) ) * nodeConst5 ) + ( ( ( ( object.nodeUniform6.y * -0.2595 ) + -0.0508 ) * object.nodeUniform6.y ) + 0.8457 ) ) * nodeVar12 ) + ( nodeConst6 * nodeVar11 ) ), lerp( ( object.nodeUniform8 * hazeFormKeep( ( object.nodeUniform9.y * ( nodeVar9 * hazeMeanExtinction( 0.0, ( 0.0 + ( nodeVar3.y * nodeVar9 ) ), object.nodeUniform10, object.nodeUniform11 ) ) ), object.nodeUniform6.y ) ), object.nodeUniform8, object.nodeUniform12 ) );
	nodeVar14 = dot( nodeVar3, object.nodeUniform13 );
	nodeVar15 = float2( nodeVar3.x, nodeVar3.z );
	nodeVar16 = ( ( nodeVar15 / float2( max( length( nodeVar15 ), 0.000001 ) ) ) * float2( 0.9563047559630354 ) );
	nodeVar17 = float3( nodeVar16.x, 0.29237170472273677, nodeVar16.y );

	if (( ( nodeVar3.y < 0.29237170472273677 ) )) {

		nodeVar18 = nodeVar17;

	} else {

		nodeVar18 = nodeVar3;

	}

	nodeVar19 = atmoSkyShadow( nodeVar18, object.nodeUniform13, object.nodeUniform14, ( object.nodeUniform15 * 0.017453292519943295 ) );
	nodeVar20 = lerp( 1.0, ( ( ( ( ( max( nodeVar3.y, 0.0 ) * 6.0 ) + 3.0 ) / 7.0 ) * nodeVar12 ) + ( nodeConst6 * nodeVar11 ) ), object.nodeUniform12 );
	nodeVar21 = ( 1.0 - object.nodeUniform8 );
	nodeVar22 = atmoCornetteShanks( nodeVar14, object.nodeUniform6.y );
	nodeVar23 = atmoSkyRayleighPhase( nodeVar14, object.nodeUniform16 );
	nodeVar24 = dot( nodeVar3, object.nodeUniform17 );
	nodeVar25 = float2( nodeVar3.x, nodeVar3.z );
	nodeVar26 = ( ( nodeVar25 / float2( max( length( nodeVar25 ), 0.000001 ) ) ) * float2( 0.9563047559630354 ) );
	nodeVar27 = float3( nodeVar26.x, 0.29237170472273677, nodeVar26.y );

	if (( ( nodeVar3.y < 0.29237170472273677 ) )) {

		nodeVar28 = nodeVar27;

	} else {

		nodeVar28 = nodeVar3;

	}

	nodeVar29 = atmoSkyShadow( nodeVar28, object.nodeUniform17, object.nodeUniform14, ( object.nodeUniform15 * 0.017453292519943295 ) );
	nodeVar30 = ( 1.0 - object.nodeUniform8 );
	nodeVar31 = atmoCornetteShanks( nodeVar24, object.nodeUniform18 );
	nodeVar32 = atmoSkyRayleighPhase( nodeVar24, object.nodeUniform16 );
	nodeVar33 = textureLoad( nodeUniform19, int2( ( mul(float3( float2( int2( 0, 0 ) ), 1.0 ), object.nodeUniform20) ).xy ), uint( 0u ) );
	nodeVar34 = ( ( nodeVar33.xyz * float3( ( ( nodeVar13 + 0.066 ) * 0.5 ) ) ) * float3( object.nodeUniform8 ) );
	nodeVar35 = dot( nodeVar3, object.nodeUniform13 );
	nodeVar36 = max( object.nodeUniform13.y, 0.05 );
	nodeVar37 = ( object.nodeUniform11.y + ( object.nodeUniform11.z * 20.0 ) );
	nodeVar38 = ( nodeVar33.xyz * float3( 0.533 ) );
	nodeVar39 = float3( 0.0, 0.0, 0.0 );
	nodeVar40 = float3( 0.0, 0.0, 0.0 );
	nodeVar41 = float3( 0.0, 0.0, 0.0 );
	nodeVar42 = min( object.nodeUniform21.x, nodeVar9 );
	nodeVar43 = ( 0.0 + ( nodeVar3.y * nodeVar42 ) );
	nodeVar44 = object.nodeUniform22;
	let nodeConst7 = ( float3( 0.0, 0.0, 0.0 ) + ( nodeVar3 * float3( ( nodeVar42 * 0.5 ) ) ) );
	nodeVar45 = ( ( ( nodeConst7.xz - ( object.nodeUniform4.xz * float2( ( nodeConst7.y / max( object.nodeUniform4.y, 0.08 ) ) ) ) ) / float2( 12000.0 ) ) + float2( 0.5 ) );
	nodeVar46 = ( ( nodeVar45 * float2( 256.0 ) ) - float2( 0.5 ) );
	nodeVar47 = floor( nodeVar46 );
	nodeVar48 = ( nodeVar46 - nodeVar47 );
	let nodeConst8 = ( nodeVar48 * nodeVar48 );
	let nodeConst9 = ( nodeConst8 * nodeVar48 );
	let nodeConst10 = ( ( ( ( nodeConst9 * float2( 3.0 ) ) - ( nodeConst8 * float2( 6.0 ) ) ) + float2( 4.0 ) ) / float2( 6.0 ) );
	nodeVar49 = ( ( ( ( ( ( - nodeConst9 ) + ( nodeConst8 * float2( 3.0 ) ) ) - ( nodeVar48 * float2( 3.0 ) ) ) + float2( 1.0 ) ) / float2( 6.0 ) ) + nodeConst10 );
	nodeVar50 = ( ( ( nodeVar47 - float2( 0.5 ) ) + ( nodeConst10 / nodeVar49 ) ) / float2( 256.0 ) );
	let nodeConst11 = ( nodeConst9 / float2( 6.0 ) );
	nodeVar51 = ( ( ( nodeVar47 + float2( 1.5 ) ) + ( nodeConst11 / ( ( ( ( ( ( nodeConst9 * float2( -3.0 ) ) + ( nodeConst8 * float2( 3.0 ) ) ) + ( nodeVar48 * float2( 3.0 ) ) ) + float2( 1.0 ) ) / float2( 6.0 ) ) + nodeConst11 ) ) ) / float2( 256.0 ) );
	nodeVar52 = ( nodeConst7 - object.nodeUniform23 );
	nodeVar53 = textureSampleLevel( nodeUniform24, nodeUniform24_sampler, nodeVar45, 0.0 );
	let nodeConst12 = float2( nodeVar51.x, nodeVar51.y );
	nodeVar54 = textureSampleLevel( nodeUniform24, nodeUniform24_sampler, nodeConst12, 0.0 );
	let nodeConst13 = float2( nodeVar50.x, nodeVar51.y );
	nodeVar55 = textureSampleLevel( nodeUniform24, nodeUniform24_sampler, nodeConst13, 0.0 );
	let nodeConst14 = float2( nodeVar51.x, nodeVar50.y );
	nodeVar56 = textureSampleLevel( nodeUniform24, nodeUniform24_sampler, nodeConst14, 0.0 );
	let nodeConst15 = float2( nodeVar50.x, nodeVar50.y );
	nodeVar57 = textureSampleLevel( nodeUniform24, nodeUniform24_sampler, nodeConst15, 0.0 );
	let nodeConst16 = abs( ( nodeVar45 - float2( 0.5 ) ) );
	let nodeConst17 = ( nodeConst7.xz - object.nodeUniform25 );
	let nodeConst18 = ( ( nodeVar52 / float3( max( length( nodeVar52 ), 0.000001 ) ) ) - object.nodeUniform27 );
	nodeVar58 = lerp( float2( nodeVar53.y, lerp( lerp( nodeVar54.y, nodeVar55.y, nodeVar49.x ), lerp( nodeVar56.y, nodeVar57.y, nodeVar49.x ), nodeVar49.y ) ), float2( 1.0, 1.0 ), max( smoothstep( 0.42, 0.5, max( nodeConst16.x, nodeConst16.y ) ), max( clamp( ( ( dot( nodeConst17, nodeConst17 ) * object.nodeUniform26.x ) + object.nodeUniform26.y ), 0.0, 1.0 ), clamp( ( ( dot( nodeConst18, nodeConst18 ) * object.nodeUniform26.z ) + object.nodeUniform26.w ), 0.0, 1.0 ) ) ) );
	nodeVar59 = ( ( 0.0 + nodeVar43 ) * 0.5 );
	nodeVar60 = ( max( nodeVar59, 0.0 ) / 1000.0 );
	nodeVar61 = float3( 0.0, 0.0, 0.0 );
	nodeVar62 = ( max( nodeVar60, 0.002 ) + 6360.0 );
	nodeVar63 = atmoMuTexel( max( lerp( nodeVar3.y, 0.5, object.nodeUniform8 ), ( ( - sqrt( max( ( 1.0 - ( 40449600.0 / ( nodeVar62 * nodeVar62 ) ) ), 0.0 ) ) ) + 0.000001 ) ), nodeVar62, 128.0 );
	nodeVar64 = atmoBsplineTaps( nodeVar63.x );
	nodeVar65 = ( clamp( nodeVar64.x, nodeVar63.y, nodeVar63.z ) / 128.0 );
	nodeVar66 = ( clamp( nodeVar64.y, nodeVar63.y, nodeVar63.z ) / 128.0 );
	nodeVar67 = atmoBsplineTaps( ( ( sqrt( clamp( ( ( nodeVar60 - 0.002 ) / ( object.nodeUniform28 - 0.002 ) ), 0.0, 1.0 ) ) * 15.0 ) + 0.5 ) );
	nodeVar68 = ( ( clamp( nodeVar67.x, 0.5, 15.5 ) + 0.0 ) / 32.0 );
	nodeVar69 = ( ( clamp( nodeVar67.y, 0.5, 15.5 ) + 0.0 ) / 32.0 );
	let nodeConst19 = float2( nodeVar66, nodeVar69 );
	nodeVar70 = textureSampleLevel( nodeUniform29, nodeUniform29_sampler, nodeConst19, 0.0 );
	let nodeConst20 = float2( nodeVar65, nodeVar69 );
	nodeVar71 = textureSampleLevel( nodeUniform29, nodeUniform29_sampler, nodeConst20, 0.0 );
	let nodeConst21 = float2( nodeVar66, nodeVar68 );
	nodeVar72 = textureSampleLevel( nodeUniform29, nodeUniform29_sampler, nodeConst21, 0.0 );
	let nodeConst22 = float2( nodeVar65, nodeVar68 );
	nodeVar73 = textureSampleLevel( nodeUniform29, nodeUniform29_sampler, nodeConst22, 0.0 );
	nodeVar74 = lerp( lerp( nodeVar70, nodeVar71, nodeVar64.z ), lerp( nodeVar72, nodeVar73, nodeVar64.z ), nodeVar67.z );
	let nodeConst23 = float2( nodeVar66, nodeVar69 );
	nodeVar75 = textureSampleLevel( nodeUniform30, nodeUniform30_sampler, nodeConst23, 0.0 ).xy;
	let nodeConst24 = float2( nodeVar65, nodeVar69 );
	nodeVar76 = textureSampleLevel( nodeUniform30, nodeUniform30_sampler, nodeConst24, 0.0 ).xy;
	let nodeConst25 = float2( nodeVar66, nodeVar68 );
	nodeVar77 = textureSampleLevel( nodeUniform30, nodeUniform30_sampler, nodeConst25, 0.0 ).xy;
	let nodeConst26 = float2( nodeVar65, nodeVar68 );
	nodeVar78 = textureSampleLevel( nodeUniform30, nodeUniform30_sampler, nodeConst26, 0.0 ).xy;
	nodeVar79 = lerp( lerp( nodeVar75, nodeVar76, nodeVar64.z ), lerp( nodeVar77, nodeVar78, nodeVar64.z ), nodeVar67.z );
	nodeVar80 = ( nodeVar74.xyz * float3( nodeVar23 ) );
	let nodeConst27 = clamp( ( nodeVar58.x + ( object.nodeUniform34.x * ( nodeVar58.x - nodeVar58.y ) ) ), 0.0, 1.0 );
	let nodeConst28 = ( nodeConst7.xz - object.nodeUniform25 );
	let nodeConst29 = ( clamp( ( ( ( nodeConst7.y + ( dot( nodeConst28, nodeConst28 ) / 12720000.0 ) ) - object.nodeUniform0 ) / object.nodeUniform1 ), 0.0, 1.0 ) * ( 1.0 - nodeConst27 ) );
	let nodeConst30 = max( max( object.nodeUniform34.y, ( ( nodeConst27 + nodeConst29 ) - ( ( nodeConst29 * object.nodeUniform34.z ) * clamp( dot( nodeVar3, object.nodeUniform35 ), 0.0, 1.0 ) ) ) ), nodeVar44 );
	let nodeConst31 = ( float3( nodeVar74.w, nodeVar79.x, nodeVar79.y ) * float3( nodeVar22 ) );
	nodeVar61 = ( nodeVar61 + ( ( ( ( lerp( nodeVar80, float3( dot( nodeVar80, float3( 0.2126, 0.7152, 0.0722 ) ) ), object.nodeUniform31 ) * ( ( ( ( object.nodeUniform32 * float3( 1.0 ) ) * float3( nodeVar20 ) ) * float3( nodeVar21 ) ) + ( object.nodeUniform33 * float3( nodeConst30 ) ) ) ) * float3( nodeVar19 ) ) * float3( object.nodeUniform36.x ) ) + ( ( ( lerp( nodeConst31, float3( dot( nodeConst31, float3( 0.2126, 0.7152, 0.0722 ) ) ), object.nodeUniform31 ) * object.nodeUniform37 ) * float3( nodeConst30 ) ) * float3( object.nodeUniform36.y ) ) ) );
	nodeVar81 = ( max( nodeVar60, 0.002 ) + 6360.0 );
	nodeVar82 = atmoMuTexel( max( object.nodeUniform17.y, ( ( - sqrt( max( ( 1.0 - ( 40449600.0 / ( nodeVar81 * nodeVar81 ) ) ), 0.0 ) ) ) + 0.000001 ) ), nodeVar81, 128.0 );
	nodeVar83 = atmoBsplineTaps( nodeVar82.x );
	nodeVar84 = ( clamp( nodeVar83.x, nodeVar82.y, nodeVar82.z ) / 128.0 );
	nodeVar85 = ( clamp( nodeVar83.y, nodeVar82.y, nodeVar82.z ) / 128.0 );
	nodeVar86 = atmoBsplineTaps( ( ( sqrt( clamp( ( ( nodeVar60 - 0.002 ) / ( object.nodeUniform28 - 0.002 ) ), 0.0, 1.0 ) ) * 15.0 ) + 0.5 ) );
	nodeVar87 = ( ( clamp( nodeVar86.x, 0.5, 15.5 ) + 16.0 ) / 32.0 );
	nodeVar88 = ( ( clamp( nodeVar86.y, 0.5, 15.5 ) + 16.0 ) / 32.0 );
	let nodeConst32 = float2( nodeVar85, nodeVar88 );
	nodeVar89 = textureSampleLevel( nodeUniform29, nodeUniform29_sampler, nodeConst32, 0.0 );
	let nodeConst33 = float2( nodeVar84, nodeVar88 );
	nodeVar90 = textureSampleLevel( nodeUniform29, nodeUniform29_sampler, nodeConst33, 0.0 );
	let nodeConst34 = float2( nodeVar85, nodeVar87 );
	nodeVar91 = textureSampleLevel( nodeUniform29, nodeUniform29_sampler, nodeConst34, 0.0 );
	let nodeConst35 = float2( nodeVar84, nodeVar87 );
	nodeVar92 = textureSampleLevel( nodeUniform29, nodeUniform29_sampler, nodeConst35, 0.0 );
	nodeVar93 = lerp( lerp( nodeVar89, nodeVar90, nodeVar83.z ), lerp( nodeVar91, nodeVar92, nodeVar83.z ), nodeVar86.z );
	let nodeConst36 = float2( nodeVar85, nodeVar88 );
	nodeVar94 = textureSampleLevel( nodeUniform30, nodeUniform30_sampler, nodeConst36, 0.0 ).xy;
	let nodeConst37 = float2( nodeVar84, nodeVar88 );
	nodeVar95 = textureSampleLevel( nodeUniform30, nodeUniform30_sampler, nodeConst37, 0.0 ).xy;
	let nodeConst38 = float2( nodeVar85, nodeVar87 );
	nodeVar96 = textureSampleLevel( nodeUniform30, nodeUniform30_sampler, nodeConst38, 0.0 ).xy;
	let nodeConst39 = float2( nodeVar84, nodeVar87 );
	nodeVar97 = textureSampleLevel( nodeUniform30, nodeUniform30_sampler, nodeConst39, 0.0 ).xy;
	nodeVar98 = lerp( lerp( nodeVar94, nodeVar95, nodeVar83.z ), lerp( nodeVar96, nodeVar97, nodeVar83.z ), nodeVar86.z );
	nodeVar99 = ( ( nodeVar93.xyz * float3( object.nodeUniform38 ) ) * float3( nodeVar32 ) );
	let nodeConst40 = ( ( float3( nodeVar93.w, nodeVar98.x, nodeVar98.y ) * float3( object.nodeUniform41 ) ) * float3( nodeVar31 ) );
	nodeVar61 = ( nodeVar61 + ( ( ( ( lerp( nodeVar99, float3( dot( nodeVar99, float3( 0.2126, 0.7152, 0.0722 ) ) ), object.nodeUniform31 ) * ( ( ( ( object.nodeUniform39 * float3( 1.0 ) ) * float3( 1.0 ) ) * float3( nodeVar30 ) ) + ( object.nodeUniform40 * float3( nodeConst30 ) ) ) ) * float3( nodeVar29 ) ) * float3( object.nodeUniform36.x ) ) + ( ( ( lerp( nodeConst40, float3( dot( nodeConst40, float3( 0.2126, 0.7152, 0.0722 ) ) ), object.nodeUniform31 ) * object.nodeUniform42 ) * float3( nodeConst30 ) ) * float3( object.nodeUniform36.y ) ) ) );
	nodeVar100 = 0.0;
	let nodeConst41 = ( nodeVar80 * object.nodeUniform32 );
	nodeVar101 = lerp( ( ( nodeVar61 * float3( ( object.nodeUniform6.z * object.nodeUniform6.x ) ) ) + ( ( lerp( nodeVar34, ( lerp( ( nodeConst41 / float3( max( dot( nodeConst41, float3( 0.2126, 0.7152, 0.0722 ) ), 1e-12 ) ) ), float3( 1.0, 1.0, 1.0 ), object.nodeUniform43 ) * float3( dot( nodeVar34, float3( 0.2126, 0.7152, 0.0722 ) ) ) ), object.nodeUniform12 ) * float3( 1.0 ) ) * float3( object.nodeUniform6.x ) ) ), ( ( ( object.nodeUniform37 * float3( ( nodeConst30 * hazeDropletPhase( nodeVar35, max( ( ( ( ( object.nodeUniform9.y * max( ( nodeVar37 - float3( 0.0, nodeVar59, 0.0 ).y ), 1.0 ) ) * hazeMeanExtinction( float3( 0.0, nodeVar59, 0.0 ).y, nodeVar37, float3( 0.0, 1000.0, 1000000000.0 ), object.nodeUniform11 ) ) / nodeVar36 ) + ( object.nodeUniform9.y * nodeVar100 ) ), 0.0 ), object.nodeUniform44, object.nodeUniform45 ) ) ) ) + ( nodeVar38 * float3( 1.0 ) ) ) * float3( object.nodeUniform6.x ) ), ( object.nodeUniform46 * clamp( ( hazeMeanExtinction( 0.0, nodeVar43, float3( 0.0, 1000.0, 1000000000.0 ), object.nodeUniform11 ) / max( hazeMeanExtinction( 0.0, nodeVar43, object.nodeUniform10, object.nodeUniform11 ), 1e-30 ) ), 0.0, 1.0 ) ) );

	for ( int i = 0; i < 64; i ++ ) {

		nodeVar102 = min( ( object.nodeUniform21.x + ( ( object.nodeUniform21.y * ( exp2( ( ( ( float( i ) + 1.0 ) * 1.0 ) * object.nodeUniform21.w ) ) - 1.0 ) ) / ( object.nodeUniform21.z - 1.0 ) ) ), nodeVar9 );
		nodeVar103 = ( 0.0 + ( nodeVar3.y * nodeVar102 ) );
		nodeVar104 = ( object.nodeUniform9 * float3( ( ( nodeVar102 - nodeVar42 ) * hazeMeanExtinction( nodeVar43, nodeVar103, object.nodeUniform10, object.nodeUniform11 ) ) ) );
		nodeVar105 = ( ( float3( 1.0, 1.0, 1.0 ) - nodeVar40 ) * ( nodeVar104 * float3( hazeExpShare( nodeVar104.x ), hazeExpShare( nodeVar104.y ), hazeExpShare( nodeVar104.z ) ) ) );
		nodeVar40 = ( nodeVar40 + nodeVar105 );
		nodeVar106 = bandToDisplay( nodeVar40, object.nodeUniform47 );
		let nodeConst42 = ( float3( 0.0, 0.0, 0.0 ) + ( nodeVar3 * float3( ( ( nodeVar42 + nodeVar102 ) * 0.5 ) ) ) );
		nodeVar107 = ( ( ( nodeConst42.xz - ( object.nodeUniform4.xz * float2( ( nodeConst42.y / max( object.nodeUniform4.y, 0.08 ) ) ) ) ) / float2( 12000.0 ) ) + float2( 0.5 ) );
		nodeVar108 = ( ( nodeVar107 * float2( 256.0 ) ) - float2( 0.5 ) );
		nodeVar109 = floor( nodeVar108 );
		nodeVar110 = ( nodeVar108 - nodeVar109 );
		let nodeConst43 = ( nodeVar110 * nodeVar110 );
		let nodeConst44 = ( nodeConst43 * nodeVar110 );
		let nodeConst45 = ( ( ( ( nodeConst44 * float2( 3.0 ) ) - ( nodeConst43 * float2( 6.0 ) ) ) + float2( 4.0 ) ) / float2( 6.0 ) );
		nodeVar111 = ( ( ( ( ( ( - nodeConst44 ) + ( nodeConst43 * float2( 3.0 ) ) ) - ( nodeVar110 * float2( 3.0 ) ) ) + float2( 1.0 ) ) / float2( 6.0 ) ) + nodeConst45 );
		nodeVar112 = ( ( ( nodeVar109 - float2( 0.5 ) ) + ( nodeConst45 / nodeVar111 ) ) / float2( 256.0 ) );
		let nodeConst46 = ( nodeConst44 / float2( 6.0 ) );
		nodeVar113 = ( ( ( nodeVar109 + float2( 1.5 ) ) + ( nodeConst46 / ( ( ( ( ( ( nodeConst44 * float2( -3.0 ) ) + ( nodeConst43 * float2( 3.0 ) ) ) + ( nodeVar110 * float2( 3.0 ) ) ) + float2( 1.0 ) ) / float2( 6.0 ) ) + nodeConst46 ) ) ) / float2( 256.0 ) );
		nodeVar114 = ( nodeConst42 - object.nodeUniform23 );
		nodeVar115 = textureSampleLevel( nodeUniform24, nodeUniform24_sampler, nodeVar107, 0.0 );
		let nodeConst47 = float2( nodeVar113.x, nodeVar113.y );
		nodeVar116 = textureSampleLevel( nodeUniform24, nodeUniform24_sampler, nodeConst47, 0.0 );
		let nodeConst48 = float2( nodeVar112.x, nodeVar113.y );
		nodeVar117 = textureSampleLevel( nodeUniform24, nodeUniform24_sampler, nodeConst48, 0.0 );
		let nodeConst49 = float2( nodeVar113.x, nodeVar112.y );
		nodeVar118 = textureSampleLevel( nodeUniform24, nodeUniform24_sampler, nodeConst49, 0.0 );
		let nodeConst50 = float2( nodeVar112.x, nodeVar112.y );
		nodeVar119 = textureSampleLevel( nodeUniform24, nodeUniform24_sampler, nodeConst50, 0.0 );
		let nodeConst51 = abs( ( nodeVar107 - float2( 0.5 ) ) );
		let nodeConst52 = ( nodeConst42.xz - object.nodeUniform25 );
		let nodeConst53 = ( ( nodeVar114 / float3( max( length( nodeVar114 ), 0.000001 ) ) ) - object.nodeUniform27 );
		nodeVar120 = lerp( float2( nodeVar115.y, lerp( lerp( nodeVar116.y, nodeVar117.y, nodeVar111.x ), lerp( nodeVar118.y, nodeVar119.y, nodeVar111.x ), nodeVar111.y ) ), float2( 1.0, 1.0 ), max( smoothstep( 0.42, 0.5, max( nodeConst51.x, nodeConst51.y ) ), max( clamp( ( ( dot( nodeConst52, nodeConst52 ) * object.nodeUniform26.x ) + object.nodeUniform26.y ), 0.0, 1.0 ), clamp( ( ( dot( nodeConst53, nodeConst53 ) * object.nodeUniform26.z ) + object.nodeUniform26.w ), 0.0, 1.0 ) ) ) );
		nodeVar121 = ( ( nodeVar43 + nodeVar103 ) * 0.5 );
		nodeVar122 = ( max( nodeVar121, 0.0 ) / 1000.0 );
		nodeVar123 = float3( 0.0, 0.0, 0.0 );
		nodeVar124 = ( max( nodeVar122, 0.002 ) + 6360.0 );
		nodeVar125 = atmoMuTexel( max( lerp( nodeVar3.y, 0.5, object.nodeUniform8 ), ( ( - sqrt( max( ( 1.0 - ( 40449600.0 / ( nodeVar124 * nodeVar124 ) ) ), 0.0 ) ) ) + 0.000001 ) ), nodeVar124, 128.0 );
		nodeVar126 = atmoBsplineTaps( nodeVar125.x );
		nodeVar127 = ( clamp( nodeVar126.x, nodeVar125.y, nodeVar125.z ) / 128.0 );
		nodeVar128 = ( clamp( nodeVar126.y, nodeVar125.y, nodeVar125.z ) / 128.0 );
		nodeVar129 = atmoBsplineTaps( ( ( sqrt( clamp( ( ( nodeVar122 - 0.002 ) / ( object.nodeUniform28 - 0.002 ) ), 0.0, 1.0 ) ) * 15.0 ) + 0.5 ) );
		nodeVar130 = ( ( clamp( nodeVar129.x, 0.5, 15.5 ) + 0.0 ) / 32.0 );
		nodeVar131 = ( ( clamp( nodeVar129.y, 0.5, 15.5 ) + 0.0 ) / 32.0 );
		let nodeConst54 = float2( nodeVar128, nodeVar131 );
		nodeVar132 = textureSampleLevel( nodeUniform29, nodeUniform29_sampler, nodeConst54, 0.0 );
		let nodeConst55 = float2( nodeVar127, nodeVar131 );
		nodeVar133 = textureSampleLevel( nodeUniform29, nodeUniform29_sampler, nodeConst55, 0.0 );
		let nodeConst56 = float2( nodeVar128, nodeVar130 );
		nodeVar134 = textureSampleLevel( nodeUniform29, nodeUniform29_sampler, nodeConst56, 0.0 );
		let nodeConst57 = float2( nodeVar127, nodeVar130 );
		nodeVar135 = textureSampleLevel( nodeUniform29, nodeUniform29_sampler, nodeConst57, 0.0 );
		nodeVar136 = lerp( lerp( nodeVar132, nodeVar133, nodeVar126.z ), lerp( nodeVar134, nodeVar135, nodeVar126.z ), nodeVar129.z );
		let nodeConst58 = float2( nodeVar128, nodeVar131 );
		nodeVar137 = textureSampleLevel( nodeUniform30, nodeUniform30_sampler, nodeConst58, 0.0 ).xy;
		let nodeConst59 = float2( nodeVar127, nodeVar131 );
		nodeVar138 = textureSampleLevel( nodeUniform30, nodeUniform30_sampler, nodeConst59, 0.0 ).xy;
		let nodeConst60 = float2( nodeVar128, nodeVar130 );
		nodeVar139 = textureSampleLevel( nodeUniform30, nodeUniform30_sampler, nodeConst60, 0.0 ).xy;
		let nodeConst61 = float2( nodeVar127, nodeVar130 );
		nodeVar140 = textureSampleLevel( nodeUniform30, nodeUniform30_sampler, nodeConst61, 0.0 ).xy;
		nodeVar141 = lerp( lerp( nodeVar137, nodeVar138, nodeVar126.z ), lerp( nodeVar139, nodeVar140, nodeVar126.z ), nodeVar129.z );
		nodeVar142 = ( nodeVar136.xyz * float3( nodeVar23 ) );
		let nodeConst62 = clamp( ( nodeVar120.x + ( object.nodeUniform34.x * ( nodeVar120.x - nodeVar120.y ) ) ), 0.0, 1.0 );
		let nodeConst63 = ( nodeConst42.xz - object.nodeUniform25 );
		let nodeConst64 = ( clamp( ( ( ( nodeConst42.y + ( dot( nodeConst63, nodeConst63 ) / 12720000.0 ) ) - object.nodeUniform0 ) / object.nodeUniform1 ), 0.0, 1.0 ) * ( 1.0 - nodeConst62 ) );
		let nodeConst65 = max( max( object.nodeUniform34.y, ( ( nodeConst62 + nodeConst64 ) - ( ( nodeConst64 * object.nodeUniform34.z ) * clamp( dot( nodeVar3, object.nodeUniform35 ), 0.0, 1.0 ) ) ) ), nodeVar44 );
		let nodeConst66 = ( float3( nodeVar136.w, nodeVar141.x, nodeVar141.y ) * float3( nodeVar22 ) );
		nodeVar123 = ( nodeVar123 + ( ( ( ( lerp( nodeVar142, float3( dot( nodeVar142, float3( 0.2126, 0.7152, 0.0722 ) ) ), object.nodeUniform31 ) * ( ( ( ( object.nodeUniform32 * float3( 1.0 ) ) * float3( nodeVar20 ) ) * float3( nodeVar21 ) ) + ( object.nodeUniform33 * float3( nodeConst65 ) ) ) ) * float3( nodeVar19 ) ) * float3( object.nodeUniform36.x ) ) + ( ( ( lerp( nodeConst66, float3( dot( nodeConst66, float3( 0.2126, 0.7152, 0.0722 ) ) ), object.nodeUniform31 ) * object.nodeUniform37 ) * float3( nodeConst65 ) ) * float3( object.nodeUniform36.y ) ) ) );
		nodeVar143 = ( max( nodeVar122, 0.002 ) + 6360.0 );
		nodeVar144 = atmoMuTexel( max( object.nodeUniform17.y, ( ( - sqrt( max( ( 1.0 - ( 40449600.0 / ( nodeVar143 * nodeVar143 ) ) ), 0.0 ) ) ) + 0.000001 ) ), nodeVar143, 128.0 );
		nodeVar145 = atmoBsplineTaps( nodeVar144.x );
		nodeVar146 = ( clamp( nodeVar145.x, nodeVar144.y, nodeVar144.z ) / 128.0 );
		nodeVar147 = ( clamp( nodeVar145.y, nodeVar144.y, nodeVar144.z ) / 128.0 );
		nodeVar148 = atmoBsplineTaps( ( ( sqrt( clamp( ( ( nodeVar122 - 0.002 ) / ( object.nodeUniform28 - 0.002 ) ), 0.0, 1.0 ) ) * 15.0 ) + 0.5 ) );
		nodeVar149 = ( ( clamp( nodeVar148.x, 0.5, 15.5 ) + 16.0 ) / 32.0 );
		nodeVar150 = ( ( clamp( nodeVar148.y, 0.5, 15.5 ) + 16.0 ) / 32.0 );
		let nodeConst67 = float2( nodeVar147, nodeVar150 );
		nodeVar151 = textureSampleLevel( nodeUniform29, nodeUniform29_sampler, nodeConst67, 0.0 );
		let nodeConst68 = float2( nodeVar146, nodeVar150 );
		nodeVar152 = textureSampleLevel( nodeUniform29, nodeUniform29_sampler, nodeConst68, 0.0 );
		let nodeConst69 = float2( nodeVar147, nodeVar149 );
		nodeVar153 = textureSampleLevel( nodeUniform29, nodeUniform29_sampler, nodeConst69, 0.0 );
		let nodeConst70 = float2( nodeVar146, nodeVar149 );
		nodeVar154 = textureSampleLevel( nodeUniform29, nodeUniform29_sampler, nodeConst70, 0.0 );
		nodeVar155 = lerp( lerp( nodeVar151, nodeVar152, nodeVar145.z ), lerp( nodeVar153, nodeVar154, nodeVar145.z ), nodeVar148.z );
		let nodeConst71 = float2( nodeVar147, nodeVar150 );
		nodeVar156 = textureSampleLevel( nodeUniform30, nodeUniform30_sampler, nodeConst71, 0.0 ).xy;
		let nodeConst72 = float2( nodeVar146, nodeVar150 );
		nodeVar157 = textureSampleLevel( nodeUniform30, nodeUniform30_sampler, nodeConst72, 0.0 ).xy;
		let nodeConst73 = float2( nodeVar147, nodeVar149 );
		nodeVar158 = textureSampleLevel( nodeUniform30, nodeUniform30_sampler, nodeConst73, 0.0 ).xy;
		let nodeConst74 = float2( nodeVar146, nodeVar149 );
		nodeVar159 = textureSampleLevel( nodeUniform30, nodeUniform30_sampler, nodeConst74, 0.0 ).xy;
		nodeVar160 = lerp( lerp( nodeVar156, nodeVar157, nodeVar145.z ), lerp( nodeVar158, nodeVar159, nodeVar145.z ), nodeVar148.z );
		nodeVar161 = ( ( nodeVar155.xyz * float3( object.nodeUniform38 ) ) * float3( nodeVar32 ) );
		let nodeConst75 = ( ( float3( nodeVar155.w, nodeVar160.x, nodeVar160.y ) * float3( object.nodeUniform41 ) ) * float3( nodeVar31 ) );
		nodeVar123 = ( nodeVar123 + ( ( ( ( lerp( nodeVar161, float3( dot( nodeVar161, float3( 0.2126, 0.7152, 0.0722 ) ) ), object.nodeUniform31 ) * ( ( ( ( object.nodeUniform39 * float3( 1.0 ) ) * float3( 1.0 ) ) * float3( nodeVar30 ) ) + ( object.nodeUniform40 * float3( nodeConst65 ) ) ) ) * float3( nodeVar29 ) ) * float3( object.nodeUniform36.x ) ) + ( ( ( lerp( nodeConst75, float3( dot( nodeConst75, float3( 0.2126, 0.7152, 0.0722 ) ) ), object.nodeUniform31 ) * object.nodeUniform42 ) * float3( nodeConst65 ) ) * float3( object.nodeUniform36.y ) ) ) );
		nodeVar162 = 0.0;
		let nodeConst76 = ( nodeVar142 * object.nodeUniform32 );
		nodeVar39 = ( nodeVar39 + ( lerp( ( ( nodeVar123 * float3( ( object.nodeUniform6.z * object.nodeUniform6.x ) ) ) + ( ( lerp( nodeVar34, ( lerp( ( nodeConst76 / float3( max( dot( nodeConst76, float3( 0.2126, 0.7152, 0.0722 ) ), 1e-12 ) ) ), float3( 1.0, 1.0, 1.0 ), object.nodeUniform43 ) * float3( dot( nodeVar34, float3( 0.2126, 0.7152, 0.0722 ) ) ) ), object.nodeUniform12 ) * float3( 1.0 ) ) * float3( object.nodeUniform6.x ) ) ), ( ( ( object.nodeUniform37 * float3( ( nodeConst65 * hazeDropletPhase( nodeVar35, max( ( ( ( ( object.nodeUniform9.y * max( ( nodeVar37 - float3( 0.0, nodeVar121, 0.0 ).y ), 1.0 ) ) * hazeMeanExtinction( float3( 0.0, nodeVar121, 0.0 ).y, nodeVar37, float3( 0.0, 1000.0, 1000000000.0 ), object.nodeUniform11 ) ) / nodeVar36 ) + ( object.nodeUniform9.y * nodeVar162 ) ), 0.0 ), object.nodeUniform44, object.nodeUniform45 ) ) ) ) + ( nodeVar38 * float3( 1.0 ) ) ) * float3( object.nodeUniform6.x ) ), ( object.nodeUniform46 * clamp( ( hazeMeanExtinction( nodeVar43, nodeVar103, float3( 0.0, 1000.0, 1000000000.0 ), object.nodeUniform11 ) / max( hazeMeanExtinction( nodeVar43, nodeVar103, object.nodeUniform10, object.nodeUniform11 ), 1e-30 ) ), 0.0, 1.0 ) ) ) * ( nodeVar106 - nodeVar41 ) ) );
		nodeVar41 = nodeVar106;
		nodeVar42 = nodeVar102;
		nodeVar43 = nodeVar103;

	}

	nodeVar163 = ( object.nodeUniform9 * float3( ( nodeVar8 * hazeMeanExtinction( 0.0, ( 0.0 + ( nodeVar3.y * nodeVar8 ) ), object.nodeUniform10, object.nodeUniform11 ) ) ) );
	nodeVar164 = bandToDisplay( ( nodeVar163 * float3( hazeExpShare( nodeVar163.x ), hazeExpShare( nodeVar163.y ), hazeExpShare( nodeVar163.z ) ) ), object.nodeUniform47 );
	let nodeConst77 = ( object.nodeUniform48.x > 0.5 );

	if (( ( nodeVar41.y > 1e-20 ) )) {

		nodeVar166 = ( nodeVar39 / max( nodeVar41, float3( 1e-20, 1e-20, 1e-20 ) ) );

	} else {

		nodeVar166 = nodeVar101;

	}


	nodeVar165 = djk_select( float3( 0.0, 0.0, 0.0 ), ( nodeVar166 * nodeVar164 ), bool3( nodeConst77 ) );

	nodeVar167 = min( ( nodeVar165 * float3( object.nodeUniform49 ) ), float3( 65504.0, 65504.0, 65504.0 ) );

	nodeVar168 = djk_select( float3( 1.0, 1.0, 1.0 ), ( float3( 1.0, 1.0, 1.0 ) - nodeVar164 ), bool3( nodeConst77 ) );

	nodeVar169 = nodeVar168;

	if (( ( frac( ( nodeVar1 * 0.5 ) ) < 0.25 ) )) {

		nodeVar170 = float4( nodeVar167, nodeVar169.x );

	} else {

		nodeVar170 = float4( nodeVar169.y, nodeVar169.z, 0.0, 0.0 );

	}


	

	output.color = nodeVar170;

	return output;
}
