

struct wp_naval_ocean_waves_Copies {
    float4 a;
    float4 b;
    float4 c;
};wp_naval_ocean_waves_Copies wp_naval_ocean_waves_copies_level(Texture2DArray<float4> map, wp_naval_ocean_waves_Scatter at, int i, float level) {
    var read = wp_naval_ocean_waves_Copies(float4(0.0), float4(0.0), float4(0.0));
    if (at.weights.x > 0.0) {
        read.a = wp_sample_level(map, wp_naval_ocean_waves_field_sampler, at.uv_a, i, level);
    }
    if (at.weights.y > 0.0) {
        read.b = wp_sample_level(map, wp_naval_ocean_waves_field_sampler, at.uv_b, i, level);
    }
    if (at.weights.z > 0.0) {
        read.c = wp_sample_level(map, wp_naval_ocean_waves_field_sampler, at.uv_c, i, level);
    }
    return read;
}


wp_naval_ocean_waves_Copies wp_naval_ocean_waves_copies_grad(Texture2DArray<float4> map, wp_naval_ocean_waves_Scatter at, int i, float2 dx, float2 dy) {
    var read = wp_naval_ocean_waves_Copies(float4(0.0), float4(0.0), float4(0.0));
    if (at.weights.x > 0.0) {
        read.a = wp_sample_grad(map, wp_naval_ocean_waves_field_sampler, at.uv_a, i, dx, dy);
    }
    if (at.weights.y > 0.0) {
        read.b = wp_sample_grad(map, wp_naval_ocean_waves_field_sampler, at.uv_b, i, dx, dy);
    }
    if (at.weights.z > 0.0) {
        read.c = wp_sample_grad(map, wp_naval_ocean_waves_field_sampler, at.uv_c, i, dx, dy);
    }
    return read;
}


float4 wp_naval_ocean_waves_mix_zero(wp_naval_ocean_waves_Copies read, wp_naval_ocean_waves_Scatter at) {
    return read.a * at.weights.x + read.b * at.weights.y + read.c * at.weights.z;
}


float4 wp_naval_ocean_waves_mix_mean(wp_naval_ocean_waves_Copies read, wp_naval_ocean_waves_Scatter at) {
    let shares = at.weights * at.weights;
    return read.a * shares.x + read.b * shares.y + read.c * shares.z;
}



float wp_naval_ocean_waves_mix_variance(wp_naval_ocean_waves_Copies extras, wp_naval_ocean_waves_Copies derivatives, wp_naval_ocean_waves_Scatter at) {
    let shares = at.weights * at.weights;
    return max(extras.a.z - dot(derivatives.a.xy, derivatives.a.xy), 0.0) * shares.x
        + max(extras.b.z - dot(derivatives.b.xy, derivatives.b.xy), 0.0) * shares.y
        + max(extras.c.z - dot(derivatives.c.xy, derivatives.c.xy), 0.0) * shares.z;
}




float wp_naval_ocean_waves_breaking_group(float2 xz, float foam, float bubbles, int i) {
    let group = wp_naval_ocean_waves_waves.groups[i];
    let wind = wp_naval_ocean_waves_waves.wind.xy;
    let fresh = clamp(bubbles / max(foam, 1e-5), exp(-wp_naval_ocean_waves_OLDEST), 1.0);
    let born = wp_naval_ocean_waves_waves.wind.z + log(fresh) * group.w;
    let along = dot(xz, wind) - born * group.z;
    let across = dot(xz, float2(-wind.y, wind.x));
    let cut = wp_naval_ocean_waves_waves.wind.w;
    return smoothstep(cut - wp_naval_ocean_waves_GROUP_EDGE, cut + wp_naval_ocean_waves_GROUP_EDGE, wp_naval_ocean_noise_value_noise(float2(along, across) * group.xy, wp_naval_ocean_waves_GROUP_SEED + uint(i)));
}




struct wp_naval_ocean_waves_Shore {
    float4 scales;
    float depth;
    float arriving;
};static const float wp_naval_ocean_waves_SHORE_BREAKING = 0.42;
