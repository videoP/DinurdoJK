// Ponlai shader translation candidate.
// DJK_ROW_MAJOR
#include "full_compat.slang"

struct OutputStruct {
    [[vk::location(0)]] float4 color : TEXCOORD0;
};

struct objectStruct {
    float2 nodeUniform1;
    float nodeUniform2;
    float nodeUniform3;
    float nodeUniform4;
    float4x4 nodeUniform7;
};

static OutputStruct output = (OutputStruct)0;

[[vk::binding(0, 1)]] SamplerState nodeUniform0_sampler : register(s0, space1);

[[vk::binding(1, 1)]] Texture2D<float4> nodeUniform0 : register(t1, space1);

[[vk::binding(2, 1)]] ConstantBuffer<objectStruct> object : register(b2, space1);

static float4 nodeVar0 = (float4)0;

static float2 nodeVar1 = (float2)0;

static float4 nodeVar2 = (float4)0;

static float4 nodeVar3 = (float4)0;

static float4 nodeVar4 = (float4)0;

static float4 nodeVar5 = (float4)0;

static float4 nodeVar6 = (float4)0;

static float2 nodeVar7 = (float2)0;

static float4 nodeVar8 = (float4)0;

static float4 nodeVar9 = (float4)0;

static float4 nodeVar10 = (float4)0;

static float4 nodeVar11 = (float4)0;

static float4 nodeVar12 = (float4)0;

static float2 nodeVar13 = (float2)0;

static float4 nodeVar14 = (float4)0;

static float4 nodeVar15 = (float4)0;

static float4 nodeVar16 = (float4)0;

static float4 nodeVar17 = (float4)0;

static float4 nodeVar18 = (float4)0;

static float2 nodeVar19 = (float2)0;

static float4 nodeVar20 = (float4)0;

static float4 nodeVar21 = (float4)0;

static float4 nodeVar22 = (float4)0;

static float4 nodeVar23 = (float4)0;

static float4 nodeVar24 = (float4)0;

float3 equirectToDir(float2 q);

float2 cloudDirectionToDome(float3 d);


float3 equirectToDir(float2 q) {
float nodeVar0 = (float)0;
	float nodeVar1 = (float)0;

	nodeVar0 = ( ( q.x - 0.5 ) * 6.283185307179586 );
	nodeVar1 = ( ( q.y - 0.5 ) * 3.141592653589793 );

	return float3( ( cos( nodeVar1 ) * cos( nodeVar0 ) ), sin( nodeVar1 ), ( cos( nodeVar1 ) * sin( nodeVar0 ) ) );
}


float2 cloudDirectionToDome(float3 d) {
return float2( ( ( atan2( d.z, d.x ) * 0.15915494309189535 ) + 0.5 ), sqrt( max( ( asin( clamp( d.y, 0.0, 1.0 ) ) * 0.6366197723675814 ), 0.0 ) ) );
}


[shader("fragment")]
OutputStruct main([[vk::location(0)]] float2 nodeVarying4 : TEXCOORD0) {
nodeVar0 = float4( 0.0, 0.0, 0.0, 0.0 );
	let nodeConst0 = ( nodeVarying4 + ( float2( 0.001953125, 0.0078125 ) * float2( -0.3, -0.3 ) ) );
	let nodeConst1 = equirectToDir( float2( nodeConst0.x, ( ( clamp( nodeConst0.y, 0.0, 1.0 ) * 0.5 ) + 0.5 ) ) );
	nodeVar1 = cloudDirectionToDome( nodeConst1 );
	nodeVar2 = textureSampleLevel( nodeUniform0, nodeUniform0_sampler, ( nodeVar1 + ( object.nodeUniform1 * float2( -1.0, -1.0 ) ) ), 0.0 );
	nodeVar3 = textureSampleLevel( nodeUniform0, nodeUniform0_sampler, ( nodeVar1 + ( object.nodeUniform1 * float2( 1.0, -1.0 ) ) ), 0.0 );
	nodeVar4 = textureSampleLevel( nodeUniform0, nodeUniform0_sampler, ( nodeVar1 + ( object.nodeUniform1 * float2( -1.0, 1.0 ) ) ), 0.0 );
	nodeVar5 = textureSampleLevel( nodeUniform0, nodeUniform0_sampler, ( nodeVar1 + ( object.nodeUniform1 * float2( 1.0, 1.0 ) ) ), 0.0 );
	nodeVar6 = ( ( ( ( nodeVar2 + nodeVar3 ) + nodeVar4 ) + nodeVar5 ) * float4( 0.25 ) );
	let nodeConst2 = smoothstep( -0.04, 0.0, nodeConst1.y );
	nodeVar0 = ( nodeVar0 + float4( ( ( ( nodeVar6.xyz * float3( object.nodeUniform2 ) ) * float3( object.nodeUniform3 ) ) * float3( nodeConst2 ) ), lerp( 1.0, nodeVar6.w, nodeConst2 ) ) );
	let nodeConst3 = ( nodeVarying4 + ( float2( 0.001953125, 0.0078125 ) * float2( 0.3, -0.3 ) ) );
	let nodeConst4 = equirectToDir( float2( nodeConst3.x, ( ( clamp( nodeConst3.y, 0.0, 1.0 ) * 0.5 ) + 0.5 ) ) );
	nodeVar7 = cloudDirectionToDome( nodeConst4 );
	nodeVar8 = textureSampleLevel( nodeUniform0, nodeUniform0_sampler, ( nodeVar7 + ( object.nodeUniform1 * float2( -1.0, -1.0 ) ) ), 0.0 );
	nodeVar9 = textureSampleLevel( nodeUniform0, nodeUniform0_sampler, ( nodeVar7 + ( object.nodeUniform1 * float2( 1.0, -1.0 ) ) ), 0.0 );
	nodeVar10 = textureSampleLevel( nodeUniform0, nodeUniform0_sampler, ( nodeVar7 + ( object.nodeUniform1 * float2( -1.0, 1.0 ) ) ), 0.0 );
	nodeVar11 = textureSampleLevel( nodeUniform0, nodeUniform0_sampler, ( nodeVar7 + ( object.nodeUniform1 * float2( 1.0, 1.0 ) ) ), 0.0 );
	nodeVar12 = ( ( ( ( nodeVar8 + nodeVar9 ) + nodeVar10 ) + nodeVar11 ) * float4( 0.25 ) );
	let nodeConst5 = smoothstep( -0.04, 0.0, nodeConst4.y );
	nodeVar0 = ( nodeVar0 + float4( ( ( ( nodeVar12.xyz * float3( object.nodeUniform2 ) ) * float3( object.nodeUniform3 ) ) * float3( nodeConst5 ) ), lerp( 1.0, nodeVar12.w, nodeConst5 ) ) );
	let nodeConst6 = ( nodeVarying4 + ( float2( 0.001953125, 0.0078125 ) * float2( -0.3, 0.3 ) ) );
	let nodeConst7 = equirectToDir( float2( nodeConst6.x, ( ( clamp( nodeConst6.y, 0.0, 1.0 ) * 0.5 ) + 0.5 ) ) );
	nodeVar13 = cloudDirectionToDome( nodeConst7 );
	nodeVar14 = textureSampleLevel( nodeUniform0, nodeUniform0_sampler, ( nodeVar13 + ( object.nodeUniform1 * float2( -1.0, -1.0 ) ) ), 0.0 );
	nodeVar15 = textureSampleLevel( nodeUniform0, nodeUniform0_sampler, ( nodeVar13 + ( object.nodeUniform1 * float2( 1.0, -1.0 ) ) ), 0.0 );
	nodeVar16 = textureSampleLevel( nodeUniform0, nodeUniform0_sampler, ( nodeVar13 + ( object.nodeUniform1 * float2( -1.0, 1.0 ) ) ), 0.0 );
	nodeVar17 = textureSampleLevel( nodeUniform0, nodeUniform0_sampler, ( nodeVar13 + ( object.nodeUniform1 * float2( 1.0, 1.0 ) ) ), 0.0 );
	nodeVar18 = ( ( ( ( nodeVar14 + nodeVar15 ) + nodeVar16 ) + nodeVar17 ) * float4( 0.25 ) );
	let nodeConst8 = smoothstep( -0.04, 0.0, nodeConst7.y );
	nodeVar0 = ( nodeVar0 + float4( ( ( ( nodeVar18.xyz * float3( object.nodeUniform2 ) ) * float3( object.nodeUniform3 ) ) * float3( nodeConst8 ) ), lerp( 1.0, nodeVar18.w, nodeConst8 ) ) );
	let nodeConst9 = ( nodeVarying4 + ( float2( 0.001953125, 0.0078125 ) * float2( 0.3, 0.3 ) ) );
	let nodeConst10 = equirectToDir( float2( nodeConst9.x, ( ( clamp( nodeConst9.y, 0.0, 1.0 ) * 0.5 ) + 0.5 ) ) );
	nodeVar19 = cloudDirectionToDome( nodeConst10 );
	nodeVar20 = textureSampleLevel( nodeUniform0, nodeUniform0_sampler, ( nodeVar19 + ( object.nodeUniform1 * float2( -1.0, -1.0 ) ) ), 0.0 );
	nodeVar21 = textureSampleLevel( nodeUniform0, nodeUniform0_sampler, ( nodeVar19 + ( object.nodeUniform1 * float2( 1.0, -1.0 ) ) ), 0.0 );
	nodeVar22 = textureSampleLevel( nodeUniform0, nodeUniform0_sampler, ( nodeVar19 + ( object.nodeUniform1 * float2( -1.0, 1.0 ) ) ), 0.0 );
	nodeVar23 = textureSampleLevel( nodeUniform0, nodeUniform0_sampler, ( nodeVar19 + ( object.nodeUniform1 * float2( 1.0, 1.0 ) ) ), 0.0 );
	nodeVar24 = ( ( ( ( nodeVar20 + nodeVar21 ) + nodeVar22 ) + nodeVar23 ) * float4( 0.25 ) );
	let nodeConst11 = smoothstep( -0.04, 0.0, nodeConst10.y );
	nodeVar0 = ( nodeVar0 + float4( ( ( ( nodeVar24.xyz * float3( object.nodeUniform2 ) ) * float3( object.nodeUniform3 ) ) * float3( nodeConst11 ) ), lerp( 1.0, nodeVar24.w, nodeConst11 ) ) );

	

	output.color = float4( min( ( ( nodeVar0.xyz * float3( 0.25 ) ) * float3( object.nodeUniform4 ) ), float3( 32768.0, 32768.0, 32768.0 ) ), ( nodeVar0.w * 0.25 ) );

	return output;
}
