// WP04 translated source fragment: crates/blue-water-gpu/src/lake_ripples.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.
struct Out {
    float4 clip : SV_Position;
    [[vk::location(0)]] float2 local : TEXCOORD0;
    [[vk::location(1)]] nointerpolation float3 ring : TEXCOORD1;
};[shader("vertex")]
Out vertex(uint i : SV_VertexID, [[vk::location(0)]] float4 position : TEXCOORD0, [[vk::location(1)]] float4 shape : TEXCOORD1) {
    let corners = wp_array_0b58d1317d(vec2(-1.,-1.),vec2(1.,-1.),vec2(-1.,1.),vec2(-1.,1.),vec2(1.,-1.),vec2(1.,1.));
    let p = corners[i];
    let uv = position.xy + p * position.z;
    var wp_out: Out = (Out)0;
    wp_out.clip = float4(uv * float2(2.,-2.) + float2(-1.,1.),0.,1.);
    wp_out.local = p * shape.x;
    wp_out.ring = float3(position.w, shape.y, shape.z);
    return wp_out;
}
[shader("fragment")]
[[vk::location(0)]] float4 fragment(Out wp_input) : SV_Target0 {
    let distance = length(wp_input.local);
    let t = (distance - wp_input.ring.x) / wp_input.ring.y;
    if (abs(t) >= 1.0) { discard; }
    
    let slope = -4.0 * t * (1.0-t*t) * wp_input.ring.z / wp_input.ring.y;
    let disturbance = -wp_input.local / max(distance,1e-4) * slope;
    return float4(disturbance,0.,0.);
}

func wp_array_0b58d1317d(a0: float2, a1: float2, a2: float2, a3: float2, a4: float2, a5: float2) -> float2[6] { var a: float2[6] = {a0, a1, a2, a3, a4, a5}; return a; }
