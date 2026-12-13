

float2 wp_naval_ocean_reflection_wind_variances(float total, float wind_speed) {
    let along = wp_naval_ocean_reflection_along_wind_share(wind_speed);
    return float2(total * along, total * (1.0 - along));
}

float wp_naval_ocean_reflection_azimuth_variance(float2 variances, float2 wind, float2 azimuth) {
    let along = dot(azimuth, wind);
    return lerp(variances.y, variances.x, along * along);
}


float wp_naval_ocean_reflection_inverse_mills(float t) {
    let bound = abs(t) * (2.319 / 1.4142135623730951) + sqrt(t * t * (1.52 / 2.0) + 4.0);
    let density = exp(t * t * -0.5);
    return select(t >= 0.0, density * wp_naval_ocean_reflection_INV_SQRT_2PI / (1.0 - density / bound), bound * wp_naval_ocean_reflection_INV_SQRT_2PI);
}

struct wp_naval_ocean_reflection_VisibleSlopes {
    float mean;
    float variance;
};wp_naval_ocean_reflection_VisibleSlopes wp_naval_ocean_reflection_visible_slopes(float cotangent, float variance) {
    let sigma = sqrt(max(variance, 1e-8));
    let t = max(cotangent / sigma, -2.0);
    let mills = wp_naval_ocean_reflection_inverse_mills(t);
    let total = max(mills + t, 1e-3);
    let mean = max(sigma / total, -cotangent + sigma * 0.05);
    let spread = variance * (1.0 + mills / total - 1.0 / (total * total));
    return wp_naval_ocean_reflection_VisibleSlopes(mean, min(max(spread, 0.0), variance));
}


float wp_naval_ocean_reflection_beckmann_lambda(float cosine, float variance) {
    let c = clamp(cosine, 1e-4, 1.0);
    let t = max(c / (sqrt(max(1.0 - c * c, 1e-8)) * sqrt(max(variance, 1e-8))), 1e-3);
    let bound = t * (2.319 / 1.4142135623730951) + sqrt(t * t * (1.52 / 2.0) + 4.0);
    return max(exp(t * t * -0.5) * (wp_naval_ocean_reflection_INV_SQRT_2PI - t / bound) / t, 0.0);
}


float wp_naval_ocean_reflection_mean_fresnel(float cosine, float sigma) {
    let grazing = pow(1.0 - clamp(cosine, 1e-4, 1.0), exp(sigma * -2.69) * 5.0);
    return wp_naval_ocean_reflection_WATER_F0 + (1.0 - wp_naval_ocean_reflection_WATER_F0) * grazing / (pow(sigma, 1.5) * 22.7 + 1.0);
}



float wp_naval_ocean_reflection_pmrem_roughness(float angle) {
    var blur = wp_array_b7a4d0e81d(
        float2(0.0185, 0.1), float2(0.0412, 0.15), float2(0.0827, 0.2), float2(0.1175, 0.3),
        float2(0.1775, 0.4), float2(0.2583, 0.5), float2(0.356, 0.6), float2(0.466, 0.7),
        float2(0.579, 0.8), float2(0.7208, 1.0),
    );
    var roughness = blur[0].y;
    for (var i = 1; i < 10; i++) {
        let lower = blur[i - 1];
        let upper = blur[i];
        roughness += clamp((angle - lower.x) / (upper.x - lower.x), 0.0, 1.0) * (upper.y - lower.y);
    }
    return roughness;
}

struct wp_naval_ocean_reflection_ReflectionLobe {
    float3 facet;
    float3 direction;
    float3 up;
    float in_plane;
    float across;
    float sigma_view;
    float3 traced;
};float wp_naval_ocean_reflection_fresnel_falloff(float cosine) {
    let c = clamp(cosine, 0.0, 1.0);
    return pow(1.0 - c, 4.0) * (5.0 * (1.0 - wp_naval_ocean_reflection_WATER_F0)) / wp_naval_ocean_reflection_schlick(c);
}



wp_naval_ocean_reflection_ReflectionLobe wp_naval_ocean_reflection_reflection_lobe(float3 view, float3 normal, float2 variances, float2 wind) {
    let cosine = dot(normal, view);
    let tangent = view - normal * cosine;
    let sine = max(length(tangent), 1e-5);
    let toward = tangent / sine;
    let azimuth = normalize(float2(toward.x, toward.z) + float2(1e-6, 0.0));
    let in_plane_variance = wp_naval_ocean_reflection_azimuth_variance(variances, wind, azimuth);
    let across_variance = max(variances.x + variances.y - in_plane_variance, 0.0);
    let shift = wp_naval_ocean_reflection_fresnel_falloff(cosine) * in_plane_variance;
    let visible = wp_naval_ocean_reflection_visible_slopes(cosine / sine - shift, in_plane_variance);
    let facet = normalize(normal + toward * (visible.mean - shift));
    let direction = reflect(-view, facet);
    let up = normalize(facet - direction * dot(facet, direction) + float3(0.0, 1e-6, 0.0));
    
    let mean = visible.mean - shift;
    let turn = 2.0 / (mean * mean + 1.0);
    let in_plane = sqrt(visible.variance) * turn;
    let below = in_plane * wp_naval_ocean_reflection_TRACE_BELOW;
    return wp_naval_ocean_reflection_ReflectionLobe(
        facet,
        direction,
        up,
        in_plane,
        sqrt(across_variance) * max(dot(facet, view), 0.0) * 2.0,
        sqrt(in_plane_variance),
        direction * cos(below) - up * sin(below),
    );
}


float3 wp_naval_ocean_reflection_lobe_tap(Texture2D<float4> atlas, SamplerState atlas_sampler, wp_naval_ocean_sky_environment_SkyEnvironment env, wp_naval_ocean_reflection_ReflectionLobe lobe, float turn, float2 level) {
    let ray = lobe.direction * cos(turn) + lobe.up * sin(turn);
    return wp_naval_ocean_sky_environment_env_radiance_level(atlas, atlas_sampler, env, normalize(float3(ray.x, max(ray.y, 0.0), ray.z)), level);
}



float3 wp_naval_ocean_reflection_sky_lobe(Texture2D<float4> atlas, SamplerState atlas_sampler, wp_naval_ocean_sky_environment_SkyEnvironment env, wp_naval_ocean_reflection_ReflectionLobe lobe) {
    let blur = max(lobe.across, lobe.in_plane * wp_naval_ocean_reflection_TAP_BLUR);
    let tap_step = sqrt(max((lobe.in_plane * lobe.in_plane - blur * blur) * 2.0, 0.0));
    let elongated = tap_step > blur * wp_naval_ocean_reflection_TAP_SPREAD;
    let level = wp_naval_ocean_sky_environment_env_level(env, wp_naval_ocean_reflection_pmrem_roughness(select(elongated, blur, max(lobe.in_plane, lobe.across))));
    if (!elongated) {
        return wp_naval_ocean_reflection_lobe_tap(atlas, atlas_sampler, env, lobe, 0.0, level);
    }
    var sky = wp_naval_ocean_reflection_lobe_tap(atlas, atlas_sampler, env, lobe, -tap_step, level) * 0.25;
    sky += wp_naval_ocean_reflection_lobe_tap(atlas, atlas_sampler, env, lobe, 0.0, level) * 0.5;
    sky += wp_naval_ocean_reflection_lobe_tap(atlas, atlas_sampler, env, lobe, tap_step, level) * 0.25;
    return sky;
}



float wp_naval_ocean_reflection_glitter_density(float3 normal, float3 view, float3 sun, float2 variances, float2 wind) {
    let half_vector = normalize(sun + view);
    let flat_wind = float3(wind.x, 0.0, wind.y);
    let along = normalize(flat_wind - normal * dot(normal, flat_wind));
    let across = cross(normal, along);
    let cosine = max(dot(normal, half_vector), 1e-3);
    let slope_along = dot(half_vector, along) / cosine;
    let slope_across = dot(half_vector, across) / cosine;
    let along_variance = variances.x + wp_naval_ocean_reflection_SUN_DISC_VARIANCE;
    let across_variance = variances.y + wp_naval_ocean_reflection_SUN_DISC_VARIANCE;
    return exp((slope_along * slope_along / along_variance + slope_across * slope_across / across_variance) * -0.5)
        / (sqrt(along_variance * across_variance) * 2.0 * wp_naval_ocean_reflection_PI);
}




float3 wp_naval_ocean_reflection_sun_glitter(float3 normal, float3 view, float3 sun, float3 irradiance, float2 variances, float2 wind) {
    let half_vector = normalize(sun + view);
    let cosine = max(dot(normal, half_vector), 1e-3);
    let density = wp_naval_ocean_reflection_glitter_density(normal, view, sun, variances, wind);
    let to_view = dot(normal, view);
    let to_sun = dot(normal, sun);
    let spread = variances + float2(wp_naval_ocean_reflection_SUN_DISC_VARIANCE);
    let view_heading = normalize(float2(view.x, view.z) + float2(1e-6, 0.0));
    let sun_heading = normalize(float2(sun.x, sun.z) + float2(1e-6, 0.0));
    let masking = 1.0 / (1.0 + wp_naval_ocean_reflection_beckmann_lambda(to_view, wp_naval_ocean_reflection_azimuth_variance(spread, wind, view_heading))
        + wp_naval_ocean_reflection_beckmann_lambda(to_sun, wp_naval_ocean_reflection_azimuth_variance(spread, wind, sun_heading)));
    let above = smoothstep(0.0, 0.02, to_sun) * smoothstep(-0.02, 0.03, sun.y);
    let cosine2 = cosine * cosine;
    return irradiance * (wp_naval_ocean_reflection_schlick(dot(view, half_vector)) * density * masking * above / (max(to_view, 0.01) * (cosine2 * cosine2) * 4.0));
}










float wp_naval_ocean_reflection_glitter_glints(float2 xz, float area, float density, float time) {
    let level = log2(sqrt(max(area, 1e-8)));
    let lower = floor(level);
    let size = exp2(lower);
    let glints = lerp(wp_naval_ocean_reflection_glint_cell(xz, size, density, time), wp_naval_ocean_reflection_glint_cell(xz, size * 2.0, density, time), level - lower);
    return lerp(1.0, glints, smoothstep(wp_naval_ocean_reflection_GLINT_FADE_START, wp_naval_ocean_reflection_GLINT_FADE_END, sqrt(area)));
}
