
static const float wp_naval_ocean_foam_DENSE_MEAN = 0.08 + (0.97 - 0.08) * (1.0 - 0.3 + (0.3 - 0.16) / 2.0);
static const float wp_naval_ocean_foam_BILLOW_MEAN = wp_naval_ocean_foam_CREASE_LIGHT + (1.0 - wp_naval_ocean_foam_CREASE_LIGHT) * (1.0 - wp_naval_ocean_foam_CREASE_HIGH + (wp_naval_ocean_foam_CREASE_HIGH - wp_naval_ocean_foam_CREASE_LOW) / 2.0);


float2 wp_naval_ocean_foam_foam_layout(float2 xz, float wind, float stretch, float tile) {
    let along = float2(cos(wind), sin(wind));
    return float2(dot(xz, along) / stretch, dot(xz, float2(-along.y, along.x))) / tile;
}


float2 wp_naval_ocean_foam_sunward(float3 sun, float wind, float stretch, float metres, float tile) {
    let along = float2(cos(wind), sin(wind));
    let offset = sun.xz * metres;
    return float2(dot(offset, along) / stretch, dot(offset, float2(-along.y, along.x))) / tile;
}
