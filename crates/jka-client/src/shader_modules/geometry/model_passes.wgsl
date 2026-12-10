// Shared WGSL source fragments. Expanded at their original declaration positions by shader_source_codegen.rs.
// Sections may require declarations in the consumer; see shader_modules/README.md.

// @djk-section fs_glass
fn fs_glass(input: VertexOut) -> @location(0) vec4<f32> {
    if (input.color.a <= -6.0) {
        return force_shockwave_shade(input.clip_position, input.uv, input.color.rgb,
            camera.view_proj, camera.camera_pos_time.xyz,
            camera.camera_forward.xyz, -input.color.a - 6.0,
            input.predator_local.y > 0.5, input.predator_local.x,
            camera.camera_pos_time.w);
    }
    if (input.color.a <= -3.0) {
        return predator_shade(input.clip_position, input.uv, input.normal, input.world_position,
            input.predator_local, predator_position_view(input.world_position),
            max(input.predator_grid, vec2<f32>(1.0)), -input.color.a - 3.0,
            input.color.b,
            camera.camera_pos_time.w, textureSampleLevel(base_texture, base_sampler, input.uv, 0.0).rgb);
    }
    if (input.color.a < -1.5) {
        return force_refraction_shade(input.clip_position, input.uv, input.color.rgb,
            camera.view_proj, camera.camera_pos_time.xyz, -input.color.a - 2.0);
    }
    if (input.color.a < 0.0) {
        return cloak_shade(input.clip_position, camera.camera_pos_time.w);
    }
    let last_mip = f32(max(textureNumLevels(base_texture), 1u) - 1u);
    let tint = textureSampleLevel(base_texture, base_sampler, vec2<f32>(0.5), last_mip).rgb;
    let brightness = dot(tint, vec3<f32>(0.2126, 0.7152, 0.0722));
    let f0 = 0.04 + 0.08 * sqrt(clamp(brightness, 0.0, 1.0));
    return glass_shade(input.world_position, input.normal, input.clip_position,
        camera.view_proj, camera.camera_pos_time.xyz, camera.camera_forward.xyz,
        camera.camera_pos_time.w, tint, f0);
}
// @djk-endsection

// @djk-section fs_mask
fn fs_mask(input: VertexOut) -> @location(0) vec4<f32> {
    return masked_color(input, false);
}
// @djk-endsection

// @djk-section fs_stage_mask_blend
fn fs_stage_mask_blend(input: VertexOut) -> @location(0) vec4<f32> {
    return legacy_effect_output(masked_color(input, true));
}
// @djk-endsection

// @djk-section fs_unlit_fog_black
fn fs_unlit_fog_black(input: VertexOut) -> @location(0) vec4<f32> {
    let tex = textureSample(base_texture, base_sampler, input.uv);
    return legacy_effect_output(fogged(legacy_effect_source(tex, input.color), input.world_position, true));
}
// @djk-endsection

// @djk-section prepass_output
fn prepass_output(world_position: vec3<f32>, normal: vec3<f32>, heat_alpha: f32) -> PrepassOut {
    var out: PrepassOut;
    out.linear_depth = distance(world_position, camera.camera_pos_time.xyz);
    out.motion_vector = vec2<f32>(0.0);
    let thermal = select(0.81, 0.83 + 0.17 * (1.0 - clamp(heat_alpha, 0.0, 1.0)), heat_alpha >= 0.0);
    // R 0.125 marks a model pixel (still < 0.5, never SSR): its colour shader
    // applied the sky world light, so the Blue Water post pass skips it.
    out.reflection_policy = vec4<f32>(0.125, cloud_shadow_facing_code(normal), thermal, 2.0 / 3.0);
    return out;
}
// @djk-endsection

// @djk-section fs_prepass
fn fs_prepass(input: PrepassVertexOut) -> PrepassOut {
    return prepass_output(input.world_position, input.normal, input.heat_alpha);
}
// @djk-endsection

// @djk-section fs_prepass_mask
fn fs_prepass_mask(input: PrepassVertexOut) -> PrepassOut {
    if (is_disintegration(input.disintegration_tag)
        && !disintegration_keep(input.disintegration_tag,
            input.world_position, input.disintegration_hit)) { discard; }

    if textureSample(base_texture, base_sampler, input.uv).a < 0.5 {
        discard;
    }
    return prepass_output(input.world_position, input.normal, input.heat_alpha);
}
// @djk-endsection

// @djk-section fs_rain_prepass
fn fs_rain_prepass(input: PrepassVertexOut) -> @location(0) f32 {
    return distance(input.world_position, camera.camera_pos_time.xyz);
}
// @djk-endsection

// @djk-section fs_rain_prepass_mask
fn fs_rain_prepass_mask(input: PrepassVertexOut) -> @location(0) f32 {
    if (is_disintegration(input.disintegration_tag)
        && !disintegration_keep(input.disintegration_tag,
            input.world_position, input.disintegration_hit)) { discard; }

    if textureSample(base_texture, base_sampler, input.uv).a < 0.5 {
        discard;
    }
    return distance(input.world_position, camera.camera_pos_time.xyz);
}
// @djk-endsection

// @djk-section fs_shadow_mask
fn fs_shadow_mask(input: PrepassVertexOut) {
    if (is_disintegration(input.disintegration_tag)
        && !disintegration_keep(input.disintegration_tag,
            input.world_position, input.disintegration_hit)) { discard; }

    if textureSample(base_texture, base_sampler, input.uv).a < 0.5 {
        discard;
    }
}
// @djk-endsection

// @djk-section fs_spec_mask_red
fn fs_spec_mask_red() -> @location(0) vec4<f32> { return vec4<f32>(1.0, 0.045, 0.025, 1.0); }
// @djk-endsection

// @djk-section fs_spec_mask_blue
fn fs_spec_mask_blue() -> @location(0) vec4<f32> { return vec4<f32>(0.035, 0.22, 1.0, 1.0); }
// @djk-endsection

// @djk-section fs_spec_mask_yellow
fn fs_spec_mask_yellow() -> @location(0) vec4<f32> { return vec4<f32>(1.0, 0.62, 0.025, 1.0); }
// @djk-endsection

// @djk-section fs_spec_mask_clear
fn fs_spec_mask_clear() -> @location(0) vec4<f32> { return vec4<f32>(0.0); }
// @djk-endsection

// @djk-section fs_studio_identity
fn fs_studio_identity() -> @location(0) vec4<f32> { return vec4<f32>(1.0); }
// @djk-endsection

// @djk-section fs_studio_identity_alpha
fn fs_studio_identity_alpha(input: VertexOut) -> @location(0) vec4<f32> {
    if textureSample(base_texture, base_sampler, input.uv).a < 0.5 { discard; }
    return vec4<f32>(1.0);
}
// @djk-endsection

// @djk-section fs_capsule_receiver
fn fs_capsule_receiver(input: VertexOut) -> @location(0) vec4<f32> {
    let n=input.normal*inverseSqrt(max(dot(input.normal,input.normal),1e-12));
    return vec4<f32>(n*0.5+vec3<f32>(0.5),1.0);
}
// @djk-endsection

// @djk-section fs_capsule_receiver_alpha
fn fs_capsule_receiver_alpha(input: VertexOut) -> @location(0) vec4<f32> {
    if textureSample(base_texture,base_sampler,input.uv).a<0.5 {discard;}
    let n=input.normal*inverseSqrt(max(dot(input.normal,input.normal),1e-12));
    return vec4<f32>(n*0.5+vec3<f32>(0.5),1.0);
}
// @djk-endsection
