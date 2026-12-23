


float wp_naval_ocean_spray_haze_spray_column(float y, float scale) {
    return select(y > 0.0, scale * (1.0 - exp(-y / scale)), y);
}



float wp_naval_ocean_spray_haze_spray_depth(float3 eye, float3 wp_point, float4 haze) {
    if (haze.x <= 0.0) {
        return 0.0;
    }
    let a = eye.y - haze.z;
    let b = wp_point.y - haze.z;
    let span = distance(eye, wp_point);
    let rise = b - a;
    if (abs(rise) < 1e-3) {
        return haze.x * span * select(a > 0.0, exp(-a / haze.y), 1.0);
    }
    return haze.x * span * (wp_naval_ocean_spray_haze_spray_column(b, haze.y) - wp_naval_ocean_spray_haze_spray_column(a, haze.y)) / rise;
}




float3 wp_naval_ocean_spray_haze_spray_light(float3 sky, float3 sun, float3 view, float3 sun_direction) {
    let g = wp_naval_ocean_spray_haze_SPRAY_ASYMMETRY;
    
    let cosine = dot(-sun_direction, view);
    let phase = (1.0 - g * g) / (4.0 * wp_naval_ocean_spray_haze_PI * pow(1.0 + g * g - 2.0 * g * cosine, 1.5));
    return sky * wp_naval_ocean_spray_haze_SPRAY_SKY_SHARE + sun * phase;
}
