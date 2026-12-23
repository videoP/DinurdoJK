// WP04 translated source fragment: vendor/blue-water-sea-and-sky/ocean/shaders/stamps.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.








static const float TRACK_RANGE = 1.3;
static const float TRACK_ZERO = 0.1;

struct StampIn {
    uint corner : SV_VertexID;
    [[vk::location(0)]] float4 box_ndc : TEXCOORD0;
    [[vk::location(1)]] float4 axes : TEXCOORD1;
    [[vk::location(2)]] float4 shape : TEXCOORD2;
    [[vk::location(3)]] float4 band : TEXCOORD3;
};struct StampOut {
    float4 position : SV_Position;
    [[vk::location(0)]] float2 local : TEXCOORD0;
    [[vk::location(1)]] float4 axes : TEXCOORD1;
    [[vk::location(2)]] float4 shape : TEXCOORD2;
    [[vk::location(3)]] float4 band : TEXCOORD3;
};[shader("vertex")]
StampOut vertex(StampIn wp_input) {
    
    var corners = wp_array_0b58d1317d(
        float2(-1.0, -1.0), float2(1.0, -1.0), float2(-1.0, 1.0),
        float2(-1.0, 1.0), float2(1.0, -1.0), float2(1.0, 1.0),
    );
    let c = corners[wp_input.corner];
    var wp_output: StampOut = (StampOut)0;
    
    wp_output.position = float4(wp_input.box_ndc.xy * float2(1.0, -1.0) + c * wp_input.box_ndc.zw, 0.0, 1.0);
    
    wp_output.local = c * float2(1.0, -1.0);
    wp_output.axes = wp_input.axes;
    wp_output.shape = wp_input.shape;
    wp_output.band = wp_input.band;
    return wp_output;
}

[shader("fragment")]
[[vk::location(0)]] float4 fragment(StampOut wp_input) : SV_Target0 {
    
    let grown = float2(dot(wp_input.local, wp_input.axes.xy) + wp_input.shape.x, dot(wp_input.local, wp_input.axes.zw) + wp_input.shape.y);
    let across = grown.x * max(wp_input.band.z, 1.0);
    let along = grown.y * max(wp_input.band.w, 1.0);
    let radius = across * across + along * along;
    let r = (sqrt(radius) - 0.75) / 0.13;
    let ring = exp(-(r * r));
    
    let slick = wp_input.shape.w > 1.5;
    let rim = wp_input.shape.w - select(slick, 2.0, 0.0) > 0.5;
    let profile = select(rim, ring, 1.0 - smoothstep(0.0, 1.0, radius));
    let coverage = select(radius < 1.0, profile * wp_input.shape.z, 0.0);
    
    
    let off_centre = abs(wp_input.band.x + across * wp_input.band.y);
    let reached = dot(grown, grown) < 1.0 && wp_input.band.y > 0.0;
    let track = select(reached, TRACK_ZERO + (1.0 - TRACK_ZERO) * (1.0 - min(off_centre / TRACK_RANGE, 1.0)), 0.0);
    return float4(select(slick, 0.0, coverage), select(slick, coverage, 0.0), select(slick, 0.0, track), select(slick, track, 0.0));
}

func wp_array_0b58d1317d(a0: float2, a1: float2, a2: float2, a3: float2, a4: float2, a5: float2) -> float2[6] { var a: float2[6] = {a0, a1, a2, a3, a4, a5}; return a; }
