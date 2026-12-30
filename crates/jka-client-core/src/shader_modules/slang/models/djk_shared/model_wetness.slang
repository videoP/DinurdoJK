// Shared model family: model wetness.

float water_ggx_distribution(float n_dot_h, float alpha) {
    let a2 = alpha * alpha;
    let d = n_dot_h * n_dot_h * (a2 - 1.0) + 1.0;
    return a2 / max(WEATHER_PI * d * d, 1.0e-6);
}

float water_smith_visibility(float n_dot_l, float n_dot_v, float alpha) {
    let a2 = alpha * alpha;
    let gv = n_dot_l * sqrt(n_dot_v * n_dot_v * (1.0 - a2) + a2);
    let gl = n_dot_v * sqrt(n_dot_l * n_dot_l * (1.0 - a2) + a2);
    return 0.5 / max(gv + gl, 1.0e-5);
}

float water_specular(float3 normal, float3 view_direction, float3 light_direction, float roughness) {
    let n_dot_l = max(dot(normal, light_direction), 0.0);
    if (n_dot_l <= 0.0) {
        return 0.0;
    }
    let n_dot_v = max(dot(normal, view_direction), 1.0e-3);
    let half_vector = normalize(light_direction + view_direction);
    let alpha = max(roughness * roughness, 0.002);

    let grazing = 1.0 - max(dot(half_vector, view_direction), 0.0);
    let grazing2 = grazing * grazing;
    let fresnel = 0.02 + 0.98 * grazing2 * grazing2 * grazing;
    return water_ggx_distribution(max(dot(normal, half_vector), 0.0), alpha)
        * water_smith_visibility(n_dot_l, n_dot_v, alpha)
        * fresnel * n_dot_l;
}

float model_wetness(float3 world_normal) {
    let wet = entity_lighting.weather_sun_radiance.w;
    if (wet <= 0.001) {
        return 0.0;
    }
    return wet * lerp(0.22, 1.0, smoothstep(-0.55, 0.65, normalize(world_normal).y));
}

float3 model_wet_albedo(float3 dry, float wet) {
    return dry * max(1.0 - 0.46 * wet, 0.08);
}

float4 model_wet_color_with_water(float4 dry, float3 world_normal, float3 world_position, float water_wet) {
    if (!ENABLE_MODEL_WET) {
        return dry;
    }

    let wet = max(model_wetness(world_normal), clamp(water_wet, 0.0, 1.0)) * twModelAboveWater(world_position);
    if (wet <= 0.001) {
        return dry;
    }
    let lit = model_wet_albedo(dry.rgb, wet);
    let n = normalize(world_normal);
    let v = normalize(camera.camera_pos_time.xyz - world_position);
    let n_dot_v = max(dot(n, v), 0.0);

    let fresnel = 0.02 + 0.98 * pow(1.0 - n_dot_v, 5.0);
    var sheen = float3(dot(lit, MODEL_WET_LUMA) * fresnel * wet * 0.55);

    let sun = entity_lighting.weather_sun_radiance.rgb * entity_lighting.weather_sun_direction.w;
    if (max(sun.r, max(sun.g, sun.b)) > 0.001) {
        let l = normalize(-entity_lighting.weather_sun_direction.xyz);
        sheen += sun * (water_specular(n, v, l, 0.22) * wet * 0.6);
    }

    return float4(lit + sheen, dry.a);
}
