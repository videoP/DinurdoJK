
float3 flash_radiance(float3 position, float3 ray_direction, float mip_level, float jitter) {
    let to_flash = world_to_planet(sky.lightning_position) - position;
    let reach = length(to_flash);
    let direction = to_flash / max(reach, 1e-3);
    let step = reach / float(FLASH_STEPS);
    var optical_depth = 0.0;
    for (var i = 0; i < FLASH_STEPS; i++) {
        optical_depth += coarse_extinction(position + direction * ((float(i) + jitter) * step), mip_level + 1.0) * step;
    }
    let distance = max(reach, FLASH_CORE);
    let irradiance = sky.lightning_intensity * 1e6 / (distance * distance);
    let diffused = RECIPROCAL_PI4 / (1.0 + 0.75 * (1.0 - DROPLET_ASYMMETRY) * optical_depth);
    let scattered = approximate_multiple_scattering(optical_depth, dot(direction, ray_direction));
    return FLASH_TINT * (irradiance * max(scattered, diffused));
}

float3 sample_radiance(float3 position, float height, float2 uv, WeatherSample weather, MediaSample media, float mip_level, float jitter, float3 ray_direction, float2 opacity, RayLight ray, FrameLight light, float2 pixel) {
    let irradiance = clouds_sun_sky_irradiance(position, height, light);
    let surface_normal = normalize(position);
    var column = make_ColumnAbove(0.0, 0.0);
    if (any_deck()) {
        column = column_above(uv, height, mip_level);
    }

    var radiance = float3(0.0);
    if (column.closed < 1.0 || column.optical_depth < SPENT_DEPTH) {
        let optical_depth = sun_optical_depth(position, height, surface_normal, mip_level, jitter, pixel);
        radiance = irradiance.sun * sun_scattering(optical_depth, opacity, media, ray);
    }

    if (clouds.state.x > 0.5 && height < clouds.heights.z && mip_level < 0.5) {
        let ground = radiance_from_ground(position, surface_normal, weather, mip_level, jitter, light);
        radiance += ground * RECIPROCAL_PI4 * clouds.scattering.y;
    }

    radiance += sky_light(irradiance, weather, media, column, surface_normal) * RECIPROCAL_PI4 * clouds.scattering.x;

    if (sky.lightning_intensity > 0.0) {
        radiance += flash_radiance(position, ray_direction, mip_level, jitter);
    }
    radiance *= media.scattering;

    let slab = dot(clouds.layer_slabs, media.weight);
    if (clouds.state.y > 0.5 && slab > 0.0) {
        radiance *= 1.0 - slab * clouds.scattering.z * exp(-media.extinction * clouds.scattering.w);
    }
    return radiance;
}

CloudMarch march_clouds(float3 ray_origin, float3 ray_direction, float2 ray_near_far, float cos_theta, float jitter, float ray_start_texels_per_pixel, FrameLight light, float2 pixel) {
    var radiance_integral = float3(0.0);
    var transmittance_integral = 1.0;
    var weighted_distance_sum = 0.0;
    var transmittance_sum = 0.0;
    let ray = ray_light(cos_theta);

    let max_ray_distance = ray_near_far.y - ray_near_far.x;
    let perspective = clouds.march_limits.x;

    let far_scale = lerp(1.0, clouds.experiments.z, smoothstep(1500.0, 5000.0, ray_near_far.x));
    let min_step = clouds.march.y * far_scale;
    let max_step = clouds.march.z * far_scale;
    var step_size = (clouds.march.y + (perspective - 1.0) * ray_near_far.x) * far_scale;

    let vertical = max(abs(dot(normalize(ray_origin), ray_direction)), 1e-3);
    let shell = max(clouds.heights.z - clouds.heights.w, min_step);
    step_size = min(step_size, max(min_step, shell / (SHELL_SAMPLES * vertical)));

    var ray_distance = step_size * jitter * 2.0;
    let max_iterations = int(clouds.march.x);

    let surface_top = select(clouds.min_layer_heights.w < 0.0, clouds.max_layer_heights.w, -1e9);

    for (var i = 0; i < max_iterations; i++) {
        if (ray_distance > max_ray_distance) {
            break;
        }
        let position = ray_distance * ray_direction + ray_origin;
        let height = length(position) - clouds.sun.w;
        let mip_level = log2(max(1.0, ray_start_texels_per_pixel + ray_distance * 1e-5));
        let in_band = height < surface_top;

        if (in_band && ray_distance > SURFACE_REACH) {

            let exit = ray_sphere_second(ray_origin, ray_direction, clouds.sun.w + surface_top);
            step_size *= perspective;
            ray_distance = max(exit, ray_distance + step_size);
            continue;
        }

        if (inside_layer_intervals(height)) {
            step_size *= perspective;
            ray_distance += lerp(step_size, max_step, min(1.0, mip_level));
            continue;
        }

        let uv = weather_uv(position);
        let weather = sample_weather(uv, height, mip_level, false);
        if (!any(weather.density > float4(clouds.march_limits.y))) {

            step_size *= perspective;
            let stride = select(in_band, SURFACE_STRIDE * ray_distance, 0.0);
            ray_distance += max(lerp(step_size, max_step, min(1.0, mip_level)), stride);
            continue;
        }

        let camera_distance = ray_near_far.x + ray_distance;
        let media = sample_media_at(weather, position, uv, mip_level, jitter, detail_lod(step_size, camera_distance));

        var segment = step_size;
        var fine = false;
        let slab = in_band || dot(media.weight, clouds.layer_slabs) > 0.5;
        let near_step = lerp(min(step_size, NEAR_STEP), step_size, smoothstep(NEAR_STEP_REACH.x, NEAR_STEP_REACH.y, camera_distance));
        if ((slab || near_step < step_size) && media.extinction > clouds.march_limits.z) {
            let even = FINE_DEPTH / media.extinction;
            let near = ray_distance < FINE_REACH;

            var most = select(slab, select(in_band, 4.0, 2.0), 1.0) * step_size;
            if (!slab) {
                most = min(most, near_step);
            }
            let least = min(min(select(slab && near, FINE_STEP, step_size), step_size), most);
            segment = clamp(even, least, most);
            fine = segment != step_size;
        }
        if (media.extinction > clouds.march_limits.z) {

            let transmittance = exp(-media.extinction * segment);
            float3 radiance = {};
            if (clouds.experiments.x >= 1.0 && clouds.experiments.x <= 4.0) {
                radiance = cloud_debug_color(position, height, mip_level, jitter, pixel) * media.extinction;
            } else {
                radiance = sample_radiance(
                position,
                height,
                uv,
                weather,
                media,
                mip_level,
                jitter,
                ray_direction,
                1.0 - transmittance_integral * float2(1.0, transmittance),
                ray,
                light,
                pixel);
            }

            let clamped_extinction = max(media.extinction, 1e-7);
            let scattering_integral = (radiance - radiance * transmittance) / clamped_extinction;
            radiance_integral += transmittance_integral * scattering_integral;
            transmittance_integral *= transmittance;

            weighted_distance_sum += ray_distance * transmittance_integral;
            transmittance_sum += transmittance_integral;
        }

        if (transmittance_integral <= clouds.march_limits.w) {
            break;
        }

        step_size *= perspective;
        ray_distance += select(fine, segment, step_size);
    }

    CloudMarch result = {};
    result.front_depth = select(transmittance_sum > 0.0, weighted_distance_sum / transmittance_sum, -1.0);
    result.color = float4(radiance_integral, remap_clamped(transmittance_integral, 1.0, clouds.march_limits.w));
    return result;
}

float march_shadow_length(float3 ray_origin, float3 ray_direction, float2 ray_near_far, float jitter, float2 pixel) {
    var shadow_length = 0.0;
    let max_ray_distance = ray_near_far.y - ray_near_far.x;
    var step_size = clouds.shafts.y;
    var ray_distance = step_size * jitter;
    let attenuation = 1.0;
    let max_iterations = int(clouds.shafts.x);
    for (var i = 0; i < max_iterations; i++) {
        if (ray_distance > max_ray_distance) {
            break;
        }
        let position = ray_distance * ray_direction + ray_origin;
        let optical_depth = shadow_optical_depth(position, 0.0, 0.0, jitter, pixel);
        shadow_length += (1.0 - exp(-optical_depth)) * step_size * attenuation;
        step_size *= clouds.march_limits.x;
        ray_distance += step_size;
    }
    return shadow_length;
}
