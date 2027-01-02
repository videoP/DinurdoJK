// Shared model family: model ghoul2 vertex.
#include "skin_specular_alpha.slang"
#include "bone_transform.slang"

float3 skin_position(float3 position, uint4 bone_indices, float4 weights, uint weight_count, uint bone_base) {
    let p0 = transform_point(bones[bone_base + bone_indices.x], position);
    if (weight_count <= 1u) {
        return p0;
    }

    let p1 = transform_point(bones[bone_base + bone_indices.y], position);
    if (weight_count == 2u) {
        
        return weights.x * (p0 - p1) + p1;
    }

    let p2 = transform_point(bones[bone_base + bone_indices.z], position);
    if (weight_count == 3u) {
        let residual = 1.0 - weights.x - weights.y;
        return weights.x * p0 + weights.y * p1 + residual * p2;
    }

    let p3 = transform_point(bones[bone_base + bone_indices.w], position);
    let residual = 1.0 - weights.x - weights.y - weights.z;
    return weights.x * p0
        + weights.y * p1
        + weights.z * p2
        + residual * p3;
}
#include "skin_jiggle_offset.slang"
#include "skin_deform.slang"

float3 jka_to_render(float3 world) {
    return float3(world.x, world.z, -world.y);
}

[shader("vertex")]
VertexOut vs_main(VertexIn input, uint draw_index : SV_VulkanInstanceID) {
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
    if (input.jiggle_weight > 0.0 && input.jiggle_region < 5u) {
        let offset = jiggle_offset(draw, input.jiggle_region);
        model_position += offset * input.jiggle_weight;
        model_normal = jiggle_tilt(model_normal, offset,
            transform_vector(bones[draw.params.x + input.bone_indices.x], jiggle_slope(input.jiggle_slope)));
    }
    skin_deform(draw_index, input.uv, model_position, model_normal);

    let world = model_to_world(draw, model_position);
    let world_normal = float3(
        draw.axis0.x * model_normal.x + draw.axis1.x * model_normal.y + draw.axis2.x * model_normal.z,
        draw.axis0.y * model_normal.x + draw.axis1.y * model_normal.y + draw.axis2.y * model_normal.z,
        draw.axis0.z * model_normal.x + draw.axis1.z * model_normal.y + draw.axis2.z * model_normal.z
    );

    let render_normal = normalize(float3(world_normal.x, world_normal.z, -world_normal.y));
    let render_position = disintegration_push(draw.color.a,
        foliage_model_position(jka_to_render(world), draw.axis0.w, camera.foliage_wind), render_normal, draw.uv_cross.xyz);

    VertexOut output;
    output.clip_position = mul(camera.view_proj, float4(render_position, 1.0));
    if (SPEC_ERASE_DEPTH_TOLERANCE > 0.0) {
        let toward_eye = camera.camera_pos_time.xyz - render_position;
        let eye_distance = length(toward_eye);
        let shift = min(SPEC_ERASE_DEPTH_TOLERANCE, eye_distance * 0.5);
        let nearer_position = render_position + toward_eye * (shift / max(eye_distance, 0.0001));
        let nearer_clip = mul(camera.view_proj, float4(nearer_position, 1.0));
        
        output.clip_position.z = nearer_clip.z * (output.clip_position.w / nearer_clip.w);
    }

    if (draw.axis1.w > 0.5) { // first-person weapon, as depth_hack in model_md3_vertex.slang
        output.clip_position.z = output.clip_position.z * 0.3 + output.clip_position.w * 0.7;
    }

    var base_uv = input.uv;
    if ((draw.params.w & 1u) != 0u) {
        let viewer = normalize(camera.camera_pos_time.xyz - render_position);
        let d = 2.0 * dot(render_normal, viewer);
        let reflected = render_normal * d - viewer;
        base_uv = float2(0.5 - reflected.z * 0.5, 0.5 - reflected.y * 0.5);
    }
    output.uv = base_uv * draw.uv_xform.xy + draw.uv_xform.zw
        + float2(base_uv.y * draw.uv_cross.x, base_uv.x * draw.uv_cross.y);
    
    if (draw.uv_cross.z != 0.0 && !is_disintegration(draw.color.a)) {
        let phase = float2(model_position.x + model_position.z, model_position.y) / 1024.0
            + draw.uv_cross.w;
        output.uv += sin(phase * 6.28318530718) * draw.uv_cross.z;
    }
    if (draw.color.a <= -3.0) { output.uv = input.uv; }
    output.predator_local = select(bool3(is_disintegration(draw.color.a)), draw.uv_cross.xyz, jka_to_render(model_position));
    output.predator_grid = select(bool2(draw.color.a <= -3.0), draw.uv_cross.xy, float2(60.0, 65.0));
    output.normal = render_normal;
    output.draw_index = draw_index;
    var draw_color = draw.color;
#if DJK_ENABLE_TIDEWATER_LIGHTING
    output.tw_excluded = uint(draw.color.a < 0.0);
    output.tw_classic_direct = float3(0.0);
    output.tw_classic_ambient = float3(0.0);
#endif

    let open = fold_open(input.jiggle_slope);
    let classic = draw.params.y != 0u && draw.color.a > -3.0;
    if (classic && (!ENABLE_SOURCE_MATERIAL || open < 1.0)) {
        var incoming = 0.0;
        let light_dir = draw.classic_direction.xyz;
        let light_len_sq = dot(light_dir, light_dir);
        if (light_len_sq > 1.0e-8) {
            incoming = max(dot(render_normal, light_dir * rsqrt(light_len_sq)), 0.0);
        }
        
        var sun_incoming = 0.0;
        let sun_dir = draw.classic_sun_direction.xyz;
        let sun_len_sq = dot(sun_dir, sun_dir);
        if (sun_len_sq > 1.0e-8) {
            sun_incoming = max(dot(render_normal, sun_dir * rsqrt(sun_len_sq)), 0.0);
        }
        let ambient = draw.classic_ambient.xyz * open;
        let direct = incoming * fold_direct(open, incoming) * draw.classic_directed.xyz
            + sun_incoming * fold_direct(open, sun_incoming) * draw.classic_sun_directed.xyz;
        let lighting = clamp((ambient + direct) / 255.0, float3(0.0), float3(1.0));
        // Negative: byte-product light, see model_light_color.slang.
        var applied = lighting * select((draw.params.y & 2u) != 0u, -1.0, 1.0);
        if (ENABLE_SOURCE_MATERIAL) {
            // Lit per pixel: only the part of this light that the fold leaves.
            applied = (ambient + direct) / max(draw.classic_ambient.xyz + incoming * draw.classic_directed.xyz
                + sun_incoming * draw.classic_sun_directed.xyz, float3(1.0e-3));
        }
#if DJK_ENABLE_TIDEWATER_LIGHTING
        output.tw_classic_ambient = ambient / 255.0;
        output.tw_classic_direct = direct / 255.0;
#endif
        draw_color = float4(draw.color.rgb * applied, draw.color.a);
    } else if ((draw.params.w & 2u) != 0u && draw.color.a > -3.0) {
        draw_color = float4(draw.color.rgb * open, draw.color.a); // Light from the irradiance volume, per pixel.
    }
    if (!is_disintegration(draw.color.a)) {
        draw_color.a = draw_color.a * specular_alpha(draw, world, world_normal);
    }
    output.color = draw_color;
    output.world_position = render_position;
    return output;
}
