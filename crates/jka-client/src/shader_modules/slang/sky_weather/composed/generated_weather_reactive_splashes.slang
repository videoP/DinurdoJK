// WP05 composed source translation; no native compiler/reflection results yet.
// Origin: sky_weather.generated.weather_reactive.splashes
// Original upstream licenses apply (vendor/blue-water-sea-and-sky/LICENSE and shader notices).
// Matrices: transposed Slang representation, row_major ABI; WGSL M*v = mul(v,M).


struct SplashVertex {
    float4 position : SV_Position;
    [[vk::location(0)]] float2 local : TEXCOORD0;
    [[vk::location(1)]] float part : TEXCOORD1;
    [[vk::location(2)]] float age : TEXCOORD2;
    [[vk::location(3)]] float fade : TEXCOORD3;
    [[vk::location(4)]] float3 water : TEXCOORD4;
    [[vk::location(5)]] float3 spray : TEXCOORD5;
};

static const float RING_OPACITY = 0.5;

static const float CROWN_LIFE = 0.25;

float ramp(float e0, float e1, float x) {
    let t = clamp((x - e0) / (e1 - e0), 0.0, 1.0);
    return t * t * (3.0 - 2.0 * t);
}

static const float CROWN_OPACITY = 0.9;

float4 splash_fragment(SplashVertex djk_in) {
    let ring_off = (length(djk_in.local) - 0.8) / 0.14;
    let ring_shape = exp(-(ring_off * ring_off)) * (1.0 - djk_in.age) * (1.0 - djk_in.age) * RING_OPACITY;
    let crown_age = djk_in.age / CROWN_LIFE;
    let across = 1.0 - djk_in.local.x * djk_in.local.x;
    let crown_shape = across * across * ramp(0.0, 0.15, djk_in.local.y) * sqrt(max(1.0 - djk_in.local.y, 0.0))
        * (1.0 - ramp(0.6, 1.0, crown_age)) * select(crown_age < 1.0, CROWN_OPACITY, 0.0);
    let is_crown = djk_in.part > 0.5;
    let alpha = select(is_crown, crown_shape, ring_shape) * djk_in.fade;
    return float4(select(is_crown, djk_in.spray, djk_in.water) * alpha, alpha);
}

[shader("fragment")]
float2 weather_reactive(SplashVertex djk_in) : SV_Target0 { let color = splash_fragment(djk_in); if (max(max(color.r,color.g),max(color.b,color.a)) < 0.01) { discard; } return float2(2.0,2.0); }
