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
    uint nodeUniform1;
};

static uint instanceIndex = (uint)0;

[[vk::binding(0, 0)]] [[vk::image_format("rgba16f")]] RWTexture2D<float4> nodeUniform0 : register(u0, space0);

[[vk::binding(1, 0)]] ConstantBuffer<objectStruct> object : register(b1, space0);

static float2 nodeVar0 = (float2)0;

static float nodeVar1 = (float)0;

static float2 nodeVar2 = (float2)0;

static float2 nodeVar3 = (float2)0;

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

static float2 nodeVar14 = (float2)0;

static float2 nodeVar15 = (float2)0;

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

static float2 nodeVar26 = (float2)0;

static float2 nodeVar27 = (float2)0;

static float nodeVar28 = (float)0;

static float nodeVar29 = (float)0;

static float nodeVar30 = (float)0;

static float nodeVar31 = (float)0;

static float nodeVar32 = (float)0;

static float nodeVar33 = (float)0;

static float nodeVar34 = (float)0;

static float nodeVar35 = (float)0;

static float nodeVar36 = (float)0;

static float nodeVar37 = (float)0;

static float2 nodeVar38 = (float2)0;

static float2 nodeVar39 = (float2)0;

static float nodeVar40 = (float)0;

static float nodeVar41 = (float)0;

static float nodeVar42 = (float)0;

static float nodeVar43 = (float)0;

static float nodeVar44 = (float)0;

static float nodeVar45 = (float)0;

static float nodeVar46 = (float)0;

static float nodeVar47 = (float)0;

static float nodeVar48 = (float)0;

static float nodeVar49 = (float)0;

float3 cloudHash33(float3 p);

float3 tsl_mod_vec3(float3 x, float3 y);

float cloudPerlin3(float3 p, float period);

float2 tsl_mod_vec2(float2 x, float2 y);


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


float2 tsl_mod_vec2(float2 x, float2 y) {
return x - y * floor( x / y );
}


[shader("compute")]
[numthreads(64, 1, 1)]
void main(uint3 globalId : SV_DispatchThreadID, uint3 workgroupId : SV_GroupID, uint3 localId : SV_GroupThreadID) {
let numWorkgroups = WorkgroupCount();

	
	

	
	instanceIndex = globalId.x
		+ globalId.y * ( 64 * numWorkgroups.x )
		+ globalId.z * ( 64 * numWorkgroups.x ) * ( 1 * numWorkgroups.y );

	
	


	
	if (( instanceIndex >= object.nodeUniform1 )) { return; }

	let nodeConst0 = int2( int( ( instanceIndex % 1024u ) ), int( ( instanceIndex / 1024u ) ) );
	nodeVar0 = ( ( float2( nodeConst0 ) + float2( 0.5 ) ) / float2( 1024.0 ) );
	nodeVar1 = clamp( ( ( ( ( ( ( ( cloudPerlin3( float3( ( nodeVar0 * float2( 5.0 ) ), 0.9 ), 5.0 ) * 0.55 ) + ( cloudPerlin3( float3( ( nodeVar0 * float2( 10.0 ) ), 2.6 ), 10.0 ) * 0.3 ) ) + ( cloudPerlin3( float3( ( nodeVar0 * float2( 20.0 ) ), 4.0 ), 20.0 ) * 0.15 ) ) * 1.6 ) + 0.5 ) * 1.6 ) - 0.3 ), 0.0, 1.0 );
	let nodeConst1 = ( nodeVar0 * float2( 110.0 ) );
	nodeVar2 = floor( nodeConst1 );
	nodeVar3 = frac( nodeConst1 );
	nodeVar4 = 0.0;
	let nodeConst2 = cloudHash33( float3( tsl_mod_vec2( ( nodeVar2 + float2( -1.0, -1.0 ) ), float2( 110.0 ) ), 0.0 ) );
	let nodeConst3 = ( ( float2( -1.0, -1.0 ) + ( ( nodeConst2.xy * float2( 0.8 ) ) + float2( 0.1 ) ) ) - nodeVar3 );

	if (( ( nodeConst2.z < ( nodeVar1 * 0.3 ) ) )) {

		nodeVar5 = 1.0;

	} else {

		nodeVar5 = 0.0;

	}

	nodeVar4 = max( nodeVar4, ( ( exp( ( dot( nodeConst3, nodeConst3 ) * -34.72222222222222 ) ) * nodeVar5 ) * ( ( cloudHash33( float3( tsl_mod_vec2( ( nodeVar2 + float2( -1.0, -1.0 ) ), float2( 110.0 ) ), 7.1 ) ).x * 0.7 ) + 0.3 ) ) );
	let nodeConst4 = cloudHash33( float3( tsl_mod_vec2( ( nodeVar2 + float2( 0.0, -1.0 ) ), float2( 110.0 ) ), 0.0 ) );
	let nodeConst5 = ( ( float2( 0.0, -1.0 ) + ( ( nodeConst4.xy * float2( 0.8 ) ) + float2( 0.1 ) ) ) - nodeVar3 );

	if (( ( nodeConst4.z < ( nodeVar1 * 0.3 ) ) )) {

		nodeVar6 = 1.0;

	} else {

		nodeVar6 = 0.0;

	}

	nodeVar4 = max( nodeVar4, ( ( exp( ( dot( nodeConst5, nodeConst5 ) * -34.72222222222222 ) ) * nodeVar6 ) * ( ( cloudHash33( float3( tsl_mod_vec2( ( nodeVar2 + float2( 0.0, -1.0 ) ), float2( 110.0 ) ), 7.1 ) ).x * 0.7 ) + 0.3 ) ) );
	let nodeConst6 = cloudHash33( float3( tsl_mod_vec2( ( nodeVar2 + float2( 1.0, -1.0 ) ), float2( 110.0 ) ), 0.0 ) );
	let nodeConst7 = ( ( float2( 1.0, -1.0 ) + ( ( nodeConst6.xy * float2( 0.8 ) ) + float2( 0.1 ) ) ) - nodeVar3 );

	if (( ( nodeConst6.z < ( nodeVar1 * 0.3 ) ) )) {

		nodeVar7 = 1.0;

	} else {

		nodeVar7 = 0.0;

	}

	nodeVar4 = max( nodeVar4, ( ( exp( ( dot( nodeConst7, nodeConst7 ) * -34.72222222222222 ) ) * nodeVar7 ) * ( ( cloudHash33( float3( tsl_mod_vec2( ( nodeVar2 + float2( 1.0, -1.0 ) ), float2( 110.0 ) ), 7.1 ) ).x * 0.7 ) + 0.3 ) ) );
	let nodeConst8 = cloudHash33( float3( tsl_mod_vec2( ( nodeVar2 + float2( -1.0, 0.0 ) ), float2( 110.0 ) ), 0.0 ) );
	let nodeConst9 = ( ( float2( -1.0, 0.0 ) + ( ( nodeConst8.xy * float2( 0.8 ) ) + float2( 0.1 ) ) ) - nodeVar3 );

	if (( ( nodeConst8.z < ( nodeVar1 * 0.3 ) ) )) {

		nodeVar8 = 1.0;

	} else {

		nodeVar8 = 0.0;

	}

	nodeVar4 = max( nodeVar4, ( ( exp( ( dot( nodeConst9, nodeConst9 ) * -34.72222222222222 ) ) * nodeVar8 ) * ( ( cloudHash33( float3( tsl_mod_vec2( ( nodeVar2 + float2( -1.0, 0.0 ) ), float2( 110.0 ) ), 7.1 ) ).x * 0.7 ) + 0.3 ) ) );
	let nodeConst10 = cloudHash33( float3( tsl_mod_vec2( ( nodeVar2 + float2( 0.0, 0.0 ) ), float2( 110.0 ) ), 0.0 ) );
	let nodeConst11 = ( ( float2( 0.0, 0.0 ) + ( ( nodeConst10.xy * float2( 0.8 ) ) + float2( 0.1 ) ) ) - nodeVar3 );

	if (( ( nodeConst10.z < ( nodeVar1 * 0.3 ) ) )) {

		nodeVar9 = 1.0;

	} else {

		nodeVar9 = 0.0;

	}

	nodeVar4 = max( nodeVar4, ( ( exp( ( dot( nodeConst11, nodeConst11 ) * -34.72222222222222 ) ) * nodeVar9 ) * ( ( cloudHash33( float3( tsl_mod_vec2( ( nodeVar2 + float2( 0.0, 0.0 ) ), float2( 110.0 ) ), 7.1 ) ).x * 0.7 ) + 0.3 ) ) );
	let nodeConst12 = cloudHash33( float3( tsl_mod_vec2( ( nodeVar2 + float2( 1.0, 0.0 ) ), float2( 110.0 ) ), 0.0 ) );
	let nodeConst13 = ( ( float2( 1.0, 0.0 ) + ( ( nodeConst12.xy * float2( 0.8 ) ) + float2( 0.1 ) ) ) - nodeVar3 );

	if (( ( nodeConst12.z < ( nodeVar1 * 0.3 ) ) )) {

		nodeVar10 = 1.0;

	} else {

		nodeVar10 = 0.0;

	}

	nodeVar4 = max( nodeVar4, ( ( exp( ( dot( nodeConst13, nodeConst13 ) * -34.72222222222222 ) ) * nodeVar10 ) * ( ( cloudHash33( float3( tsl_mod_vec2( ( nodeVar2 + float2( 1.0, 0.0 ) ), float2( 110.0 ) ), 7.1 ) ).x * 0.7 ) + 0.3 ) ) );
	let nodeConst14 = cloudHash33( float3( tsl_mod_vec2( ( nodeVar2 + float2( -1.0, 1.0 ) ), float2( 110.0 ) ), 0.0 ) );
	let nodeConst15 = ( ( float2( -1.0, 1.0 ) + ( ( nodeConst14.xy * float2( 0.8 ) ) + float2( 0.1 ) ) ) - nodeVar3 );

	if (( ( nodeConst14.z < ( nodeVar1 * 0.3 ) ) )) {

		nodeVar11 = 1.0;

	} else {

		nodeVar11 = 0.0;

	}

	nodeVar4 = max( nodeVar4, ( ( exp( ( dot( nodeConst15, nodeConst15 ) * -34.72222222222222 ) ) * nodeVar11 ) * ( ( cloudHash33( float3( tsl_mod_vec2( ( nodeVar2 + float2( -1.0, 1.0 ) ), float2( 110.0 ) ), 7.1 ) ).x * 0.7 ) + 0.3 ) ) );
	let nodeConst16 = cloudHash33( float3( tsl_mod_vec2( ( nodeVar2 + float2( 0.0, 1.0 ) ), float2( 110.0 ) ), 0.0 ) );
	let nodeConst17 = ( ( float2( 0.0, 1.0 ) + ( ( nodeConst16.xy * float2( 0.8 ) ) + float2( 0.1 ) ) ) - nodeVar3 );

	if (( ( nodeConst16.z < ( nodeVar1 * 0.3 ) ) )) {

		nodeVar12 = 1.0;

	} else {

		nodeVar12 = 0.0;

	}

	nodeVar4 = max( nodeVar4, ( ( exp( ( dot( nodeConst17, nodeConst17 ) * -34.72222222222222 ) ) * nodeVar12 ) * ( ( cloudHash33( float3( tsl_mod_vec2( ( nodeVar2 + float2( 0.0, 1.0 ) ), float2( 110.0 ) ), 7.1 ) ).x * 0.7 ) + 0.3 ) ) );
	let nodeConst18 = cloudHash33( float3( tsl_mod_vec2( ( nodeVar2 + float2( 1.0, 1.0 ) ), float2( 110.0 ) ), 0.0 ) );
	let nodeConst19 = ( ( float2( 1.0, 1.0 ) + ( ( nodeConst18.xy * float2( 0.8 ) ) + float2( 0.1 ) ) ) - nodeVar3 );

	if (( ( nodeConst18.z < ( nodeVar1 * 0.3 ) ) )) {

		nodeVar13 = 1.0;

	} else {

		nodeVar13 = 0.0;

	}

	nodeVar4 = max( nodeVar4, ( ( exp( ( dot( nodeConst19, nodeConst19 ) * -34.72222222222222 ) ) * nodeVar13 ) * ( ( cloudHash33( float3( tsl_mod_vec2( ( nodeVar2 + float2( 1.0, 1.0 ) ), float2( 110.0 ) ), 7.1 ) ).x * 0.7 ) + 0.3 ) ) );
	let nodeConst20 = ( nodeVar0 * float2( 44.0 ) );
	nodeVar14 = floor( nodeConst20 );
	nodeVar15 = frac( nodeConst20 );
	nodeVar16 = 0.0;
	let nodeConst21 = cloudHash33( float3( tsl_mod_vec2( ( nodeVar14 + float2( -1.0, -1.0 ) ), float2( 44.0 ) ), 3.3 ) );
	let nodeConst22 = ( ( float2( -1.0, -1.0 ) + ( ( nodeConst21.xy * float2( 0.8 ) ) + float2( 0.1 ) ) ) - nodeVar15 );

	if (( ( nodeConst21.z < ( nodeVar1 * 0.3 ) ) )) {

		nodeVar17 = 1.0;

	} else {

		nodeVar17 = 0.0;

	}

	nodeVar16 = max( nodeVar16, ( ( exp( ( dot( nodeConst22, nodeConst22 ) * -15.4320987654321 ) ) * nodeVar17 ) * ( ( cloudHash33( float3( tsl_mod_vec2( ( nodeVar14 + float2( -1.0, -1.0 ) ), float2( 44.0 ) ), 10.399999999999999 ) ).x * 0.7 ) + 0.3 ) ) );
	let nodeConst23 = cloudHash33( float3( tsl_mod_vec2( ( nodeVar14 + float2( 0.0, -1.0 ) ), float2( 44.0 ) ), 3.3 ) );
	let nodeConst24 = ( ( float2( 0.0, -1.0 ) + ( ( nodeConst23.xy * float2( 0.8 ) ) + float2( 0.1 ) ) ) - nodeVar15 );

	if (( ( nodeConst23.z < ( nodeVar1 * 0.3 ) ) )) {

		nodeVar18 = 1.0;

	} else {

		nodeVar18 = 0.0;

	}

	nodeVar16 = max( nodeVar16, ( ( exp( ( dot( nodeConst24, nodeConst24 ) * -15.4320987654321 ) ) * nodeVar18 ) * ( ( cloudHash33( float3( tsl_mod_vec2( ( nodeVar14 + float2( 0.0, -1.0 ) ), float2( 44.0 ) ), 10.399999999999999 ) ).x * 0.7 ) + 0.3 ) ) );
	let nodeConst25 = cloudHash33( float3( tsl_mod_vec2( ( nodeVar14 + float2( 1.0, -1.0 ) ), float2( 44.0 ) ), 3.3 ) );
	let nodeConst26 = ( ( float2( 1.0, -1.0 ) + ( ( nodeConst25.xy * float2( 0.8 ) ) + float2( 0.1 ) ) ) - nodeVar15 );

	if (( ( nodeConst25.z < ( nodeVar1 * 0.3 ) ) )) {

		nodeVar19 = 1.0;

	} else {

		nodeVar19 = 0.0;

	}

	nodeVar16 = max( nodeVar16, ( ( exp( ( dot( nodeConst26, nodeConst26 ) * -15.4320987654321 ) ) * nodeVar19 ) * ( ( cloudHash33( float3( tsl_mod_vec2( ( nodeVar14 + float2( 1.0, -1.0 ) ), float2( 44.0 ) ), 10.399999999999999 ) ).x * 0.7 ) + 0.3 ) ) );
	let nodeConst27 = cloudHash33( float3( tsl_mod_vec2( ( nodeVar14 + float2( -1.0, 0.0 ) ), float2( 44.0 ) ), 3.3 ) );
	let nodeConst28 = ( ( float2( -1.0, 0.0 ) + ( ( nodeConst27.xy * float2( 0.8 ) ) + float2( 0.1 ) ) ) - nodeVar15 );

	if (( ( nodeConst27.z < ( nodeVar1 * 0.3 ) ) )) {

		nodeVar20 = 1.0;

	} else {

		nodeVar20 = 0.0;

	}

	nodeVar16 = max( nodeVar16, ( ( exp( ( dot( nodeConst28, nodeConst28 ) * -15.4320987654321 ) ) * nodeVar20 ) * ( ( cloudHash33( float3( tsl_mod_vec2( ( nodeVar14 + float2( -1.0, 0.0 ) ), float2( 44.0 ) ), 10.399999999999999 ) ).x * 0.7 ) + 0.3 ) ) );
	let nodeConst29 = cloudHash33( float3( tsl_mod_vec2( ( nodeVar14 + float2( 0.0, 0.0 ) ), float2( 44.0 ) ), 3.3 ) );
	let nodeConst30 = ( ( float2( 0.0, 0.0 ) + ( ( nodeConst29.xy * float2( 0.8 ) ) + float2( 0.1 ) ) ) - nodeVar15 );

	if (( ( nodeConst29.z < ( nodeVar1 * 0.3 ) ) )) {

		nodeVar21 = 1.0;

	} else {

		nodeVar21 = 0.0;

	}

	nodeVar16 = max( nodeVar16, ( ( exp( ( dot( nodeConst30, nodeConst30 ) * -15.4320987654321 ) ) * nodeVar21 ) * ( ( cloudHash33( float3( tsl_mod_vec2( ( nodeVar14 + float2( 0.0, 0.0 ) ), float2( 44.0 ) ), 10.399999999999999 ) ).x * 0.7 ) + 0.3 ) ) );
	let nodeConst31 = cloudHash33( float3( tsl_mod_vec2( ( nodeVar14 + float2( 1.0, 0.0 ) ), float2( 44.0 ) ), 3.3 ) );
	let nodeConst32 = ( ( float2( 1.0, 0.0 ) + ( ( nodeConst31.xy * float2( 0.8 ) ) + float2( 0.1 ) ) ) - nodeVar15 );

	if (( ( nodeConst31.z < ( nodeVar1 * 0.3 ) ) )) {

		nodeVar22 = 1.0;

	} else {

		nodeVar22 = 0.0;

	}

	nodeVar16 = max( nodeVar16, ( ( exp( ( dot( nodeConst32, nodeConst32 ) * -15.4320987654321 ) ) * nodeVar22 ) * ( ( cloudHash33( float3( tsl_mod_vec2( ( nodeVar14 + float2( 1.0, 0.0 ) ), float2( 44.0 ) ), 10.399999999999999 ) ).x * 0.7 ) + 0.3 ) ) );
	let nodeConst33 = cloudHash33( float3( tsl_mod_vec2( ( nodeVar14 + float2( -1.0, 1.0 ) ), float2( 44.0 ) ), 3.3 ) );
	let nodeConst34 = ( ( float2( -1.0, 1.0 ) + ( ( nodeConst33.xy * float2( 0.8 ) ) + float2( 0.1 ) ) ) - nodeVar15 );

	if (( ( nodeConst33.z < ( nodeVar1 * 0.3 ) ) )) {

		nodeVar23 = 1.0;

	} else {

		nodeVar23 = 0.0;

	}

	nodeVar16 = max( nodeVar16, ( ( exp( ( dot( nodeConst34, nodeConst34 ) * -15.4320987654321 ) ) * nodeVar23 ) * ( ( cloudHash33( float3( tsl_mod_vec2( ( nodeVar14 + float2( -1.0, 1.0 ) ), float2( 44.0 ) ), 10.399999999999999 ) ).x * 0.7 ) + 0.3 ) ) );
	let nodeConst35 = cloudHash33( float3( tsl_mod_vec2( ( nodeVar14 + float2( 0.0, 1.0 ) ), float2( 44.0 ) ), 3.3 ) );
	let nodeConst36 = ( ( float2( 0.0, 1.0 ) + ( ( nodeConst35.xy * float2( 0.8 ) ) + float2( 0.1 ) ) ) - nodeVar15 );

	if (( ( nodeConst35.z < ( nodeVar1 * 0.3 ) ) )) {

		nodeVar24 = 1.0;

	} else {

		nodeVar24 = 0.0;

	}

	nodeVar16 = max( nodeVar16, ( ( exp( ( dot( nodeConst36, nodeConst36 ) * -15.4320987654321 ) ) * nodeVar24 ) * ( ( cloudHash33( float3( tsl_mod_vec2( ( nodeVar14 + float2( 0.0, 1.0 ) ), float2( 44.0 ) ), 10.399999999999999 ) ).x * 0.7 ) + 0.3 ) ) );
	let nodeConst37 = cloudHash33( float3( tsl_mod_vec2( ( nodeVar14 + float2( 1.0, 1.0 ) ), float2( 44.0 ) ), 3.3 ) );
	let nodeConst38 = ( ( float2( 1.0, 1.0 ) + ( ( nodeConst37.xy * float2( 0.8 ) ) + float2( 0.1 ) ) ) - nodeVar15 );

	if (( ( nodeConst37.z < ( nodeVar1 * 0.3 ) ) )) {

		nodeVar25 = 1.0;

	} else {

		nodeVar25 = 0.0;

	}

	nodeVar16 = max( nodeVar16, ( ( exp( ( dot( nodeConst38, nodeConst38 ) * -15.4320987654321 ) ) * nodeVar25 ) * ( ( cloudHash33( float3( tsl_mod_vec2( ( nodeVar14 + float2( 1.0, 1.0 ) ), float2( 44.0 ) ), 10.399999999999999 ) ).x * 0.7 ) + 0.3 ) ) );
	let nodeConst39 = ( nodeVar0 * float2( 40.0 ) );
	nodeVar26 = floor( nodeConst39 );
	nodeVar27 = frac( nodeConst39 );
	nodeVar28 = 0.0;
	let nodeConst40 = cloudHash33( float3( tsl_mod_vec2( ( nodeVar26 + float2( -1.0, -1.0 ) ), float2( 40.0 ) ), 6.1 ) );
	let nodeConst41 = ( ( float2( -1.0, -1.0 ) + ( ( nodeConst40.xy * float2( 0.8 ) ) + float2( 0.1 ) ) ) - nodeVar27 );

	if (( ( nodeConst40.z < ( nodeVar1 * 0.4 ) ) )) {

		nodeVar29 = 1.0;

	} else {

		nodeVar29 = 0.0;

	}

	nodeVar28 = max( nodeVar28, ( ( exp( ( dot( nodeConst41, nodeConst41 ) * -49.99999999999999 ) ) * nodeVar29 ) * ( ( cloudHash33( float3( tsl_mod_vec2( ( nodeVar26 + float2( -1.0, -1.0 ) ), float2( 40.0 ) ), 13.2 ) ).x * 0.7 ) + 0.3 ) ) );
	let nodeConst42 = cloudHash33( float3( tsl_mod_vec2( ( nodeVar26 + float2( 0.0, -1.0 ) ), float2( 40.0 ) ), 6.1 ) );
	let nodeConst43 = ( ( float2( 0.0, -1.0 ) + ( ( nodeConst42.xy * float2( 0.8 ) ) + float2( 0.1 ) ) ) - nodeVar27 );

	if (( ( nodeConst42.z < ( nodeVar1 * 0.4 ) ) )) {

		nodeVar30 = 1.0;

	} else {

		nodeVar30 = 0.0;

	}

	nodeVar28 = max( nodeVar28, ( ( exp( ( dot( nodeConst43, nodeConst43 ) * -49.99999999999999 ) ) * nodeVar30 ) * ( ( cloudHash33( float3( tsl_mod_vec2( ( nodeVar26 + float2( 0.0, -1.0 ) ), float2( 40.0 ) ), 13.2 ) ).x * 0.7 ) + 0.3 ) ) );
	let nodeConst44 = cloudHash33( float3( tsl_mod_vec2( ( nodeVar26 + float2( 1.0, -1.0 ) ), float2( 40.0 ) ), 6.1 ) );
	let nodeConst45 = ( ( float2( 1.0, -1.0 ) + ( ( nodeConst44.xy * float2( 0.8 ) ) + float2( 0.1 ) ) ) - nodeVar27 );

	if (( ( nodeConst44.z < ( nodeVar1 * 0.4 ) ) )) {

		nodeVar31 = 1.0;

	} else {

		nodeVar31 = 0.0;

	}

	nodeVar28 = max( nodeVar28, ( ( exp( ( dot( nodeConst45, nodeConst45 ) * -49.99999999999999 ) ) * nodeVar31 ) * ( ( cloudHash33( float3( tsl_mod_vec2( ( nodeVar26 + float2( 1.0, -1.0 ) ), float2( 40.0 ) ), 13.2 ) ).x * 0.7 ) + 0.3 ) ) );
	let nodeConst46 = cloudHash33( float3( tsl_mod_vec2( ( nodeVar26 + float2( -1.0, 0.0 ) ), float2( 40.0 ) ), 6.1 ) );
	let nodeConst47 = ( ( float2( -1.0, 0.0 ) + ( ( nodeConst46.xy * float2( 0.8 ) ) + float2( 0.1 ) ) ) - nodeVar27 );

	if (( ( nodeConst46.z < ( nodeVar1 * 0.4 ) ) )) {

		nodeVar32 = 1.0;

	} else {

		nodeVar32 = 0.0;

	}

	nodeVar28 = max( nodeVar28, ( ( exp( ( dot( nodeConst47, nodeConst47 ) * -49.99999999999999 ) ) * nodeVar32 ) * ( ( cloudHash33( float3( tsl_mod_vec2( ( nodeVar26 + float2( -1.0, 0.0 ) ), float2( 40.0 ) ), 13.2 ) ).x * 0.7 ) + 0.3 ) ) );
	let nodeConst48 = cloudHash33( float3( tsl_mod_vec2( ( nodeVar26 + float2( 0.0, 0.0 ) ), float2( 40.0 ) ), 6.1 ) );
	let nodeConst49 = ( ( float2( 0.0, 0.0 ) + ( ( nodeConst48.xy * float2( 0.8 ) ) + float2( 0.1 ) ) ) - nodeVar27 );

	if (( ( nodeConst48.z < ( nodeVar1 * 0.4 ) ) )) {

		nodeVar33 = 1.0;

	} else {

		nodeVar33 = 0.0;

	}

	nodeVar28 = max( nodeVar28, ( ( exp( ( dot( nodeConst49, nodeConst49 ) * -49.99999999999999 ) ) * nodeVar33 ) * ( ( cloudHash33( float3( tsl_mod_vec2( ( nodeVar26 + float2( 0.0, 0.0 ) ), float2( 40.0 ) ), 13.2 ) ).x * 0.7 ) + 0.3 ) ) );
	let nodeConst50 = cloudHash33( float3( tsl_mod_vec2( ( nodeVar26 + float2( 1.0, 0.0 ) ), float2( 40.0 ) ), 6.1 ) );
	let nodeConst51 = ( ( float2( 1.0, 0.0 ) + ( ( nodeConst50.xy * float2( 0.8 ) ) + float2( 0.1 ) ) ) - nodeVar27 );

	if (( ( nodeConst50.z < ( nodeVar1 * 0.4 ) ) )) {

		nodeVar34 = 1.0;

	} else {

		nodeVar34 = 0.0;

	}

	nodeVar28 = max( nodeVar28, ( ( exp( ( dot( nodeConst51, nodeConst51 ) * -49.99999999999999 ) ) * nodeVar34 ) * ( ( cloudHash33( float3( tsl_mod_vec2( ( nodeVar26 + float2( 1.0, 0.0 ) ), float2( 40.0 ) ), 13.2 ) ).x * 0.7 ) + 0.3 ) ) );
	let nodeConst52 = cloudHash33( float3( tsl_mod_vec2( ( nodeVar26 + float2( -1.0, 1.0 ) ), float2( 40.0 ) ), 6.1 ) );
	let nodeConst53 = ( ( float2( -1.0, 1.0 ) + ( ( nodeConst52.xy * float2( 0.8 ) ) + float2( 0.1 ) ) ) - nodeVar27 );

	if (( ( nodeConst52.z < ( nodeVar1 * 0.4 ) ) )) {

		nodeVar35 = 1.0;

	} else {

		nodeVar35 = 0.0;

	}

	nodeVar28 = max( nodeVar28, ( ( exp( ( dot( nodeConst53, nodeConst53 ) * -49.99999999999999 ) ) * nodeVar35 ) * ( ( cloudHash33( float3( tsl_mod_vec2( ( nodeVar26 + float2( -1.0, 1.0 ) ), float2( 40.0 ) ), 13.2 ) ).x * 0.7 ) + 0.3 ) ) );
	let nodeConst54 = cloudHash33( float3( tsl_mod_vec2( ( nodeVar26 + float2( 0.0, 1.0 ) ), float2( 40.0 ) ), 6.1 ) );
	let nodeConst55 = ( ( float2( 0.0, 1.0 ) + ( ( nodeConst54.xy * float2( 0.8 ) ) + float2( 0.1 ) ) ) - nodeVar27 );

	if (( ( nodeConst54.z < ( nodeVar1 * 0.4 ) ) )) {

		nodeVar36 = 1.0;

	} else {

		nodeVar36 = 0.0;

	}

	nodeVar28 = max( nodeVar28, ( ( exp( ( dot( nodeConst55, nodeConst55 ) * -49.99999999999999 ) ) * nodeVar36 ) * ( ( cloudHash33( float3( tsl_mod_vec2( ( nodeVar26 + float2( 0.0, 1.0 ) ), float2( 40.0 ) ), 13.2 ) ).x * 0.7 ) + 0.3 ) ) );
	let nodeConst56 = cloudHash33( float3( tsl_mod_vec2( ( nodeVar26 + float2( 1.0, 1.0 ) ), float2( 40.0 ) ), 6.1 ) );
	let nodeConst57 = ( ( float2( 1.0, 1.0 ) + ( ( nodeConst56.xy * float2( 0.8 ) ) + float2( 0.1 ) ) ) - nodeVar27 );

	if (( ( nodeConst56.z < ( nodeVar1 * 0.4 ) ) )) {

		nodeVar37 = 1.0;

	} else {

		nodeVar37 = 0.0;

	}

	nodeVar28 = max( nodeVar28, ( ( exp( ( dot( nodeConst57, nodeConst57 ) * -49.99999999999999 ) ) * nodeVar37 ) * ( ( cloudHash33( float3( tsl_mod_vec2( ( nodeVar26 + float2( 1.0, 1.0 ) ), float2( 40.0 ) ), 13.2 ) ).x * 0.7 ) + 0.3 ) ) );
	let nodeConst58 = ( nodeVar0 * float2( 40.0 ) );
	nodeVar38 = floor( nodeConst58 );
	nodeVar39 = frac( nodeConst58 );
	nodeVar40 = 0.0;
	let nodeConst59 = cloudHash33( float3( tsl_mod_vec2( ( nodeVar38 + float2( -1.0, -1.0 ) ), float2( 40.0 ) ), 6.1 ) );
	let nodeConst60 = ( ( float2( -1.0, -1.0 ) + ( ( nodeConst59.xy * float2( 0.8 ) ) + float2( 0.1 ) ) ) - nodeVar39 );

	if (( ( nodeConst59.z < ( nodeVar1 * 0.4 ) ) )) {

		nodeVar41 = 1.0;

	} else {

		nodeVar41 = 0.0;

	}

	nodeVar40 = max( nodeVar40, ( ( exp( ( dot( nodeConst60, nodeConst60 ) * -5.555555555555555 ) ) * nodeVar41 ) * ( ( cloudHash33( float3( tsl_mod_vec2( ( nodeVar38 + float2( -1.0, -1.0 ) ), float2( 40.0 ) ), 13.2 ) ).x * 0.7 ) + 0.3 ) ) );
	let nodeConst61 = cloudHash33( float3( tsl_mod_vec2( ( nodeVar38 + float2( 0.0, -1.0 ) ), float2( 40.0 ) ), 6.1 ) );
	let nodeConst62 = ( ( float2( 0.0, -1.0 ) + ( ( nodeConst61.xy * float2( 0.8 ) ) + float2( 0.1 ) ) ) - nodeVar39 );

	if (( ( nodeConst61.z < ( nodeVar1 * 0.4 ) ) )) {

		nodeVar42 = 1.0;

	} else {

		nodeVar42 = 0.0;

	}

	nodeVar40 = max( nodeVar40, ( ( exp( ( dot( nodeConst62, nodeConst62 ) * -5.555555555555555 ) ) * nodeVar42 ) * ( ( cloudHash33( float3( tsl_mod_vec2( ( nodeVar38 + float2( 0.0, -1.0 ) ), float2( 40.0 ) ), 13.2 ) ).x * 0.7 ) + 0.3 ) ) );
	let nodeConst63 = cloudHash33( float3( tsl_mod_vec2( ( nodeVar38 + float2( 1.0, -1.0 ) ), float2( 40.0 ) ), 6.1 ) );
	let nodeConst64 = ( ( float2( 1.0, -1.0 ) + ( ( nodeConst63.xy * float2( 0.8 ) ) + float2( 0.1 ) ) ) - nodeVar39 );

	if (( ( nodeConst63.z < ( nodeVar1 * 0.4 ) ) )) {

		nodeVar43 = 1.0;

	} else {

		nodeVar43 = 0.0;

	}

	nodeVar40 = max( nodeVar40, ( ( exp( ( dot( nodeConst64, nodeConst64 ) * -5.555555555555555 ) ) * nodeVar43 ) * ( ( cloudHash33( float3( tsl_mod_vec2( ( nodeVar38 + float2( 1.0, -1.0 ) ), float2( 40.0 ) ), 13.2 ) ).x * 0.7 ) + 0.3 ) ) );
	let nodeConst65 = cloudHash33( float3( tsl_mod_vec2( ( nodeVar38 + float2( -1.0, 0.0 ) ), float2( 40.0 ) ), 6.1 ) );
	let nodeConst66 = ( ( float2( -1.0, 0.0 ) + ( ( nodeConst65.xy * float2( 0.8 ) ) + float2( 0.1 ) ) ) - nodeVar39 );

	if (( ( nodeConst65.z < ( nodeVar1 * 0.4 ) ) )) {

		nodeVar44 = 1.0;

	} else {

		nodeVar44 = 0.0;

	}

	nodeVar40 = max( nodeVar40, ( ( exp( ( dot( nodeConst66, nodeConst66 ) * -5.555555555555555 ) ) * nodeVar44 ) * ( ( cloudHash33( float3( tsl_mod_vec2( ( nodeVar38 + float2( -1.0, 0.0 ) ), float2( 40.0 ) ), 13.2 ) ).x * 0.7 ) + 0.3 ) ) );
	let nodeConst67 = cloudHash33( float3( tsl_mod_vec2( ( nodeVar38 + float2( 0.0, 0.0 ) ), float2( 40.0 ) ), 6.1 ) );
	let nodeConst68 = ( ( float2( 0.0, 0.0 ) + ( ( nodeConst67.xy * float2( 0.8 ) ) + float2( 0.1 ) ) ) - nodeVar39 );

	if (( ( nodeConst67.z < ( nodeVar1 * 0.4 ) ) )) {

		nodeVar45 = 1.0;

	} else {

		nodeVar45 = 0.0;

	}

	nodeVar40 = max( nodeVar40, ( ( exp( ( dot( nodeConst68, nodeConst68 ) * -5.555555555555555 ) ) * nodeVar45 ) * ( ( cloudHash33( float3( tsl_mod_vec2( ( nodeVar38 + float2( 0.0, 0.0 ) ), float2( 40.0 ) ), 13.2 ) ).x * 0.7 ) + 0.3 ) ) );
	let nodeConst69 = cloudHash33( float3( tsl_mod_vec2( ( nodeVar38 + float2( 1.0, 0.0 ) ), float2( 40.0 ) ), 6.1 ) );
	let nodeConst70 = ( ( float2( 1.0, 0.0 ) + ( ( nodeConst69.xy * float2( 0.8 ) ) + float2( 0.1 ) ) ) - nodeVar39 );

	if (( ( nodeConst69.z < ( nodeVar1 * 0.4 ) ) )) {

		nodeVar46 = 1.0;

	} else {

		nodeVar46 = 0.0;

	}

	nodeVar40 = max( nodeVar40, ( ( exp( ( dot( nodeConst70, nodeConst70 ) * -5.555555555555555 ) ) * nodeVar46 ) * ( ( cloudHash33( float3( tsl_mod_vec2( ( nodeVar38 + float2( 1.0, 0.0 ) ), float2( 40.0 ) ), 13.2 ) ).x * 0.7 ) + 0.3 ) ) );
	let nodeConst71 = cloudHash33( float3( tsl_mod_vec2( ( nodeVar38 + float2( -1.0, 1.0 ) ), float2( 40.0 ) ), 6.1 ) );
	let nodeConst72 = ( ( float2( -1.0, 1.0 ) + ( ( nodeConst71.xy * float2( 0.8 ) ) + float2( 0.1 ) ) ) - nodeVar39 );

	if (( ( nodeConst71.z < ( nodeVar1 * 0.4 ) ) )) {

		nodeVar47 = 1.0;

	} else {

		nodeVar47 = 0.0;

	}

	nodeVar40 = max( nodeVar40, ( ( exp( ( dot( nodeConst72, nodeConst72 ) * -5.555555555555555 ) ) * nodeVar47 ) * ( ( cloudHash33( float3( tsl_mod_vec2( ( nodeVar38 + float2( -1.0, 1.0 ) ), float2( 40.0 ) ), 13.2 ) ).x * 0.7 ) + 0.3 ) ) );
	let nodeConst73 = cloudHash33( float3( tsl_mod_vec2( ( nodeVar38 + float2( 0.0, 1.0 ) ), float2( 40.0 ) ), 6.1 ) );
	let nodeConst74 = ( ( float2( 0.0, 1.0 ) + ( ( nodeConst73.xy * float2( 0.8 ) ) + float2( 0.1 ) ) ) - nodeVar39 );

	if (( ( nodeConst73.z < ( nodeVar1 * 0.4 ) ) )) {

		nodeVar48 = 1.0;

	} else {

		nodeVar48 = 0.0;

	}

	nodeVar40 = max( nodeVar40, ( ( exp( ( dot( nodeConst74, nodeConst74 ) * -5.555555555555555 ) ) * nodeVar48 ) * ( ( cloudHash33( float3( tsl_mod_vec2( ( nodeVar38 + float2( 0.0, 1.0 ) ), float2( 40.0 ) ), 13.2 ) ).x * 0.7 ) + 0.3 ) ) );
	let nodeConst75 = cloudHash33( float3( tsl_mod_vec2( ( nodeVar38 + float2( 1.0, 1.0 ) ), float2( 40.0 ) ), 6.1 ) );
	let nodeConst76 = ( ( float2( 1.0, 1.0 ) + ( ( nodeConst75.xy * float2( 0.8 ) ) + float2( 0.1 ) ) ) - nodeVar39 );

	if (( ( nodeConst75.z < ( nodeVar1 * 0.4 ) ) )) {

		nodeVar49 = 1.0;

	} else {

		nodeVar49 = 0.0;

	}

	nodeVar40 = max( nodeVar40, ( ( exp( ( dot( nodeConst76, nodeConst76 ) * -5.555555555555555 ) ) * nodeVar49 ) * ( ( cloudHash33( float3( tsl_mod_vec2( ( nodeVar38 + float2( 1.0, 1.0 ) ), float2( 40.0 ) ), 13.2 ) ).x * 0.7 ) + 0.3 ) ) );
	let nodeConst77 = ( nodeVar0 + float2( 0.0, 0.0009765625 ) );
	let nodeConst78 = ( nodeVar0 - float2( 0.0, 0.0009765625 ) );
	let nodeConst79 = ( nodeVar0 - float2( 0.0009765625, 0.0 ) );
	let nodeConst80 = ( nodeVar0 + float2( 0.0009765625, 0.0 ) );
	let nodeConst81 = normalize( ( ( float2( 1.0, 0.0 ) + float2( 0.0, ( cloudPerlin3( float3( ( ( nodeVar0 + float2( 0.13 ) ) * float2( 3.0 ) ), 0.4 ), 3.0 ) * 0.5 ) ) ) + ( ( float2( ( ( ( ( cloudPerlin3( float3( ( nodeConst77 * float2( 3.0 ) ), 0.1 ), 3.0 ) * 0.5 ) + ( cloudPerlin3( float3( ( ( nodeConst77 + float2( 0.37 ) ) * float2( 7.0 ) ), 0.2 ), 7.0 ) * 0.25 ) ) + ( cloudPerlin3( float3( ( ( nodeConst77 + float2( 0.71 ) ) * float2( 15.0 ) ), 0.3 ), 15.0 ) * 0.1 ) ) - ( ( ( cloudPerlin3( float3( ( nodeConst78 * float2( 3.0 ) ), 0.1 ), 3.0 ) * 0.5 ) + ( cloudPerlin3( float3( ( ( nodeConst78 + float2( 0.37 ) ) * float2( 7.0 ) ), 0.2 ), 7.0 ) * 0.25 ) ) + ( cloudPerlin3( float3( ( ( nodeConst78 + float2( 0.71 ) ) * float2( 15.0 ) ), 0.3 ), 15.0 ) * 0.1 ) ) ), ( ( ( ( cloudPerlin3( float3( ( nodeConst79 * float2( 3.0 ) ), 0.1 ), 3.0 ) * 0.5 ) + ( cloudPerlin3( float3( ( ( nodeConst79 + float2( 0.37 ) ) * float2( 7.0 ) ), 0.2 ), 7.0 ) * 0.25 ) ) + ( cloudPerlin3( float3( ( ( nodeConst79 + float2( 0.71 ) ) * float2( 15.0 ) ), 0.3 ), 15.0 ) * 0.1 ) ) - ( ( ( cloudPerlin3( float3( ( nodeConst80 * float2( 3.0 ) ), 0.1 ), 3.0 ) * 0.5 ) + ( cloudPerlin3( float3( ( ( nodeConst80 + float2( 0.37 ) ) * float2( 7.0 ) ), 0.2 ), 7.0 ) * 0.25 ) ) + ( cloudPerlin3( float3( ( ( nodeConst80 + float2( 0.71 ) ) * float2( 15.0 ) ), 0.3 ), 15.0 ) * 0.1 ) ) ) ) / float2( 0.001953125 ) ) * float2( 0.05 ) ) ) );
	textureStore( nodeUniform0, uint2( nodeConst0 ), float4( max( nodeVar4, ( nodeVar16 * 0.8 ) ), atan2( nodeConst81.y, nodeConst81.x ), nodeVar28, nodeVar40 ) );
}
