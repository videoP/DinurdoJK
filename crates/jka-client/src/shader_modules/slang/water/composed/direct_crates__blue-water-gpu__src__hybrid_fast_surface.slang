// WP04 source candidate, offline assembled before translation.
// Direct declaration candidate; host composition must be matched
#include "../translated/wp04_compat.slang"





struct JkaFastWave {
    float3 normal;
    float foam;
    float variance;
    float jacobian;
    float raw_jacobian;
};JkaFastWave jka_fast_wave_grad(float2 xz, float calm, float2 dx, float2 dy, float fft_detail) {
    let footprint = max(min(length(dx), length(dy)), max(length(dx), length(dy)) / ANISOTROPY);
    let coast = shore_at(xz);
    var slope = float2(0.0);
    var strain = float3(0.0);
    var foam = 0.0;
    var variance = waves.tail.x;
    for (var i = 0; i < CASCADES; i++) {
        let level = log2(max(footprint * waves.texels[i], 1e-6));
        let detail = (1.0 - smoothstep(waves.info.x - 1.0, waves.info.x, level))
            * clamp(fft_detail * float(CASCADES) - float(i), 0.0, 1.0);
        let copies = scatter(xz, i);
        
        
        let dr = copies_grad(field_derivatives, copies, i, dx / waves.tile[i], dy / waves.tile[i]);
        let er = copies_grad(field_extras, copies, i, dx / waves.tile[i], dy / waves.tile[i]);
        let kept = coast.scales[i];
        let d = mix_zero(dr, copies) * kept;
        let e = mix_mean(er, copies);
        let cross_strain = mix_zero(er, copies).x * kept;
        slope += d.xy * detail * (1.0 - calm * waves.slick_shares[i]);
        strain += float3(d.zw, cross_strain) * detail;
        foam = max(foam, e.y * kept * kept * detail);
        variance += lerp(waves.slopes[i], max(e.z - dot(d.xy, d.xy), 0.0), detail) * kept * kept;
    }
    slope = slope * jka_hybrid.motion_mix.z + jka_hybrid_slope(xz);
    let raw_strain = strain * jka_hybrid.motion_mix.z + jka_hybrid_strain(xz);
    strain = raw_strain * jka_hybrid_crest_scale();
    var raw_jacobian = 1.0;
    if (jka_hybrid.breaker.x > 2.5) { raw_jacobian = jka_crest_jacobian(raw_strain); }
    let xx = 1.0 + strain.x;
    let zz = 1.0 + strain.y;
    let determinant = xx * zz - strain.z * strain.z;
    let normal = normalize(float3(-(zz * slope.x - strain.z * slope.y),
        determinant, -(xx * slope.y - strain.z * slope.x)) + float3(0.0, 1e-6, 0.0));
    return JkaFastWave(normal, foam / clamp(determinant, FOAM_JACOBIAN_MIN, FOAM_JACOBIAN_MAX), variance, determinant, raw_jacobian);
}




float3 jka_fast_sun(float3 up, float3 view, float3 light, float3 radiance, float alpha) {
    let half_vector = normalize(light + view + float3(0.0, 1e-6, 0.0));
    let nv = max(dot(up, view), 0.00002);
    let nl = max(dot(up, light), 0.00002);
    let nh = max(dot(up, half_vector), 0.0);
    let a2 = alpha * alpha;
    let denominator = nh * nh * (a2 - 1.0) + 1.0;
    let distribution = a2 / max(3.14159265359 * denominator * denominator, 1e-6);
    let visibility = 2.0 * nl / max(nl * sqrt(a2 + (1.0 - a2) * nv * nv)
        + nv * sqrt(a2 + (1.0 - a2) * nl * nl), 1e-5);
    let fresnel = 0.02 + 0.98 * pow(1.0 - nv, 5.0);
    
    
    return radiance * (fresnel * distribution * visibility * 0.25 * nv / (nv + 0.025));
}

FoamPatterns jka_fast_patterns(float2 xz, float stretch, float3 sun) {
    if (jka_hybrid.breaker.z > 0.5) {
        return foam_patterns(foam_map, foam_sampler, surface.foam.z, xz, waves.sea.z, stretch, sun);
    }
    let heading = float2(cos(waves.sea.z), sin(waves.sea.z));
    let uv = float2(dot(xz, heading) / stretch, dot(xz, float2(-heading.y, heading.x))) / 40.0;
    let pattern = wp_sample(foam_map, foam_sampler, uv);
    let blur = smoothstep(0.5, 3.0, max(length(ddx(uv)), length(ddy(uv))) * 512.0);
    return FoamPatterns(pattern, blur, pattern.r, blur, pattern.b, pattern.g, pattern, blur, pattern.a);
}

[shader("fragment")]
[[vk::location(0)]] float4 fragment(VertexOut wp_input, bool front : SV_IsFrontFace) : SV_Target0 {
    let xz = wp_input.grid;
    let footprint = max(length(ddx(xz)), length(ddy(xz)));
    let wake = wake_surface(xz, wp_input.world, footprint);
    let wave_detail = 1.0;
    let wp_sample_value = jka_fast_wave_grad(xz, wake.slick, ddx(xz), ddy(xz), wave_detail);
    let to_camera = camera.position.xyz - wp_input.world;
    let distance = max(length(to_camera), 1e-5);
    let view = to_camera / distance;
    let pixel_size = distance * 2.0 * camera.tan_half_fov_y * camera.viewport.w / sqrt(max(abs(view.y), 0.05));
    let rain = rain_surface(xz, waves.wind.z, surface.weather.x, pixel_size);
    let wake_slope = -wake.normal.xz / max(wake.normal.y, 0.05) + jka_player_interaction(xz).yz;
    var up = normalize(wp_sample_value.normal - float3(wake_slope.x + rain.slope.x, 0.0,
        wake_slope.y + rain.slope.y) * abs(wp_sample_value.normal.y));
    if (dot(up, view) < 0.0) { up = -up; }
    var alpha = clamp(sqrt(max(wp_sample_value.variance + rain.variance + wake.variance, 0.0025)), 0.05, 0.6);
    let reflectance = 0.02 + 0.98 * pow(1.0 - max(dot(up, view), 0.0), 5.0);
    let direction = reflect(-view, up);
    let sun_direction = sky_env.light_direction;
    let sun_intensity = sky_env.light_intensity;
    let sun_radiance = sky_env.light_color * sun_intensity;
    let shadow = water_sun_shadow(wp_input.world, uint(surface.shadows.x)) * cloud_shadow(cloud_map, cloud_sampler, cloud_params, wp_input.world);
    let lit = lerp(1.0, shadow, clamp(sun_intensity / 2.0, 0.0, 1.0));
    let beam = clamp((shadow - CLOUD_SHADOW_FLOOR) / (1.0 - CLOUD_SHADOW_FLOOR), 0.0, 1.0);
    let daylight = env_irradiance(sky_atlas, sky_sampler, sky_env, float3(0.0, 1.0, 0.0));
    
    
    
    let sky = env_radiance(sky_atlas, sky_sampler, sky_env,
        normalize(float3(direction.x, max(direction.y, 0.0), direction.z)), alpha)
        * (jka_admission * jka_hybrid.breaker.w);
    var reflected = sky;
    let pixel = int2(wp_input.clip.xy);
    let depth = wp_load(scene_depth, pixel, 0);
    let scene_view_z = -camera.near * camera.far / (depth * (camera.far - camera.near) + camera.near);
    let ray_view_z = (camera.view * float4(-view, 0.0)).z;
    let receiver_range = scene_view_z / min(ray_view_z, -1e-4);
    let column = select(depth <= 0.0 || receiver_range + 0.03 < distance, OPEN_DEEP, max(receiver_range - distance, 0.0));
    let optics = sample_water(surface.water, xz, surface.absorption.rgb);
    let absorption = optics.absorption;
    let backscatter = optics.backscatter;
    let attenuation = select(surface.water.absorption.w > 0.5, water_beam(optics) - backscatter, absorption);
    var deep = upwelling(subsurface_reflectance(absorption, backscatter), sun_direction, sun_radiance, daylight, lit)
        * (surface.transmission.rgb / JKA_FAST_TRANSMISSION);
    let bent = jka_refracted_scene(wp_input.world, -view, up, 1.0 / 1.333, column * 2.0, true);
    let transmitted = select(bent.a >= 0.0, bent.rgb, wp_load(scene_color, pixel, 0).rgb);
    let through = select(bent.a >= 0.0, bent.a, column);
    let body = water_body(transmitted, deep, column_transmittance(attenuation, backscatter, through, view));
    let water = lerp(body, reflected, reflectance);
    let stretch = surface.foam.x * 2.0 + 1.0;
    var patterns = jka_fast_patterns(xz, stretch, sun_direction);
    let pattern = patterns.pattern;
    let blur = patterns.blur;
    let foam_light = foam_radiance(daylight / 3.14159265359, sun_radiance, up, sun_direction, lit);
    var crest_cover = wp_sample_value.foam;
    if (jka_hybrid.breaker.x > 2.5) {
        crest_cover = max(crest_cover, jka_crest_spilling_cue(wp_sample_value.raw_jacobian, wp_input.world.y, waves.sea.x));
    }
    let cover = max(crest_cover * surface.crest_foam.a, wake.foam);
    var crest_foam = foam_share(cover, pattern.r, blur, 0.08);
    let breakers = surf_at(wp_input.world.xz, footprint, footprint).x;
    if (breakers > 0.0) {
        crest_foam = max(crest_foam, foam_share(breakers, pattern.r, blur, SURF_EDGE) * surface.crest_foam.a);
    }
    let shore_foam = foam_share(pow(1.0 - smoothstep(0.0, SHORE_DEPTH, column), 2.0) * SHORE_COVER,
        pattern.r, blur, SHORE_EDGE) * surface.shoreline_foam.a;
    let windrow = windrow_opacity(surface.foam.y, patterns.lines, max(surface.foam.z, 0.001),
        patterns.gather, pattern.r, patterns.streaks, max(blur, patterns.streaks_blur), wp_sample_value.jacobian);
    
    
    let old = wp_sample_grad(field_displacement, field_sampler, field_uv(xz, 1), 1, ddx(xz) / waves.tile.y, ddy(xz) / waves.tile.y).w;
    let wind = waves.wind.xy;
    let patches = value_noise(float2(dot(xz, wind) / STREAK_PATCH_ALONG,
        dot(xz, float2(-wind.y, wind.x)) / STREAK_PATCH_ACROSS), 907u);
    let streaks = gale_streaks(old * smoothstep(0.25, 0.6, patches), patterns.streaks, pattern.r,
        max(blur, patterns.streaks_blur), 0.5);
    let windrows = clamp(max(windrow, streaks) * surface.crest_foam.a * jka_hybrid.breaker.y, 0.0, 1.0);
    var foam = clamp(max(crest_foam, shore_foam) * jka_hybrid.breaker.y, 0.0, 1.0);
    var sun = jka_fast_sun(up, view, sun_direction, sun_radiance, alpha) * beam;
    var above = water + sun;
    above = foam_over(above, water, foam_light * surface.surface_foam.rgb * thin_foam(absorption), reflected, reflectance, windrows);
    above = lerp(above, foam_light * lerp(surface.crest_foam.rgb, surface.shoreline_foam.rgb, shore_foam), clamp(foam, 0.0, 1.0));
    var color = jka_surface_legacy_fog(apply_fog(above, wp_input.world), wp_input.world);
    let submerged = select(jka_hybrid.breaker.x > 0.5, surface.pigment.w > 1.5, surface.pigment.w > 0.5 && wp_load(underwater_probe, int2(0, 0), 0).g > 0.0);
    if (!front && submerged) {
        let pigment = select(surface.water.absorption.w > 0.5, water_pigment(optics, surface.absorption.rgb, surface.pigment.rgb), surface.pigment.rgb);
        color = underside(view, -up, pigment, select(surface.water.absorption.w > 0.5, water_beam(optics), absorption), sun_direction, sky_env.light_color);
        let mirror = jka_underwater_reflection(wp_input.world, view, up);
        color = lerp(color, mirror.rgb, mirror.a);
        let window_scene = jka_refracted_scene(wp_input.world, -view, up, 1.333, 100.0, false);
        let window_ray = refract(-view, up, 1.333);
        if (window_scene.a >= 0.0) {
            color += (window_scene.rgb - sky_reflection(window_ray, 0.0)) * WINDOW_GAIN * (1.0 - water_fresnel(max(dot(window_ray, -up), 0.0)));
        }
    }
    return float4(color, 1.0);
}


