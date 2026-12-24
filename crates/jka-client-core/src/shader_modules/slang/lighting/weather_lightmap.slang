// Weather light applied to one lightmap page, luxel by luxel, while relighting is off (weather_light_sky.rs).
// DJK_ROW_MAJOR
#include "full_compat.slang"
#include "djk_shared/weather_light.slang"

[[vk::binding(0, 0)]] Texture2D<float4> source : register(t0, space0);
[[vk::binding(1, 0)]] Texture2D<float4> sky_share : register(t1, space0);     // r sky share, gba normal * 0.5 + 0.5
[[vk::binding(2, 0)]] [[vk::image_format("rgba16f")]] RWTexture2D<float4> tinted : register(u2, space0);
[[vk::binding(3, 0)]] ConstantBuffer<WeatherLight> weather_light : register(b3, space0);

[shader("compute")]
[numthreads(8, 8, 1)]
void main(uint3 id : SV_DispatchThreadID) {
    uint width, height;
    tinted.GetDimensions(width, height);
    if (id.x >= width || id.y >= height) { return; }
    let at = int3(int2(id.xy), 0);
    let texel = source.Load(at);
    let page = sky_share.Load(at);
    tinted[id.xy] = float4(weather_light_baked(weather_light, texel.rgb, page.r, page.gba * 2.0 - 1.0), texel.a);
}
