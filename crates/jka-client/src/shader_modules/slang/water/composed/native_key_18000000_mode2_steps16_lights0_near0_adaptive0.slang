// WP04 source candidate, offline assembled before translation.
// Source-key specialization: cost mask, pixel scale, reflection steps, light and pass selection; no runtime superset branch
#include "../translated/wp04_compat.slang"
#include "djk_shared/water__native_surface_common_210ac6479eff.slang"
#include "djk_shared/water__wp_naval_ocean_foam_foam_blur_afee2003ffab.slang"
#include "djk_shared/water__native_surface_common_c22b6d4cac87.slang"
#include "djk_shared/water__wp_naval_ocean_reflection_footprint_variance_1024cc2f2fd0.slang"
#include "djk_shared/water__native_key_18000000_common_03.slang"

struct WaveSample {
    float3 jka_normal;
    float jka_raw_jacobian;
    float2 slope;
    float jacobian;
    float foam;
    float fresh;
    float foam_soft;
    float whitecap_share;
    float bubbles;
    float slope_variance;
    float unresolved_variance;
    float2 breakers;
};WaveSample wave_surface(float2 xz, float calm, float2 at) {
    
    let ddx = (0.25 * ddx(xz));
    let ddy = (0.25 * ddy(xz));
    let across = length(ddx);
    let down = length(ddy);
    let footprint = max(min(across, down), max(across, down) / ANISOTROPY);
    let wide = max(across, down);
    let wind = wp_naval_ocean_waves_waves.wind.xy;
    let crestward = float2(-wind.y, wind.x);
    let grazing = smoothstep(ANISOTROPY / 2.0, ANISOTROPY, wide / max(min(across, down), 1e-6));
    let gain = gust_gain(xz, wide);
    let top = wp_naval_ocean_waves_waves.info.x;
    let shore = wp_naval_ocean_waves_shore_at(xz);
    
    var hulls = wp_naval_ocean_waves_HullSurface(float2(0.0), float3(0.0), float2(0.0), 0.0);
    if (wp_naval_ocean_waves_hull_sea_active()) {
        hulls = wp_naval_ocean_waves_hull_surface(xz, at, footprint, shore);
    }
    var slope = float2(0.0);
    var strain = float3(0.0);
    var foam = 0.0;
    var fresh = 0.0;
    var foam_soft = 0.0;
    var bubbles = 0.0;
    let still = 1.0 - calm;
    var variance = wp_naval_ocean_waves_waves.tail.x * still * gain;
    var unresolved = wp_naval_ocean_waves_waves.tail.y * still * gain;
    for (var i = 0; i < CASCADES; i++) {
        let tile = wp_naval_ocean_waves_waves.tile[i];
        let copies = wp_naval_ocean_waves_scatter(xz, i);
        
        let level = log2(footprint * wp_naval_ocean_waves_waves.texels[i]);
        let detail = 1.0 - smoothstep(top - 1.0, top, level);
        
        let statistical = (1.0 - smoothstep(SETTLE_FULL, STATS_START, wp_naval_ocean_waves_waves.slope_lengths[i] / max(wide, 1e-3))) * grazing;
        var read_derivatives = wp_naval_ocean_waves_Copies(float4(0.0), float4(0.0), float4(0.0));
        if (statistical < 1.0) {
            read_derivatives = wp_naval_ocean_waves_copies_grad(wp_naval_ocean_waves_field_derivatives, copies, i, ddx / tile, ddy / tile);
        }
        let read_extras = wp_naval_ocean_waves_copies_grad(wp_naval_ocean_waves_field_extras, copies, i, ddx / tile, ddy / tile);
        
        
        let kept = shore.scales[i];
        let derivatives = wp_naval_ocean_waves_mix_zero(read_derivatives, copies) * (kept * (1.0 - statistical));
        let means = wp_naval_ocean_waves_mix_mean(read_extras, copies) * float4(1.0, kept * kept, 1.0, kept * kept);
        let extras = float4(wp_naval_ocean_waves_mix_zero(read_extras, copies).x * (kept * (1.0 - statistical)), means.y, means.z, means.w);
        
        let crests = select(i > 0, smoothstep(GATE_NONE, GATE_FULL, -(strain.x + strain.y) * wp_naval_ocean_waves_waves.gates[i]), 1.0);
        let shown = crests * wp_naval_ocean_waves_breaking_group(xz, extras.y, extras.w, i) * detail;
        foam = max(foam, extras.y * shown);
        fresh = max(fresh, extras.w * shown);
        
        var spread = means;
        var spread_shown = shown;
        if (statistical < 1.0) {
            let read_spread = wp_naval_ocean_waves_mix_mean(wp_naval_ocean_waves_copies_grad(wp_naval_ocean_waves_field_extras, copies, i, crestward * max(wide, CREST_SPREAD) / tile,
                wind * max(wide, CROSS_SPREAD) / tile), copies) * (kept * kept);
            spread = lerp(read_spread, means, statistical);
            spread_shown = crests * wp_naval_ocean_waves_breaking_group(xz, spread.y, spread.w, i) * detail;
        }
        bubbles = max(bubbles, spread.w * spread_shown);
        foam_soft = max(foam_soft, spread.y * spread_shown);
        let roughened = 1.0 + (gain - 1.0) * wp_naval_ocean_waves_waves.gust_shares[i];
        let stilled = 1.0 - calm * wp_naval_ocean_waves_waves.slick_shares[i];
        slope += derivatives.xy * detail * stilled * sqrt(roughened);
        strain += float3(derivatives.zw, extras.x) * detail;
        let filtered = wp_naval_ocean_waves_mix_variance(read_extras, read_derivatives, copies);
        
        let share = wp_naval_ocean_waves_waves.slope_lengths[i] / max(wide, 1e-3);
        let settled = lerp(filtered, wp_naval_ocean_waves_waves.slopes[i] * max(1.0 - share * (1.0 - statistical), 0.0), (1.0 - smoothstep(SETTLE_FULL, SETTLE_START, share)) * grazing);
        let cascade_variance = lerp(wp_naval_ocean_waves_waves.slopes[i], settled, detail) * stilled * roughened * kept * kept;
        variance += cascade_variance;
        unresolved += cascade_variance;
        
        if (i == 0) {
            slope += hulls.slope * detail;
            strain += hulls.strain * detail;
        }
    }
    
    var jka_raw_jacobian = 1.0;
    if (jka_hybrid.breaker.x > 0.5) {
        
        
        slope = slope * jka_hybrid.motion_mix.z + jka_hybrid_slope(xz);
        let jka_raw_strain = strain * jka_hybrid.motion_mix.z + jka_hybrid_strain(xz);
        if (jka_hybrid.breaker.x > 2.5) { jka_raw_jacobian = jka_crest_jacobian(jka_raw_strain); }
        strain = jka_raw_strain * jka_hybrid_crest_scale();
    }
    let xx = strain.x + 1.0;
    let zz = strain.y + 1.0;
    let cross_strain = strain.z;
    let jacobian = xx * zz - cross_strain * cross_strain;
    let world = float2(zz * slope.x - cross_strain * slope.y, xx * slope.y - cross_strain * slope.x) / max(jacobian, MIN_JACOBIAN);
    
    var ripple_slope = float2(0.0);
    var ripple_variance = 0.0;
    var ripple_unresolved = 0.0;
    if (CASCADES > 1) {
        let finest = CASCADES - 1;
        let ripple_level = max(log2(footprint * wp_naval_ocean_waves_waves.tail.w), 0.0);
        let ripple_shown = 1.0 - smoothstep(top - 1.0, top, ripple_level);
        let read = wp_sample_bias(wp_naval_ocean_waves_field_derivatives, wp_naval_ocean_waves_field_sampler, xz / wp_naval_ocean_waves_waves.tail.z + 0.5 / wp_naval_ocean_waves_waves.info.z, finest, -2.0);
        let drawn = -max(1.0 - ripple_level / top, 0.0) * ripple_shown;
        let kept = shore.scales[finest];
        ripple_slope = read.xy * ripple_shown * still * sqrt(gain) * kept;
        ripple_variance = min(wp_naval_ocean_waves_waves.slopes[finest], wp_naval_ocean_waves_waves.tail.x) * drawn * still * gain * kept * kept;
        ripple_unresolved = min(wp_naval_ocean_waves_waves.slopes[finest], wp_naval_ocean_waves_waves.tail.y) * drawn * still * gain * kept * kept;
    }
    
    let surf_cover = wp_naval_ocean_waves_surf_at(at, wide, footprint);
    bubbles = max(bubbles, surf_cover.x);
    
    let gathered = 1.0 / clamp(jacobian, FOAM_JACOBIAN_MIN, FOAM_JACOBIAN_MAX);
    return WaveSample(
        float3(-(zz * slope.x - cross_strain * slope.y), jacobian,
            -(xx * slope.y - cross_strain * slope.x))
            - float3(ripple_slope.x + hulls.world.x, 0.0, ripple_slope.y + hulls.world.y) * jacobian,
        jka_raw_jacobian,
        world + ripple_slope + hulls.world,
        jacobian,
        foam * gathered,
        fresh * gathered,
        foam_soft * gathered,
        wp_naval_ocean_waves_waves.info.w * wp_naval_ocean_waves_shore_whitecaps(shore),
        bubbles,
        variance + ripple_variance + hulls.variance,
        unresolved + ripple_unresolved + hulls.variance,
        surf_cover,
    );
}
#include "djk_shared/water__native_surface_common_31f785bf3275.slang"

[shader("fragment")]
JkaReducedOut fragment(VertexOut wp_input, bool front : SV_IsFrontFace) {
    if (!jka_water_contains(wp_input.grid)) { discard; }
    let jka_admission = jka_water_sky_admission(wp_input.grid);
    let xz = wp_input.grid;
    
    let footprint = max((0.25 * fwidth(xz.x)), (0.25 * fwidth(xz.y)));
    
    let grid_dx = (0.25 * ddx(xz));
    let grid_dy = (0.25 * ddy(xz));
    let pixel_area = abs(grid_dx.x * grid_dy.y - grid_dx.y * grid_dy.x);
    let wake = wp_naval_ocean_wake_wake_surface(xz, wp_input.world, footprint);
    let wp_sample_value = wave_surface(xz, wake.slick, wp_input.world.xz);
    let jka_raw_crest_jacobian = wp_sample_value.jka_raw_jacobian;
    let to_camera = wp_naval_camera_camera.position.xyz - wp_input.world;
    let distance = length(to_camera);
    let view = to_camera / distance;
    
    
    let pixel_size = distance * 2.0 * wp_naval_camera_camera.tan_half_fov_y * wp_naval_camera_camera.viewport.w / sqrt(max(abs(view.y), 0.05));
    let rain = wp_naval_ocean_rain_rain_surface(xz, wp_naval_ocean_waves_waves.wind.z, surface.weather.x, pixel_size);
    
    let legacy_slope = wp_sample_value.slope * jka_hybrid.motion_mix.z + jka_hybrid_slope(xz);
    let player_slope = jka_player_interaction(xz).yz;
    let total = select(jka_hybrid.breaker.x > 0.5, wp_sample_value.slope, legacy_slope) + player_slope - wake.normal.xz / max(wake.normal.y, 0.05);
    
    
    var dry = normalize(float3(-total.x, 1.0, -total.y));
    if (jka_hybrid.breaker.x > 0.5) {
        
        
        let wake_slope = -wake.normal.xz / max(wake.normal.y, 0.05);
        let signed = wp_sample_value.jka_normal - float3(wake_slope.x, 0.0, wake_slope.y) * wp_sample_value.jacobian;
        dry = normalize(signed + float3(0.0, 1e-6, 0.0));
        if (surface.pigment.w < 1.5 && dot(dry, view) < 0.0) { dry = -dry; }
    }
    var up = normalize(float3(-total.x - rain.slope.x, 1.0, -total.y - rain.slope.y));
    if (jka_hybrid.breaker.x > 0.5) {
        up = normalize(dry - float3(rain.slope.x, 0.0, rain.slope.y) * abs(dry.y));
    }
    
    let sun_direction = sky_env.light_direction;
    let sun_intensity = sky_env.light_intensity;
    let sun_radiance = sky_env.light_color * sun_intensity * jka_admission;
    
    let shadow = wp_naval_shadow_water_sun_shadow(wp_input.world, uint(surface.shadows.x)) * wp_naval_clouds_shadow_cloud_shadow(cloud_map, cloud_sampler, cloud_params, wp_input.world);
    let lit = lerp(1.0, shadow, clamp(sun_intensity / 2.0, 0.0, 1.0));
    
    
    let beam = clamp((shadow - CLOUD_SHADOW_FLOOR) / (1.0 - CLOUD_SHADOW_FLOOR), 0.0, 1.0);
    let heading = wp_naval_ocean_waves_waves.sea.z;
    let downwind = float2(cos(heading), sin(heading));
    let wind_speed = wp_naval_ocean_waves_waves.sea.y;
    
    let variances = wp_naval_ocean_reflection_wind_variances(wp_sample_value.unresolved_variance + wp_naval_ocean_reflection_footprint_variance(dry), wind_speed)
        + float2(rain.variance + wake.variance) * 0.5;
    let lobe = wp_naval_ocean_reflection_reflection_lobe(view, up, variances, downwind);
    let daylight = wp_naval_ocean_sky_environment_env_irradiance(sky_atlas, sky_sampler, sky_env, float3(0.0, 1.0, 0.0));
    
    let contact = wp_naval_ocean_wake_shelter_light(wp_naval_ocean_wake_hull_shelter(wp_input.world, lobe.direction, lobe.in_plane), daylight, sun_radiance, sun_direction);

    
    let pixel = int2(wp_input.clip.xy * float(4));
    let depth = wp_load(scene_depth, pixel, 0);
    let near = wp_naval_camera_camera.near;
    let far = wp_naval_camera_camera.far;
    let scene_view_z = -near * far / (depth * (far - near) + near);
    let ray_view_z = (wp_naval_camera_camera.view * float4(-view, 0.0)).z;
    
    
    let receiver_range = scene_view_z / min(ray_view_z, -1e-4);
    let column = select(depth <= 0.0 || receiver_range + 0.03 < distance, OPEN_DEEP, max(receiver_range - distance, 0.0));
    let optics = wp_naval_ocean_water_properties_sample_water(surface.water, xz, surface.absorption.rgb);
    let absorption = optics.absorption;
    let backscatter = optics.backscatter;
    let attenuation = select(surface.water.absorption.w > 0.5, wp_naval_ocean_water_properties_water_beam(optics) - backscatter, absorption);
    let pigment = select(surface.water.absorption.w > 0.5, wp_naval_ocean_water_properties_water_pigment(optics, surface.absorption.rgb, surface.pigment.rgb), surface.pigment.rgb);
    
    let deep = wp_naval_ocean_water_body_upwelling(wp_naval_ocean_water_body_subsurface_reflectance(absorption, backscatter), sun_direction, sun_radiance, contact.irradiance, lit) * (surface.transmission.rgb / float3(0.06662593864377289,0.0953074666309647,0.1119324278369056));
    let bent = jka_refracted_scene(wp_input.world, -view, up, 1.0 / 1.333, column * 2.0, true);
    let transmitted = select(bent.a >= 0.0, bent.rgb, wp_load(scene_color, pixel, 0).rgb);
    let through = select(bent.a >= 0.0, bent.a, column);
    let body = wp_naval_ocean_water_body_water_body(transmitted, deep, wp_naval_ocean_water_body_column_transmittance(attenuation, backscatter, through, view));

    
    let reflectance = wp_naval_ocean_reflection_mean_fresnel(dot(up, view), lobe.sigma_view);
    let sky = wp_naval_ocean_wake_shelter_reflect(contact, wp_naval_ocean_reflection_sky_lobe(sky_atlas, sky_sampler, sky_env, lobe)) * (jka_admission * jka_hybrid.breaker.w);
    
    
    let to_view = wp_naval_camera_camera.view;
    let traced = wp_naval_ocean_screen_reflection_screen_space_reflection(
        scene_color,
        wp_naval_ocean_wake_wake_sampler,
        scene_depth,
        (to_view * float4(wp_naval_camera_curved(wp_input.world), 1.0)).xyz,
        (to_view * float4(lobe.traced, 0.0)).xyz,
        surface.reflections.x > 0.5,
        surface.reflections.y,
        REFLECTION_STEPS,
        (to_view * float4(lobe.up, 0.0)).xyz,
        lobe.in_plane,
        wp_naval_ocean_reflection_TRACE_BELOW,
    );
    let reflected = lerp(sky, traced.color, traced.confidence);
    
    let crest = clamp(wp_input.world.y / max(wp_naval_ocean_waves_waves.sea.x, 0.1), 0.0, 1.0);
    
    let glint = wp_naval_ocean_reflection_luminance_ceiling(
        wp_naval_ocean_reflection_soft_knee(wp_naval_ocean_reflection_sun_glitter(up, view, sun_direction, sun_radiance, variances, downwind), sun_intensity * GLITTER_KNEE)
            * wp_naval_ocean_reflection_glitter_glints(xz, pixel_area, wp_naval_ocean_reflection_glitter_density(up, view, sun_direction, variances, downwind), wp_naval_ocean_waves_waves.wind.z),
        sun_intensity * GLINT_PEAK,
    );
    let direct = glint + crest_transmission(view, sun_direction, sun_radiance, surface.transmission.rgb, crest);

    
    let stretch = surface.foam.x * 2.0 + 1.0;
    let patterns = wp_naval_ocean_foam_foam_patterns(foam_map, foam_sampler, surface.foam.z, xz, heading, stretch, sun_direction);
    let lace = patterns.pattern.r;
    let foam_size = wp_naval_ocean_foam_foam_footprint(xz);
    let whitecaps = wp_naval_ocean_foam_whitecap_foam(wp_sample_value.foam, wp_sample_value.fresh, wp_sample_value.foam_soft, wp_sample_value.whitecap_share, patterns, foam_size, xz);
    let sky_up = wp_naval_ocean_sky_environment_env_radiance(sky_atlas, sky_sampler, sky_env, normalize(float3(up.x, max(up.y, 0.0), up.z)), 1.0);
    let foam_light = wp_naval_ocean_foam_foam_radiance(sky_up * contact.sky_share, sun_radiance, up, sun_direction, lit);
    
    let churned = wp_naval_ocean_foam_churned_water(wake.foam, wake.young, patterns.pattern, patterns.blur);
    let aerated = wp_naval_ocean_foam_aeration_with_wake(wp_sample_value.bubbles * surface.crest_foam.a * (1.0 - whitecaps.averaged), wake.bubbles);
    let water = lerp(wp_naval_ocean_foam_bubble_cloud(body, aerated, foam_light, absorption), reflected, wp_naval_ocean_foam_aerated_reflectance(reflectance, aerated));
    var above = water + direct * beam;

    
    var windrows = wp_naval_ocean_foam_windrow_opacity(surface.foam.y, patterns.lines, surface.foam.z, patterns.gather, lace, patterns.streaks,
        max(patterns.blur, patterns.streaks_blur), wp_sample_value.jacobian) * surface.surface_foam.a;
    
    
    if (CASCADES > 1) {
        let old = wp_sample_bias(wp_naval_ocean_waves_field_displacement, wp_naval_ocean_waves_field_sampler, wp_naval_ocean_waves_field_uv(xz, 1), 1, -2.0).w;
        let wind = wp_naval_ocean_waves_waves.wind.xy;
        let patches = wp_naval_ocean_noise_value_noise(float2(dot(xz, wind) / STREAK_PATCH_ALONG, dot(xz, float2(-wind.y, wind.x)) / STREAK_PATCH_ACROSS), 907u);
        let gathered = old * smoothstep(0.25, 0.6, patches);
        
        var tear = 0.5;
        if (gathered > 1e-3) {
            let wind_frame = float2(dot(xz, wind) / wp_naval_ocean_foam_STREAK_TEAR_STRETCH, dot(xz, float2(-wind.y, wind.x)));
            tear = wp_naval_ocean_foam_foam_tear(wind_frame, foam_size.size);
        }
        let streaks = wp_naval_ocean_foam_gale_streaks(gathered, patterns.streaks, lace, max(patterns.streaks_blur, patterns.blur), tear);
        windrows = max(windrows, streaks);
    }
    windrows *= surface.crest_foam.a;
    let white = wp_naval_ocean_foam_billows(patterns.pattern.a, patterns.churn_sunward, lace, max(whitecaps.dense, churned.dense), patterns.blur,
        absorption);
    
    
    var shore_tear = 0.5;
    if (column < SHORE_DEPTH) {
        shore_tear = wp_naval_ocean_foam_foam_tear(xz * SHORE_TEAR_SCALE, foam_size.size * SHORE_TEAR_SCALE);
    }
    let shore_thin = 1.0 - smoothstep(0.0, SHORE_DEPTH, column);
    
    
    let against_hull = smoothstep(0.03, 0.2, 1.0 - contact.sky_share) * SHORE_HULL;
    let shore_cover = shore_thin * shore_thin * SHORE_COVER * wp_naval_ocean_foam_torn_cover(shore_tear) * (1.0 - against_hull);
    let shore = wp_naval_ocean_foam_foam_share(shore_cover, lace, patterns.blur, SHORE_EDGE) * surface.shoreline_foam.a;
    above = wp_naval_ocean_foam_foam_over(above, water, foam_light * surface.surface_foam.rgb * wp_naval_ocean_foam_thin_foam(absorption), reflected, reflectance, windrows);
    above = wp_naval_ocean_foam_foam_over(above, water, foam_light * surface.crest_foam.rgb * white, reflected, reflectance,
        max(whitecaps.opacity * surface.crest_foam.a, churned.opacity));
    
    var crest_breaking = 0.0;
    if (jka_hybrid.breaker.x > 1.5) {
        
        
        let crest_j = select(jka_hybrid.breaker.x > 2.5, jka_raw_crest_jacobian, wp_sample_value.jacobian);
        crest_breaking = jka_crest_spilling_cue(crest_j, wp_input.world.y, wp_naval_ocean_waves_waves.sea.x);
    }
    let breakers = wp_naval_ocean_foam_foam_share(max(wp_sample_value.breakers.x, crest_breaking), lace, patterns.blur, SURF_EDGE) * surface.crest_foam.a;
    let breakers_white = wp_naval_ocean_foam_billows(patterns.pattern.a, patterns.churn_sunward, lace, wp_sample_value.breakers.y, patterns.blur,
        absorption);
    above = wp_naval_ocean_foam_foam_over(above, water, foam_light * surface.crest_foam.rgb * breakers_white, reflected, reflectance,
        breakers);
    above = wp_naval_ocean_foam_foam_over(above, water, foam_light * surface.shoreline_foam.rgb * wp_naval_ocean_foam_thin_foam(absorption), reflected, reflectance, shore);
    
    
    
    let submerged = select(jka_hybrid.breaker.x > 0.5, surface.pigment.w > 1.5, surface.pigment.w > 0.5 && wp_load(underwater_probe, int2(0, 0), 0).g > 0.0);
    
    
    
    let veil = exp(-wp_naval_ocean_spray_haze_spray_depth(wp_naval_camera_camera.position.xyz, wp_input.world, float4(surface.weather.yzw, 0.0)));
    if (veil < 1.0) {
        above = lerp(wp_naval_ocean_spray_haze_spray_light(daylight * (1.0 / 3.141592653589793), sun_radiance * lit, view, sun_direction), above, veil);
    }
    var color = jka_surface_legacy_fog(apply_fog(above, wp_input.world), wp_input.world);
    if (!front && (submerged || (jka_hybrid.breaker.x < 0.5 && wp_input.world.y > wp_naval_camera_camera.position.y))) {
        color = underside(view, up, pigment, select(surface.water.absorption.w > 0.5, wp_naval_ocean_water_properties_water_beam(optics), absorption), sun_direction, sky_env.light_color);
        let mirror = jka_underwater_reflection(wp_input.world, view, up);
        color = lerp(color, mirror.rgb, mirror.a);
        let window_ray = refract(-view, -up, 1.333);
        let window_scene = jka_refracted_scene(wp_input.world, -view, -up, 1.333, 100.0, false);
        if (window_scene.a >= 0.0) {
            color += (window_scene.rgb - sky_reflection(window_ray, 0.0)) * WINDOW_GAIN * (1.0 - water_fresnel(max(dot(window_ray, up), 0.0)));
        }
        
        
        
        
        let crest_cover = clamp(max(max(whitecaps.opacity * surface.crest_foam.a, churned.opacity), breakers), 0.0, 1.0);
        let afloat = 1.0 - (1.0 - crest_cover * FOAM_BELOW_DENSE) * (1.0 - clamp(max(windrows, shore), 0.0, 1.0) * FOAM_BELOW_THIN)
            * (1.0 - clamp(aerated, 0.0, 1.0) * FOAM_BELOW_BUBBLES);
        let glow = foam_light * lerp(float3(1.0), surface.transmission.rgb, FOAM_BELOW_TINT) * FOAM_BELOW_LIGHT;
        color = lerp(color, glow, afloat);
    }
    return JkaReducedOut(float4(color, 1.0), float4(0.0), float4(0.0));
}
#include "djk_shared/helpers__wp_naval_motion_motion_response_8965efd8e64d.slang"
#include "djk_shared/atmosphere__jka_surface_legacy_fog_ca2edaeabd03.slang"
#include "djk_shared/interface__JkaReducedOut_1ebd727284f8.slang"
#include "djk_shared/water__native_surface_common_1e134414f1fd.slang"
