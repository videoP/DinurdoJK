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

[[vk::binding(0, 0)]] [[vk::image_format("rgba8")]] RWTexture2D<float4> nodeUniform0 : register(u0, space0);

[[vk::binding(1, 0)]] ConstantBuffer<objectStruct> object : register(b1, space0);

static float2 nodeVar0 = (float2)0;

static float2 nodeVar1 = (float2)0;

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

static float2 nodeVar16 = (float2)0;

static float2 nodeVar17 = (float2)0;

static float2 nodeVar18 = (float2)0;

float2 tsl_mod_vec2(float2 x, float2 y);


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

	let nodeConst0 = int2( int( ( instanceIndex % 512u ) ), int( ( instanceIndex / 512u ) ) );
	nodeVar0 = ( ( float2( nodeConst0 ) + float2( 0.5 ) ) / float2( 512.0 ) );
	let nodeConst1 = ( ( nodeVar0 + float2( 0.83 ) ) * float2( 20.0, 28.0 ) );
	nodeVar1 = floor( nodeConst1 );
	nodeVar2 = frac( nodeConst1 );
	nodeVar3 = ( ( nodeVar2 * nodeVar2 ) * ( ( nodeVar2 * ( ( nodeVar2 * float2( 6.0 ) ) - float2( 15.0 ) ) ) + float2( 10.0 ) ) );
	let nodeConst2 = ( ( nodeVar0 + float2( 1.4109999999999998 ) ) * float2( 40.0, 56.0 ) );
	nodeVar4 = floor( nodeConst2 );
	nodeVar5 = frac( nodeConst2 );
	nodeVar6 = ( ( nodeVar5 * nodeVar5 ) * ( ( nodeVar5 * ( ( nodeVar5 * float2( 6.0 ) ) - float2( 15.0 ) ) ) + float2( 10.0 ) ) );
	let nodeConst3 = ( ( nodeVar0 + float2( 1.9089999999999998 ) ) * float2( 80.0, 112.0 ) );
	nodeVar7 = floor( nodeConst3 );
	nodeVar8 = frac( nodeConst3 );
	nodeVar9 = ( ( nodeVar8 * nodeVar8 ) * ( ( nodeVar8 * ( ( nodeVar8 * float2( 6.0 ) ) - float2( 15.0 ) ) ) + float2( 10.0 ) ) );
	let nodeConst4 = ( ( nodeVar0 + float2( 0.21 ) ) * float2( 56.0, 80.0 ) );
	nodeVar10 = floor( nodeConst4 );
	nodeVar11 = frac( nodeConst4 );
	nodeVar12 = ( ( nodeVar11 * nodeVar11 ) * ( ( nodeVar11 * ( ( nodeVar11 * float2( 6.0 ) ) - float2( 15.0 ) ) ) + float2( 10.0 ) ) );
	let nodeConst5 = ( ( nodeVar0 + float2( 0.357 ) ) * float2( 112.0, 160.0 ) );
	nodeVar13 = floor( nodeConst5 );
	nodeVar14 = frac( nodeConst5 );
	nodeVar15 = ( ( nodeVar14 * nodeVar14 ) * ( ( nodeVar14 * ( ( nodeVar14 * float2( 6.0 ) ) - float2( 15.0 ) ) ) + float2( 10.0 ) ) );
	let nodeConst6 = ( ( nodeVar0 + float2( 0.48299999999999993 ) ) * float2( 224.0, 320.0 ) );
	nodeVar16 = floor( nodeConst6 );
	nodeVar17 = frac( nodeConst6 );
	nodeVar18 = ( ( nodeVar17 * nodeVar17 ) * ( ( nodeVar17 * ( ( nodeVar17 * float2( 6.0 ) ) - float2( 15.0 ) ) ) + float2( 10.0 ) ) );
	let nodeConst7 = ( frac( ( sin( dot( tsl_mod_vec2( ( nodeVar1 + float2( 0.0, 0.0 ) ), float2( 20.0, 28.0 ) ), float2( 127.1, 311.7 ) ) ) * 43758.5453 ) ) * 6.283185307179586 );
	let nodeConst8 = ( frac( ( sin( dot( tsl_mod_vec2( ( nodeVar1 + float2( 1.0, 0.0 ) ), float2( 20.0, 28.0 ) ), float2( 127.1, 311.7 ) ) ) * 43758.5453 ) ) * 6.283185307179586 );
	let nodeConst9 = ( frac( ( sin( dot( tsl_mod_vec2( ( nodeVar1 + float2( 0.0, 1.0 ) ), float2( 20.0, 28.0 ) ), float2( 127.1, 311.7 ) ) ) * 43758.5453 ) ) * 6.283185307179586 );
	let nodeConst10 = ( frac( ( sin( dot( tsl_mod_vec2( ( nodeVar1 + float2( 1.0, 1.0 ) ), float2( 20.0, 28.0 ) ), float2( 127.1, 311.7 ) ) ) * 43758.5453 ) ) * 6.283185307179586 );
	let nodeConst11 = ( frac( ( sin( dot( tsl_mod_vec2( ( nodeVar4 + float2( 0.0, 0.0 ) ), float2( 40.0, 56.0 ) ), float2( 127.1, 311.7 ) ) ) * 43758.5453 ) ) * 6.283185307179586 );
	let nodeConst12 = ( frac( ( sin( dot( tsl_mod_vec2( ( nodeVar4 + float2( 1.0, 0.0 ) ), float2( 40.0, 56.0 ) ), float2( 127.1, 311.7 ) ) ) * 43758.5453 ) ) * 6.283185307179586 );
	let nodeConst13 = ( frac( ( sin( dot( tsl_mod_vec2( ( nodeVar4 + float2( 0.0, 1.0 ) ), float2( 40.0, 56.0 ) ), float2( 127.1, 311.7 ) ) ) * 43758.5453 ) ) * 6.283185307179586 );
	let nodeConst14 = ( frac( ( sin( dot( tsl_mod_vec2( ( nodeVar4 + float2( 1.0, 1.0 ) ), float2( 40.0, 56.0 ) ), float2( 127.1, 311.7 ) ) ) * 43758.5453 ) ) * 6.283185307179586 );
	let nodeConst15 = ( frac( ( sin( dot( tsl_mod_vec2( ( nodeVar7 + float2( 0.0, 0.0 ) ), float2( 80.0, 112.0 ) ), float2( 127.1, 311.7 ) ) ) * 43758.5453 ) ) * 6.283185307179586 );
	let nodeConst16 = ( frac( ( sin( dot( tsl_mod_vec2( ( nodeVar7 + float2( 1.0, 0.0 ) ), float2( 80.0, 112.0 ) ), float2( 127.1, 311.7 ) ) ) * 43758.5453 ) ) * 6.283185307179586 );
	let nodeConst17 = ( frac( ( sin( dot( tsl_mod_vec2( ( nodeVar7 + float2( 0.0, 1.0 ) ), float2( 80.0, 112.0 ) ), float2( 127.1, 311.7 ) ) ) * 43758.5453 ) ) * 6.283185307179586 );
	let nodeConst18 = ( frac( ( sin( dot( tsl_mod_vec2( ( nodeVar7 + float2( 1.0, 1.0 ) ), float2( 80.0, 112.0 ) ), float2( 127.1, 311.7 ) ) ) * 43758.5453 ) ) * 6.283185307179586 );
	let nodeConst19 = ( frac( ( sin( dot( tsl_mod_vec2( ( nodeVar10 + float2( 0.0, 0.0 ) ), float2( 56.0, 80.0 ) ), float2( 127.1, 311.7 ) ) ) * 43758.5453 ) ) * 6.283185307179586 );
	let nodeConst20 = ( frac( ( sin( dot( tsl_mod_vec2( ( nodeVar10 + float2( 1.0, 0.0 ) ), float2( 56.0, 80.0 ) ), float2( 127.1, 311.7 ) ) ) * 43758.5453 ) ) * 6.283185307179586 );
	let nodeConst21 = ( frac( ( sin( dot( tsl_mod_vec2( ( nodeVar10 + float2( 0.0, 1.0 ) ), float2( 56.0, 80.0 ) ), float2( 127.1, 311.7 ) ) ) * 43758.5453 ) ) * 6.283185307179586 );
	let nodeConst22 = ( frac( ( sin( dot( tsl_mod_vec2( ( nodeVar10 + float2( 1.0, 1.0 ) ), float2( 56.0, 80.0 ) ), float2( 127.1, 311.7 ) ) ) * 43758.5453 ) ) * 6.283185307179586 );
	let nodeConst23 = ( frac( ( sin( dot( tsl_mod_vec2( ( nodeVar13 + float2( 0.0, 0.0 ) ), float2( 112.0, 160.0 ) ), float2( 127.1, 311.7 ) ) ) * 43758.5453 ) ) * 6.283185307179586 );
	let nodeConst24 = ( frac( ( sin( dot( tsl_mod_vec2( ( nodeVar13 + float2( 1.0, 0.0 ) ), float2( 112.0, 160.0 ) ), float2( 127.1, 311.7 ) ) ) * 43758.5453 ) ) * 6.283185307179586 );
	let nodeConst25 = ( frac( ( sin( dot( tsl_mod_vec2( ( nodeVar13 + float2( 0.0, 1.0 ) ), float2( 112.0, 160.0 ) ), float2( 127.1, 311.7 ) ) ) * 43758.5453 ) ) * 6.283185307179586 );
	let nodeConst26 = ( frac( ( sin( dot( tsl_mod_vec2( ( nodeVar13 + float2( 1.0, 1.0 ) ), float2( 112.0, 160.0 ) ), float2( 127.1, 311.7 ) ) ) * 43758.5453 ) ) * 6.283185307179586 );
	let nodeConst27 = ( frac( ( sin( dot( tsl_mod_vec2( ( nodeVar16 + float2( 0.0, 0.0 ) ), float2( 224.0, 320.0 ) ), float2( 127.1, 311.7 ) ) ) * 43758.5453 ) ) * 6.283185307179586 );
	let nodeConst28 = ( frac( ( sin( dot( tsl_mod_vec2( ( nodeVar16 + float2( 1.0, 0.0 ) ), float2( 224.0, 320.0 ) ), float2( 127.1, 311.7 ) ) ) * 43758.5453 ) ) * 6.283185307179586 );
	let nodeConst29 = ( frac( ( sin( dot( tsl_mod_vec2( ( nodeVar16 + float2( 0.0, 1.0 ) ), float2( 224.0, 320.0 ) ), float2( 127.1, 311.7 ) ) ) * 43758.5453 ) ) * 6.283185307179586 );
	let nodeConst30 = ( frac( ( sin( dot( tsl_mod_vec2( ( nodeVar16 + float2( 1.0, 1.0 ) ), float2( 224.0, 320.0 ) ), float2( 127.1, 311.7 ) ) ) * 43758.5453 ) ) * 6.283185307179586 );
	textureStore( nodeUniform0, uint2( nodeConst0 ), float4( clamp( ( ( ( ( ( ( ( lerp( lerp( dot( float2( cos( nodeConst7 ), sin( nodeConst7 ) ), ( nodeVar2 - float2( 0.0, 0.0 ) ) ), dot( float2( cos( nodeConst8 ), sin( nodeConst8 ) ), ( nodeVar2 - float2( 1.0, 0.0 ) ) ), nodeVar3.x ), lerp( dot( float2( cos( nodeConst9 ), sin( nodeConst9 ) ), ( nodeVar2 - float2( 0.0, 1.0 ) ) ), dot( float2( cos( nodeConst10 ), sin( nodeConst10 ) ), ( nodeVar2 - float2( 1.0, 1.0 ) ) ), nodeVar3.x ), nodeVar3.y ) * 0.55 ) + ( lerp( lerp( dot( float2( cos( nodeConst11 ), sin( nodeConst11 ) ), ( nodeVar5 - float2( 0.0, 0.0 ) ) ), dot( float2( cos( nodeConst12 ), sin( nodeConst12 ) ), ( nodeVar5 - float2( 1.0, 0.0 ) ) ), nodeVar6.x ), lerp( dot( float2( cos( nodeConst13 ), sin( nodeConst13 ) ), ( nodeVar5 - float2( 0.0, 1.0 ) ) ), dot( float2( cos( nodeConst14 ), sin( nodeConst14 ) ), ( nodeVar5 - float2( 1.0, 1.0 ) ) ), nodeVar6.x ), nodeVar6.y ) * 0.3 ) ) + ( lerp( lerp( dot( float2( cos( nodeConst15 ), sin( nodeConst15 ) ), ( nodeVar8 - float2( 0.0, 0.0 ) ) ), dot( float2( cos( nodeConst16 ), sin( nodeConst16 ) ), ( nodeVar8 - float2( 1.0, 0.0 ) ) ), nodeVar9.x ), lerp( dot( float2( cos( nodeConst17 ), sin( nodeConst17 ) ), ( nodeVar8 - float2( 0.0, 1.0 ) ) ), dot( float2( cos( nodeConst18 ), sin( nodeConst18 ) ), ( nodeVar8 - float2( 1.0, 1.0 ) ) ), nodeVar9.x ), nodeVar9.y ) * 0.15 ) ) * 1.6 ) + 0.5 ) * 0.7 ) + ( ( ( ( ( ( lerp( lerp( dot( float2( cos( nodeConst19 ), sin( nodeConst19 ) ), ( nodeVar11 - float2( 0.0, 0.0 ) ) ), dot( float2( cos( nodeConst20 ), sin( nodeConst20 ) ), ( nodeVar11 - float2( 1.0, 0.0 ) ) ), nodeVar12.x ), lerp( dot( float2( cos( nodeConst21 ), sin( nodeConst21 ) ), ( nodeVar11 - float2( 0.0, 1.0 ) ) ), dot( float2( cos( nodeConst22 ), sin( nodeConst22 ) ), ( nodeVar11 - float2( 1.0, 1.0 ) ) ), nodeVar12.x ), nodeVar12.y ) * 0.55 ) + ( lerp( lerp( dot( float2( cos( nodeConst23 ), sin( nodeConst23 ) ), ( nodeVar14 - float2( 0.0, 0.0 ) ) ), dot( float2( cos( nodeConst24 ), sin( nodeConst24 ) ), ( nodeVar14 - float2( 1.0, 0.0 ) ) ), nodeVar15.x ), lerp( dot( float2( cos( nodeConst25 ), sin( nodeConst25 ) ), ( nodeVar14 - float2( 0.0, 1.0 ) ) ), dot( float2( cos( nodeConst26 ), sin( nodeConst26 ) ), ( nodeVar14 - float2( 1.0, 1.0 ) ) ), nodeVar15.x ), nodeVar15.y ) * 0.3 ) ) + ( lerp( lerp( dot( float2( cos( nodeConst27 ), sin( nodeConst27 ) ), ( nodeVar17 - float2( 0.0, 0.0 ) ) ), dot( float2( cos( nodeConst28 ), sin( nodeConst28 ) ), ( nodeVar17 - float2( 1.0, 0.0 ) ) ), nodeVar18.x ), lerp( dot( float2( cos( nodeConst29 ), sin( nodeConst29 ) ), ( nodeVar17 - float2( 0.0, 1.0 ) ) ), dot( float2( cos( nodeConst30 ), sin( nodeConst30 ) ), ( nodeVar17 - float2( 1.0, 1.0 ) ) ), nodeVar18.x ), nodeVar18.y ) * 0.15 ) ) * 1.6 ) + 0.5 ) * 0.3 ) ), 0.0, 1.0 ), 0.0, 0.0, 1.0 ) );
}
