// Ponlai shader translation candidate.
// DJK_ROW_MAJOR
#include "full_compat.slang"

struct OutputStruct {
    [[vk::location(0)]] float4 color : TEXCOORD0;
};

struct objectStruct {
    float3x3 nodeUniform1;
    float4x4 nodeUniform4;
};

static OutputStruct output = (OutputStruct)0;

[[vk::binding(1, 1)]] Texture2D<float4> nodeUniform0 : register(t1, space1);

[[vk::binding(2, 1)]] ConstantBuffer<objectStruct> object : register(b2, space1);

static float3 nodeVar0 = (float3)0;

static float nodeVar1 = (float)0;

static float nodeVar2 = (float)0;

static float4 nodeVar3 = (float4)0;

static float4 nodeVar4 = (float4)0;

static float nodeVar5 = (float)0;

static float nodeVar6 = (float)0;

static float nodeVar7 = (float)0;


[shader("fragment")]
OutputStruct main() {
nodeVar0 = float3( 0.0, 0.0, 0.0 );
	nodeVar1 = 0.0;
	nodeVar2 = 0.0;

	for ( int i = 0; i < 2048; i ++ ) {

		nodeVar3 = textureLoad( nodeUniform0, int2( ( mul(float3( float2( int2( ( i % 64 ), ( i / 64 ) ) ), 1.0 ), object.nodeUniform1) ).xy ), uint( 0u ) );
		nodeVar4 = nodeVar3;
		nodeVar5 = max( nodeVar4.w, 0.0 );
		nodeVar6 = sqrt( max( ( 1.0 - ( nodeVar5 * nodeVar5 ) ), 0.0 ) );
		nodeVar0 = ( nodeVar0 + ( nodeVar4.xyz * float3( ( ( nodeVar5 * nodeVar6 ) * 0.0030679615757712823 ) ) ) );

		if (( ( nodeVar4.w > 0.0 ) )) {

			nodeVar7 = nodeVar6;

		} else {

			nodeVar7 = 0.0;

		}

		nodeVar1 = ( nodeVar1 + ( log2( max( dot( nodeVar4.xyz, float3( 0.2126, 0.7152, 0.0722 ) ), 9.094947017729282e-13 ) ) * nodeVar7 ) );
		nodeVar2 = ( nodeVar2 + nodeVar7 );

	}


	

	output.color = float4( nodeVar0, ( nodeVar1 / max( nodeVar2, 0.000001 ) ) );

	return output;
}
