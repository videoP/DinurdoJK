// WP04 translated source fragment: vendor/blue-water-sea-and-sky/clouds/shaders/march.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.













SunSky key_scalar_irradiance(float3 point_km) {
    if (clouds.key_light.w < 0.5) {
        return sun_sky_scalar_irradiance(point_km);
    }
    let moon = get_sun_and_sky_scalar_irradiance(air, transmittance_table, irradiance_table, linear_clamp, point_km, sky.moon_direction);
    var skylight = moon.skylight * sky.moon_scale + GRADE_FLOOR * sky.haze.z * PI2;
    if (sky.sun_active > 0.5) {
        skylight += get_sun_and_sky_scalar_irradiance(air, transmittance_table, irradiance_table, linear_clamp, point_km, sky.sun_direction).skylight * sky.diffuse_scale;
    }
    return SunSky(moon.sun * clouds.key_light.xyz, skylight);
}


SunSky key_irradiance(float3 point_km, float3 normal) {
    if (clouds.key_light.w < 0.5) {
        return sun_sky_irradiance(point_km, normal);
    }
    let moon = get_sun_and_sky_irradiance(air, transmittance_table, irradiance_table, linear_clamp, point_km, normal, sky.moon_direction);
    let up = dot(normal, normalize(point_km)) * 0.5 + 0.5;
    var skylight = moon.skylight * sky.moon_scale + GRADE_FLOOR * sky.haze.z * (PI * up);
    if (sky.sun_active > 0.5) {
        skylight += get_sun_and_sky_irradiance(air, transmittance_table, irradiance_table, linear_clamp, point_km, normal, sky.sun_direction).skylight * sky.diffuse_scale;
    }
    return SunSky(moon.sun * clouds.key_light.xyz, skylight);
}




float2 shadow_uv(float3 world, int cascade) {
    let clip = clouds.shadow_matrices[cascade] * float4(world, 1.0);
    let ndc = clip.xy / clip.w;
    return float2(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5);
}


float distance_to_shadow_top(float3 position) {
    return ray_sphere_second(position, clouds.sun.xyz, clouds.sun.w + clouds.heights.z);
}


float cascade_depth(float3 world) {
    let view = clouds.view * float4(world, 1.0);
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


float read_shadow_optical_depth(float2 uv, float distance_to_top, float distance_offset, int cascade) {
    
    let shadow = wp_sample_level(shadow_maps, clamp_sampler, uv, cascade, 0.0);
    let distance_to_front = max(0.0, distance_to_top - distance_offset - shadow.r * 1000.0);
    return min(shadow.b + shadow.a, shadow.g * distance_to_front);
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



struct Intersections {
    float4 first;
    float4 second;
};Intersections ray_spheres(float3 origin, float3 direction, float4 radii) {
    let b = 2.0 * dot(direction, origin);
    let c = dot(origin, origin) - radii * radii;
    let discriminant = b * b - 4.0 * c;
    let miss = discriminant <= float4(0.0);
    let q = sqrt(max(float4(0.0), discriminant));
    return Intersections(
        select(miss, float4(-1.0), (-b - q) * 0.5),
        select(miss, float4(-1.0), (-b + q) * 0.5),
    );
}

bool ray_intersects_ground(float3 origin, float3 direction) {
    let r = length(origin);
    let mu = dot(origin, direction) / r;
    let bottom = clouds.sun.w;
    return mu < 0.0 && r * r * (mu * mu - 1.0) + bottom * bottom >= 0.0;
}



float2 henyey_greenstein(float2 g, float cos_theta) {
    let g2 = g * g;
    return RECIPROCAL_PI4 * ((1.0 - g2) / max(float2(1e-7), pow(1.0 + g2 - 2.0 * g * cos_theta, float2(1.5))));
}



float phase_function(float cos_theta, float attenuation) {
    let g = clouds.phase.xy;
    let weights = float2(1.0 - clouds.phase.z, clouds.phase.z);
    return dot(henyey_greenstein(g * attenuation, cos_theta), weights);
}




static const int SLAB_OCTAVES = 8;


float later_slab_octaves(float optical_depth, float cos_theta) {
    var scale = 0.5;
    var scattering = 0.0;
    for (var i = 1; i < SLAB_OCTAVES; i++) {
        scattering += scale * exp(-optical_depth * scale) * phase_function(cos_theta, scale);
        scale *= 0.5;
    }
    return scattering;
}



float approximate_multiple_scattering(float optical_depth, float cos_theta) {
    return exp(-optical_depth) * phase_function(cos_theta, 1.0) + later_slab_octaves(optical_depth, cos_theta);
}













static const float OCTAVE_CONTRIBUTION = 0.8;
static const float OCTAVE_ATTENUATION = 0.7;
static const float OCTAVE_PHASE_ATTENUATION = 0.6;






static const float SILVER_INTENSITY = 0.7;
static const float SILVER_ANISOTROPY = 0.8;









static const float EDGE_ALBEDO = 0.0;
static const float EDGE_DEPTH = 0.8;






static const float LAYER_BODY_DEPTH = 8.0;
static const float VEIL_FORWARD = 0.5;


float4 layer_bodies() {
    let thickness = clouds.density_scales * (clouds.max_layer_heights - clouds.min_layer_heights) * (clouds.medium.x + clouds.medium.y);
    return saturate4(thickness / LAYER_BODY_DEPTH);
}





struct RayLight {
    float forward;
    float body;
    float3 later;
    float edge;
    float cos_theta;
};RayLight ray_light(float cos_theta) {
    let lobes = henyey_greenstein(clouds.phase.xy, cos_theta) * float2(1.0 - clouds.phase.z, clouds.phase.z);
    let silver = SILVER_INTENSITY * henyey_greenstein(float2(SILVER_ANISOTROPY), cos_theta).x;
    let octaves = int(clouds.phase.w);
    var later = wp_array_5e570fd9b5(0.0, 0.0, 0.0);
    var contribution = OCTAVE_CONTRIBUTION;
    var anisotropy = OCTAVE_PHASE_ATTENUATION;
    for (var i = 1; i < 4; i++) {
        if (i >= octaves) {
            break;
        }
        later[i - 1] = contribution * phase_function(cos_theta, anisotropy);
        contribution *= OCTAVE_CONTRIBUTION;
        anisotropy *= OCTAVE_PHASE_ATTENUATION;
    }
    let toward = clamp(cos_theta, 0.0, 1.0);
    let toward2 = toward * toward;
    let toward4 = toward2 * toward2;
    return RayLight(
        lobes.x,
        lobes.y + max(silver - lobes.x, 0.0),
        float3(later[0], later[1], later[2]),
        1.0 - toward4 * toward4,
        cos_theta,
    );
}







float edge_ramp(float2 opacity) {
    let span = opacity.y - opacity.x;
    if (span < 1e-3) {
        return clamp(0.5 * (opacity.x + opacity.y) / EDGE_DEPTH, 0.0, 1.0);
    }
    
    let below = min(opacity, float2(EDGE_DEPTH));
    let integral = below * below / (2.0 * EDGE_DEPTH) + max(opacity - EDGE_DEPTH, float2(0.0));
    return clamp((integral.y - integral.x) / span, 0.0, 1.0);
}









float sun_scattering(float optical_depth, float2 opacity, MediaSample media, RayLight ray) {
    let body = dot(layer_bodies(), media.weight);
    let slab = dot(clouds.layer_slabs, media.weight);
    let a = OCTAVE_ATTENUATION;
    let edge = lerp(EDGE_ALBEDO, 1.0, edge_ramp(opacity));
    var later = lerp(1.0, edge, ray.edge) * dot(ray.later, exp(-optical_depth * float3(a, a * a, a * a * a)));
    if (slab > 0.0) {
        later = lerp(later, later_slab_octaves(optical_depth, ray.cos_theta), slab);
    }
    let first = ray.forward * lerp(VEIL_FORWARD, 1.0, body) + body * ray.body;
    return first * exp(-optical_depth) + body * later;
}




static const float3 FLASH_TINT = float3(0.8, 0.87, 1.0);

static const float FLASH_CORE = 60.0;

static const int FLASH_STEPS = 3;


static const float DROPLET_ASYMMETRY = 0.85;




float coarse_extinction(float3 position, float mip_level) {
    let weather = sample_weather(weather_uv(position), length(position) - clouds.sun.w, mip_level, false);
    let density = saturate4(weather.density * clouds.density_scales * layer_density(weather.height_fraction));
    return dot(density, float4(1.0)) * (clouds.medium.x + clouds.medium.y);
}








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


struct OpticalDepth {
    float value;
    float ray_distance;
};OpticalDepth march_optical_depth(float3 origin, float3 direction, int max_iterations, float mip_level, float jitter) {
    let iterations = int(max(0.0, lerp(float(max_iterations + 1), 1.0, mip_level) - jitter));
    if (iterations == 0) {
        
        return OpticalDepth(0.5, 0.0);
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
    return OpticalDepth(optical_depth, ray_distance);
}



struct FrameLight {
    SunSky ground;
    SunSky lowest;
    SunSky highest;
};FrameLight frame_light(float3 camera) {
    let up = normalize(camera);
    
    let radii = clouds.sun.w + max(clouds.heights.xy, float2(0.0));
    return FrameLight(
        key_scalar_irradiance(camera * METER_TO_KM),
        key_scalar_irradiance(up * radii.x * METER_TO_KM),
        key_scalar_irradiance(up * radii.y * METER_TO_KM),
    );
}

SunSky clouds_sun_sky_irradiance(float3 position, float height, FrameLight light) {
    if (clouds.switch(es.w > 0.5)) {
        return key_scalar_irradiance(position * METER_TO_KM);
    }
    let alpha = remap_clamped(height, clouds.heights.x, clouds.heights.y);
    return SunSky(lerp(light.lowest.sun, light.highest.sun, alpha), lerp(light.lowest.skylight, light.highest.skylight, alpha));
}



static const float SLAB_DIFFUSION = 0.1125;







float3 deck_skylight(float3 skylight, float3 sun, ColumnAbove column, float3 surface_normal) {
    let mu = max(dot(clouds.sun.xyz, surface_normal), 0.0);
    let diffused = 1.0 / (1.0 + SLAB_DIFFUSION * column.optical_depth);
    let beam = exp(-column.optical_depth / max(mu, 0.05));
    return max((skylight + sun * mu) * diffused - sun * mu * beam, float3(0.0));
}












static const float GROUND_FILL = 0.1;

float3 radiance_from_ground(float3 position, float3 surface_normal, WeatherSample weather, float mip_level, float jitter, FrameLight light) {
    var optical_depth = 0.0;
    let iterations = int(clouds.secondary.y);
    if (iterations > 0) {
        optical_depth = march_optical_depth(position, -surface_normal, iterations, mip_level, jitter).value;
    } else {
        let extinction = saturate4(weather.density * clouds.density_scales * layer_density(weather.height_fraction)) * (clouds.medium.x + clouds.medium.y);
        let below = weather.height_fraction * (clouds.max_layer_heights - clouds.min_layer_heights);
        optical_depth = GROUND_FILL * dot(extinction, below);
    }
    let ground_albedo = 0.3;
    let ground_irradiance = light.ground.skylight + (1.0 - clouds.medium.z) * light.ground.sun;
    let bounced = ground_albedo * RECIPROCAL_PI * ground_irradiance;
    return bounced * exp(-optical_depth);
}








static const float AMBIENT_FLOOR = 0.4;

float sky_occlusion(WeatherSample weather, MediaSample media) {
    let profile = clamp(dot(weather.density * layer_bodies(), media.weight), 0.0, 1.0);
    return lerp(AMBIENT_FLOOR, 1.0, sqrt(1.0 - profile));
}




float3 sky_light(SunSky irradiance, WeatherSample weather, MediaSample media, ColumnAbove column, float3 surface_normal) {
    let sky_gradient = dot(weather.height_fraction * 0.5 + 0.5, media.weight);
    var skylight = irradiance.skylight * (sky_gradient * sky_occlusion(weather, media));
    if (column.closed > 0.0) {
        skylight = lerp(skylight, deck_skylight(irradiance.skylight, irradiance.sun, column, surface_normal), column.closed);
    }
    return skylight;
}



float sun_optical_depth(float3 position, float height, float3 surface_normal, float mip_level, float jitter, float2 pixel) {
    
    var toward_sun = OpticalDepth(0.5, 0.0);
    if (clouds.experiments.w < 0.5) {
        toward_sun = march_optical_depth(position, clouds.sun.xyz, int(clouds.secondary.x), mip_level, jitter);
    }
    var optical_depth = toward_sun.value;
    if (height < clouds.heights.z) {
        optical_depth += shadow_optical_depth(
            position,
            toward_sun.ray_distance,
            clouds.shadow_map.z * remap_clamped(dot(clouds.sun.xyz, surface_normal), 0.1, 0.0),
            jitter,
            pixel,
        );
    }
    return optical_depth;
}




static const float SPENT_DEPTH = 60.0;








float3 sample_radiance(float3 position, float height, float2 uv, WeatherSample weather, MediaSample media, float mip_level, float jitter, float3 ray_direction, float2 opacity, RayLight ray, FrameLight light, float2 pixel) {
    let irradiance = clouds_sun_sky_irradiance(position, height, light);
    let surface_normal = normalize(position);
    var column = ColumnAbove(0.0, 0.0);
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




static const float SHELL_SAMPLES = 16.0;


static const float FINE_REACH = 600.0;
static const float FINE_DEPTH = 0.35;
static const float FINE_STEP = 8.0;






static const float NEAR_STEP = 20.0;
static const float2 NEAR_STEP_REACH = float2(800.0, 1500.0);




static const float SURFACE_STRIDE = 0.06;
static const float SURFACE_REACH = 12000.0;



float3 cloud_debug_color(float3 position, float height, float mip_level, float jitter, float2 pixel) {
    let mode = int(clouds.experiments.x);
    if (mode == 1) { return float3(1.0); }
    if (mode == 2) {
        let tau = sun_optical_depth(position, height, normalize(position), mip_level, jitter, pixel);
        return float3(exp(-tau));
    }
    let world = planet_to_world(position);
    let cascade = faded_cascade_index(world, jitter);
    if (cascade < 0) { return float3(1.0, 0.0, 1.0); }
    if (mode == 3) {
        let palette = wp_array_cfdd4dbe90(float3(0.1, 1.0, 0.15), float3(0.15, 0.4, 1.0),
            float3(1.0, 0.8, 0.1), float3(0.8, 0.1, 1.0));
        return palette[cascade];
    }
    let uv = shadow_uv(world, cascade);
    if (any(uv < float2(0.0)) || any(uv > float2(1.0))) {
        return float3(1.0, 0.03, 0.0);
    }
    let radius = clouds.shadow_map.z * remap_clamped(dot(clouds.sun.xyz, normalize(position)), 0.1, 0.0);
    
    let border = (radius + 0.5) / clouds.shadow_map.y;
    if (any(uv < float2(border)) || any(uv > float2(1.0 - border))) {
        return float3(1.0, 0.4, 0.0);
    }
    return float3(0.03, 1.0, 0.1);
}

struct CloudMarch {
    float4 color;
    float front_depth;
};CloudMarch march_clouds(float3 ray_origin, float3 ray_direction, float2 ray_near_far, float cos_theta, float jitter, float ray_start_texels_per_pixel, FrameLight light, float2 pixel) {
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
            var radiance: float3 = (float3)0;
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
                pixel,
                );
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

    var result: CloudMarch = (CloudMarch)0;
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


float4 approximate_haze(float3 ray_origin, float3 ray_direction, float max_ray_distance, float cos_theta, float shadow_length, FrameLight light) {
    let camera_height = clouds.camera.w;
    let modulation = remap_clamped(clouds.medium.z, 0.2, 0.4);
    if (camera_height * modulation < 0.0) {
        return float4(0.0);
    }
    let density = modulation * clouds.haze.x * exp(-camera_height * clouds.haze.y);
    if (density < 1e-7) {
        return float4(0.0);
    }
    
    let bottom = clouds.sun.w;
    let normal_at_origin = normalize(ray_origin);
    let normal_at_horizon = (ray_origin - dot(ray_origin, ray_direction) * ray_direction) / bottom;
    let alpha = remap_clamped(dot(normal_at_origin, normal_at_horizon), 0.9, 1.0);
    let normal = lerp(normal_at_origin, normal_at_horizon, alpha);

    
    let angle = max(dot(normal, ray_direction), 1e-5);
    let exponent = angle * clouds.haze.y;
    let linear_term = density / clouds.haze.y / angle;

    
    let exp_term = 1.0 - exp(-max_ray_distance * exponent);
    let shadow_exp_term = 1.0 - exp(-min(max_ray_distance, shadow_length) * exponent);
    let optical_depth = exp_term * linear_term;
    let shadow_optical_depth = max((exp_term - shadow_exp_term) * linear_term, 0.0);
    let transmittance = clamp(1.0 - exp(-optical_depth), 0.0, 1.0);
    let shadow_transmittance = clamp(1.0 - exp(-shadow_optical_depth), 0.0, 1.0);

    var inscatter = light.ground.sun * phase_function(cos_theta, 1.0) * shadow_transmittance;
    inscatter += light.ground.skylight * RECIPROCAL_PI4 * clouds.scattering.x * transmittance;
    inscatter *= clouds.haze.z / (clouds.haze.w + clouds.haze.z);
    return float4(inscatter, transmittance);
}



float4 apply_aerial_perspective(float3 camera, float3 front, float shadow_length, float4 color) {
    let air = sky_radiance_to_point(camera * METER_TO_KM, front * METER_TO_KM, shadow_length * METER_TO_KM);
    return float4(color.rgb * air.transmittance + air.radiance * color.a, color.a);
}



struct RayRanges {
    bool ground;
    float4 first;
    float4 second;
};RayRanges ray_ranges(float3 camera, float3 direction) {
    let spheres = ray_spheres(camera, direction, clouds.sun.w + float4(0.0, clouds.heights.x, clouds.heights.y, clouds.heights.z));
    return RayRanges(ray_intersects_ground(camera, direction), spheres.first, spheres.second);
}



float layers_floor(RayRanges ranges) {
    let to_sea = ranges.first.x;
    return min(select(ranges.first.y < 0.0, to_sea, ranges.first.y), to_sea);
}


float2 clouds_near_far(RayRanges ranges) {
    let camera_height = clouds.camera.w;
    var near_far: float2 = (float2)0;
    if (camera_height < clouds.heights.x) {
        
        if (ranges.ground) {
            near_far = float2(-1.0);
        } else {
            near_far = float2(ranges.second.y, min(ranges.second.z, clouds.march.w));
        }
    } else if (camera_height < clouds.heights.y) {
        
        near_far = float2(clouds.planes.x, select(ranges.ground, layers_floor(ranges), ranges.second.z));
    } else {
        
        near_far = float2(ranges.first.z, select(ranges.ground, layers_floor(ranges), ranges.second.z));
    }
    return near_far;
}


float2 shadow_near_far(RayRanges ranges) {
    let camera_height = clouds.camera.w;
    var near_far: float2 = (float2)0;
    if (camera_height < clouds.heights.z) {
        near_far = float2(clouds.planes.x, select(ranges.ground, ranges.first.x, ranges.second.w));
    } else {
        near_far = float2(ranges.first.w, select(ranges.ground, ranges.first.x, ranges.second.w));
    }
    near_far.y = min(near_far.y, clouds.shafts.z);
    return near_far;
}


float2 haze_near_far(RayRanges ranges) {
    return float2(clouds.planes.x, select(ranges.ground, ranges.first.x, ranges.second.z));
}

func wp_array_5e570fd9b5(a0: float, a1: float, a2: float) -> float[3] { var a: float[3] = {a0, a1, a2}; return a; }
func wp_array_cfdd4dbe90(a0: float3, a1: float3, a2: float3, a3: float3) -> float3[4] { var a: float3[4] = {a0, a1, a2, a3}; return a; }
