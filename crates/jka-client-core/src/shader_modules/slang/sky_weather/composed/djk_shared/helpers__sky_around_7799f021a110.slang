
float3 sky_around(float3 view, float grey) {
    let color = sky_radiance(normalize(float3(view.x, max(view.y, SKY_ELEVATION), view.z)), false);
    return lerp(color, float3(dot(color, float3(0.2126, 0.7152, 0.0722))), grey);
}
