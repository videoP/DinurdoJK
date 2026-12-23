// Shared model family: model disintegration.

bool is_disintegration(float tag) {
    return (tag >= -22.01 && tag <= -20.99)
        || (tag >= -20.01 && tag <= -18.99);
}

float disintegration_threshold2(float tag) {
    let progress = select(tag > -20.5, tag + 20.0, tag + 22.0);
    let radius = clamp(progress, 0.0, 1.0) * 1500.0 * 0.045;
    return radius * radius;
}

// RB_CalcDisintegrateVertDeform: the burn pass (tag -22..-21) lifts off the body around the hole.
float3 disintegration_push(float tag, float3 world, float3 normal, float3 hit) {
    if (tag < -22.01 || tag > -20.99) { return world; }
    let diff = hit - world;
    let d2 = dot(diff, diff);
    let threshold2 = disintegration_threshold2(tag);
    // JKA scales (2, 2, 0.5) and (1, 1, 0) in renderer axes.
    if (d2 < threshold2) { return world + normal * float3(2.0, 0.5, 2.0); }
    if (d2 < threshold2 + 50.0) { return world + normal * float3(1.0, 0.0, 1.0); }
    return world;
}

bool disintegration_keep(float tag, float3 world, float3 hit) {
    let diff = hit - world;
    return dot(diff, diff) >= disintegration_threshold2(tag);
}

float4 disintegration_body_color(float4 color, float tag, float3 world, float3 hit) {
    let diff = hit - world;
    let d2 = dot(diff, diff);
    let threshold2 = disintegration_threshold2(tag);
    if (d2 < threshold2) { discard; }
    var shade = 1.0;
    if (d2 < threshold2 + 60.0) {
        shade = 0.0;
    } else if (d2 < threshold2 + 150.0) {
        shade = 111.0 / 255.0;
    } else if (d2 < threshold2 + 180.0) {
        shade = 175.0 / 255.0;
    }
    return float4(color.rgb * shade, 1.0);
}

float4 disintegration_burn_color(float4 color, float tag, float3 world, float3 hit) {
    if (!disintegration_keep(tag, world, hit)) { discard; }
    return float4(color.rgb, clamp(color.a, 0.0, 1.0));
}
