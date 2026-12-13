
float moon_rays(float2 p, float2 centre, float reach, float strength, float seed) {
    let v = p - centre;
    let d = length(v);
    let streak = smoothstep(0.3, 0.85, mx_noise_float3(float3(normalize(v) * 3.9, seed)));
    return streak * exp(d / -reach) * smoothstep(0.02, 0.07, d) * strength;
}

float moon_ejecta(float2 p, float scale, float share, float seed) {
    let grid = p * scale + seed;
    let cell = floor(grid);
    let hash = frac(sin(dot(cell, float2(127.1, 311.7))) * 43758.5453);
    let size = frac(hash * 13.7 + 0.31);
    let centre = cell + frac(float2(hash * 17.3, hash * 29.9)) * 0.6 + 0.2;
    let r = length(grid - centre) / (size * 0.25 + 0.08);
    return exp(r * r * -1.5) * (size * 0.22 + 0.08) * smoothstep(1.0 - share, 1.02 - share, hash);
}

float3 moon_albedo(float2 p, float pixels) {
    let coarse = smoothstep(20.0, 70.0, pixels);
    let detail = smoothstep(60.0, 220.0, pixels);
    let warped = p
        + float2(mx_noise_float2(p * 3.1), mx_noise_float2(p * 3.1 + 17.3)) * 0.09
        + float2(mx_noise_float2(p * 8.3 + 3.7), mx_noise_float2(p * 8.3 + 9.1)) * 0.035;
    let shore = mx_noise_float2(p * 12.7 + 4.1) * 0.1;
    var dark = 0.0;
    for (var i = 0u; i < MARIA_COUNT; i++) {
        let m = MARIA[i];
        let e = length((warped - m.xy) / m.zw) + shore;
        dark = max(dark, smoothstep(1.08, 0.74, e) * MARIA_DEPTH[i]);
    }
    dark *= mx_noise_float2(p * 6.1 + 11.7) * 0.16 + 0.92;
    let mottle = mx_noise_float2(p * 8.3 + 1.3) * 0.09 * coarse + mx_noise_float2(p * 21.5 + 8.2) * 0.05 * detail;
    var albedo = (1.0 - dark * 0.44) * (mottle + 1.0);
    for (var i = 0u; i < 8u; i++) {
        let c = CRATERS[i];
        let d = length(p - c.xy);
        let near = d / c.z;
        let far = d / (c.z * 3.0);
        albedo += exp(-(near * near)) * c.w * coarse + exp(-(far * far)) * (c.w * 0.2);
    }
    albedo += moon_rays(p, float2(-0.14, -0.69), 0.55, 0.26, 1.7) * (coarse * 0.5 + 0.5)
        + moon_rays(p, float2(-0.34, 0.17), 0.22, 0.14, 5.3) * coarse;
    let craters = (moon_ejecta(p, 21.0, 0.22, 0.0) + moon_ejecta(p, 53.0, 0.15, 7.3)) * detail;
    return lerp(float3(1.0, 0.98, 0.95), float3(0.93, 0.95, 1.0), dark) * (albedo + craters);
}

float3 moon_disc(float3 direction, float pixel) {

    let radius = DISC_RADIUS * sky.discs.y;
    let halo_width = MOON_HALO_WIDTH * sky.discs.y;
    let reach = radius + halo_width * 10.0;
    let offset = direction - sky.moon_direction;
    let angle2 = dot(offset, offset);
    if (angle2 >= reach * reach) {
        return float3(0.0);
    }
    let angle = sqrt(angle2);
    let edge = smoothstep(-pixel * EDGE_PX, pixel * EDGE_PX, -(angle - radius));
    var result = sky.moon_surface * sky.moon_glow * exp(max(angle - radius, 0.0) / -halo_width) * (1.0 - edge);
    if (edge > 0.0) {
        let p = float2(dot(offset, sky.moon_right), dot(offset, sky.moon_up)) / radius;
        let z = sqrt(max(1.0 - dot(p, p), 0.0));
        let rough = mx_noise_float2(p * 9.3 + 2.2) * 0.03 + mx_noise_float2(p * 23.1) * 0.01;
        let lit = max(dot(float3(p, z), sky.moon_sun) + rough, 0.0);
        let shade = lit / (lit + z + 1e-3) * 1.7 + lit * 0.15;
        let albedo = moon_albedo(p, (1.0 / pixel) * (radius * 2.0));
        result += sky.moon_surface * albedo * (sky.earthshine * pow(z, 0.4) + shade * sky.moon_opposition) * edge;
    }
    return result;
}
