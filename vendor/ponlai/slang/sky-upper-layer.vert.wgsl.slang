// Ponlai shader translation candidate.
// DJK_ROW_MAJOR
#include "full_compat.slang"

struct renderStruct {
    float4x4 cameraProjectionMatrix;
    float4x4 cameraViewMatrix;
};

struct objectStruct {
    float2 nodeUniform1;
    float nodeUniform2;
    float nodeUniform3;
    float nodeUniform4;
    float4x4 nodeUniform7;
};

struct VaryingsStruct {
    [[vk::location(0)]] float2 nodeVarying4 : TEXCOORD0;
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
VaryingsStruct main([[vk::location(0)]] float2 uv : TEXCOORD0, [[vk::location(1)]] float3 position : TEXCOORD1) {
varyings.nodeVarying4 = uv;
	modelViewMatrix = ( mul(object.nodeUniform7, render.cameraViewMatrix) );
	positionLocal = position;
	v_positionView = mul( float4( positionLocal, 1.0 ), modelViewMatrix ).xyz;
	let VERTEX_nodeConst12 = ( mul(float4( v_positionView, 1.0 ), render.cameraProjectionMatrix) );
	VERTEX_v_modelViewProjection = VERTEX_nodeConst12;

	

	varyings.builtinClipSpace = VERTEX_v_modelViewProjection;

	return varyings;
}
