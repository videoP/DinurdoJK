
float read_shadow_optical_depth(float2 uv, float distance_to_top, float distance_offset, int cascade) {

    let shadow = shadow_maps.SampleLevel(clamp_sampler, float3(uv, float(cascade)), 0.0);
    let distance_to_front = max(0.0, distance_to_top - distance_offset - shadow.r * 1000.0);
    return min(shadow.b + shadow.a, shadow.g * distance_to_front);
}

float interleaved_gradient_noise(float2 coord) {
    return frac(52.9829189 * frac(dot(coord, float2(0.06711056, 0.00583715))));
}

float2 vogel_disk(int index, int count, float phi) {
    let golden_angle = 2.39996322972865332;
    let r = sqrt(float(index) + 0.5) / sqrt(float(count));
    let theta = float(index) * golden_angle + phi;
    return r * float2(cos(theta), sin(theta));
}

float shadow_optical_depth_pcf(float3 world, float distance_to_top, float distance_offset, float radius, int cascade, float2 pixel) {
    let uv = shadow_uv(world, cascade);
    if (any(uv < float2(0.0)) || any(uv > float2(1.0))) {
        return 0.0;
    }
    if (radius < 0.1) {
        return read_shadow_optical_depth(uv, distance_to_top, distance_offset, cascade);
    }
    let count = int(clouds.shadow_map.w);
    let texel = 1.0 / clouds.shadow_map.y;
    let phi = interleaved_gradient_noise(pixel) * PI2;
    var sum = 0.0;
    for (var i = 0; i < 16; i++) {
        if (i >= count) {
            break;
        }
        let offset = vogel_disk(i, count, phi);
        sum += read_shadow_optical_depth(uv + offset * radius * texel, distance_to_top, distance_offset, cascade);
    }
    return sum / float(count);
}

float shadow_optical_depth(float3 position, float distance_offset, float radius, float jitter, float2 pixel) {
    if (clouds.experiments.y > 0.5) {
        return 0.0;
    }
    let distance_to_top = distance_to_shadow_top(position);
    if (distance_to_top <= 0.0) {
        return 0.0;
    }
    let world = planet_to_world(position);
    let cascade = faded_cascade_index(world, jitter);
    if (cascade < 0) {
        return 0.0;
    }
    return shadow_optical_depth_pcf(world, distance_to_top, distance_offset, radius, cascade, pixel);
}
