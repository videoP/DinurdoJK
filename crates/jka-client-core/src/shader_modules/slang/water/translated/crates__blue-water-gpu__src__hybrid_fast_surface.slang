// WP04 translated source fragment: crates/blue-water-gpu/src/hybrid_fast_surface.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.




struct JkaFastWave {
    float3 normal;
    float foam;
    float variance;
    float jacobian;
    float raw_jacobian;
};JkaFastWave jka_fast_wave_grad(float2 xz, float calm, float2 dx, float2 dy, float fft_detail) {
    let footprint = max(min(length(dx), length(dy)), max(length(dx), length(dy)) / ANISOTROPY);
    let coast = shore_at(xz);

#ifdef JKA_ADAPTIVE_HYBRID

    
    
    
    let span = max(length(dx), length(dy));
    
    
    let fine_share = 1.0 - smoothstep(0.12, 0.7, span);
    var gust = 1.0;
    if (fine_share > 0.001) {
        gust = lerp(1.0, gust_gain(xz, span), fine_share);
    }

#endif

    var slope = float2(0.0);
    var strain = float3(0.0);
    var foam = 0.0;
    var variance = waves.tail.x;
    for (var i = 0; i < CASCADES; i++) {
        let level = log2(max(footprint * waves.texels[i], 1e-6));
        let detail = (1.0 - smoothstep(waves.info.x - 1.0, waves.info.x, level))
            * clamp(fft_detail * float(CASCADES) - float(i), 0.0, 1.0);

#if(def JKA_NINJA_OPEN_SEA

        if (detail <= 0.0)) {
            let kept = coast.scales[i];
            variance += waves.slopes[i] * kept * kept;
            continue;
        }

#endif


#if(def JKA_ADAPTIVE_HYBRID

        if (detail <= 0.0)) {
            
            
            
            let kept = coast.scales[i];
            variance += waves.slopes[i] * kept * kept * gust;
            continue;
        }

#endif

        let copies = scatter(xz, i);
        
        
        let dr = copies_grad(field_derivatives, copies, i, dx / waves.tile[i], dy / waves.tile[i]);
        let er = copies_grad(field_extras, copies, i, dx / waves.tile[i], dy / waves.tile[i]);
        let kept = coast.scales[i];
        let d = mix_zero(dr, copies) * kept;
        let e = mix_mean(er, copies);
        let cross_strain = mix_zero(er, copies).x * kept;

#ifdef JKA_ADAPTIVE_HYBRID

        
        
        slope += d.xy * detail * (1.0 - calm * waves.slick_shares[i]) * sqrt(gust);

#else

        slope += d.xy * detail * (1.0 - calm * waves.slick_shares[i]);

#endif

        strain += float3(d.zw, cross_strain) * detail;
        foam = max(foam, e.y * kept * kept * detail);

#ifdef JKA_ADAPTIVE_HYBRID

        
        
        
        var filtered = max(e.z - dot(d.xy, d.xy), 0.0);
        if (fine_share > 0.001) {
            filtered = lerp(filtered, mix_variance(er, dr, copies), fine_share);
        }
        variance += lerp(waves.slopes[i], filtered, detail) * kept * kept * gust;

#else

        variance += lerp(waves.slopes[i], max(e.z - dot(d.xy, d.xy), 0.0), detail) * kept * kept;

#endif

    }

#if(def JKA_ADAPTIVE_HYBRID

    
    
    
    
    
    if (fine_share > 0.001 && CASCADES > 1)) {
        let finest = CASCADES - 1;
        let level = max(log2(max(footprint * waves.tail.w, 1e-6)), 0.0);
        let shown = (1.0 - smoothstep(waves.info.x - 1.0, waves.info.x, level)) * fine_share;
        if (shown > 0.0) {
            let read = wp_sample_grad(field_derivatives, field_sampler, xz / waves.tail.z + 0.5 / waves.info.z, finest, dx / waves.tail.z, dy / waves.tail.z);
            let kept = coast.scales[finest];
            let still = (1.0 - calm) * sqrt(gust);
            slope += read.xy * shown * still * kept;
            let drawn = -max(1.0 - level / waves.info.x, 0.0) * shown;
            variance += min(waves.slopes[finest], waves.tail.x) * drawn * (1.0 - calm) * gust * kept * kept;
        }
    }
    variance = max(variance, 0.0001);

#endif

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

#if(def JKA_ADAPTIVE_HYBRID





float jka_glint_hash(int2 cell, uint salt)) {
    var h = (asuint(cell.x) * 0x8da6b343u)
        ^ (asuint(cell.y) * 0xd8163841u) ^ (salt * 0xcb1ab31fu);
    h ^= h >> 16u;
    h *= 0x7feb352du;
    h ^= h >> 15u;
    h *= 0x846ca68bu;
    h ^= h >> 16u;
    return (float(h >> 8u) + 0.5) / 16777216.0;
}

float jka_glint_cell(float2 xz, float size, float probability, float time) {
    let cell = int2(floor(xz / size));
    let clock = time * 2.5 + jka_glint_hash(cell, 17u);
    let slot = int(floor(clock));
    
    
    let a = select(jka_glint_hash(cell, asuint(slot) * 977u + 31u) < probability, 1.0, 0.0);
    let b = select(jka_glint_hash(cell, asuint(slot + 1) * 977u + 31u) < probability, 1.0, 0.0);
    return lerp(a, b, smoothstep(0.0, 1.0, frac(clock)));
}

float jka_cheap_glints(float2 xz, float pixel_area, float time) {
    
    
    
    let span = sqrt(max(pixel_area, 1e-10));
    let lod = log2(max(span, 0.0009765625));
    let size = exp2(floor(lod));
    let probability = clamp(0.10 + 0.014 * max(lod, 0.0), 0.10, 0.23);
    let a = jka_glint_cell(xz, size, probability, time);
    let b = jka_glint_cell(xz, size * 2.0, probability, time);
    let draw = lerp(a, b, smoothstep(0.0, 1.0, frac(lod)));
    
    
    
    
    let strength = 0.26 / (1.0 + 0.30 * span);
    return 1.0 + strength * (draw / probability - 1.0);
}

#endif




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

#ifdef JKA_NINJA_WAVE_CLIPMAP

    let wp_sample_value = ninja_cached_wave(xz, wake.slick, ddx(xz), ddy(xz), ninja_host.detail.y);

#else


#ifdef JKA_NINJA_OPEN_SEA

    let wave_detail = ninja_host.detail.y;

#else

    let wave_detail = 1.0;

#endif

    let wp_sample_value = jka_fast_wave_grad(xz, wake.slick, ddx(xz), ddy(xz), wave_detail);

#endif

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

#ifdef JKA_NINJA_OPEN_SEA

    alpha = lerp(alpha, max(alpha, 0.3), ninja_wake_foam);

#endif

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

#ifdef JKA_NINJA_REDUCED

    var highlight_hit = false;

#endif


#ifdef JKA_FAST_SSR

    let to_view = camera.view;
    let traced = screen_space_reflection(scene_color, wake_sampler, scene_depth,
        (to_view * float4(curved(wp_input.world), 1.0)).xyz,
        (to_view * float4(direction, 0.0)).xyz, surface.reflections.x > 0.5,
        surface.reflections.y, REFLECTION_STEPS,
        (to_view * float4(up, 0.0)).xyz, alpha, TRACE_BELOW);
    reflected = lerp(sky, traced.color, traced.confidence);

#ifdef JKA_NINJA_REDUCED

    highlight_hit = traced.confidence > 0.05;

#endif


#endif


#ifdef JKA_NINJA_REDUCED

    let pixel = ninja_coarse_scene_pixel(wp_input.clip.xy);

#else

    let pixel = int2(wp_input.clip.xy);

#endif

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

#ifdef JKA_NINJA_OPEN_SEA

    deep.r += max(deep.g, deep.b) * ninja_host.detail.w;

#endif

    let bent = jka_refracted_scene(wp_input.world, -view, up, 1.0 / 1.333, column * 2.0, true);
    let transmitted = select(bent.a >= 0.0, bent.rgb, wp_load(scene_color, pixel, 0).rgb);
    let through = select(bent.a >= 0.0, bent.a, column);
    let body = water_body(transmitted, deep, column_transmittance(attenuation, backscatter, through, view));
    let water = lerp(body, reflected, reflectance);
    let stretch = surface.foam.x * 2.0 + 1.0;
    var patterns = jka_fast_patterns(xz, stretch, sun_direction);

#if(def JKA_NINJA_OPEN_SEA

    if (ninja_host.detail.z > 0.5)) {
        let heading = float2(cos(waves.sea.z), sin(waves.sea.z));
        let uv = float2(dot(xz, heading) / stretch, dot(xz, float2(-heading.y, heading.x))) / 40.0;
        let density = wp_sample(ninja_flow, ninja_repeat, uv).b;
        
        
        
        let lace = 0.50 * smoothstep(0.0, 0.006, density)
            + 0.25 * smoothstep(0.006, 0.030, density)
            + 0.15 * smoothstep(0.030, 0.065, density)
            + 0.10 * smoothstep(0.065, 0.42, density);
        patterns.pattern.r = lace;
        patterns.streaks = lace;
    }

#endif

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

#ifdef JKA_ADAPTIVE_HYBRID

    
    
    
    
    
    let grid_dx = ddx(xz);
    let grid_dy = ddy(xz);
    let pixel_area = abs(grid_dx.x * grid_dy.y - grid_dx.y * grid_dy.x);
    if (sun_intensity > 0.0 && sun_direction.y > 0.0 && beam > 0.0) {
        sun *= jka_cheap_glints(xz, pixel_area, waves.wind.z);
    }

#endif

    var above = water + sun;
    above = foam_over(above, water, foam_light * surface.surface_foam.rgb * thin_foam(absorption), reflected, reflectance, windrows);
    above = lerp(above, foam_light * lerp(surface.crest_foam.rgb, surface.shoreline_foam.rgb, shore_foam), clamp(foam, 0.0, 1.0));

#ifdef JKA_NINJA_OPEN_SEA

    
    
    above = lerp(above, foam_light * float3(jka_admission), ninja_wake_foam);
    foam = max(foam, ninja_wake_foam); 

#endif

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

#ifdef JKA_NINJA_REDUCED

    let glint = dot(sun, float3(0.2126, 0.7152, 0.0722));
    let salient = highlight_hit || bent.a >= 0.0 || max(foam, windrows) > 0.12 || glint > 0.035;
    return float4(color, select(salient, 2.0, 1.0));

#else

    return float4(color, 1.0);

#endif

}


