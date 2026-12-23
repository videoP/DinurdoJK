
OpticalDepth march_optical_depth(float3 origin, float3 direction, int max_iterations, float mip_level, float jitter) {
    let iterations = int(max(0.0, lerp(float(max_iterations + 1), 1.0, mip_level) - jitter));
    if (iterations == 0) {

        return make_OpticalDepth(0.5, 0.0);
    }
    var step_size = clouds.secondary.z / float(iterations);
    var next_distance = step_size * jitter;
    var optical_depth = 0.0;
    var ray_distance = 0.0;
    for (var i = 0; i < iterations; i++) {
        ray_distance = next_distance;
        let position = ray_distance * direction + origin;
        let uv = weather_uv(position);
        let height = length(position) - clouds.sun.w;
        let weather = sample_weather(uv, height, mip_level, false);
        let media = sample_media(weather, position, uv, mip_level, jitter);
        optical_depth += media.extinction * step_size;
        next_distance += step_size;
        step_size *= clouds.secondary.w;
    }
    return make_OpticalDepth(optical_depth, ray_distance);
}

float distance_to_shadow_top(float3 position) {
    return ray_sphere_second(position, clouds.sun.xyz, clouds.sun.w + clouds.heights.z);
}

float cascade_depth(float3 world) {
    let view = mul(float4(world, 1.0), clouds.view);
    let near = clouds.planes.x;
    let far = clouds.planes.z;
    return (view.z + near) / (near - far);
}

int faded_cascade_index(float3 world, float jitter) {
    let depth = cascade_depth(world);
    let count = int(clouds.shadow_map.x);
    var next = -1;
    var previous = -1;
    var alpha = 0.0;
    for (var i = 0; i < 4; i++) {
        if (i >= count) {
            break;
        }
        var interval = clouds.shadow_intervals[i].xy;
        let center = (interval.x + interval.y) * 0.5;
        let edge = select(depth < center, interval.x, interval.y);
        let margin = edge * edge * 0.5;
        interval += margin * float2(-0.5, 0.5);
        if (i < count - 1) {
            if (depth >= interval.x && depth < interval.y) {
                previous = next;
                next = i;
                alpha = clamp(min(depth - interval.x, interval.y - depth) / margin, 0.0, 1.0);
            }
        } else if (depth >= interval.x) {

            previous = next;
            next = i;
            alpha = clamp((depth - interval.x) / margin, 0.0, 1.0);
        }
    }
    return select(jitter <= alpha, next, previous);
}

float2 shadow_uv(float3 world, int cascade) {
    let clip = mul(float4(world, 1.0), clouds.shadow_matrices[cascade]);
    let ndc = clip.xy / clip.w;
    return float2(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5);
}
