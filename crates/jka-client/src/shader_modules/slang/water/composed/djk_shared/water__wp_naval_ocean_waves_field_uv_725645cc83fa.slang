
float2 wp_naval_ocean_waves_field_uv(float2 xz, int i) {
    return xz / wp_naval_ocean_waves_waves.tile[i] + 0.5 / wp_naval_ocean_waves_waves.info.z;
}









static const float wp_naval_ocean_waves_SCATTER_CELL = 0.93;
