// WP02 standalone source candidate; derived from live WGSL and composed helpers.
// See RESULTS.md for origin, ABI and unverified backend status.
struct BoneMatrix {
    float4 row0;
    float4 row1;
    float4 row2;
};

struct SkinDraw {
    float4 axis0;
    float4 axis1;
    float4 axis2;
    float4 origin;
    float4 color;
    uint4 params;
    float4 classic_ambient;
    float4 classic_directed;
    float4 classic_direction;
    float4 classic_sun_directed;
    float4 classic_sun_direction;
    float4 uv_xform;
    float4 uv_cross;
    float4 spec_light;
    float4 spec_viewer;
    float4 jiggle0;
    float4 jiggle1;
    float4 jiggle2;
    float4 jiggle3;
    float4 jiggle4;
    float4 source_phong;
    float4 source_fresnel;
    float4 water_bands0;
    float4 water_bands1;
    float4 water_base;
};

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

float specular_alpha(SkinDraw draw, float3 world, float3 world_normal) {
    if (draw.spec_light.w == 0.0) {
        return 1.0;
    }
    let normal = normalize(world_normal);
    let light_dir = normalize(draw.spec_light.xyz - world);
    let reflected = normal * (2.0 * dot(normal, light_dir)) - light_dir;
    let viewer = normalize(draw.spec_viewer.xyz - world);
    let l = dot(reflected, viewer);
    if (l < 0.0) {
        return 0.0;
    }
    let l2 = l * l;
    return min(l2 * l2, 1.0);
}

float3 transform_point(BoneMatrix bone, float3 point_) {
    let p = float4(point_, 1.0);
    return float3(dot(bone.row0, p), dot(bone.row1, p), dot(bone.row2, p));
}

float3 transform_vector(BoneMatrix bone, float3 vector_) {
    let v = float4(vector_, 0.0);
    return float3(dot(bone.row0, v), dot(bone.row1, v), dot(bone.row2, v));
}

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

float3 jiggle_offset(SkinDraw draw, uint region) {
    switch (region) {
        case 0u: { return draw.jiggle0.xyz; }
        case 1u: { return draw.jiggle1.xyz; }
        case 2u: { return draw.jiggle2.xyz; }
        case 3u: { return draw.jiggle3.xyz; }
        case 4u: { return draw.jiggle4.xyz; }
        default: { return float3(0.0); }
    }
}

float jiggle_effective_weight(SkinDraw draw, float weight, float coord) {
    if (abs(coord) < 2.0) {
        let bottom = draw.jiggle0.w;
        let top = draw.jiggle1.w;
        let lower = smoothstep(-0.70 + bottom, -0.15 + bottom, coord);
        var upper = 1.0;
        if (top < 0.0) {
            upper = 1.0 - smoothstep(0.65 + top, 1.0 + top, coord);
        }
        return weight * lower * upper;
    }
    return weight;
}

float3 model_to_world(SkinDraw draw, float3 model_position) {
    return float3(
        draw.origin.x + draw.axis0.x * model_position.x + draw.axis1.x * model_position.y + draw.axis2.x * model_position.z,
        draw.origin.y + draw.axis0.y * model_position.x + draw.axis1.y * model_position.y + draw.axis2.y * model_position.z,
        draw.origin.z + draw.axis0.z * model_position.x + draw.axis1.z * model_position.y + draw.axis2.z * model_position.z
    );
}

float3 jka_to_render(float3 world) {
    return float3(world.x, world.z, -world.y);
}

float heat_source_alpha(SkinDraw draw, float3 model_position) {
    let index = uint(draw.origin.w);
    if (index == 0u) {
        return -1.0;
    }
    let sources = bones[draw.params.x + index];
    let nearest = min(distance(model_position, sources.row0.xyz), distance(model_position, sources.row1.xyz));
    return min(nearest * length(draw.axis0.xyz) / 36.0, 1.0);
}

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
    let jiggle_coord = asfloat(input.params.w);
    if (jiggle_weight > 0.0 && input.params.y < 5u) {
        let effective_weight = jiggle_effective_weight(draw, jiggle_weight, jiggle_coord);
        model_position += jiggle_offset(draw, input.params.y) * effective_weight;
    }

    let model_normal = transform_vector(
        bones[bone_base + input.bone_indices.x],
        input.normal_uv_y.xyz
    );
    let world = model_to_world(draw, model_position);
    let world_normal = float3(
        draw.axis0.x * model_normal.x + draw.axis1.x * model_normal.y + draw.axis2.x * model_normal.z,
        draw.axis0.y * model_normal.x + draw.axis1.y * model_normal.y + draw.axis2.y * model_normal.z,
        draw.axis0.z * model_normal.x + draw.axis1.z * model_normal.y + draw.axis2.z * model_normal.z
    );
    let render_position = jka_to_render(world);
    let render_normal = normalize(float3(world_normal.x, world_normal.z, -world_normal.y));

    var draw_color = draw.color;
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
            (draw.classic_ambient.xyz
                + incoming * draw.classic_directed.xyz
                + sun_incoming * draw.classic_sun_directed.xyz) / 255.0,
            float3(0.0),
            float3(1.0)
        );
        draw_color = float4(draw.color.rgb * lighting, draw.color.a);
    }

    let disintegrating = (draw.color.a >= -22.01 && draw.color.a <= -20.99)
        || (draw.color.a >= -20.01 && draw.color.a <= -18.99);
    if (!disintegrating) {
        draw_color.a = draw_color.a * specular_alpha(draw, world, world_normal);
    }
    let original_uv = float2(input.position_uv_x.w, input.normal_uv_y.w);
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
        select(disintegrating, draw.uv_cross.x, thermal));
}
