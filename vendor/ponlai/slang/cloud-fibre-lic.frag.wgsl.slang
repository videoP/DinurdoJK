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

static OutputStruct output = (OutputStruct)0;

[[vk::binding(0, 1)]] SamplerState nodeUniform0_sampler : register(s0, space1);

[[vk::binding(1, 1)]] Texture2D<float4> nodeUniform0 : register(t1, space1);

static float2 nodeVar0 = (float2)0;

static float2 nodeVar1 = (float2)0;

static float2 nodeVar2 = (float2)0;

static float nodeVar3 = (float)0;

static float nodeVar4 = (float)0;

static float4 nodeVar5 = (float4)0;

static float4 nodeVar6 = (float4)0;

float3 tsl_mod_vec3(float3 x, float3 y);

float3 cloudHash33(float3 p);

float cloudPerlin3(float3 p, float period);


float3 tsl_mod_vec3(float3 x, float3 y) {
return x - y * floor( x / y );
}


float3 cloudHash33(float3 p) {
float3 nodeVar0 = (float3)0;

	nodeVar0 = frac( ( p * float3( 0.1031, 0.103, 0.0973 ) ) );
	nodeVar0 = ( nodeVar0 + float3( dot( nodeVar0, ( nodeVar0.yxz + float3( 33.33 ) ) ) ) );

	return frac( ( ( nodeVar0.xxy + nodeVar0.yxx ) * nodeVar0.zyx ) );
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


[shader("fragment")]
OutputStruct main([[vk::location(0)]] float2 nodeVarying4 : TEXCOORD0) {
nodeVar0 = nodeVarying4;
	nodeVar1 = nodeVar0;
	nodeVar2 = nodeVar0;
	nodeVar3 = 0.0;
	nodeVar4 = 0.0;

	for ( int i = 0; i < 72; i ++ ) {

		nodeVar5 = textureSampleLevel( nodeUniform0, nodeUniform0_sampler, nodeVar1, 0.0 );
		let nodeConst0 = float( i );
		nodeVar3 = ( nodeVar3 + ( nodeVar5.x * sin( ( ( nodeConst0 + 0.5 ) * 0.04363323129985824 ) ) ) );
		nodeVar1 = ( nodeVar1 - ( float2( cos( nodeVar5.y ), sin( nodeVar5.y ) ) / float2( 1024.0 ) ) );
		nodeVar6 = textureSampleLevel( nodeUniform0, nodeUniform0_sampler, nodeVar2, 0.0 );
		nodeVar4 = ( nodeVar4 + ( nodeVar6.z * exp( ( nodeConst0 * -0.08333333333333333 ) ) ) );
		nodeVar2 = ( nodeVar2 - ( normalize( float2( cos( nodeVar6.y ), ( sin( nodeVar6.y ) + ( nodeVar6.w * 1.2 ) ) ) ) / float2( 1024.0 ) ) );

	}


	

	output.color = float4( clamp( max( ( ( 1.0 - exp( ( nodeVar3 * -0.4861111111111111 ) ) ) * clamp( ( ( ( ( ( ( ( cloudPerlin3( float3( ( nodeVar0 * float2( 24.0 ) ), 0.71 ), 24.0 ) * 0.55 ) + ( cloudPerlin3( float3( ( nodeVar0 * float2( 48.0 ) ), 2.41 ), 48.0 ) * 0.3 ) ) + ( cloudPerlin3( float3( ( nodeVar0 * float2( 96.0 ) ), 3.81 ), 96.0 ) * 0.15 ) ) * 1.6 ) + 0.5 ) * 1.6 ) - 0.25 ), 0.0, 1.0 ) ), ( 1.0 - exp( ( nodeVar4 * -0.5 ) ) ) ), 0.0, 1.0 ), clamp( ( ( ( ( ( ( ( cloudPerlin3( float3( ( nodeVar0 * float2( 5.0 ) ), 0.9 ), 5.0 ) * 0.55 ) + ( cloudPerlin3( float3( ( nodeVar0 * float2( 10.0 ) ), 2.6 ), 10.0 ) * 0.3 ) ) + ( cloudPerlin3( float3( ( nodeVar0 * float2( 20.0 ) ), 4.0 ), 20.0 ) * 0.15 ) ) * 1.6 ) + 0.5 ) * 1.6 ) - 0.3 ), 0.0, 1.0 ), 0.0, 1.0 );

	return output;
}
