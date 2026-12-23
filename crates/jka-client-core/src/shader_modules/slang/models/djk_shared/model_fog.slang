// Shared model family: model fog.

float openjk_local_fog_alpha(float forward_normalized, float row) {
    float2 xy = clamp(float2(forward_normalized * 32.0, row), float2(0.0), float2(255.0, 31.0));
    float2 base = floor(xy);
    float2 columns = min(base.xx + float2(0.0, 1.0), float2(255.0));
    float2 scales = saturate((base.yy + float2(-0.5, 0.5)) / 30.0);
    float4 indices = floor(saturate(columns.xyxy * (1.0 / 32.0) * scales.xxyy) * 255.0);
    float4 alpha = floor(sqrt(indices / 255.0) * 255.0) / 255.0;
    float2 rows = lerp(alpha.xz, alpha.yw, frac(xy.x));
    return lerp(rows.x, rows.y, frac(xy.y));
}

float entity_fog_encode_channel(float value) {
    float v = max(value, 0.0);
    return v <= 0.0031308 ? 12.92 * v : 1.055 * pow(v, 1.0 / 2.4) - 0.055;
}

float entity_fog_decode_channel(float value) {
    float v = max(value, 0.0);
    return v <= 0.04045 ? v / 12.92 : pow((v + 0.055) / 1.055, 2.4);
}

float3 apply_entity_local_fog(float3 rgb, float3 world_position) {
    uint count = min(uint(entity_lighting.legacy_fog_params.z), 16u);
    float3 camera_position = camera.camera_pos_time.xyz;
    for (uint index = 0u; index < count; index = index + 1u) {
        float4 mins = entity_lighting.local_fogs[index * 3u];
        float4 maxs = entity_lighting.local_fogs[index * 3u + 1u];
        float4 color_depth = entity_lighting.local_fogs[index * 3u + 2u];
        if (any(world_position < mins.xyz) || any(world_position > maxs.xyz)) {
            continue;
        }
        float depth_here = 1.0;
        float eye_depth = 1.0;
        if (abs(mins.w) > 0.5) {
            uint axis = uint(abs(mins.w) + 0.5) - 1u;
            float sign_axis = mins.w > 0.0 ? 1.0 : -1.0;
            depth_here = maxs.w - sign_axis * world_position[axis];
            eye_depth = maxs.w - sign_axis * camera_position[axis];
        }
        float row = depth_here >= 0.0 ? 30.5 : 0.5;
        if (eye_depth < 0.0) {
            row = 0.5;
            if (depth_here >= 1.0) {
                row = 0.5 + 30.0 * depth_here / (depth_here - eye_depth);
            }
        }
        float forward = dot(world_position - camera_position, normalize(camera.camera_forward.xyz));
        float amount = openjk_local_fog_alpha(forward / max(color_depth.w, 1.0) * entity_lighting.legacy_fog_params.y, row);
        float3 encoded = float3(entity_fog_encode_channel(rgb.x), entity_fog_encode_channel(rgb.y), entity_fog_encode_channel(rgb.z));
        float3 fog_encoded = float3(entity_fog_encode_channel(color_depth.x), entity_fog_encode_channel(color_depth.y), entity_fog_encode_channel(color_depth.z));
        float3 mixed = lerp(encoded, fog_encoded, amount);
        return float3(entity_fog_decode_channel(mixed.x), entity_fog_decode_channel(mixed.y), entity_fog_decode_channel(mixed.z));
    }
    return rgb;
}

float3 apply_self_legacy_fog(float3 rgb, float3 world_position, bool fog_to_black) {
    if (!ENABLE_LEGACY_FOG) {
        return rgb;
    }
    let mode = max(entity_lighting.legacy_fog_params.x, entity_lighting.legacy_fog_params.w * 3.0);
    if (mode < 0.5) {
        return rgb;
    }
    if (mode > 2.5) {
        if (fog_to_black) {
            return rgb;
        }
        return apply_entity_local_fog(rgb, world_position);
    }
    let authored_depth = max(entity_lighting.legacy_fog_color_depth.a, 0.001);
    let scale = entity_lighting.legacy_fog_params.y;
    var amount = 0.0;
    if (mode < 1.5) {
        
        let forward_distance = max(
            dot(world_position - camera.camera_pos_time.xyz, normalize(camera.camera_forward.xyz)),
            0.0
        );
        let scaled = forward_distance / authored_depth * scale;
        amount = 1.0 - exp(-5.5412635 * scaled * scaled);
    } else {
        let radial = distance(world_position, camera.camera_pos_time.xyz) / authored_depth;
        amount = 1.0 - exp(-radial * scale * 0.26);
    }

    let fog_color = select(bool3(fog_to_black), float3(0.0), entity_lighting.legacy_fog_color_depth.rgb);
    return lerp(rgb, fog_color, clamp(amount, 0.0, 1.0));
}

float4 fogged(float4 color, float3 world_position, bool fog_to_black) {
    return float4(apply_self_legacy_fog(color.rgb, world_position, fog_to_black || FORCE_FOG_BLACK), color.a);
}
