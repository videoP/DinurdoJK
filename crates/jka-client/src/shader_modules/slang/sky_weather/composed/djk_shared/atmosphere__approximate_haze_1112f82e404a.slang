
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

Marched march_pixel(uint2 pixel, float jitter) {
    let size = clouds.screen.xy;
    let uv = (float2(pixel) + 0.5) / size;
    let ndc = float2(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0);

    let tangent = 1.0 / clouds.forward.w;
    let view_ray = float3(ndc.x * tangent * clouds.viewport.x / clouds.viewport.y, ndc.y * tangent, -1.0);
    let rotation = float3x3(clouds.view[0].xyz, clouds.view[1].xyz, clouds.view[2].xyz);
    let ray_direction = normalize(mul(view_ray, transpose(rotation)));
    let camera = camera_planet();
    let cos_theta = dot(clouds.sun.xyz, ray_direction);

    let ranges = ray_ranges(camera, ray_direction);
    var ray_near_far = clouds_near_far(ranges);
    var shadow_ray_near_far = shadow_near_far(ranges);
    var haze_ray_near_far = haze_near_far(ranges);

    let depth_size = djk_dimensions(scene_depth);
    let depth_pixel = min(uint2(uv * float2(depth_size)), depth_size - 1u);
    let depth = djk_load(scene_depth, depth_pixel, 0);
    var scene_view_z = 0.0;
    var ray_distance_to_scene = 0.0;
    if (depth > 0.0) {
        scene_view_z = view_depth(depth);
        ray_distance_to_scene = scene_view_z / max(dot(ray_direction, clouds.forward.xyz), 1e-4);
        ray_near_far.y = min(ray_near_far.y, ray_distance_to_scene);
        shadow_ray_near_far.y = min(shadow_ray_near_far.y, ray_distance_to_scene);
        haze_ray_near_far.y = min(haze_ray_near_far.y, ray_distance_to_scene);
    }

    let submerged = ray_starts_under_water(underwater_probe, uv);
    let intersects_ground = submerged || any(ray_near_far < float2(0.0));
    let intersects_scene = ray_near_far.y < ray_near_far.x;

    let light = frame_light(camera);
    let pixel_position = float2(pixel);

    let pixel_angle = 2.0 / (clouds.forward.w * size.y);

    var color = float4(0.0);
    var front_depth = ray_near_far.y;
    var velocity = float2(0.0);
    var shadow_length = 0.0;
    var hit_clouds = false;

    if (!intersects_ground && !intersects_scene) {
        let ray_origin = ray_near_far.x * ray_direction + camera;
        let slant = abs(dot(normalize(ray_origin), ray_direction));
        var mip_level = weather_mip_level(ray_near_far.x, slant, pixel_angle) * clouds.planes.w;
        mip_level = lerp(0.0, mip_level, min(1.0, 0.2 * clouds.camera.w / clouds.heights.y));
        let marched = march_clouds(ray_origin, ray_direction, ray_near_far, cos_theta, jitter, pow(2.0, mip_level), light, pixel_position);
        color = marched.color;

        hit_clouds = marched.front_depth >= 0.0;
        if (hit_clouds) {
            front_depth = ray_near_far.x + marched.front_depth;
            if (clouds.shafts.w > 0.5) {

                shadow_ray_near_far.y = lerp(shadow_ray_near_far.y, min(front_depth, shadow_ray_near_far.y), color.a);

                if (all(shadow_ray_near_far >= float2(0.0))) {
                    shadow_length = march_shadow_length(
                        shadow_ray_near_far.x * ray_direction + camera,
                        ray_direction,
                        shadow_ray_near_far,
                        jitter,
                        pixel_position);
                }
            }
            if (clouds.switches.z > 0.5) {
                haze_ray_near_far.y = lerp(haze_ray_near_far.y, min(front_depth, haze_ray_near_far.y), color.a);
            }

            if (clouds.experiments.x < 0.5 || clouds.experiments.x > 4.5) {
                let air = aerial_along(uv, front_depth);
                color = float4(color.rgb * air.transmittance + air.inscatter * color.a, color.a);
            }

            let front_world = clouds.camera.xyz + ray_direction * front_depth;
            let previous = mul(float4(front_world - clouds.drift_step.xyz, 1.0), clouds.previous_view_projection);
            velocity = uv - clip_to_uv(previous);
        }
    }

    if (!hit_clouds) {
        if (clouds.shafts.w > 0.5 && !submerged && all(shadow_ray_near_far >= float2(0.0))) {
            shadow_length = march_shadow_length(
                shadow_ray_near_far.x * ray_direction + camera,
                ray_direction,
                shadow_ray_near_far,
                jitter,
                pixel_position);
        }

        float4 previous = {};
        if (scene_view_z > 0.0) {
            front_depth = scene_view_z;
            previous = mul(float4(clouds.camera.xyz + ray_direction * ray_distance_to_scene, 1.0), clouds.previous_view_projection);
        } else {
            front_depth = clouds.planes.y;
            previous = mul(float4(ray_direction, 0.0), clouds.previous_view_projection);
        }
        velocity = uv - clip_to_uv(previous);
    }

    if (clouds.switches.z > 0.5 && !submerged && (clouds.experiments.x < 0.5 || clouds.experiments.x > 4.5)) {
        let haze = approximate_haze(
            clouds.planes.x * ray_direction + camera,
            ray_direction,
            haze_ray_near_far.y - haze_ray_near_far.x,
            cos_theta,
            shadow_length,
            light);
        color = float4(lerp(color.rgb, haze.rgb, haze.a), color.a * (1.0 - haze.a) + haze.a);
    }
    return make_Marched(color, front_depth, velocity, scene_view_z, shadow_length);
}
