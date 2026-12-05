// Reference: vendor/blue-water-sea-and-sky/ocean/shaders/stamps.wgsl.
// Same max-blended coverage atlas; RG are coverage, BA track coordinates.
static const float TRACK_RANGE = 1.3;
static const float TRACK_ZERO = 0.1;
struct StampIn {
    uint corner : SV_VertexID;
    [[vk::location(0)]] float4 box_ndc : TEXCOORD0;
    [[vk::location(1)]] float4 axes : TEXCOORD1;
    [[vk::location(2)]] float4 shape : TEXCOORD2;
    [[vk::location(3)]] float4 band : TEXCOORD3;
};
struct StampOut {
    float4 position : SV_Position;
    [[vk::location(0)]] float2 localPos : TEXCOORD0;
    [[vk::location(1)]] float4 axes : TEXCOORD1;
    [[vk::location(2)]] float4 shape : TEXCOORD2;
    [[vk::location(3)]] float4 band : TEXCOORD3;
};
[shader("vertex")]
StampOut vertex(StampIn input) {
    const float2 corners[6] = {float2(-1.0,-1.0),float2(1.0,-1.0),float2(-1.0,1.0),
        float2(-1.0,1.0),float2(1.0,-1.0),float2(1.0,1.0)};
    let c = corners[input.corner];
    StampOut result;
    result.position = float4(input.box_ndc.xy * float2(1.0,-1.0) + c * input.box_ndc.zw,0.0,1.0);
    result.localPos = c * float2(1.0,-1.0);
    result.axes = input.axes;
    result.shape = input.shape;
    result.band = input.band;
    return result;
}
[shader("fragment")]
float4 fragment(StampOut input) : SV_Target0 {
    let grown = float2(dot(input.localPos,input.axes.xy)+input.shape.x,dot(input.localPos,input.axes.zw)+input.shape.y);
    let across = grown.x * max(input.band.z,1.0);
    let along = grown.y * max(input.band.w,1.0);
    let radius = across*across+along*along;
    let r = (sqrt(radius)-0.75)/0.13;
    let ring = exp(-(r*r));
    let slick = input.shape.w > 1.5;
    let rim = input.shape.w - (slick ? 2.0 : 0.0) > 0.5;
    let profile = rim ? ring : (1.0-smoothstep(0.0,1.0,radius));
    let coverage = radius < 1.0 ? profile*input.shape.z : 0.0;
    let off_centre = abs(input.band.x+across*input.band.y);
    let reached = dot(grown,grown)<1.0 && input.band.y>0.0;
    let track = reached ? TRACK_ZERO+(1.0-TRACK_ZERO)*(1.0-min(off_centre/TRACK_RANGE,1.0)) : 0.0;
    return float4(slick ? 0.0 : coverage, slick ? coverage : 0.0, slick ? 0.0 : track, slick ? track : 0.0);
}
