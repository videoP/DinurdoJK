// WP05 composed source translation; no native compiler/reflection results yet.
// Origin: sky_weather.generated.weather_reactive.bolt
// Original upstream licenses apply (vendor/blue-water-sea-and-sky/LICENSE and shader notices).
// Matrices: transposed Slang representation, row_major ABI; WGSL M*v = mul(v,M).


struct BoltVertex {
    float4 position : SV_Position;
    [[vk::location(0)]] float across : TEXCOORD0;
    [[vk::location(1)]] float along : TEXCOORD1;
    [[vk::location(2)]] float pixels : TEXCOORD2;
    [[vk::location(3)]] float sigma : TEXCOORD3;
    [[vk::location(4)]] float halo_sigma : TEXCOORD4;
    [[vk::location(5)]] float core : TEXCOORD5;
    [[vk::location(6)]] float halo : TEXCOORD6;
};

static const float3 BOLT_COLOR = float3(0.78, 0.85, 1.0);

float4 bolt_fragment(BoltVertex djk_in) {

    let beyond = max(max(-djk_in.along, djk_in.along - djk_in.pixels), 0.0);
    let distance2 = djk_in.across * djk_in.across + beyond * beyond;
    let cap = select(beyond > 0.0, 0.5, 1.0);
    let radiance = djk_in.core * exp(-distance2 / (djk_in.sigma * djk_in.sigma)) + djk_in.halo * exp(-distance2 / (djk_in.halo_sigma * djk_in.halo_sigma));
    return float4(BOLT_COLOR * (radiance * cap), 0.0);
}

[shader("fragment")]
float2 weather_reactive(BoltVertex djk_in) : SV_Target0 { let color = bolt_fragment(djk_in); if (max(max(color.r,color.g),max(color.b,color.a)) < 0.01) { discard; } return float2(2.0,2.0); }
