// Ponlai shader translation candidate.
// DJK_ROW_MAJOR
#include "full_compat.slang"

struct renderStruct {
    float4x4 cameraProjectionMatrix;
    float4x4 cameraViewMatrix;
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

struct VaryingsStruct {
    float4 builtinClipSpace : SV_Position;
};

[[vk::binding(0, 0)]] ConstantBuffer<renderStruct> render : register(b0, space0);

[[vk::binding(2, 1)]] ConstantBuffer<objectStruct> object : register(b2, space1);

static VaryingsStruct varyings = (VaryingsStruct)0;

static float4x4 modelViewMatrix = (float4x4)0;

static float3 v_positionView = (float3)0;

static float3 positionLocal = (float3)0;

static float4 VERTEX_v_modelViewProjection = (float4)0;


[shader("vertex")]
VaryingsStruct main([[vk::location(0)]] float3 position : TEXCOORD0) {
modelViewMatrix = ( mul(object.nodeUniform21, render.cameraViewMatrix) );
	positionLocal = position;
	v_positionView = mul( float4( positionLocal, 1.0 ), modelViewMatrix ).xyz;
	let VERTEX_nodeConst8 = ( mul(float4( v_positionView, 1.0 ), render.cameraProjectionMatrix) );
	VERTEX_v_modelViewProjection = VERTEX_nodeConst8;

	

	varyings.builtinClipSpace = VERTEX_v_modelViewProjection;

	return varyings;
}
