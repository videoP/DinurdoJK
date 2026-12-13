






wp_naval_ocean_screen_reflection_ScreenReflection wp_naval_ocean_screen_reflection_screen_space_reflection(Texture2D<float4> color_copy, SamplerState color_sampler, Texture2D<float> depth_copy, float3 position, float3 direction, bool enabled, float max_distance, int steps, float3 blur_up, float spread, float blur_centre) {
    var result: wp_naval_ocean_screen_reflection_ScreenReflection = (wp_naval_ocean_screen_reflection_ScreenReflection)0;
    result.color = float3(0.0);
    result.confidence = 0.0;
    let up = (wp_naval_camera_camera.view * float4(0.0, 1.0, 0.0, 0.0)).xyz;
    
    let reflected = normalize(direction);
    let mirrored = reflected - up * (min(dot(reflected, up), 0.0) * 2.0);
    
    
    let facing = 1.0 - smoothstep(0.0, 0.5, mirrored.z);
    if (!enabled || dot(mirrored, up) <= 0.0 || steps <= 0 || facing <= 0.0) {
        return result;
    }
    let origin = position;
    
    let to_near = (wp_naval_camera_camera.near * -1.001 - origin.z) / mirrored.z;
    let length_along = select(mirrored.z > 1e-6, min(to_near, max_distance), max_distance);
    let end = origin + mirrored * length_along;
    let clip_start = mul(float4(origin, 1.0), wp_naval_camera_camera.projection);
    let clip_end = mul(float4(end, 1.0), wp_naval_camera_camera.projection);
    let k_start = 1.0 / clip_start.w;
    let k_end = 1.0 / clip_end.w;
    let s_start = wp_naval_ocean_screen_reflection_pixel_of(clip_start, k_start);
    let s_end = wp_naval_ocean_screen_reflection_pixel_of(clip_end, k_end);
    
    let delta = s_end - s_start;
    let size = wp_naval_camera_camera.viewport.xy;
    let exit = clamp(min(wp_naval_ocean_screen_reflection_exit_axis(delta.x, s_start.x, s_end.x, size.x), wp_naval_ocean_screen_reflection_exit_axis(delta.y, s_start.y, s_end.y, size.y)), 0.0, 1.0);
    var ray: wp_naval_ocean_screen_reflection_Ray = (wp_naval_ocean_screen_reflection_Ray)0;
    ray.s_start = s_start;
    ray.s_stop = s_start + delta * exit;
    ray.q_start = origin * k_start;
    ray.q_stop = lerp(ray.q_start, end * k_end, exit);
    ray.k_start = k_start;
    ray.k_stop = lerp(k_start, k_end, exit);
    
    
    if (!wp_naval_ocean_screen_reflection_surface_between(depth_copy, ray.s_start, ray.s_stop)) {
        return result;
    }

    
    var hit = -1.0;
    var front = true;
    var last_front = 0.0;
    var front_scene = wp_naval_camera_camera.far;
    var searches = 0;
    var traced = false;
    
    
    for (var first = 0; first < steps && !traced; first += wp_naval_ocean_screen_reflection_MARCH_BATCH) {
        var depths = float4(
            wp_naval_ocean_screen_reflection_depth_along(ray, depth_copy, float(first + 1) / float(steps)),
            wp_naval_ocean_screen_reflection_depth_along(ray, depth_copy, float(first + 2) / float(steps)),
            wp_naval_ocean_screen_reflection_depth_along(ray, depth_copy, float(first + 3) / float(steps)),
            wp_naval_ocean_screen_reflection_depth_along(ray, depth_copy, float(first + 4) / float(steps)),
        );
        for (var k = 0; k < wp_naval_ocean_screen_reflection_MARCH_BATCH; k += 1) {
            let i = first + k;
            if (i >= steps) {
                break;
            }
            let t = float(i + 1) / float(steps);
            let wp_sample_value = wp_naval_ocean_screen_reflection_probe_at(ray, t, depths[k]);
            
            
            let edge = wp_sample_value.along > front_scene && wp_sample_value.scene > front_scene * (1.0 + wp_naval_ocean_screen_reflection_THICKNESS);
            if (front && (wp_sample_value.behind || edge) && searches < wp_naval_ocean_screen_reflection_SEARCHES) {
                searches += 1;
                var low = last_front;
                var high = t;
                
                var refined = wp_sample_value;
                
                
                
                for (var r = 0; r < wp_naval_ocean_screen_reflection_REFINEMENTS; r += 2) {
                    let middle = (low + high) * 0.5;
                    let lower = (low + middle) * 0.5;
                    let upper = (middle + high) * 0.5;
                    let at_middle = wp_naval_ocean_screen_reflection_depth_along(ray, depth_copy, middle);
                    let at_lower = wp_naval_ocean_screen_reflection_depth_along(ray, depth_copy, lower);
                    let at_upper = wp_naval_ocean_screen_reflection_depth_along(ray, depth_copy, upper);
                    let centre = wp_naval_ocean_screen_reflection_probe_at(ray, middle, at_middle);
                    if (wp_naval_ocean_screen_reflection_crossed(centre, edge, front_scene)) {
                        high = middle;
                        refined = centre;
                        let quarter = wp_naval_ocean_screen_reflection_probe_at(ray, lower, at_lower);
                        if (wp_naval_ocean_screen_reflection_crossed(quarter, edge, front_scene)) {
                            high = lower;
                            refined = quarter;
                        } else {
                            low = lower;
                        }
                    } else {
                        low = middle;
                        let quarter = wp_naval_ocean_screen_reflection_probe_at(ray, upper, at_upper);
                        if (wp_naval_ocean_screen_reflection_crossed(quarter, edge, front_scene)) {
                            high = upper;
                            refined = quarter;
                        } else {
                            low = upper;
                        }
                    }
                }
                
                let span = refined.along - wp_naval_ocean_screen_reflection_along_at(ray, low);
                if (refined.behind && refined.along - refined.scene < refined.scene * wp_naval_ocean_screen_reflection_THICKNESS + span) {
                    hit = high;
                    traced = true;
                    break;
                }
            }
            front = !wp_sample_value.behind;
            if (front) {
                last_front = t;
                front_scene = select(wp_sample_value.sky, wp_naval_camera_camera.far, wp_sample_value.scene);
            }
        }
    }
    if (hit < 0.0) {
        return result;
    }
    let uv = lerp(ray.s_start, ray.s_stop, hit) / size;
    let wp_point = lerp(ray.q_start, ray.q_stop, hit) / lerp(ray.k_start, ray.k_stop, hit);
    
    let unprojected = mul(float4(uv.x * 2.0 - 1.0, uv.y * -2.0 + 1.0, wp_naval_ocean_screen_reflection_depth_at(depth_copy, uv), 1.0), wp_naval_camera_camera.inverse_projection);
    let wall = unprojected.xyz / unprojected.w;
    
    let struck = (mul(float4(wall, 1.0), wp_naval_camera_camera.inverse_view)).xz;
    let water = wp_naval_ocean_waves_displacement(struck, wp_naval_ocean_screen_reflection_WATERLINE_SPACING).y + wp_naval_ocean_wake_wake_height(struck);
    let edges = smoothstep(0.0, wp_naval_ocean_screen_reflection_EDGE, min(uv.x, 1.0 - uv.x)) * smoothstep(0.0, wp_naval_ocean_screen_reflection_EDGE, min(uv.y, 1.0 - uv.y));
    let range = 1.0 - smoothstep(0.7, 1.0, distance(wp_point, origin) / max_distance);
    
    
    let reach = wall - origin;
    let climb = dot(reach, up);
    let across = max(length(reach - up * climb), 1e-3);
    let elevation = atan2(climb, across);
    let deviation = across * tan(clamp(elevation + spread, wp_naval_ocean_screen_reflection_SMEAR_LOWEST, wp_naval_ocean_screen_reflection_SMEAR_HIGHEST)) - climb;
    let lifted = mul(float4(wall + up * deviation, 1.0), wp_naval_camera_camera.projection);
    let smear = float2(lifted.x / lifted.w * 0.5 + 0.5, lifted.y / lifted.w * -0.5 + 0.5) - uv;
    let shortened = min(1.0, wp_naval_ocean_screen_reflection_SMEAR_LIMIT / max(length(smear), 1e-6));
    
    let taps = wp_array_070a0c395f(float2(-1.5, 0.1344), float2(-0.5, 0.3656), float2(0.5, 0.3656), float2(1.5, 0.1344));
    var cover = 0.0;
    var color = float3(0.0);
    for (var j = 0; j < 4; j += 1) {
        let turn = (taps[j].x + blur_centre) * shortened;
        let rise = across * tan(clamp(elevation + spread * turn, wp_naval_ocean_screen_reflection_SMEAR_LOWEST, wp_naval_ocean_screen_reflection_SMEAR_HIGHEST)) - climb;
        let expected = wall + up * rise;
        let clip = mul(float4(expected, 1.0), wp_naval_camera_camera.projection);
        let at = clamp(float2(clip.x / clip.w * 0.5 + 0.5, clip.y / clip.w * -0.5 + 0.5), float2(0.0), float2(1.0));
        let share = wp_naval_ocean_screen_reflection_seen(depth_copy, at, origin, up, water, expected, rise) * taps[j].y;
        cover += share;
        color += wp_sample_level(color_copy, color_sampler, at, 0.0).rgb * share;
    }
    result.color = color / max(cover, 1e-4);
    result.confidence = edges * range * facing * cover;
    return result;
}
