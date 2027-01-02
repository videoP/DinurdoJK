// Debug views of a world stage. Appended to the lean BSP template, which owns
// the bindings, material helpers and varyings; never part of an ordinary stage.
#ifndef DJK_MATERIAL_MAP_DEBUG
#define DJK_MATERIAL_MAP_DEBUG 1u
#endif
static const uint MATERIAL_MAP_DEBUG = DJK_MATERIAL_MAP_DEBUG;

[shader("fragment")]
float4 fs_material_map_debug(VertexOut input) : SV_Target0 {
    let flags = material_flags();
    let map_flag = djk_select(MATERIAL_FLAG_NORMAL_MAP, MATERIAL_FLAG_HEIGHT_MAP, MATERIAL_MAP_DEBUG == 2u);
    let has_map = (flags & map_flag) != 0u;
    // The opaque stage establishes coverage. Ignore decorative blended
    // stages, but let a diffuse filter stage replace a preceding lightmap.
    if ((flags & MATERIAL_FLAG_OPAQUE_STAGE) == 0u
        && !has_map && (material_flags_w() & MATERIAL_FLAG_REVERSE_LIGHTMAP_DIFFUSE) == 0u) {
        discard;
    }
    if (ENABLE_ALPHA_TEST && material.params.x != 0.0) {
        let texture_alpha = textureSample(base_texture, base_sampler, input.uv).a;
        var stage_alpha = material.color.a;
        if ((flags & MATERIAL_FLAG_ALPHA_VERTEX) != 0u) {
            stage_alpha *= input.color.a;
        } else if ((flags & MATERIAL_FLAG_ALPHA_ONE_MINUS_VERTEX) != 0u) {
            stage_alpha *= 1.0 - input.color.a;
        }
        let alpha = texture_alpha * apply_wave_gens(float4(1.0, 1.0, 1.0, stage_alpha)).a;
        let mask_alpha = djk_select(alpha, texture_alpha * material.color.a, (flags & MATERIAL_FLAG_MASK_TEXTURE_ALPHA) != 0u);
        if (material_alpha_rejects(mask_alpha)) {
            discard;
        }
    }

    // Use pre-parallax UVs to show the height pattern without its own UV shift.
    var rgb = float3(1.0, 0.0, 1.0);
    // Z comes from X and Y, as in cotangent_normal: BC5 normal maps store no Z.
    var map_normal = float3(0.0, 0.0, 1.0);
    if (has_map && MATERIAL_MAP_DEBUG != 2u) {
        map_normal = companion_sample_normal(input.uv).xyz * 2.0 - float3(1.0);
        if (MATERIAL_MAP_DEBUG == 3u) { map_normal.xy *= material.pbr_params0.xy; }
        map_normal.z = sqrt(clamp(1.0 - dot(map_normal.xy, map_normal.xy), 0.0, 1.0));
    }
    if (MATERIAL_MAP_DEBUG == 3u) {
        // The direction the surface faces, normal map included, on JKA axes (Z up).
        let frame = cotangent_frame(input);
        let n = normalize(frame[0] * map_normal.x + frame[1] * map_normal.y + frame[2] * map_normal.z);
        rgb = float3(n.x, -n.z, n.y) * 0.5 + float3(0.5);
    } else if (has_map) {
        if (MATERIAL_MAP_DEBUG == 2u) {
            let height = companion_sample_height(input.uv, ddx(input.uv), ddy(input.uv));
            rgb = float3(djk_select(height.r, height.a, (flags & MATERIAL_FLAG_HEIGHT_FROM_ALPHA) != 0u));
        } else {
            rgb = map_normal * 0.5 + float3(0.5);
        }
    }
    if (!LEGACY_WORLD_ENCODED_BLEND) {
        rgb = legacy_rgb_decode(rgb);
    }
    return float4(rgb, 1.0);
}

[shader("fragment")]
float4 fs_material_map_skip() : SV_Target0 {
    return float4(0.0);
}

// The leading varyings every world vertex entry shares, fused ones included.
struct CostVertexOut {
    float4 clip_position : SV_Position;
    [[vk::location(0)]] centroid float2 uv : TEXCOORD0;
    [[vk::location(1)]] centroid float2 second_uv : TEXCOORD1;
    [[vk::location(2)]] float4 color : TEXCOORD2;
};

[shader("fragment")]
float4 fs_cost(CostVertexOut input) : SV_Target0 {
    let sampled = textureSample(base_texture, base_sampler, input.uv);
    var stage_alpha = material.color.a;
    if ((material.header.z & MATERIAL_FLAG_ALPHA_VERTEX) != 0u) {
        stage_alpha *= input.color.a;
    } else if ((material.header.z & MATERIAL_FLAG_ALPHA_ONE_MINUS_VERTEX) != 0u) {
        stage_alpha *= 1.0 - input.color.a;
    }
    let alpha = sampled.a * stage_alpha;
    let source_alpha = sampled.a * material.color.a;
    let mask_alpha = djk_select(alpha, source_alpha, (material.header.z & MATERIAL_FLAG_MASK_TEXTURE_ALPHA) != 0u);
    if ((material.params.x > 0.0 && mask_alpha < material.params.x)
        || (material.params.x < 0.0 && mask_alpha >= -material.params.x)) {
        discard;
    }
    if (alpha <= 0.001) { discard; }
    // One additive contribution per *surviving fragment*.
    // No blend-alpha attenuation: even a very translucent pixel executes FS work.
    return float4(max(material.params.z, 0.0), 0.0, 0.0, 0.0);
}
