












struct wp_naval_ocean_waves_WaveUniforms {
    float4 tile;
    float4 texels;
    float4 longest;
    float4 slopes;
    float4 slope_lengths;
    float4 gates;
    float4 gust_shares;
    float4 groups[3];
    float4 tail;
    float4 info;
    float4 wind;
    float4 gusts;
    float4 sea;
    float4 slick_shares;
    float4 wp_naval_ocean_waves_shore_heights;
    float4 wp_naval_ocean_waves_shore_exposure;
    float4 shore_waves;
    float4 shore;
    float4 shore_fetch[16];
};struct wp_naval_ocean_waves_HullSea {
    float4 slots[32];
    float4 wp_naval_ocean_waves_waves[2];
    float4 swell[16];
    float4 origin;
    float4 count;
    float4 clock;
};[[vk::binding(0, 2)]] Texture2DArray<float4> wp_naval_ocean_waves_field_displacement : register(t0, space2);
