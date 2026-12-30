float3 jk2_fast_encode(float3 linear) {
    let x = clamp(linear, float3(0.0), float3(1.0));
    let root = sqrt(x);
    let fourth = sqrt(root);
    let eighth = sqrt(fourth);
    let high = 0.662002687 * root + 0.684122060 * fourth
        - 0.323583601 * eighth - 0.022541147 * x;
    return select(x <= float3(0.0031308), 12.92 * x, high);
}
float3 jk2_fast_decode(float3 encoded) {
    let x = clamp(encoded, float3(0.0), float3(1.0));
    let high = 0.000945259493 + x * (0.032443209706 + x * (
        0.516486173775 + x * (0.700847650651 + x * (
        -0.409055501740 + x * (0.207285015737 - x * 0.048960661348)))));
    return select(x <= float3(0.04045), x / 12.92, high);
}
float4 vanilla_sky_night_tone(float4 authored) {
    var color = authored;
    // runtime_sun_direction.w: night 0..1, plus 2 per 1/64 of rain overcast (r_rainWeatherLight).
    let packed = max(lighting_settings.runtime_sun_direction.w, 0.0);
    let overcast = saturate(floor(packed * 0.5) / 64.0);
    if (overcast > 0.0) {
        let grey = dot(color.rgb, float3(0.2126, 0.7152, 0.0722)) * float3(0.90, 0.96, 1.04) * (1.0 - 0.38 * overcast);
        color = float4(lerp(color.rgb, grey, 0.85 * overcast), color.a);
    }
    let night = clamp(packed - 2.0 * floor(packed * 0.5), 0.0, 1.0);
    if (night <= 0.0) { return color; }
    let luminance = dot(color.rgb, float3(0.2126, 0.7152, 0.0722));
    let muted = lerp(color.rgb, float3(luminance), night * 0.35);
    let night_gain = lerp(float3(1.0), float3(0.0125, 0.01875, 0.03), float3(night));
    return float4(muted * night_gain, color.a);
}
