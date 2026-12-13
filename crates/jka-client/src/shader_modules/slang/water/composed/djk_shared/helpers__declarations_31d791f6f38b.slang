[[vk::binding(1, 2)]] Texture2DArray<float4> wp_naval_ocean_waves_field_derivatives : register(t1, space2);
[[vk::binding(2, 2)]] Texture2DArray<float4> wp_naval_ocean_waves_field_extras : register(t2, space2);
[[vk::binding(3, 2)]] SamplerState wp_naval_ocean_waves_field_sampler : register(s3, space2);
[[vk::binding(4, 2)]] ConstantBuffer<wp_naval_ocean_waves_WaveUniforms> wp_naval_ocean_waves_waves : register(b4, space2);
[[vk::binding(5, 2)]] ConstantBuffer<wp_naval_ocean_waves_HullSea> wp_naval_ocean_waves_hull_sea : register(b5, space2);


[[vk::binding(6, 2)]] Texture2D<float4> wp_naval_ocean_waves_shore_heights : register(t6, space2);
[[vk::binding(7, 2)]] Texture2D<float4> wp_naval_ocean_waves_shore_exposure : register(t7, space2);
[[vk::binding(8, 2)]] SamplerState wp_naval_ocean_waves_shore_sampler : register(s8, space2);
