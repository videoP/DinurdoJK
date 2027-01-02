// WP02 standalone source candidate; derived from live WGSL and composed helpers.
// See RESULTS.md for origin, ABI and unverified backend status.
struct BoneMatrix {
    float4 row0;
    float4 row1;
    float4 row2;
};
#include "djk_shared/skin_draw_layout.slang"

struct InputVertex {
    float4 position_uv_x;
    float4 normal_uv_y;
    uint4 bone_indices;
    float4 weights;
    uint4 params;
};

[[vk::binding(0, 0)]] StructuredBuffer<InputVertex> input_vertices : register(t0, space0);
[[vk::binding(1, 0)]] StructuredBuffer<uint> draw_indices : register(t1, space0);
[[vk::binding(0, 1)]] StructuredBuffer<BoneMatrix> bones : register(t0, space1);
[[vk::binding(1, 1)]] StructuredBuffer<SkinDraw> skin_draws : register(t1, space1);

[[vk::binding(2, 1)]] RWStructuredBuffer<uint> output_words : register(u2, space1);

uint djk_length_draw_indices() { uint count, stride; draw_indices.GetDimensions(count, stride); return count; }
uint djk_length_input_vertices() { uint count, stride; input_vertices.GetDimensions(count, stride); return count; }
#include "djk_shared/skin_specular_alpha.slang"
#include "djk_shared/bone_transform.slang"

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
#include "djk_shared/skin_jiggle_offset.slang"
#include "djk_shared/skin_deform.slang"

float3 jka_to_render(float3 world) {
    return float3(world.x, world.z, -world.y);
}
#include "djk_shared/skin_heat_alpha.slang"

void write_f32(uint word, float value) {
    output_words[word] = asuint(value);
}

void write_vertex(uint output_vertex, float3 position, float3 normal, float2 uv, float4 color, float wetness, float foliage_wind, float depth_hack) {
    let base = output_vertex * 15u;
    write_f32(base + 0u, position.x);
    write_f32(base + 1u, position.y);
    write_f32(base + 2u, position.z);
    write_f32(base + 3u, normal.x);
    write_f32(base + 4u, normal.y);
    write_f32(base + 5u, normal.z);
    write_f32(base + 6u, uv.x);
    write_f32(base + 7u, uv.y);
    write_f32(base + 8u, color.x);
    write_f32(base + 9u, color.y);
    write_f32(base + 10u, color.z);
    write_f32(base + 11u, color.w);

    write_f32(base + 12u, depth_hack);
    write_f32(base + 13u, wetness);
    write_f32(base + 14u, foliage_wind);
}

[shader("compute")]
[numthreads(64,  1,  1)]
void cs_main(uint3 gid : SV_DispatchThreadID) {
    let vertex_index = gid.x;
    let batch_instance = gid.y;
    if (vertex_index >= djk_length_input_vertices() || batch_instance >= djk_length_draw_indices()) {
        return;
    }

    let draw_index = draw_indices[batch_instance];
    let draw = skin_draws[draw_index];
    let input = input_vertices[vertex_index];
    let bone_base = draw.params.x;
    var model_position = skin_position(
        input.position_uv_x.xyz,
        input.bone_indices,
        input.weights,
        input.params.x,
        bone_base
    );
    let jiggle_weight = asfloat(input.params.z);
    var model_normal = transform_vector(
        bones[bone_base + input.bone_indices.x],
        input.normal_uv_y.xyz
    );
    if (jiggle_weight > 0.0 && input.params.y < 5u) {
        let offset = jiggle_offset(draw, input.params.y);
        model_position += offset * jiggle_weight;
        model_normal = jiggle_tilt(model_normal, offset,
            transform_vector(bones[bone_base + input.bone_indices.x], jiggle_slope(input.params.w)));
    }
    let original_uv = float2(input.position_uv_x.w, input.normal_uv_y.w);
    skin_deform(draw_index, original_uv, model_position, model_normal);
    let world = model_to_world(draw, model_position);
    let world_normal = float3(
        draw.axis0.x * model_normal.x + draw.axis1.x * model_normal.y + draw.axis2.x * model_normal.z,
        draw.axis0.y * model_normal.x + draw.axis1.y * model_normal.y + draw.axis2.y * model_normal.z,
        draw.axis0.z * model_normal.x + draw.axis1.z * model_normal.y + draw.axis2.z * model_normal.z
    );
    let render_position = jka_to_render(world);
    let render_normal = normalize(float3(world_normal.x, world_normal.z, -world_normal.y));

    var draw_color = draw.color;
    let open = fold_open(input.params.w);
    if (draw.params.y != 0u) {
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
        let lighting = clamp(
            (draw.classic_ambient.xyz * open
                + incoming * fold_direct(open, incoming) * draw.classic_directed.xyz
                + sun_incoming * fold_direct(open, sun_incoming) * draw.classic_sun_directed.xyz) / 255.0,
            float3(0.0),
            float3(1.0)
        );
        // Negative: byte-product light, see model_light_color.slang.
        let applied = lighting * select((draw.params.y & 2u) != 0u && draw.color.a > -3.0, -1.0, 1.0);
        draw_color = float4(draw.color.rgb * applied, draw.color.a);
    } else if ((draw.params.w & 2u) != 0u && draw.color.a > -3.0) {
        draw_color = float4(draw.color.rgb * open, draw.color.a); // Light from the irradiance volume, per pixel.
    }

    let disintegrating = (draw.color.a >= -22.01 && draw.color.a <= -20.99)
        || (draw.color.a >= -20.01 && draw.color.a <= -18.99);
    if (!disintegrating) {
        draw_color.a = draw_color.a * specular_alpha(draw, world, world_normal);
    }
    let uv = select(bool2(disintegrating), original_uv, original_uv * draw.uv_xform.xy + draw.uv_xform.zw
            + float2(original_uv.y * draw.uv_cross.x, original_uv.x * draw.uv_cross.y));
    var wetness = 0.0;
    if (draw.water_base.w > 0.5) {
        let band = clamp((render_position.y - draw.water_base.x) * 0.125, 0.0, 7.0);
        float levels[8] = {draw.water_bands0.x, draw.water_bands0.y, draw.water_bands0.z, draw.water_bands0.w, draw.water_bands1.x, draw.water_bands1.y, draw.water_bands1.z, draw.water_bands1.w};
        let lo = uint(band);
        wetness = lerp(levels[lo], levels[min(lo + 1u, 7u)], frac(band));
    }
    let heat_alpha = heat_source_alpha(draw, model_position);
    let thermal = select(heat_alpha >= 0.0, 0.01 + 0.48 * (1.0 - heat_alpha), 0.0);

    write_vertex(draw.params.z + vertex_index, render_position, render_normal, uv,
        draw_color, select(disintegrating, draw.uv_cross.y, wetness),
        select(disintegrating, draw.uv_cross.z, draw.axis0.w),
        select(disintegrating, draw.uv_cross.x, select(draw.axis1.w > 0.5, 1.0, thermal)));
}
