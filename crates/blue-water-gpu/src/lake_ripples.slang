// Lake expanding ripple normals
// DJK_ROW_MAJOR
#include "full_compat.slang"

struct Out {
    float4 clip : SV_Position;
    [[vk::location(0)]] float2 local : TEXCOORD0;
    [[vk::location(1)]] nointerpolation float3 ring : TEXCOORD1;
};


[shader("vertex")]
Out vertex(uint i : SV_VulkanVertexID, [[vk::location(0)]] float4 position : TEXCOORD0, [[vk::location(1)]] float4 shape : TEXCOORD1) {
float2 corners[6] = {float2(-1.,-1.), float2(1.,-1.), float2(-1.,1.), float2(-1.,1.), float2(1.,-1.), float2(1.,1.)};
    let p = corners[i];
    let uv = position.xy + p * position.z;
    Out djk_out = (Out)0;
    djk_out.clip = float4(uv * float2(2.,-2.) + float2(-1.,1.),0.,1.);
    djk_out.local = p * shape.x;
    djk_out.ring = float3(position.w, shape.y, shape.z);
    return djk_out;
}


[shader("fragment")]
float4 fragment(Out input) : SV_Target0 {
let distance = length(input.local);
    let t = (distance - input.ring.x) / input.ring.y;
    if (abs(t) >= 1.0) { discard; }
    
    let slope = -4.0 * t * (1.0-t*t) * input.ring.z / input.ring.y;
    let disturbance = -input.local / max(distance,1e-4) * slope;
    return float4(disturbance,0.,0.);
}
