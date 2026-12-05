// WP04 translated source fragment: vendor/blue-water-sea-and-sky/clouds/shaders/hooks.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.







float clouds_shadow_length(float2 pixel) {
    if (clouds.state.z < 0.5 || clouds.shafts.w < 0.5) {
        return 0.0;
    }
    let size = wp_dims(shadow_length_a);
    let at = min(uint2(max(pixel / clouds.viewport.xy * float2(size), float2(0.0))), size - 1u);
    if (clouds.state.w > 0.5) {
        return wp_load(shadow_length_b, at, 0).r;
    }
    return wp_load(shadow_length_a, at, 0).r;
}





static const int BAKE_SUN_STEPS = 6;

float bake_sun_optical_depth(float3 position, float mip_level) {
    let sun = clouds.sun.xyz;
    let top = clouds.sun.w + clouds.heights.z;
    let b = dot(position, sun);
    let reach = -b + sqrt(max(b * b - dot(position, position) + top * top, 0.0));
    if (reach <= 0.0) {
        return 0.0;
    }
    let step_size = reach / float(BAKE_SUN_STEPS);
    var depth = 0.0;
    for (var i = 0; i < BAKE_SUN_STEPS; i++) {
        let wp_point = position + sun * ((float(i) + 0.5) * step_size);
        let uv = weather_uv(wp_point);
        let weather = sample_weather(uv, length(wp_point) - clouds.sun.w, mip_level, true);
        if (!any(weather.density > float4(clouds.march_limits.y))) {
            continue;
        }
        depth += sample_media(weather, wp_point, uv, mip_level, 0.5).extinction * step_size;
    }
    return depth;
}





float clouds_bake_light(float3 origin, float3 toward) {
    if (clouds.state.z < 0.5 || toward.y <= 0.0) {
        return 1.0;
    }
    let ground = world_to_planet(origin);
    let enter = max(ray_sphere_second(ground, toward, clouds.sun.w + clouds.heights.w), 0.0);
    let leave = ray_sphere_second(ground, toward, clouds.sun.w + clouds.heights.z);
    var optical_depth = 0.0;
    if (leave > enter) {
        let step_size = (leave - enter) / float(BAKE_SUN_STEPS);
        for (var i = 0; i < BAKE_SUN_STEPS; i++) {
            let position = ground + toward * (enter + (float(i) + 0.5) * step_size);
            let uv = weather_uv(position);
            let weather = sample_weather(uv, length(position) - clouds.sun.w, 0.0, true);
            if (any(weather.density > float4(clouds.shadow_march.w))) {
                optical_depth += sample_media(weather, position, uv, 0.0, 0.5).extinction * step_size;
            }
        }
    }
    return lerp(1.0, exp(-optical_depth), clouds.bake.y);
}




float light_depth(float extinction, float stretch) {
    let depth = extinction * stretch;
    if (depth < 0.05) {
        return stretch * (0.5 - depth / 12.0);
    }
    let through = exp(-depth);
    return (1.0 - (1.0 + depth) * through) / ((1.0 - through) * extinction);
}








float4 clouds_bake(float3 origin, float3 direction) {
    if (clouds.state.z < 0.5) {
        return float4(0.0, 0.0, 0.0, 1.0);
    }
    let start = world_to_planet(origin);
    if (ray_intersects_ground(start, direction)) {
        return float4(0.0, 0.0, 0.0, 1.0);
    }
    let spheres = ray_spheres(start, direction, clouds.sun.w + float4(0.0, clouds.heights.x, clouds.heights.y, 0.0));
    let near = max(spheres.second.y, 0.0);
    let far = min(spheres.second.z, clouds.march.w);
    if (far <= near) {
        return float4(0.0, 0.0, 0.0, 1.0);
    }
    let steps = max(int(clouds.bake.x), 1);
    let step_size = (far - near) / float(steps);
    let light = frame_light(start);
    let ray = ray_light(dot(clouds.sun.xyz, direction));
    var radiance = float3(0.0);
    var transmittance = 1.0;
    var weighted_distance_sum = 0.0;
    var transmittance_sum = 0.0;
    for (var i = 0; i < steps; i++) {
        let distance = near + (float(i) + 0.5) * step_size;
        let position = start + direction * distance;
        let height = length(position) - clouds.sun.w;
        let uv = weather_uv(position);
        let mip_level = log2(1.0 + distance * 1e-5);
        let weather = sample_weather(uv, height, mip_level, false);
        if (!any(weather.density > float4(clouds.march_limits.y))) {
            continue;
        }
        let media = sample_media(weather, position, uv, mip_level, 0.5);
        if (media.extinction <= clouds.march_limits.z) {
            continue;
        }
        let step_transmittance = exp(-media.extinction * step_size);
        let opacity = 1.0 - transmittance * float2(1.0, step_transmittance);
        
        var lit = position;
        var lit_height = height;
        var lit_uv = uv;
        let slab = dot(clouds.layer_slabs, media.weight);
        if (slab > 0.0) {
            let from_start = lerp(0.5 * step_size, light_depth(media.extinction, step_size), slab);
            lit = start + direction * (near + float(i) * step_size + from_start);
            lit_height = length(lit) - clouds.sun.w;
            lit_uv = weather_uv(lit);
        }
        
        let irradiance = clouds_sun_sky_irradiance(lit, lit_height, light);
        let toward_sun = bake_sun_optical_depth(lit, mip_level);
        var source = irradiance.sun * sun_scattering(toward_sun, opacity, media, ray);
        var column = ColumnAbove(0.0, 0.0);
        if (any_deck()) {
            column = column_above(lit_uv, lit_height, mip_level);
        }
        source += sky_light(irradiance, weather, media, column, normalize(lit)) * RECIPROCAL_PI4 * clouds.scattering.x;
        source *= media.scattering;
        radiance += transmittance * (source - source * step_transmittance) / max(media.extinction, 1e-7);
        transmittance *= step_transmittance;
        weighted_distance_sum += distance * transmittance;
        transmittance_sum += transmittance;
        if (transmittance <= clouds.march_limits.w) {
            break;
        }
    }
    if (transmittance_sum <= 0.0) {
        return float4(radiance, transmittance);
    }
    let front = start + direction * (weighted_distance_sum / transmittance_sum);
    let color = apply_aerial_perspective(start, front, 0.0, float4(radiance, 1.0 - transmittance));
    return float4(color.rgb, transmittance);
}


