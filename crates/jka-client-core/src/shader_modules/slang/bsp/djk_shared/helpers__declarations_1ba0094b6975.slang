
[[vk::binding(0, 3)]] Texture2DArray<float> shadow_texture : register(t0, space3);

[[vk::binding(1, 3)]] SamplerComparisonState shadow_sampler : register(s1, space3);

[[vk::binding(2, 3)]] ConstantBuffer<ShadowSettings> shadow_settings : register(b2, space3);

[[vk::binding(3, 3)]] ConstantBuffer<LegacyFogControl> legacy_fog : register(b3, space3);

[[vk::binding(4, 3)]] Texture2D<float4> weather_occlusion_height : register(t4, space3);
// Weather snow melt mask, map-wide (weather/melt.rs).
[[vk::binding(37, 3)]] Texture2D<float4> snow_melt_mask : register(t37, space3);

[[vk::binding(5, 3)]] ConstantBuffer<WeatherSurfaceSettings> weather_surface : register(b5, space3);

[[vk::binding(7, 3)]] Texture2DArray<float> sky_admission_texture : register(t7, space3);

[[vk::binding(0, 4)]] Texture2DArray<float4> planar_reflection_texture : register(t0, space4);

[[vk::binding(1, 4)]] SamplerState planar_reflection_sampler : register(s1, space4);

[[vk::binding(2, 4)]] ConstantBuffer<PlanarReflectionSettings> planar_reflection : register(b2, space4);
