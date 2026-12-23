
struct wp_naval_ocean_rain_RainSurface {
    float2 slope;
    float variance;
};float3 wp_naval_ocean_rain_rain_hash(float2 cell, float life, uint seed) {
    var v = uint3(asuint(int(cell.x)), asuint(int(cell.y)), asuint(int(life)) ^ seed);
    v = v * 1664525u + 1013904223u;
    v.x += v.y * v.z;
    v.y += v.z * v.x;
    v.z += v.x * v.y;
    v ^= v >> uint3(16u);
    v.x += v.y * v.z;
    v.y += v.z * v.x;
    v.z += v.x * v.y;
    return float3(v >> uint3(8u)) * (1.0 / 16777216.0);
}



float2 wp_naval_ocean_rain_rain_rings(float2 xz, float time, float landing, float cell, float life, float wavelength, float amplitude, uint seed) {
    let p = xz / cell;
    let base = floor(p);
    let k = wp_naval_ocean_rain_TAU / wavelength;
    
    let width = wavelength * 0.7;
    var slope = float2(0.0);
    for (var j = -1; j <= 1; j++) {
        for (var i = -1; i <= 1; i++) {
            let c = base + float2(float(i), float(j));
            let age = time / life + wp_naval_ocean_rain_rain_hash(c, 0.0, seed).x;
            let lived = floor(age);
            let h = wp_naval_ocean_rain_rain_hash(c, lived + 1.0, seed);
            if (h.z >= landing) {
                continue;
            }
            let t = age - lived;
            let d = xz - (c + 0.2 + 0.6 * h.xy) * cell;
            let r = length(d);
            let x = r - wp_naval_ocean_rain_RING_SPEED * life * t;
            let fade = (1.0 - t) * sqrt(1.0 - t);
            let envelope = exp(-(x * x) / (width * width)) * fade;
            let rise = amplitude * envelope * (k * cos(k * x) - 2.0 * x / (width * width) * sin(k * x));
            slope += d / max(r, 1e-4) * rise;
        }
    }
    return slope;
}



wp_naval_ocean_rain_RainSurface wp_naval_ocean_rain_rain_surface(float2 xz, float time, float rain, float footprint) {
    let amount = clamp(rain, 0.0, 1.0);
    let variance = wp_naval_ocean_rain_RAIN_SLOPE_VARIANCE * amount;
    
    let shown = 1.0 - smoothstep(0.02, 0.04, footprint);
    var slope = float2(0.0);
    if (amount > 0.0 && shown > 0.0) {
        
        let landing = min(0.15 + 0.7 * sqrt(amount), 0.85);
        let size = 0.7 + 0.3 * amount;
        
        slope = wp_naval_ocean_rain_rain_rings(xz, time, landing, 0.55, 1.2, 0.08, 0.0045 * size, 0x5eedu)
            + wp_naval_ocean_rain_rain_rings(xz, time + 0.37, landing, 0.32, 0.8, 0.04, 0.0022 * size, 0xd809u);
        slope *= shown;
    }
    return wp_naval_ocean_rain_RainSurface(slope, variance * (1.0 - shown * wp_naval_ocean_rain_RESOLVED_SHARE));
}

























static const float wp_naval_ocean_point_lights_INV_PI = 0.3183098861837907;
