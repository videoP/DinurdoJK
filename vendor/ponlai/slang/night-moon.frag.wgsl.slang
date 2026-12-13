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
    float3 nodeUniform0;
    float nodeUniform2;
    float3 nodeUniform4;
    float3 nodeUniform5;
    float nodeUniform6;
    float nodeUniform7;
    float4x4 nodeUniform10;
};

static OutputStruct output = (OutputStruct)0;

[[vk::binding(1, 1)]] SamplerState nodeUniform1_sampler : register(s1, space1);

[[vk::binding(2, 1)]] Texture2D<float4> nodeUniform1 : register(t2, space1);

[[vk::binding(3, 1)]] SamplerState nodeUniform3_sampler : register(s3, space1);

[[vk::binding(4, 1)]] Texture2D<float4> nodeUniform3 : register(t4, space1);

[[vk::binding(0, 1)]] ConstantBuffer<objectStruct> object : register(b0, space1);

static float3 nodeVar0 = (float3)0;

static float3 nodeVar1 = (float3)0;

static float nodeVar2 = (float)0;

static float nodeVar3 = (float)0;

static float3 nodeVar4 = (float3)0;

static float3 nodeVar5 = (float3)0;

static float3 nodeVar6 = (float3)0;

static float3 nodeVar7 = (float3)0;

static float3 nodeVar8 = (float3)0;

static float2 nodeVar9 = (float2)0;

static float nodeVar10 = (float)0;

static float2 nodeVar11 = (float2)0;

static float2 nodeVar12 = (float2)0;

static float3 nodeVar13 = (float3)0;

static float3 nodeVar14 = (float3)0;

static float3 nodeVar15 = (float3)0;

static float3 nodeVar16 = (float3)0;

static float3 nodeVar17 = (float3)0;

static float nodeVar18 = (float)0;

static float4 nodeVar19 = (float4)0;

static float4 nodeVar20 = (float4)0;

static float4 nodeVar21 = (float4)0;

static float4 nodeVar22 = (float4)0;

static float3 nodeVar23 = (float3)0;

static float3 nodeVar24 = (float3)0;

static float3 nodeVar25 = (float3)0;

static float4 nodeVar26 = (float4)0;

static float3 nodeVar27 = (float3)0;

static float3 nodeVar28 = (float3)0;

static float nodeVar29 = (float)0;

static float nodeVar30 = (float)0;

static float nodeVar31 = (float)0;

static float nodeVar32 = (float)0;

float3 ponlaiMoonNormal(float3 ray, float3 center, float angularRadius);

float ponlaiMoonOrenNayar(float3 light, float3 view, float3 normal);

float ponlaiEarthPhaseLaw(float elongation);

float3 ponlaiNightMoonGlow(float3 direction, float3 sunDir, float3 moonDir, float3 moonColor);


float3 ponlaiMoonNormal(float3 ray, float3 center, float angularRadius) {
float3 nodeVar0 = (float3)0;

	nodeVar0 = ( ( ray * float3( dot( center, ray ) ) ) - center );

	return ( ( nodeVar0 - ( ray * float3( sqrt( max( ( ( angularRadius * angularRadius ) - dot( nodeVar0, nodeVar0 ) ), 0.0 ) ) ) ) ) / float3( angularRadius ) );
}


float ponlaiMoonOrenNayar(float3 light, float3 view, float3 normal) {
float nodeVar0 = (float)0;
	float nodeVar1 = (float)0;
	float nodeVar2 = (float)0;

	nodeVar0 = dot( normal, light );
	nodeVar1 = dot( normal, view );
	nodeVar2 = ( dot( light, view ) - ( nodeVar0 * nodeVar1 ) );

	return ( max( nodeVar0, 0.0 ) * ( ( ( nodeVar2 / lerp( 1.0, max( max( nodeVar0, nodeVar1 ), 0.1 ), smoothstep( 0.0, 0.1, nodeVar2 ) ) ) * 0.13141233833275762 ) + 0.24653184344795553 ) );
}


float ponlaiEarthPhaseLaw(float elongation) {
float nodeVar0 = (float)0;

	nodeVar0 = clamp( ( elongation * 0.5 ), 0.001, 1.5697963267948967 );

	return clamp( ( 1.0 - ( ( sin( nodeVar0 ) * tan( nodeVar0 ) ) * log( ( 1.0 / tan( ( nodeVar0 * 0.5 ) ) ) ) ) ), 0.0, 1.0 );
}


float3 ponlaiNightMoonGlow(float3 direction, float3 sunDir, float3 moonDir, float3 moonColor) {
float nodeVar0 = (float)0;

	nodeVar0 = acos( clamp( dot( direction, moonDir ), -1.0, 1.0 ) );

	return ( ( ( moonColor * float3( ( ( exp( ( nodeVar0 / -0.035 ) ) * 0.12 ) + ( exp( ( nodeVar0 / -0.3 ) ) * 0.015 ) ) ) ) * float3( ( ( 1.0 - dot( sunDir, moonDir ) ) * 0.5 ) ) ) * float3( smoothstep( -0.05, 0.05, moonDir.y ) ) );
}


[shader("fragment")]
OutputStruct main([[vk::location(0)]] float2 nodeVarying4 : TEXCOORD0) {
nodeVar0 = normalize( float3( ( ( nodeVarying4 - float2( 0.5 ) ) * float2( 0.9, -0.5 ) ), -1.0 ) );
	nodeVar1 = ( nodeVar0 - object.nodeUniform0 );
	nodeVar2 = dot( nodeVar1, nodeVar1 );
	nodeVar3 = fwidth( nodeVar2 );

	if (( ( abs( object.nodeUniform0.y ) > 0.98 ) )) {

		nodeVar4 = float3( 0.0, 0.0, 1.0 );

	} else {

		nodeVar4 = float3( 0.0, 1.0, 0.0 );

	}

	nodeVar5 = normalize( cross( object.nodeUniform0, nodeVar4 ) );
	nodeVar6 = cross( nodeVar5, object.nodeUniform0 );
	nodeVar7 = ponlaiMoonNormal( nodeVar0, object.nodeUniform0, 0.0225 );
	nodeVar8 = float3( ( - dot( nodeVar7, object.nodeUniform0 ) ), dot( nodeVar7, nodeVar5 ), dot( nodeVar7, nodeVar6 ) );
	nodeVar9 = float2( ( ( atan2( nodeVar8.y, nodeVar8.x ) * 0.15915494309189535 ) + 0.5 ), ( ( asin( clamp( nodeVar8.z, -1.0, 1.0 ) ) * 0.3183098861837907 ) + 0.5 ) );
	nodeVar10 = ( length( fwidth( nodeVar0 ) ) * 42.44131815783876 );
	let nodeConst0 = ddx( nodeVar9 );
	nodeVar11 = ( nodeConst0 * float2( min( 1.0, ( nodeVar10 / max( length( nodeConst0 ), 1e-9 ) ) ) ) );
	let nodeConst1 = - ddy( nodeVar9 );
	nodeVar12 = ( nodeConst1 * float2( min( 1.0, ( nodeVar10 / max( length( nodeConst1 ), 1e-9 ) ) ) ) );
	nodeVar13 = ddx( nodeVar8 );
	nodeVar14 = - ddy( nodeVar8 );
	nodeVar15 = float3( 0.0, 0.0, 0.0 );

	if (( ( nodeVar2 < 0.0005062286429384777 ) )) {

		nodeVar16 = cross( nodeVar14, nodeVar8 );
		nodeVar17 = cross( nodeVar8, nodeVar13 );
		nodeVar18 = dot( nodeVar13, nodeVar16 );
		let nodeConst2 = ( nodeVar9 + nodeVar11 );
		nodeVar19 = textureSampleGrad( nodeUniform1, nodeUniform1_sampler, nodeConst2, nodeVar11, nodeVar12 );
		let nodeConst3 = ( nodeVar9 + ( - nodeVar11 ) );
		nodeVar20 = textureSampleGrad( nodeUniform1, nodeUniform1_sampler, nodeConst3, nodeVar11, nodeVar12 );
		let nodeConst4 = ( nodeVar9 + nodeVar12 );
		nodeVar21 = textureSampleGrad( nodeUniform1, nodeUniform1_sampler, nodeConst4, nodeVar11, nodeVar12 );
		let nodeConst5 = ( nodeVar9 + ( - nodeVar12 ) );
		nodeVar22 = textureSampleGrad( nodeUniform1, nodeUniform1_sampler, nodeConst5, nodeVar11, nodeVar12 );
		nodeVar23 = ( ( ( ( ( nodeVar16 * float3( ( ( ( ( ( nodeVar19.x * 65280.0 ) + ( nodeVar19.y * 255.0 ) ) * 2.877863474156786e-7 ) - ( ( ( nodeVar20.x * 65280.0 ) + ( nodeVar20.y * 255.0 ) ) * 2.877863474156786e-7 ) ) * 0.5 ) ) ) + ( nodeVar17 * float3( ( ( ( ( ( nodeVar21.x * 65280.0 ) + ( nodeVar21.y * 255.0 ) ) * 2.877863474156786e-7 ) - ( ( ( nodeVar22.x * 65280.0 ) + ( nodeVar22.y * 255.0 ) ) * 2.877863474156786e-7 ) ) * 0.5 ) ) ) ) * float3( sign( nodeVar18 ) ) ) * float3( object.nodeUniform2 ) ) / float3( max( abs( nodeVar18 ), 1e-20 ) ) );
		nodeVar24 = lerp( nodeVar8, normalize( ( nodeVar8 - ( nodeVar23 * float3( min( 1.0, ( 0.4 / max( length( nodeVar23 ), 1e-9 ) ) ) ) ) ) ), smoothstep( 0.0, 0.3, ( - dot( nodeVar7, nodeVar0 ) ) ) );
		nodeVar25 = ( ( ( object.nodeUniform0 * float3( ( - nodeVar24.x ) ) ) + ( nodeVar5 * float3( nodeVar24.y ) ) ) + ( nodeVar6 * float3( nodeVar24.z ) ) );
		nodeVar26 = textureSampleGrad( nodeUniform3, nodeUniform3_sampler, nodeVar9, nodeVar11, nodeVar12 );
		nodeVar27 = nodeVar26.xyz;
		nodeVar28 = ( lerp( float3( dot( nodeVar27, float3( 0.2126, 0.7152, 0.0722 ) ) ), nodeVar27, 0.4 ) * float3( 1.81360201511335 ) );
		nodeVar29 = ( - dot( object.nodeUniform4, object.nodeUniform0 ) );
		nodeVar30 = acos( clamp( ( - nodeVar29 ), -1.0, 1.0 ) );

		if (( ( nodeVar29 > 0.0 ) )) {

			nodeVar31 = 1.0;

		} else {

			nodeVar31 = ( sqrt( max( ( 1.0 - ( nodeVar29 * nodeVar29 ) ), 0.0 ) ) * ( ( nodeVar29 * 0.5330440745294618 ) + 1.0 ) );

		}

		nodeVar15 = ( ( ( ( ( object.nodeUniform5 * nodeVar28 ) * float3( lerp( 1.0, 0.65, smoothstep( 0.0, 0.9, nodeVar29 ) ) ) ) * ( float3( ( ( ponlaiMoonOrenNayar( object.nodeUniform4, ( - nodeVar0 ), nodeVar25 ) * ( ( 1.0 / lerp( 1.0, max( nodeVar31, 0.05 ), 0.7 ) ) * 4.056271133230326 ) ) * smoothstep( 0.0, 0.0002, ( ( 1.0 - dot( object.nodeUniform4, object.nodeUniform0 ) ) * 0.5 ) ) ) ) + ( float3( 0.18, 0.3, 0.55 ) * float3( ( ( ( ( ponlaiEarthPhaseLaw( nodeVar30 ) * ( 1.0 - smoothstep( 0.0, 0.1, dot( nodeVar25, object.nodeUniform4 ) ) ) ) * smoothstep( 0.1, 0.35, nodeVar30 ) ) * object.nodeUniform6 ) * 0.0475 ) ) ) ) ) * float3( ( 1.0 - smoothstep( ( 0.0005062286429384777 - nodeVar3 ), 0.0005062286429384777, nodeVar2 ) ) ) ) * float3( smoothstep( -0.0225, 0.015, nodeVar0.y ) ) );
		

	}

	let nodeConst6 = dot( nodeVar0, object.nodeUniform0 );

	if (( ( nodeConst6 > 0.0 ) )) {

		nodeVar32 = smoothstep( 0.98, 1.06, ( length( ( nodeVar0 - ( object.nodeUniform0 * float3( nodeConst6 ) ) ) ) / 0.0225 ) );

	} else {

		nodeVar32 = 1.0;

	}


	

	output.color = float4( ( ( nodeVar15 + ( ponlaiNightMoonGlow( nodeVar0, object.nodeUniform4, object.nodeUniform0, object.nodeUniform5 ) * float3( object.nodeUniform7 ) ) ) * float3( nodeVar32 ) ), 1.0 );

	return output;
}
