// WP04 translated source fragment: vendor/blue-water-sea-and-sky/shared/render/shaders/color.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.


static const float3 REC709_LUMINANCE = float3(0.2126, 0.7152, 0.0722);

float luminance(float3 color) {
    return dot(color, REC709_LUMINANCE);
}



float3 srgb_oetf(float3 color) {
    let a = pow(max(color, float3(0.0)), float3(0.41666)) * 1.055 - 0.055;
    let b = color * 12.92;
    return select(color <= float3(0.0031308), b, a);
}


float3 srgb_eotf(float3 color) {
    let a = pow(max(color * 0.9478672986 + 0.0521327014, float3(0.0)), float3(2.4));
    let b = color * 0.0773993808;
    return select(color <= float3(0.04045), b, a);
}


