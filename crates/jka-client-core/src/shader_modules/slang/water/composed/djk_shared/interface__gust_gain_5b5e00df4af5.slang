


float gust_gain(float2 xz, float length) {
    var octaves = wp_array_9ae7192ab7(
        float4(4200.0, 2600.0, 0.6, 0.3),
        float4(1200.0, 750.0, 1.0, 0.45),
        float4(400.0, 250.0, 0.55, 0.6),
    );
    let wind = wp_naval_ocean_waves_waves.wind.xy;
    let along = dot(xz, wind);
    let across = dot(xz, float2(-wind.y, wind.x));
    let size = wp_naval_ocean_waves_waves.gusts.z;
    let travel = wp_naval_ocean_waves_waves.wind.z * wp_naval_ocean_waves_waves.gusts.y * wp_naval_ocean_waves_waves.gusts.w;
    var gust = 0.0;
    var variance = 0.0;
    for (var i = 0; i < 3; i++) {
        let octave = octaves[i];
        let width = size * octave.y;
        let shown = (1.0 - smoothstep(width * GUST_FADE_START, width * GUST_FADE_END, length)) * octave.z;
        let cell = float2((along - travel * octave.w) / (size * octave.x), across / width);
        gust += (wp_naval_ocean_noise_value_noise(cell, 301u + uint(i)) - 0.5) * shown;
        variance += shown * shown;
    }
    gust /= GUST_SUM_DEVIATION;
    variance /= GUST_TOTAL_WEIGHT;
    let strength = wp_naval_ocean_waves_waves.gusts.x;
    return exp(gust * strength - variance * strength * strength * 0.5);
}
