// WP04 translated source fragment: vendor/blue-water-sea-and-sky/ocean/shaders/spray_haze.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.


static const float PI = 3.141592653589793;

static const float SPRAY_ASYMMETRY = 0.75;

static const float SPRAY_SKY_SHARE = 0.55;



float spray_column(float y, float scale) {
    return select(y > 0.0, scale * (1.0 - exp(-y / scale)), y);
}



float spray_depth(float3 eye, float3 wp_point, float4 haze) {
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
    return haze.x * span * (spray_column(b, haze.y) - spray_column(a, haze.y)) / rise;
}




float3 spray_light(float3 sky, float3 sun, float3 view, float3 sun_direction) {
    let g = SPRAY_ASYMMETRY;
    
    let cosine = dot(-sun_direction, view);
    let phase = (1.0 - g * g) / (4.0 * PI * pow(1.0 + g * g - 2.0 * g * cosine, 1.5));
    return sky * SPRAY_SKY_SHARE + sun * phase;
}


