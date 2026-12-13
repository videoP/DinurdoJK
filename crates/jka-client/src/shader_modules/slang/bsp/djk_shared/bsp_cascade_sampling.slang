

float sample_cascade_shadow_legacy(float3 world_position, float3 normal, int cascade) {
let clip = mul(float4(world_position, 1.0), shadow_settings.view_proj[uint(cascade)]);
    if ((clip.w <= 0.0)) { return 1.0; }
    let ndc = clip.xyz / clip.w;
    let uv = float2(ndc.x * 0.5 + 0.5, -ndc.y * 0.5 + 0.5);
    if ((uv.x <= 0.0 || uv.x >= 1.0 || uv.y <= 0.0 || uv.y >= 1.0 || ndc.z <= 0.0 || ndc.z >= 1.0)) {
        return 1.0;
    }
    let light_direction = normalize(shadow_settings.light_direction_enabled.xyz);
    let receiver_normal = normalize(normal);
    let slope = 1.0 - max(dot(receiver_normal, -light_direction), 0.0);
    let bias = shadow_settings.params.y * (1.0 + slope * 4.0);
    let texel = 1.0 / max(shadow_settings.params.x, 1.0);
    var visibility = 0.0;
    for (int y = -1; y <= 1; y += 1) {
        for (int x = -1; x <= 1; x += 1) {
            let offset = float2(float(x), float(y)) * texel;
            visibility += textureSampleCompare(shadow_texture, shadow_sampler, uv + offset, cascade, ndc.z - bias);
        }
    }
    return visibility / 9.0;
}


float sample_cascade_shadow_bevy(float3 world_position, float3 normal, int cascade) {
if (shadow_settings.params.w > 1.5) {
        return sample_dynamic_cascade(world_position, normal, cascade);
    }
    let light_direction = normalize(shadow_settings.light_direction_enabled.xyz);
    let texel_size = shadow_settings.cascade_texel_sizes[uint(cascade)];
    let normal_offset = shadow_settings.bevy_params.y * texel_size * normal;
    let depth_offset = shadow_settings.bevy_params.x * -light_direction;
    let clip = mul(float4(world_position + normal_offset + depth_offset, 1.0), shadow_settings.view_proj[uint(cascade)]);
    if ((clip.w <= 0.0)) { return 1.0; }
    let ndc = clip.xyz / clip.w;
    if ((any(ndc.xy < float2(-1.0)) || ndc.z < 0.0 || any(ndc > float3(1.0)))) { return 1.0; }
    let uv = ndc.xy * float2(0.5, -0.5) + float2(0.5, 0.5);
    let moving = sample_dynamic_cascade(world_position, normal, cascade);
    let static_vis = sample_shadow_map_bevy_castano(uv, ndc.z, cascade);
    if (shadow_settings.params.w > 1.1 && shadow_settings.params.w < 1.5) {
        return 1.0 - (1.0 - moving) * static_vis;
    }
    return min(static_vis, moving);
}


float shader_sun_sky_admission(VertexOut input, int cascade) {
if (shadow_settings.params.w > 1.5) { return 1.0; }
    let mode = shadow_settings.camera_forward.w;
    if ((mode < 0.5)) {
        return 1.0;
    }
    let clip = mul(float4(input.world_position, 1.0), shadow_settings.view_proj[uint(cascade)]);
    if ((clip.w <= 0.0)) {
        return 0.0;
    }
    let ndc = clip.xyz / clip.w;
    
    if ((any(abs(ndc.xy) > float2(1.0)))) {
        return 1.0;
    }
    let uv = ndc.xy * float2(0.5, -0.5) + float2(0.5, 0.5);
    let dims = int2(textureDimensions(sky_admission_texture));
    let pixel = clamp(int2(uv * float2(dims)), int2(0), dims - int2(1));
    let sky_depth = textureLoad(sky_admission_texture, pixel, cascade, 0);
    let bevy_mode = shadow_settings.params.w > 0.5;
    let clear_depth = djk_select(1.0, 0.0, bevy_mode);
    if ((abs(sky_depth - clear_depth) < 0.000001)) {
        return 0.0;
    }
    let receiver_depth = 0.5 + atan(ndc.z) / 3.14159265358979323846;
    let epsilon = 0.0005;
    return djk_select(
        djk_select(0.0, 1.0, sky_depth <= receiver_depth + epsilon),
        djk_select(0.0, 1.0, sky_depth >= receiver_depth - epsilon),
        bevy_mode
    );
}


float cascaded_shadow_visibility(VertexOut input, float3 normal) {
if ((!ENABLE_CASCADED_SHADOWS || camera.render_flags.x != 0u)) {
        return 1.0;
    }
    // Keep this a separate early-out: folding it into the || above makes
    // slangc 2026.8 emit ~30 extra uniform loads across inlined call sites.
    if ((shadow_settings.light_direction_enabled.w < 0.5)) {
        return 1.0;
    }
    let world_position = input.world_position;
    let camera_depth = max(dot(world_position - camera.camera_pos_time.xyz, normalize(shadow_settings.camera_forward.xyz)), 0.0);
    let bevy_mode = shadow_settings.params.w > 0.5;
    let cascade_count = int(shadow_settings.bevy_params.w + 0.5);
    var cascade = 0;
    if ((camera_depth > shadow_settings.split_depths.x)) { cascade = 1; }
    if ((camera_depth > shadow_settings.split_depths.y)) { cascade = 2; }
    if ((camera_depth > shadow_settings.split_depths.z)) { cascade = 3; }
    if ((cascade >= cascade_count || camera_depth > shadow_settings.split_depths[uint(cascade)])) { return 1.0; }

    if ((bevy_mode)) {
        var visibility = sample_cascade_shadow_bevy(world_position, normal, cascade);
        let next_cascade = cascade + 1;
        if ((next_cascade < cascade_count)) {
            let this_far_bound = shadow_settings.split_depths[uint(cascade)];
            let next_near_bound = (1.0 - shadow_settings.bevy_params.z) * this_far_bound;
            if ((camera_depth >= next_near_bound)) {
                let next_visibility = sample_cascade_shadow_bevy(world_position, normal, next_cascade);
                visibility = lerp(visibility, next_visibility, (camera_depth - next_near_bound) / (this_far_bound - next_near_bound));
            }
        }
        let sky = shader_sun_sky_admission(input, cascade);
        if (shadow_settings.params.w > 1.1 && shadow_settings.params.w < 1.5) {
            return 1.0 - (1.0 - visibility) * sky;
        }
        return visibility * sky;
    }

    var visibility = sample_cascade_shadow_legacy(world_position, normal, cascade);
    if ((cascade < 2 && cascade + 1 < cascade_count)) {
        let split = shadow_settings.split_depths[uint(cascade)];
        let blend_width = max(split * 0.08, 64.0);
        let blend = smoothstep(split - blend_width, split, camera_depth);
        if ((blend > 0.0)) {
            let next_visibility = sample_cascade_shadow_legacy(world_position, normal, cascade + 1);
            visibility = lerp(visibility, next_visibility, blend);
        }
    }
    return visibility * shader_sun_sky_admission(input, cascade);
}
