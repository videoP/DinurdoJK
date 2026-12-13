
[shader("fragment")]
[[vk::location(0)]] float4 fragment(VertexOut wp_input, bool front : SV_IsFrontFace) : SV_Target0 {
    if (!jka_water_contains(wp_input.grid)) { discard; }
    let jka_admission = jka_water_sky_admission(wp_input.grid);
    let xz = wp_input.grid;
    let footprint = max(length(ddx(xz)), length(ddy(xz)));
    let wake = wp_naval_ocean_wake_wake_surface(xz, wp_input.world, footprint);
    let wave_detail = 1.0;
    let wp_sample_value = jka_fast_wave_grad(xz, wake.slick, ddx(xz), ddy(xz), wave_detail);
    let to_camera = wp_naval_camera_camera.position.xyz - wp_input.world;
    let distance = max(length(to_camera), 1e-5);
    let view = to_camera / distance;
    let pixel_size = distance * 2.0 * wp_naval_camera_camera.tan_half_fov_y * wp_naval_camera_camera.viewport.w / sqrt(max(abs(view.y), 0.05));
    let rain = wp_naval_ocean_rain_rain_surface(xz, wp_naval_ocean_waves_waves.wind.z, surface.weather.x, pixel_size);
    let wake_slope = -wake.normal.xz / max(wake.normal.y, 0.05) + jka_player_interaction(xz).yz;
    var up = normalize(wp_sample_value.normal - float3(wake_slope.x + rain.slope.x, 0.0,
        wake_slope.y + rain.slope.y) * abs(wp_sample_value.normal.y));
    if (dot(up, view) < 0.0) { up = -up; }
    var alpha = clamp(sqrt(max(wp_sample_value.variance + rain.variance + wake.variance, 0.0025)), 0.05, 0.6);
    let reflectance = 0.02 + 0.98 * pow(1.0 - max(dot(up, view), 0.0), 5.0);
    let direction = reflect(-view, up);
    let sun_direction = sky_env.light_direction;
    let sun_intensity = sky_env.light_intensity;
    let sun_radiance = sky_env.light_color * sun_intensity * jka_admission;
    let shadow = wp_naval_shadow_water_sun_shadow(wp_input.world, uint(surface.shadows.x)) * wp_naval_clouds_shadow_cloud_shadow(cloud_map, cloud_sampler, cloud_params, wp_input.world);
    let lit = lerp(1.0, shadow, clamp(sun_intensity / 2.0, 0.0, 1.0));
    let beam = clamp((shadow - CLOUD_SHADOW_FLOOR) / (1.0 - CLOUD_SHADOW_FLOOR), 0.0, 1.0);
    let daylight = wp_naval_ocean_sky_environment_env_irradiance(sky_atlas, sky_sampler, sky_env, float3(0.0, 1.0, 0.0));
    
    
    
    let sky = wp_naval_ocean_sky_environment_env_radiance(sky_atlas, sky_sampler, sky_env,
        normalize(float3(direction.x, max(direction.y, 0.0), direction.z)), alpha)
        * (jka_admission * jka_hybrid.breaker.w);
    var reflected = sky;
    let to_view = wp_naval_camera_camera.view;
    let traced = wp_naval_ocean_screen_reflection_screen_space_reflection(scene_color, wp_naval_ocean_wake_wake_sampler, scene_depth,
        (to_view * float4(wp_naval_camera_curved(wp_input.world), 1.0)).xyz,
        (to_view * float4(direction, 0.0)).xyz, surface.reflections.x > 0.5,
        surface.reflections.y, REFLECTION_STEPS,
        (to_view * float4(up, 0.0)).xyz, alpha, wp_naval_ocean_reflection_TRACE_BELOW);
    reflected = lerp(sky, traced.color, traced.confidence);
    let pixel = int2(wp_input.clip.xy);
    let depth = wp_load(scene_depth, pixel, 0);
    let scene_view_z = -wp_naval_camera_camera.near * wp_naval_camera_camera.far / (depth * (wp_naval_camera_camera.far - wp_naval_camera_camera.near) + wp_naval_camera_camera.near);
    let ray_view_z = (wp_naval_camera_camera.view * float4(-view, 0.0)).z;
    let receiver_range = scene_view_z / min(ray_view_z, -1e-4);
    let column = select(depth <= 0.0 || receiver_range + 0.03 < distance, OPEN_DEEP, max(receiver_range - distance, 0.0));
    let optics = wp_naval_ocean_water_properties_sample_water(surface.water, xz, surface.absorption.rgb);
    let absorption = optics.absorption;
    let backscatter = optics.backscatter;
    let attenuation = select(surface.water.absorption.w > 0.5, wp_naval_ocean_water_properties_water_beam(optics) - backscatter, absorption);
    var deep = wp_naval_ocean_water_body_upwelling(wp_naval_ocean_water_body_subsurface_reflectance(absorption, backscatter), sun_direction, sun_radiance, daylight, lit)
        * (surface.transmission.rgb / float3(0.06662593864377289,0.0953074666309647,0.1119324278369056));
    let bent = jka_refracted_scene(wp_input.world, -view, up, 1.0 / 1.333, column * 2.0, true);
    let transmitted = select(bent.a >= 0.0, bent.rgb, wp_load(scene_color, pixel, 0).rgb);
    let through = select(bent.a >= 0.0, bent.a, column);
    let body = wp_naval_ocean_water_body_water_body(transmitted, deep, wp_naval_ocean_water_body_column_transmittance(attenuation, backscatter, through, view));
    let water = lerp(body, reflected, reflectance);
    let stretch = surface.foam.x * 2.0 + 1.0;
    var patterns = jka_fast_patterns(xz, stretch, sun_direction);
    let pattern = patterns.pattern;
    let blur = patterns.blur;
    let foam_light = wp_naval_ocean_foam_foam_radiance(daylight / 3.14159265359, sun_radiance, up, sun_direction, lit);
    var crest_cover = wp_sample_value.foam;
    if (jka_hybrid.breaker.x > 2.5) {
        crest_cover = max(crest_cover, jka_crest_spilling_cue(wp_sample_value.raw_jacobian, wp_input.world.y, wp_naval_ocean_waves_waves.sea.x));
    }
    let cover = max(crest_cover * surface.crest_foam.a, wake.foam);
    var crest_foam = wp_naval_ocean_foam_foam_share(cover, pattern.r, blur, 0.08);
    let breakers = wp_naval_ocean_waves_surf_at(wp_input.world.xz, footprint, footprint).x;
    if (breakers > 0.0) {
        crest_foam = max(crest_foam, wp_naval_ocean_foam_foam_share(breakers, pattern.r, blur, SURF_EDGE) * surface.crest_foam.a);
    }
    let shore_foam = wp_naval_ocean_foam_foam_share(pow(1.0 - smoothstep(0.0, SHORE_DEPTH, column), 2.0) * SHORE_COVER,
        pattern.r, blur, SHORE_EDGE) * surface.shoreline_foam.a;
    let windrow = wp_naval_ocean_foam_windrow_opacity(surface.foam.y, patterns.lines, max(surface.foam.z, 0.001),
        patterns.gather, pattern.r, patterns.streaks, max(blur, patterns.streaks_blur), wp_sample_value.jacobian);
    
    
    let old = wp_sample_grad(wp_naval_ocean_waves_field_displacement, wp_naval_ocean_waves_field_sampler, wp_naval_ocean_waves_field_uv(xz, 1), 1, ddx(xz) / wp_naval_ocean_waves_waves.tile.y, ddy(xz) / wp_naval_ocean_waves_waves.tile.y).w;
    let wind = wp_naval_ocean_waves_waves.wind.xy;
    let patches = wp_naval_ocean_noise_value_noise(float2(dot(xz, wind) / STREAK_PATCH_ALONG,
        dot(xz, float2(-wind.y, wind.x)) / STREAK_PATCH_ACROSS), 907u);
    let streaks = wp_naval_ocean_foam_gale_streaks(old * smoothstep(0.25, 0.6, patches), patterns.streaks, pattern.r,
        max(blur, patterns.streaks_blur), 0.5);
    let windrows = clamp(max(windrow, streaks) * surface.crest_foam.a * jka_hybrid.breaker.y, 0.0, 1.0);
    var foam = clamp(max(crest_foam, shore_foam) * jka_hybrid.breaker.y, 0.0, 1.0);
    var sun = jka_fast_sun(up, view, sun_direction, sun_radiance, alpha) * beam;
    
    
    
    
    
    let grid_dx = ddx(xz);
    let grid_dy = ddy(xz);
    let pixel_area = abs(grid_dx.x * grid_dy.y - grid_dx.y * grid_dy.x);
    if (sun_intensity > 0.0 && sun_direction.y > 0.0 && beam > 0.0) {
        sun *= jka_cheap_glints(xz, pixel_area, wp_naval_ocean_waves_waves.wind.z);
    }
    var above = water + sun;
    above = wp_naval_ocean_foam_foam_over(above, water, foam_light * surface.surface_foam.rgb * wp_naval_ocean_foam_thin_foam(absorption), reflected, reflectance, windrows);
    above = lerp(above, foam_light * lerp(surface.crest_foam.rgb, surface.shoreline_foam.rgb, shore_foam), clamp(foam, 0.0, 1.0));
    var color = jka_surface_legacy_fog(apply_fog(above, wp_input.world), wp_input.world);
    let submerged = select(jka_hybrid.breaker.x > 0.5, surface.pigment.w > 1.5, surface.pigment.w > 0.5 && wp_load(underwater_probe, int2(0, 0), 0).g > 0.0);
    if (!front && submerged) {
        let pigment = select(surface.water.absorption.w > 0.5, wp_naval_ocean_water_properties_water_pigment(optics, surface.absorption.rgb, surface.pigment.rgb), surface.pigment.rgb);
        color = underside(view, -up, pigment, select(surface.water.absorption.w > 0.5, wp_naval_ocean_water_properties_water_beam(optics), absorption), sun_direction, sky_env.light_color);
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
