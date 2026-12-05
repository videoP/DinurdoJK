// WP05 composed source translation; no native compiler/reflection results yet.
// Origin: sky_weather.generated.weather_reactive.rain
// Original upstream licenses apply (vendor/blue-water-sea-and-sky/LICENSE and shader notices).
// Matrices: transposed Slang representation, row_major ABI; WGSL M*v = mul(v,M).


struct RainVertex {
    float4 position : SV_Position;
    [[vk::location(0)]] float across : TEXCOORD0;
    [[vk::location(1)]] float along : TEXCOORD1;
    [[vk::location(2)]] float half_width : TEXCOORD2;
    [[vk::location(3)]] float pixels : TEXCOORD3;
    [[vk::location(4)]] float alpha : TEXCOORD4;
    [[vk::location(5)]] float3 core : TEXCOORD5;
    [[vk::location(6)]] float3 rim : TEXCOORD6;
    [[vk::location(7)]] float3 glint : TEXCOORD7;
};

float ramp(float e0, float e1, float x) {
    let t = clamp((x - e0) / (e1 - e0), 0.0, 1.0);
    return t * t * (3.0 - 2.0 * t);
}

static const float MARGIN = 0.35;

float4 streak(RainVertex djk_in) {
    let offset = abs(djk_in.across);
    let profile = 1.0 - ramp(djk_in.half_width - MARGIN, djk_in.half_width + MARGIN, offset);
    let ends = ramp(-djk_in.half_width, djk_in.half_width * 0.5, djk_in.along) * (1.0 - ramp(djk_in.pixels - djk_in.half_width * 0.5, djk_in.pixels + djk_in.half_width, djk_in.along));
    let edge_light = min(offset / max(djk_in.half_width, 0.5), 1.0);
    let radiance = lerp(djk_in.core, djk_in.rim, edge_light * edge_light) + djk_in.glint;
    let alpha = djk_in.alpha * profile * ends;
    return float4(radiance * alpha, alpha);
}

float4 rain_fragment(RainVertex djk_in) {
    return streak(djk_in);
}

[shader("fragment")]
float2 weather_reactive(RainVertex djk_in) : SV_Target0 { let color = rain_fragment(djk_in); if (max(max(color.r,color.g),max(color.b,color.a)) < 0.01) { discard; } return float2(2.0,2.0); }
