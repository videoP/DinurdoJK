// preview. Ported from WGSL; edit this file.
// DJK_ROW_MAJOR
#include "full_compat.slang"

struct Params {
    uint2 size;
    uint encode_srgb;
    uint _pad;
};

struct VertexOut {
    float4 position : SV_Position;
    [[vk::location(0)]] float2 uv : TEXCOORD0;
};

VertexOut djk_make_VertexOut(float4 v_position, float2 v_uv) { VertexOut r = (VertexOut)0; r.position = v_position; r.uv = v_uv; return r; }

[[vk::binding(0, 0)]] ConstantBuffer<Params> params : register(b0, space0);

[[vk::binding(1, 0)]] StructuredBuffer<float4> irradiance : register(t1, space0);

uint djk_length_irradiance() { uint n, stride; irradiance.GetDimensions(n,stride); return n; }


[shader("vertex")]
VertexOut vs(uint i : SV_VulkanVertexID) {
float2 corners[3] = {float2(-1.,-1.),float2(3.,-1.),float2(-1.,3.)};
    let p=corners[i];
    return djk_make_VertexOut(float4(p,0.,1.),p*float2(0.5,-0.5)+0.5);
}


[shader("fragment")]
float4 fs(VertexOut input) : SV_Target0 {
let p=min(uint2(clamp(input.uv,float2(0.),float2(1.))*float2(params.size)),params.size-1u);
    let e=irradiance[p.x+p.y*params.size.x];
    if ((e.a<=0.0)) { return float4(0.,0.,0.,1.); }
    let x=max(e.rgb,float3(0.));
    
    var color=x/(1.0+x);
    if ((params.encode_srgb!=0u)) {
        color=djk_select(12.92*color,1.055*pow(color,float3(1.0/2.4))-0.055,color>float3(0.0031308));
    }
    return float4(color,1.);
}
