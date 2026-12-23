// RT-shadow-only compute skinning path. The deformation math is a direct port
// of ghoul2_skin.wgsl, which itself mirrors OpenJK RB_SurfaceGhoul weighting.
// Unlike the normal RT-off path, this materializes the final world-space
// DynamicModelVertex once so both rasterization and hardware BLAS builds consume
// the same skinned result.

// @djk-include geometry/skinning.wgsl#BoneMatrix

struct SkinDraw {
    axis0: vec4<f32>,
    axis1: vec4<f32>,
    axis2: vec4<f32>,
    origin: vec4<f32>,
    color: vec4<f32>,
    params: vec4<u32>,
    classic_ambient: vec4<f32>,
    classic_directed: vec4<f32>,
    classic_direction: vec4<f32>,
    classic_sun_directed: vec4<f32>,
    classic_sun_direction: vec4<f32>,
    uv_xform: vec4<f32>,
    uv_cross: vec4<f32>,
    spec_light: vec4<f32>,
    spec_viewer: vec4<f32>,
    jiggle0: vec4<f32>,
    jiggle1: vec4<f32>,
    jiggle2: vec4<f32>,
    jiggle3: vec4<f32>,
    jiggle4: vec4<f32>,
    // Same storage-array stride as Ghoul2GpuDrawUniform and ghoul2_skin.wgsl,
    // even though this compute path does not evaluate Source material lighting.
    source_phong: vec4<f32>,
    source_fresnel: vec4<f32>,
    water_bands0: vec4<f32>,
    water_bands1: vec4<f32>,
    water_base: vec4<f32>,
    // Slang only (`skin_deform`); keeps the storage-array stride.
    deform_ops: array<vec4<f32>, 6>,
};
// q3 RB_CalcSpecularAlpha: (reflected light . viewer)^4, all in JKA world space.
// @djk-include lighting/model.wgsl#specular_alpha


// Storage-friendly repack of Ghoul2GpuVertex. The normal raster path keeps its
// original packed vertex format; this copy exists lazily only while RT shadows
// are active.
struct InputVertex {
    position_uv_x: vec4<f32>,
    normal_uv_y: vec4<f32>,
    bone_indices: vec4<u32>,
    weights: vec4<f32>,
    params: vec4<u32>,
};

@group(0) @binding(0) var<storage, read> input_vertices: array<InputVertex>;
@group(0) @binding(1) var<storage, read> draw_indices: array<u32>;
@group(1) @binding(0) var<storage, read> bones: array<BoneMatrix>;
@group(1) @binding(1) var<storage, read> skin_draws: array<SkinDraw>;
// Packed DynamicModelVertex words: position3, normal3, uv2, color4, depth_hack1, water_wetness1
// + foliage flag = 15 words. DYNAMIC_MODEL_VERTEX_WORDS in api.rs static-asserts the match;
// a new DynamicModelVertex field must be added to write_vertex below as well.
@group(1) @binding(2) var<storage, read_write> output_words: array<u32>;

// @djk-include geometry/skinning.wgsl#transform_point

fn skin_position(
    position: vec3<f32>,
    bone_indices: vec4<u32>,
    weights: vec4<f32>,
    weight_count: u32,
    bone_base: u32,
) -> vec3<f32> {
    let p0 = transform_point(bones[bone_base + bone_indices.x], position);
    if weight_count <= 1u {
        return p0;
    }

    let p1 = transform_point(bones[bone_base + bone_indices.y], position);
    if weight_count == 2u {
        // Exact OpenJK/RB_SurfaceGhoul optimized two-weight form, copied from
        // the existing Ghoul2 vertex shader.
        return weights.x * (p0 - p1) + p1;
    }

    let p2 = transform_point(bones[bone_base + bone_indices.z], position);
    if weight_count == 3u {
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

// @djk-include geometry/skinning.wgsl#jiggle_offset

// @djk-include geometry/skinning.wgsl#jka_to_render

// Same as ghoul2_skin.wgsl heat_source_alpha (AvP 1999 heat-source distance).
// @djk-include lighting/model.wgsl#heat_source_alpha

// @djk-include geometry/skinning.wgsl#write_f32

fn write_vertex(
    output_vertex: u32,
    position: vec3<f32>,
    normal: vec3<f32>,
    uv: vec2<f32>,
    color: vec4<f32>,
    wetness: f32,
    foliage_wind: f32,
    depth_hack: f32,
) {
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
    // RF_DEPTHHACK never applies to a skinned Ghoul2 surface, but the slot is
    // part of the stride and the reserved range is only zero-filled on the CPU,
    // so write it rather than leaving the previous frame's value behind. A warm
    // body puts its thermal heat in (0, 0.5], which both md3.wgsl depth-hack
    // tests ignore (> 0.5 view weapon, < 0 legacy blob).
    write_f32(base + 12u, depth_hack);
    write_f32(base + 13u, wetness);
    write_f32(base + 14u, foliage_wind);
}

@compute @workgroup_size(64, 1, 1)
fn cs_main(@builtin(global_invocation_id) gid: vec3<u32>) {
    let vertex_index = gid.x;
    let batch_instance = gid.y;
    if vertex_index >= arrayLength(&input_vertices) || batch_instance >= arrayLength(&draw_indices) {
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
        bone_base,
    );
    let jiggle_weight = bitcast<f32>(input.params.z);
    let jiggle_coord = bitcast<f32>(input.params.w);
    if (jiggle_weight > 0.0 && input.params.y < 5u) {
        let effective_weight = jiggle_effective_weight(draw, jiggle_weight, jiggle_coord);
        model_position += jiggle_offset(draw, input.params.y) * effective_weight;
    }

    // Match OpenJK's fast Ghoul2 normal path exactly: weight-0's bone only.
    let model_normal = transform_vector(
        bones[bone_base + input.bone_indices.x],
        input.normal_uv_y.xyz,
    );
    let world = model_to_world(draw, model_position);
    let world_normal = vec3<f32>(
        draw.axis0.x * model_normal.x + draw.axis1.x * model_normal.y + draw.axis2.x * model_normal.z,
        draw.axis0.y * model_normal.x + draw.axis1.y * model_normal.y + draw.axis2.y * model_normal.z,
        draw.axis0.z * model_normal.x + draw.axis1.z * model_normal.y + draw.axis2.z * model_normal.z,
    );
    let render_position = jka_to_render(world);
    let render_normal = normalize(vec3<f32>(world_normal.x, world_normal.z, -world_normal.y));

    var draw_color = draw.color;
    if draw.params.y != 0u {
        var incoming = 0.0;
        let light_dir = draw.classic_direction.xyz;
        let light_len_sq = dot(light_dir, light_dir);
        if light_len_sq > 1.0e-8 {
            incoming = max(dot(render_normal, light_dir * inverseSqrt(light_len_sq)), 0.0);
        }
        // Runtime sun (entity sun lighting): zero radiance when the feature is off.
        var sun_incoming = 0.0;
        let sun_dir = draw.classic_sun_direction.xyz;
        let sun_len_sq = dot(sun_dir, sun_dir);
        if sun_len_sq > 1.0e-8 {
            sun_incoming = max(dot(render_normal, sun_dir * inverseSqrt(sun_len_sq)), 0.0);
        }
        let lighting = clamp(
            (draw.classic_ambient.xyz
                + incoming * draw.classic_directed.xyz
                + sun_incoming * draw.classic_sun_directed.xyz) / 255.0,
            vec3<f32>(0.0),
            vec3<f32>(1.0),
        );
        // Negative: byte-product light, see md3.wgsl model_light_texture.
        let applied = select(lighting, -lighting, (draw.params.y & 2u) != 0u && draw.color.a > -3.0);
        draw_color = vec4<f32>(draw.color.rgb * applied, draw.color.a);
    }

    // The RT Shadows compute-skinning path also serves normal MD3 raster
    // draws. Preserve the temporary disintegration marker and hit position,
    // instead of overwriting the alpha with specular strength / heat metadata.
    // Matches the direct ghoul2_skin.wgsl vertex path without changing ABI.
    let disintegrating = (draw.color.a >= -22.01 && draw.color.a <= -20.99)
        || (draw.color.a >= -20.01 && draw.color.a <= -18.99);
    if (!disintegrating) {
        draw_color.a = draw_color.a * specular_alpha(draw, world, world_normal);
    }
    let original_uv = vec2<f32>(input.position_uv_x.w, input.normal_uv_y.w);
    let uv = select(
        original_uv * draw.uv_xform.xy + draw.uv_xform.zw
            + vec2<f32>(original_uv.y * draw.uv_cross.x, original_uv.x * draw.uv_cross.y),
        original_uv, disintegrating);
    var wetness = 0.0;
    if (draw.water_base.w > 0.5) {
        let band = clamp((render_position.y - draw.water_base.x) * 0.125, 0.0, 7.0);
        let levels = array<f32, 8>(
            draw.water_bands0.x, draw.water_bands0.y, draw.water_bands0.z, draw.water_bands0.w,
            draw.water_bands1.x, draw.water_bands1.y, draw.water_bands1.z, draw.water_bands1.w
        );
        let lo = u32(band);
        wetness = mix(levels[lo], levels[min(lo + 1u, 7u)], fract(band));
    }
    let heat_alpha = heat_source_alpha(draw, model_position);
    let thermal = select(0.0, 0.01 + 0.48 * (1.0 - heat_alpha), heat_alpha >= 0.0);
    // MD3 uses depth_hack / water_wetness / foliage_wind as a transient
    // 3-float carrier for the hit origin only on disintegration surfaces.
    write_vertex(draw.params.z + vertex_index, render_position, render_normal, uv,
        draw_color, select(wetness, draw.uv_cross.y, disintegrating),
        select(draw.axis0.w, draw.uv_cross.z, disintegrating),
        select(thermal, draw.uv_cross.x, disintegrating));
}
