// Shared model family: model prepass.

float cloud_shadow_facing_code(float3 normal) {
    let sun = entity_lighting.cloud_shadow_sun;
    if (sun.w < 0.5) {
        return 0.0;
    }
    let length_sq = dot(normal, normal);
    if (length_sq < 1.0e-6) {
        return 0.0;
    }
    let facing = smoothstep(0.0, 0.3, dot(normal * rsqrt(length_sq), sun.xyz));
    return (26.0 + 100.0 * facing) / 255.0;
}
#if DJK_MODEL_SKINNED
#include "skin_heat_alpha.slang"
#endif

PrepassOut prepass_output(float3 world_position, float3 normal, float heat_alpha) {
    PrepassOut result_;
    result_.linear_depth = distance(world_position, camera.camera_pos_time.xyz);
    result_.motion_vector = float2(0.0);
    let thermal = select(heat_alpha >= 0.0, 0.83 + 0.17 * (1.0 - clamp(heat_alpha, 0.0, 1.0)), 0.81);

    result_.reflection_policy = float4(0.125, cloud_shadow_facing_code(normal), thermal, 2.0 / 3.0);
    return result_;
}
#if DJK_MODEL_SKINNED

[shader("vertex")]
PrepassVertexOut vs_prepass(VertexIn input, uint draw_index : SV_VulkanInstanceID) {
    return prepass_vertex(input, draw_index);
}

PrepassVertexOut prepass_vertex(VertexIn input, uint draw_index) {
    let draw = skin_draws[draw_index];
    var model_position = skin_position(
        input.position,
        input.bone_indices,
        input.weights,
        input.weight_count,
        draw.params.x
    );
    var model_normal = transform_vector(
        bones[draw.params.x + input.bone_indices.x],
        input.normal
    );
    skin_deform(draw_index, input.uv, model_position, model_normal);
    let render_position = foliage_model_position(jka_to_render(model_to_world(draw, model_position)), draw.axis0.w, camera.foliage_wind);
    let world_normal = float3(
        draw.axis0.x * model_normal.x + draw.axis1.x * model_normal.y + draw.axis2.x * model_normal.z,
        draw.axis0.y * model_normal.x + draw.axis1.y * model_normal.y + draw.axis2.y * model_normal.z,
        draw.axis0.z * model_normal.x + draw.axis1.z * model_normal.y + draw.axis2.z * model_normal.z
    );
    PrepassVertexOut output;
    output.clip_position = mul(camera.view_proj, float4(render_position, 1.0));
    output.uv = input.uv;
    output.world_position = render_position;
    output.normal = float3(world_normal.x, world_normal.z, -world_normal.y);
    output.heat_alpha = heat_source_alpha(draw, model_position);
    output.disintegration_tag = draw.color.a;
    output.disintegration_hit = draw.uv_cross.xyz;
    return output;
}
#else

[shader("vertex")]
PrepassVertexOut vs_prepass(VertexIn input) {
    PrepassVertexOut output;

    let is_predator = input.color.a <= -3.0;
    let world_position = select(bool3(is_predator), input.position, foliage_model_position(input.position, input.foliage_wind, camera.foliage_wind));
    output.clip_position = mul(camera.view_proj, float4(world_position, 1.0));
    output.uv = input.uv;
    output.world_position = world_position;
    output.normal = input.normal;

    let warm = !is_predator && input.depth_hack > 0.0 && input.depth_hack <= 0.5;
    output.heat_alpha = select(warm, 1.0 - (input.depth_hack - 0.01) / 0.48, -1.0);
    output.disintegration_tag = input.color.a;
    output.disintegration_hit = float3(input.depth_hack, input.water_wetness, input.foliage_wind);
    return output;
}
#endif

[shader("fragment")]
PrepassOut fs_prepass(PrepassVertexOut input) {
    return prepass_output(input.world_position, input.normal, input.heat_alpha);
}
#if DJK_MODEL_SKINNED

float3 previous_skin_position(float3 position, uint4 bone_indices, float4 weights, uint weight_count, uint bone_base) {
    let p0 = transform_point(previous_bones[bone_base + bone_indices.x], position);
    if (weight_count <= 1u) {
        return p0;
    }
    let p1 = transform_point(previous_bones[bone_base + bone_indices.y], position);
    if (weight_count == 2u) {
        return weights.x * (p0 - p1) + p1;
    }
    let p2 = transform_point(previous_bones[bone_base + bone_indices.z], position);
    if (weight_count == 3u) {
        let residual = 1.0 - weights.x - weights.y;
        return weights.x * p0 + weights.y * p1 + residual * p2;
    }
    let p3 = transform_point(previous_bones[bone_base + bone_indices.w], position);
    let residual = 1.0 - weights.x - weights.y - weights.z;
    return weights.x * p0 + weights.y * p1 + weights.z * p2 + residual * p3;
}

[shader("vertex")]
PrepassMotionVertexOut vs_prepass_motion(VertexIn input, uint draw_index : SV_VulkanInstanceID) {
    let base = prepass_vertex(input, draw_index);
    let motion = skin_motion[draw_index];
    var previous_position = base.world_position;
    if (motion.params.y != 0u) {
        var model_position = previous_skin_position(
            input.position,
            input.bone_indices,
            input.weights,
            input.weight_count,
            motion.params.x
        );
        // This frame's deformation: its own frame-to-frame motion is not tracked.
        var previous_normal = transform_vector(previous_bones[motion.params.x + input.bone_indices.x], input.normal);
        skin_deform(draw_index, input.uv, model_position, previous_normal);
        let world = motion.origin.xyz
            + motion.axis0.xyz * model_position.x
            + motion.axis1.xyz * model_position.y
            + motion.axis2.xyz * model_position.z;
        previous_position = foliage_model_position(jka_to_render(world), motion.axis0.w, camera.foliage_wind);
    }
    PrepassMotionVertexOut output;
    output.clip_position = base.clip_position;
    output.uv = base.uv;
    output.world_position = base.world_position;
    output.normal = base.normal;
    output.heat_alpha = base.heat_alpha;
    output.disintegration_tag = base.disintegration_tag;
    output.disintegration_hit = base.disintegration_hit;
    output.current_clip = mul(camera.unjittered_view_proj, float4(base.world_position, 1.0));
    output.previous_clip = mul(camera.previous_unjittered_view_proj, float4(previous_position, 1.0));
    return output;
}

float2 clip_motion(float4 current, float4 previous) {
    return (current.xy / current.w - previous.xy / previous.w) * float2(0.5, -0.5);
}

[shader("fragment")]
PrepassOut fs_prepass_motion(PrepassMotionVertexOut input) {
    var result_ = prepass_output(input.world_position, input.normal, input.heat_alpha);
    result_.motion_vector = clip_motion(input.current_clip, input.previous_clip);
    return result_;
}

[shader("fragment")]
PrepassOut fs_prepass_mask_motion(PrepassMotionVertexOut input) {
    if (is_disintegration(input.disintegration_tag)
        && !disintegration_keep(input.disintegration_tag,
            input.world_position, input.disintegration_hit)) { discard; }

    if (base_texture.Sample(base_sampler, input.uv).a < 0.5) {
        discard;
    }
    var result_ = prepass_output(input.world_position, input.normal, input.heat_alpha);
    result_.motion_vector = clip_motion(input.current_clip, input.previous_clip);
    return result_;
}
#else

float2 camera_motion(float3 world_position) {
    let current = mul(camera.unjittered_view_proj, float4(world_position, 1.0));
    let previous = mul(camera.previous_unjittered_view_proj, float4(world_position, 1.0));
    return (current.xy / current.w - previous.xy / previous.w) * float2(0.5, -0.5);
}

[shader("fragment")]
PrepassOut fs_prepass_motion(PrepassVertexOut input) {
    var result_ = prepass_output(input.world_position, input.normal, input.heat_alpha);
    result_.motion_vector = camera_motion(input.world_position);
    return result_;
}

[shader("fragment")]
PrepassOut fs_prepass_mask_motion(PrepassVertexOut input) {
    if (is_disintegration(input.disintegration_tag)
        && !disintegration_keep(input.disintegration_tag,
            input.world_position, input.disintegration_hit)) { discard; }

    if (base_texture.Sample(base_sampler, input.uv).a < 0.5) {
        discard;
    }
    var result_ = prepass_output(input.world_position, input.normal, input.heat_alpha);
    result_.motion_vector = camera_motion(input.world_position);
    return result_;
}
#endif

[shader("fragment")]
PrepassOut fs_prepass_mask(PrepassVertexOut input) {
    if (is_disintegration(input.disintegration_tag)
        && !disintegration_keep(input.disintegration_tag,
            input.world_position, input.disintegration_hit)) { discard; }

    if (base_texture.Sample(base_sampler, input.uv).a < 0.5) {
        discard;
    }
    return prepass_output(input.world_position, input.normal, input.heat_alpha);
}

[shader("fragment")]
float fs_rain_prepass(PrepassVertexOut input) : SV_Target0 {
    return distance(input.world_position, camera.camera_pos_time.xyz);
}

[shader("fragment")]
float fs_rain_prepass_mask(PrepassVertexOut input) : SV_Target0 {
    if (is_disintegration(input.disintegration_tag)
        && !disintegration_keep(input.disintegration_tag,
            input.world_position, input.disintegration_hit)) { discard; }

    if (base_texture.Sample(base_sampler, input.uv).a < 0.5) {
        discard;
    }
    return distance(input.world_position, camera.camera_pos_time.xyz);
}

[shader("fragment")]
float4 fs_spec_mask_red() : SV_Target0 { return float4(1.0, 0.045, 0.025, 1.0); }

[shader("fragment")]
float4 fs_spec_mask_blue() : SV_Target0 { return float4(0.035, 0.22, 1.0, 1.0); }

[shader("fragment")]
float4 fs_spec_mask_yellow() : SV_Target0 { return float4(1.0, 0.62, 0.025, 1.0); }

[shader("fragment")]
float4 fs_spec_mask_clear() : SV_Target0 { return float4(0.0); }

[shader("fragment")]
float4 fs_studio_identity() : SV_Target0 { return float4(1.0); }

[shader("fragment")]
float4 fs_studio_identity_alpha(VertexOut input) : SV_Target0 {
    if (base_texture.Sample(base_sampler, input.uv).a < 0.5) { discard; }
    return float4(1.0);
}

[shader("fragment")]
float4 fs_glass_mask(VertexOut input) : SV_Target0 { return glass_mask_value(input.world_position,input.normal,camera.camera_pos_time.xyz,camera.camera_forward.xyz); }

float4 glass_mask_value(float3 world, float3 normal, float3 eye, float3 forward) {
    let n=select(bool3(length(normal)>0.0001), normal/max(length(normal),0.0001), float3(0.0,0.0,1.0));
    var oct=n.xy/(abs(n.x)+abs(n.y)+abs(n.z));
    if (n.z<0.0) { oct=(1.0-abs(oct.yx))*select(oct>=float2(0.0), float2(1.0), float2(-1.0)); }
    return float4(oct,clamp(dot(world-eye,forward),0.0,60000.0),1.0);
}

// Depth-only alpha-tested entity shadow, geometry/model_passes.wgsl.
[shader("fragment")]
void fs_shadow_mask(PrepassVertexOut input) {
    if (is_disintegration(input.disintegration_tag)
        && !disintegration_keep(input.disintegration_tag, input.world_position, input.disintegration_hit)) { discard; }
    if (base_texture.Sample(base_sampler, input.uv).a < 0.5) { discard; }
}
