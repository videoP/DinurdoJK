

float wp_naval_ocean_reflection_glint_cell(float2 xz, float size, float density, float time) {
    let expected = density * wp_naval_ocean_reflection_GLINT_DISC_SLOPES * wp_naval_ocean_reflection_GLINT_FACETS * size * size;
    if (expected > wp_naval_ocean_reflection_GLINT_DENSE || expected < wp_naval_ocean_reflection_GLINT_FEWEST) {
        return 1.0;
    }
    let cell = floor(xz / size);
    let clock = time * wp_naval_ocean_reflection_GLINT_TWINKLE + wp_naval_ocean_reflection_glint_hash(cell, 17u);
    let slot = floor(clock);
    let now = wp_naval_ocean_reflection_glint_count(expected, cell, wp_naval_ocean_reflection_glint_salt(slot));
    let next = wp_naval_ocean_reflection_glint_count(expected, cell, wp_naval_ocean_reflection_glint_salt(slot + 1.0));
    return lerp(now, next, smoothstep(wp_naval_ocean_reflection_GLINT_HOLD, 1.0, clock - slot)) / expected;
}

uint wp_naval_ocean_reflection_glint_salt(float slot) {
    return uint(int(slot) & 0xffff) * 977u + 3u;
}


float wp_naval_ocean_reflection_glint_hash(float2 cell, uint salt) {
    var h = (asuint(int(cell.x)) * 0x8da6b343u) ^ (asuint(int(cell.y)) * 0xd8163841u) ^ (salt * 0xcb1ab31fu);
    h ^= h >> 16u;
    h *= 0x7feb352du;
    h ^= h >> 15u;
    h *= 0x846ca68bu;
    h ^= h >> 16u;
    return (float(h >> 8u) + 0.5) / 16777216.0;
}


float wp_naval_ocean_reflection_glint_count(float expected, float2 cell, uint salt) {
    let u = wp_naval_ocean_reflection_glint_hash(cell, salt);
    if (expected > 10.0) {
        let v = wp_naval_ocean_reflection_glint_hash(cell, salt + 7919u);
        return max(expected + sqrt(expected) * sqrt(-2.0 * log(u)) * cos(2.0 * wp_naval_ocean_reflection_PI * v), 0.0);
    }
    var p = exp(-expected);
    var cdf = p;
    var k = 0.0;
    for (var i = 1; i < 40; i++) {
        if (u <= cdf) {
            break;
        }
        p *= expected / float(i);
        cdf += p;
        k = float(i);
    }
    return k;
}

float wp_naval_ocean_reflection_luminance(float3 color) {
    return dot(color, float3(0.2126, 0.7152, 0.0722));
}


float3 wp_naval_ocean_reflection_soft_knee(float3 radiance, float knee) {
    return radiance / (1.0 + wp_naval_ocean_reflection_luminance(radiance) / max(knee, 1e-4));
}




float3 wp_naval_ocean_reflection_luminance_ceiling(float3 radiance, float ceiling) {
    return radiance * min(1.0, ceiling / max(wp_naval_ocean_reflection_luminance(radiance), 1e-6));
}
