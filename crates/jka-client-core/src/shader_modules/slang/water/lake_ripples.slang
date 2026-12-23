// Reference: crates/blue-water-gpu/src/lake_ripples.wgsl.
// Signed normal atlas disturbance; preserve the caller's blend and attachment.
struct RippleOut {
    float4 clip : SV_Position;
    [[vk::location(0)]] float2 localPos : TEXCOORD0;
    [[vk::location(1)]] nointerpolation float3 ring : TEXCOORD1;
};
[shader("vertex")]
RippleOut vertex(uint i : SV_VertexID,
    [[vk::location(0)]] float4 position : TEXCOORD0,
    [[vk::location(1)]] float4 shape : TEXCOORD1) {
    const float2 corners[6] = {float2(-1.,-1.),float2(1.,-1.),float2(-1.,1.),
        float2(-1.,1.),float2(1.,-1.),float2(1.,1.)};
    let p = corners[i];
    let uv = position.xy + p * position.z;
    RippleOut result;
    result.clip = float4(uv * float2(2.,-2.) + float2(-1.,1.),0.,1.);
    result.localPos = p * shape.x;
    result.ring = float3(position.w, shape.y, shape.z);
    return result;
}
[shader("fragment")]
float4 fragment(RippleOut input) : SV_Target0 {
    let distance = length(input.localPos);
    let t = (distance - input.ring.x) / input.ring.y;
    if (abs(t) >= 1.0) { discard; }
    let slope = -4.0 * t * (1.0-t*t) * input.ring.z / input.ring.y;
    let disturbance = -input.localPos / max(distance,1e-4) * slope;
    return float4(disturbance,0.,0.);
}
