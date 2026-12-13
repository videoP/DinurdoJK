// Ponlai shader translation candidate.
// DJK_ROW_MAJOR
#include "full_compat.slang"

struct OutputStruct {
    [[vk::location(0)]] float4 color : TEXCOORD0;
};

struct objectStruct {
    float nodeUniform1;
    float nodeUniform2;
    float3 nodeUniform5;
    float3 nodeUniform6;
    float nodeUniform7;
    float nodeUniform8;
    float nodeUniform9;
    float nodeUniform10;
    float nodeUniform11;
    float3 nodeUniform12;
    float nodeUniform13;
    float nodeUniform14;
    float nodeUniform15;
    float3 nodeUniform16;
    float nodeUniform17;
    float nodeUniform18;
    float4x4 nodeUniform21;
};

static OutputStruct output = (OutputStruct)0;

[[vk::binding(0, 1)]] SamplerState nodeUniform0_sampler : register(s0, space1);

[[vk::binding(1, 1)]] Texture2D<float4> nodeUniform0 : register(t1, space1);

[[vk::binding(3, 1)]] SamplerState nodeUniform3_sampler : register(s3, space1);

[[vk::binding(4, 1)]] Texture2D<float4> nodeUniform3 : register(t4, space1);

[[vk::binding(5, 1)]] SamplerState nodeUniform4_sampler : register(s5, space1);

[[vk::binding(6, 1)]] Texture2D<float4> nodeUniform4 : register(t6, space1);

[[vk::binding(2, 1)]] ConstantBuffer<objectStruct> object : register(b2, space1);

static float3 nodeVar0 = (float3)0;

static float nodeVar1 = (float)0;

static float nodeVar2 = (float)0;

static float3 nodeVar3 = (float3)0;

static float2 nodeVar4 = (float2)0;

static float4 nodeVar5 = (float4)0;

static float4 nodeVar6 = (float4)0;

static float4 nodeVar7 = (float4)0;

static float3 nodeVar8 = (float3)0;

static float3 nodeVar9 = (float3)0;

static float nodeVar10 = (float)0;

static float nodeVar11 = (float)0;

static float4 nodeVar12 = (float4)0;

static float4 nodeVar13 = (float4)0;

static float4 nodeVar14 = (float4)0;

static float2 nodeVar15 = (float2)0;

static float2 nodeVar16 = (float2)0;

static float2 nodeVar17 = (float2)0;

static float nodeVar18 = (float)0;

static float3 nodeVar19 = (float3)0;

static float3 nodeVar20 = (float3)0;

static float nodeVar21 = (float)0;

static float nodeVar22 = (float)0;

static float4 nodeVar23 = (float4)0;

static float4 nodeVar24 = (float4)0;

static float4 nodeVar25 = (float4)0;

static float2 nodeVar26 = (float2)0;

static float2 nodeVar27 = (float2)0;

static float2 nodeVar28 = (float2)0;

static float nodeVar29 = (float)0;

float2 dirToEquirect(float3 d);

float3 atmoMuTexel(float mu, float r, float n);

float3 atmoBsplineTaps(float c);

float atmoSkyRayleighPhase(float nu, float k);

float atmoPolariser(float nu, float p);

float atmoCornetteShanks(float nu, float g);

float atmoSkyShadow(float3 dir, float3 light, float depth, float softness);


float2 dirToEquirect(float3 d) {
return float2( ( ( atan2( d.z, d.x ) * 0.15915494309189535 ) + 0.5 ), ( ( asin( clamp( d.y, -1.0, 1.0 ) ) / 3.141592653589793 ) + 0.5 ) );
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


float atmoSkyRayleighPhase(float nu, float k) {
return ( ( ( ( nu * nu ) + 1.0 ) * 0.029841551829730376 ) + ( ( ( k * nu ) + 1.0 ) * 0.039788735772973836 ) );
}


float atmoPolariser(float nu, float p) {
float nodeVar0 = (float)0;

	nodeVar0 = ( nu * nu );

	return ( 1.0 - ( ( p * ( 1.0 - nodeVar0 ) ) / ( nodeVar0 + 1.0 ) ) );
}


float atmoCornetteShanks(float nu, float g) {
float nodeVar0 = (float)0;

	nodeVar0 = ( g * g );

	return ( ( ( ( 1.0 - nodeVar0 ) * ( ( nu * nu ) + 1.0 ) ) * 0.1193662073189215 ) / ( ( nodeVar0 + 2.0 ) * pow( max( ( ( nodeVar0 + 1.0 ) - ( ( g * nu ) * 2.0 ) ), 0.0001 ), 1.5 ) ) );
}


float atmoSkyShadow(float3 dir, float3 light, float depth, float softness) {
float3 nodeVar0 = (float3)0;

	nodeVar0 = ( float3( 0.0, 1.0, 0.0 ) - ( light * float3( light.y ) ) );

	return ( 1.0 - ( ( depth * max( ( - dot( dir, light ) ), 0.0 ) ) * exp( ( - ( max( dot( dir, ( nodeVar0 / float3( max( length( nodeVar0 ), 0.000001 ) ) ) ), 0.0 ) / softness ) ) ) ) );
}


[shader("fragment")]
OutputStruct main() {
nodeVar0 = float3( 0.0, 0.0, 0.0 );

	for ( int i = 0; i < 512; i ++ ) {

		nodeVar1 = ( ( float( ( i % 32 ) ) + 0.5 ) * 0.19634954084936207 );
		nodeVar2 = ( ( float( ( i / 32 ) ) + 0.5 ) * 0.09817477042468103 );
		nodeVar3 = float3( ( cos( nodeVar2 ) * cos( nodeVar1 ) ), sin( nodeVar2 ), ( cos( nodeVar2 ) * sin( nodeVar1 ) ) );
		nodeVar4 = dirToEquirect( nodeVar3 );
		nodeVar5 = textureSampleLevel( nodeUniform0, nodeUniform0_sampler, float2( nodeVar4.x, ( ( nodeVar4.y - 0.5 ) * 2.0 ) ), 0.0 );
		nodeVar6 = nodeVar5;
		nodeVar7 = float4( ( nodeVar6.xyz * float3( object.nodeUniform1 ) ), nodeVar6.w );
		nodeVar8 = atmoMuTexel( nodeVar3.y, object.nodeUniform2, 512.0 );
		nodeVar9 = atmoBsplineTaps( nodeVar8.x );
		nodeVar10 = ( clamp( nodeVar9.x, nodeVar8.y, nodeVar8.z ) / 512.0 );
		nodeVar11 = ( clamp( nodeVar9.y, nodeVar8.y, nodeVar8.z ) / 512.0 );
		let nodeConst0 = float2( nodeVar11, 0.25 );
		nodeVar12 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst0, 0.0 );
		let nodeConst1 = float2( nodeVar10, 0.25 );
		nodeVar13 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst1, 0.0 );
		nodeVar14 = lerp( nodeVar12, nodeVar13, nodeVar9.z );
		let nodeConst2 = float2( nodeVar11, 0.25 );
		nodeVar15 = textureSampleLevel( nodeUniform4, nodeUniform4_sampler, nodeConst2, 0.0 ).xy;
		let nodeConst3 = float2( nodeVar10, 0.25 );
		nodeVar16 = textureSampleLevel( nodeUniform4, nodeUniform4_sampler, nodeConst3, 0.0 ).xy;
		nodeVar17 = lerp( nodeVar15, nodeVar16, nodeVar9.z );
		nodeVar18 = dot( nodeVar3, object.nodeUniform5 );
		nodeVar19 = atmoMuTexel( nodeVar3.y, object.nodeUniform2, 512.0 );
		nodeVar20 = atmoBsplineTaps( nodeVar19.x );
		nodeVar21 = ( clamp( nodeVar20.x, nodeVar19.y, nodeVar19.z ) / 512.0 );
		nodeVar22 = ( clamp( nodeVar20.y, nodeVar19.y, nodeVar19.z ) / 512.0 );
		let nodeConst4 = float2( nodeVar22, 0.75 );
		nodeVar23 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst4, 0.0 );
		let nodeConst5 = float2( nodeVar21, 0.75 );
		nodeVar24 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst5, 0.0 );
		nodeVar25 = lerp( nodeVar23, nodeVar24, nodeVar20.z );
		let nodeConst6 = float2( nodeVar22, 0.75 );
		nodeVar26 = textureSampleLevel( nodeUniform4, nodeUniform4_sampler, nodeConst6, 0.0 ).xy;
		let nodeConst7 = float2( nodeVar21, 0.75 );
		nodeVar27 = textureSampleLevel( nodeUniform4, nodeUniform4_sampler, nodeConst7, 0.0 ).xy;
		nodeVar28 = lerp( nodeVar26, nodeVar27, nodeVar20.z );
		nodeVar29 = dot( nodeVar3, object.nodeUniform6 );
		nodeVar0 = ( nodeVar0 + ( ( ( ( ( ( ( ( ( ( nodeVar14.xyz * float3( ( atmoSkyRayleighPhase( nodeVar18, object.nodeUniform7 ) * atmoPolariser( nodeVar18, object.nodeUniform8 ) ) ) ) + ( float3( nodeVar14.w, nodeVar17.x, nodeVar17.y ) * float3( atmoCornetteShanks( nodeVar18, object.nodeUniform9 ) ) ) ) * float3( atmoSkyShadow( nodeVar3, object.nodeUniform5, object.nodeUniform10, ( object.nodeUniform11 * 0.017453292519943295 ) ) ) ) * object.nodeUniform12 ) * float3( object.nodeUniform13 ) ) + ( ( ( ( ( ( nodeVar25.xyz * float3( object.nodeUniform14 ) ) * float3( ( atmoSkyRayleighPhase( nodeVar29, object.nodeUniform7 ) * atmoPolariser( nodeVar29, object.nodeUniform8 ) ) ) ) + ( ( float3( nodeVar25.w, nodeVar28.x, nodeVar28.y ) * float3( object.nodeUniform15 ) ) * float3( atmoCornetteShanks( nodeVar29, object.nodeUniform9 ) ) ) ) * float3( atmoSkyShadow( nodeVar3, object.nodeUniform6, object.nodeUniform10, ( object.nodeUniform11 * 0.017453292519943295 ) ) ) ) * object.nodeUniform16 ) * float3( object.nodeUniform17 ) ) ) * float3( nodeVar7.w ) ) + nodeVar7.xyz ) * float3( ( sin( nodeVar2 ) * cos( nodeVar2 ) ) ) ) * float3( 0.006135923151542565 ) ) );

	}


	

	output.color = float4( ( nodeVar0 * float3( object.nodeUniform18 ) ), 1.0 );

	return output;
}
