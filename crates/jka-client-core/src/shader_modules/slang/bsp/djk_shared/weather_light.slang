// Weather light (r_snowWeatherLight, r_sandWeatherLight): its only definition. Used by the weather light
// lightmap, the relight compositors (lightmap_compose, vertex_sky), the world surface and the models.
// The light keeps its brightness (the map's own shadows and falloff) and takes the sky's hue, and
// the sun still inside it loses the part the falling snow or sand takes. Relighting puts its own
// sun on top afterwards, already dimmed by the host (relight_direct_fraction).
struct WeatherLight {
    float4 hue;     // rgb luminance-normalized sky hue (0 = off), w how far weather light follows the sky share
    float4 sun;     // xyz travel direction of the sun inside the light, w the part the weather takes
};

float weather_light_luminance(float3 c) {
    return dot(c, float3(0.2126, 0.7152, 0.0722));
}

// `share`: how much of the weather light applies. `sun_loss`: the part of the light lost with its sun.
float3 weather_light_tint(float3 light, float3 hue, float share, float sun_loss) {
    return lerp(light, weather_light_luminance(light) * (1.0 - sun_loss) * hue, share);
}

bool weather_light_active(WeatherLight weather_light) {
    return weather_light_luminance(weather_light.hue.rgb) > 0.0;
}

// For baked receivers. `sky_share`: the traced share of the light that comes from the sky.
// A zero normal means the light holds no sun.
float3 weather_light_baked(WeatherLight weather_light, float3 light, float sky_share, float3 normal) {
    if (!weather_light_active(weather_light)) { return light; }
    float sun_loss = 0.0;
    if (weather_light.sun.w > 0.0 && dot(normal, normal) > 0.25) {
        sun_loss = weather_light.sun.w * max(dot(normalize(normal), -weather_light.sun.xyz), 0.0);
    }
    return weather_light_tint(light, weather_light.hue.rgb, lerp(1.0, clamp(sky_share, 0.0, 1.0), weather_light.hue.w), sun_loss);
}
