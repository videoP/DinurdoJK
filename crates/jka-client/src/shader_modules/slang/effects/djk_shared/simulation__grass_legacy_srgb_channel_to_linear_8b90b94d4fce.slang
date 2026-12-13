

float grass_legacy_srgb_channel_to_linear(float value) {
let c = clamp(value, 0.0, 1.0);
    return djk_select(c / 12.92, pow((c + 0.055) / 1.055, 2.4), c > 0.04045);
}


float3 grass_legacy_authored_fog_color(float3 color) {
return float3(
        grass_legacy_srgb_channel_to_linear(color.r),
        grass_legacy_srgb_channel_to_linear(color.g),
        grass_legacy_srgb_channel_to_linear(color.b)
    );
}


float3 apply_grass_legacy_fog(float3 rgb, float3 world_position, uint fog_slot) {
if ((!ENABLE_LEGACY_FOG)) {
        return rgb;
    }
    if ((fog_slot != 0u)) {
        let local_fog = grass.local_fog_color_depth[min(fog_slot, 255u)];
        if ((local_fog.a > 0.0)) {
            let radial = distance(world_position, camera.camera_pos_time.xyz)
                / max(local_fog.a, 0.001);
            let amount = clamp(radial * grass.legacy_fog_params.z, 0.0, 1.0);
            return lerp(rgb, grass_legacy_authored_fog_color(local_fog.rgb), amount);
        }
    }
    let mode = grass.legacy_fog_params.x;
    if ((mode < 0.5)) {
        return rgb;
    }
    let authored_depth = max(grass.legacy_fog_color_depth.a, 0.001);
    let scale = grass.legacy_fog_params.y;
    var amount = 0.0;
    if ((mode < 1.5)) {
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
    return lerp(rgb, grass.legacy_fog_color_depth.rgb, clamp(amount, 0.0, 1.0));
}
