// r_motionBlur. World pixels follow the camera; skinned models follow their own
// motion vector, so a character the camera follows stays sharp. Neither gathers
// from the other, which keeps silhouettes clean.
// legacy_weather.z: shutter scale of the motion vectors, .w: longest blur in pixels.

int2 motion_blur_pixel(float2 uv) {
    let dims = float2(textureDimensions(reflection_policy_texture));
    return clamp(int2(uv * dims), int2(0), int2(dims) - 1);
}

// 16/255 is OBJECT_MOTION_POLICY in models/ghoul2_speed.slang.
bool motion_blur_object(int2 pixel) {
    return abs(textureLoad(reflection_policy_texture, pixel, 0).r - 16.0 / 255.0) < 0.008;
}

float4 motion_blur_tap(float2 uv, bool object, float weight) {
    if (motion_blur_object(motion_blur_pixel(uv)) != object) { return float4(0.0); }
    return float4(scene(uv) * weight, weight);
}

float3 camera_motion_blur(float2 uv, float3 color, float depth) {
    let shutter_scale = max(settings.camera_fx.x, 0.0);
    if ((shutter_scale <= 0.001 || !valid_depth(depth))) {
        return color;
    }

    let viewport = max(settings.aa.yz, float2(1.0));
    let pixel = motion_blur_pixel(uv);
    let object = motion_blur_object(pixel);
    float2 motion_px;
    if (object) {
        motion_px = textureLoad(taa_motion_vectors, pixel, 0).rg * viewport * settings.legacy_weather.z;
    } else {
        let world = world_position(uv, depth);
        let prev_clip = mul(float4(world, 1.0), settings.motion_prev_view_proj);
        if ((prev_clip.w <= 1e-5)) {
            return color;
        }
        let prev_ndc = prev_clip.xy / prev_clip.w;
        let prev_uv = float2(prev_ndc.x * 0.5 + 0.5, 0.5 - prev_ndc.y * 0.5);
        if ((any(prev_uv < float2(-0.10)) || any(prev_uv > float2(1.10)))) {
            return color;
        }
        motion_px = (prev_uv - uv) * viewport * shutter_scale;
    }
    let length_px = length(motion_px);
    if ((length_px < 0.35)) {
        return color;
    }
    let limit = max(settings.legacy_weather.w, 40.0);
    motion_px *= min(1.0, limit / length_px);
    let motion_uv = motion_px / viewport;

    var sum = float4(color * 0.30, 0.30);
    if (length_px <= 40.0 || limit <= 40.0) {
        sum += motion_blur_tap(uv - motion_uv * 0.50, object, 0.12);
        sum += motion_blur_tap(uv - motion_uv * 0.25, object, 0.23);
        sum += motion_blur_tap(uv + motion_uv * 0.25, object, 0.23);
        sum += motion_blur_tap(uv + motion_uv * 0.50, object, 0.12);
        return sum.rgb / sum.w;
    }
    // Longer streaks need more taps; the per-pixel offset hides their spacing.
    let offset = frac(52.9829189 * frac(dot(floor(uv * viewport), float2(0.06711056, 0.00583715))));
    sum = float4(color, 1.0) * 0.08;
    for (int i = 0; i < 12; i++) {
        let t = (float(i) + offset) / 12.0 - 0.5;
        sum += motion_blur_tap(uv + motion_uv * t, object, 1.0 - abs(t));
    }
    return sum.rgb / sum.w;
}
