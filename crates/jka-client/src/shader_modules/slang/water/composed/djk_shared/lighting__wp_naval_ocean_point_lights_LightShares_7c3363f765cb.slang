


struct wp_naval_ocean_point_lights_LightShares {
    float3 glint;
    float3 into_water;
    float3 foam;
    float least;
};struct wp_naval_ocean_point_lights_SeaLights {
    float3 glint;
    float3 into_water;
    float3 foam;
};struct wp_naval_ocean_point_lights_LightFrame {
    float3 along;
    float3 across;
    float2 inverse_spread;
};wp_naval_ocean_point_lights_LightFrame wp_naval_ocean_point_lights_light_frame(float3 normal, float2 variances, float2 wind) {
    let flat_wind = float3(wind.x, 0.0, wind.y);
    let along = normalize(flat_wind - normal * dot(normal, flat_wind));
    return wp_naval_ocean_point_lights_LightFrame(along, cross(normal, along), 1.0 / (variances + float2(wp_naval_ocean_reflection_SUN_DISC_VARIANCE)));
}



float wp_naval_ocean_point_lights_light_dither(float2 pixel) {
    let f = float(wp_naval_camera_camera.frame % 64u) * 5.588238;
    let p = floor(pixel) + float2(f, f);
    return frac(52.9829189 * frac(dot(p, float2(0.06711056, 0.00583715))));
}





bool wp_naval_ocean_point_lights_light_seen(Texture2D<float> depth, float3 world, float3 light, float dither) {
    let origin = (wp_naval_camera_camera.view * float4(wp_naval_camera_curved(world), 1.0)).xyz;
    let span = (wp_naval_camera_camera.view * float4(wp_naval_camera_curved(light + float3(0.0, wp_naval_ocean_point_lights_SEEN_RISE, 0.0)), 1.0)).xyz - origin;
    let length_total = length(span);
    if (length_total <= wp_naval_ocean_point_lights_SEEN_CLEARANCE) {
        return true;
    }
    
    var reach = 1.0 - wp_naval_ocean_point_lights_SEEN_CLEARANCE / length_total;
    let near = -wp_naval_camera_camera.near * 1.001;
    if (origin.z + span.z * reach > near) {
        reach = (near - origin.z) / span.z;
    }
    
    let clip_origin = mul(float4(origin, 1.0), wp_naval_camera_camera.projection);
    let clip_span = mul(float4(span, 0.0), wp_naval_camera_camera.projection) * reach;
    let size = float2(wp_dims(depth));
    
    for (var first = 0; first < wp_naval_ocean_point_lights_SEEN_STEPS; first += wp_naval_ocean_point_lights_SEEN_BATCH) {
        var alongs = float4(0.0);
        var depths = float4(0.0);
        for (var k = 0; k < wp_naval_ocean_point_lights_SEEN_BATCH; k++) {
            let place = (float(first + k) + dither) / float(wp_naval_ocean_point_lights_SEEN_STEPS);
            let t = 1.0 - place * place;
            let clip = clip_origin + clip_span * t;
            let ndc = clip.xy / clip.w;
            
            alongs[k] = select(abs(ndc.x) >= 1.0 || abs(ndc.y) >= 1.0, -1.0, -(origin.z + span.z * reach * t));
            let texel = clamp(int2(float2(ndc.x * 0.5 + 0.5, ndc.y * -0.5 + 0.5) * size), int2(0),
                int2(size) - int2(1));
            depths[k] = wp_load(depth, texel, 0);
        }
        for (var k = 0; k < wp_naval_ocean_point_lights_SEEN_BATCH; k++) {
            let scene = wp_naval_camera_camera.near * wp_naval_camera_camera.far / (depths[k] * (wp_naval_camera_camera.far - wp_naval_camera_camera.near) + wp_naval_camera_camera.near);
            let behind = alongs[k] - scene;
            if (scene < wp_naval_camera_camera.far * 0.999 && behind > wp_naval_ocean_point_lights_SEEN_BIAS && behind < max(wp_naval_ocean_point_lights_SEEN_DEPTH, alongs[k] * wp_naval_ocean_point_lights_SEEN_DEPTH_SHARE)) {
                return false;
            }
        }
    }
    return true;
}




wp_naval_ocean_point_lights_SeaLights wp_naval_ocean_point_lights_sea_point_light(wp_naval_lights_PointLight light, wp_naval_ocean_point_lights_LightFrame frame, float3 world, float3 normal, float3 view, float2 variances, float2 wind, Texture2D<float> depth, float dither, wp_naval_ocean_point_lights_LightShares shares) {
    var wp_out = wp_naval_ocean_point_lights_SeaLights(float3(0.0), float3(0.0), float3(0.0));
    let to_light = light.position.xyz - world;
    let squared = max(dot(to_light, to_light), wp_naval_ocean_point_lights_NEAREST * wp_naval_ocean_point_lights_NEAREST);
    let inverse_distance = rsqrt(squared);
    let direction = to_light * inverse_distance;
    if (direction.y <= 0.0) {
        return wp_out;
    }
    var irradiance = light.color.rgb * (inverse_distance * inverse_distance);
    if (dot(light.cone.xyz, light.cone.xyz) > 0.5) {
        let inner = lerp(light.cone.w, 1.0, 0.15);
        irradiance *= smoothstep(light.cone.w, inner, dot(light.cone.xyz, -direction));
        if (light.position.w > 0.0) {
            let ratio = sqrt(squared) / light.position.w;
            let window = clamp(1.0 - ratio * ratio * ratio * ratio, 0.0, 1.0);
            irradiance *= window * window;
        }
    }
    if (dot(irradiance, float3(0.2126, 0.7152, 0.0722)) > wp_naval_ocean_point_lights_FAINT) {
        wp_out.into_water = irradiance * (direction.y * (1.0 - wp_naval_ocean_reflection_schlick(direction.y)));
        let facing = max((dot(normal, direction) + wp_naval_ocean_foam_FOAM_WRAP) / (1.0 + wp_naval_ocean_foam_FOAM_WRAP), 0.0);
        wp_out.foam = irradiance * (facing * (wp_naval_ocean_foam_FOAM_SUN * wp_naval_ocean_point_lights_INV_PI) * wp_naval_ocean_foam_FOAM_ALBEDO);
    }
    
    
    let halfway = direction + view;
    let rise = max(dot(normal, halfway), 1e-6);
    let slope_along = dot(halfway, frame.along) / rise;
    let slope_across = dot(halfway, frame.across) / rise;
    let deviations = slope_along * slope_along * frame.inverse_spread.x
        + slope_across * slope_across * frame.inverse_spread.y;
    if (deviations <= wp_naval_ocean_point_lights_NO_GLINT) {
        let spread = variances + float2(wp_naval_ocean_reflection_SUN_DISC_VARIANCE);
        let half_vector = normalize(halfway);
        let cosine = max(dot(normal, half_vector), 1e-3);
        let to_view = dot(normal, view);
        let to_light_facing = dot(normal, direction);
        let view_heading = normalize(float2(view.x, view.z) + float2(1e-6, 0.0));
        let light_heading = normalize(float2(direction.x, direction.z) + float2(1e-6, 0.0));
        let masking = 1.0 / (1.0 + wp_naval_ocean_reflection_beckmann_lambda(to_view, wp_naval_ocean_reflection_azimuth_variance(spread, wind, view_heading))
            + wp_naval_ocean_reflection_beckmann_lambda(to_light_facing, wp_naval_ocean_reflection_azimuth_variance(spread, wind, light_heading)));
        let above = smoothstep(0.0, 0.02, to_light_facing) * smoothstep(-0.02, 0.03, direction.y);
        let cosine2 = cosine * cosine;
        let density = exp(deviations * -0.5) / (sqrt(spread.x * spread.y) * 2.0 * wp_naval_ocean_reflection_PI);
        wp_out.glint = irradiance * (wp_naval_ocean_reflection_schlick(dot(view, half_vector)) * density * masking * above
            / (max(to_view, 0.01) * (cosine2 * cosine2) * 4.0));
    }
    let shown = wp_out.glint * shares.glint + wp_out.into_water * shares.into_water + wp_out.foam * shares.foam;
    if (dot(shown, float3(0.2126, 0.7152, 0.0722)) > shares.least && !wp_naval_ocean_point_lights_light_seen(depth, world, light.position.xyz, dither)) {
        return wp_naval_ocean_point_lights_SeaLights(float3(0.0), float3(0.0), float3(0.0));
    }
    return wp_out;
}













struct wp_naval_lights_PointLight {
    float4 position;
    float4 color;
    float4 cone;
};struct wp_naval_lights_PointLights {
    uint4 count;
    wp_naval_lights_PointLight lights[8];
};struct wp_naval_lights_SceneFog {
    float4 color;
    float4 params;
};struct wp_naval_lights_LightSample {
    float3 direction;
    float3 radiance;
};float wp_naval_lights_distance_attenuation(float distance, float cutoff, float decay) {
    let falloff = 1.0 / max(pow(distance, decay), 0.01);
    if (cutoff > 0.0) {
        let ratio = distance / cutoff;
        let window = clamp(1.0 - ratio * ratio * ratio * ratio, 0.0, 1.0);
        return falloff * window * window;
    }
    return falloff;
}


wp_naval_lights_LightSample wp_naval_lights_point_light_at(wp_naval_lights_PointLight light, float3 world) {
    let to_light = light.position.xyz - world;
    let distance = length(to_light);
    var wp_out: wp_naval_lights_LightSample = (wp_naval_lights_LightSample)0;
    wp_out.direction = to_light / max(distance, 1e-4);
    wp_out.radiance = light.color.rgb * wp_naval_lights_distance_attenuation(distance, light.position.w, light.color.w);
    if (dot(light.cone.xyz, light.cone.xyz) > 0.5) {
        let inner = lerp(light.cone.w, 1.0, 0.15);
        wp_out.radiance *= smoothstep(light.cone.w, inner, dot(light.cone.xyz, -wp_out.direction));
    }
    return wp_out;
}


uint wp_naval_lights_point_light_count(wp_naval_lights_PointLights lights) {
    return min(lights.count.x, 8u);
}
