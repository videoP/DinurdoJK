// WP05 composed source translation; no native compiler/reflection results yet.
// Origin: sky_weather.clouds.shaders.rain.wgsl.rain_motion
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

float4 motion_response(float response) {
    return float4(0.0, 0.0, response, 0.0);
}
#include "djk_shared/helpers__ramp_4f9a4e1fd0da.slang"

static const float MARGIN = 0.35;
#include "djk_shared/helpers__streak_ea97f7c77728.slang"

[shader("fragment")]
float4 rain_motion(RainVertex djk_in) : SV_Target0 {
    return motion_response(min(streak(djk_in).a * 50.0, 1.0));
}
