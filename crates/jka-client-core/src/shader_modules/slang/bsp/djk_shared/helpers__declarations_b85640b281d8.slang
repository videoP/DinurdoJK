
[[vk::binding(34, 1)]] Texture2DArray<float4> baked_local_texture : register(t34, space1);

[[vk::binding(35, 1)]] Texture2D<float4> static_sun_aux : register(t35, space1);
[[vk::binding(38, 1)]] Texture2D<float4> static_sun_detail : register(t38, space1);
// Weather light: share of the baked light that comes from the sky (weather_light_sky.rs), 1x1 = none.
[[vk::binding(39, 1)]] Texture2D<float4> weather_light_sky_share : register(t39, space1);
