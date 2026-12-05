// Full lean minimal entry pair (not generated recipe mode).
#define DJK_LEAN_FOG 1
#include "material_color_fog.slang"
struct VertexIn {
    [[vk::location(0)]] float3 position : TEXCOORD0;
    [[vk::location(1)]] float2 uv : TEXCOORD1;
    [[vk::location(2)]] float2 lightmap_uv : TEXCOORD2;
    [[vk::location(5)]] float3 normal : TEXCOORD5;
    [[vk::location(3)]] float4 color : TEXCOORD3;
    [[vk::location(4)]] float static_ao : TEXCOORD4;
};
struct MinimalVertexOut {
    precise float4 clip_position : SV_Position;
    [[vk::location(0)]] centroid float2 uv : TEXCOORD0;
    [[vk::location(1)]] centroid float2 lightmap_uv : TEXCOORD1;
    [[vk::location(2)]] float4 color : TEXCOORD2;
    [[vk::location(3)]] float4 world_ao : TEXCOORD3;
};

// materials/stage_animation.wgsl#apply_tc_mods
float2 apply_tc_mods(float2 base_uv, float3 world_pos) {
    var uv = base_uv;
    let time = shader_stage_time();
    for (var i = 0u; i < 4u; i = i + 1u) {
        if (i >= material.header.y) {
            break;
        }
        let a = material.mods[i * 2u];
        let b = material.mods[i * 2u + 1u];
        let kind = uint(a.x + 0.5);
        if (kind == 1u) {

            let scroll = a.yz * time;
            uv = uv + scroll - floor(scroll);
        }
        if (kind == 2u) {
            uv = uv * a.yz;
        }
        if (kind == 3u) {

            let radians = -a.y * time * 0.017453292519943295;
            let c = cos(radians);
            let sn = sin(radians);
            let p = uv - float2(0.5);
            uv = float2(p.x * c - p.y * sn, p.x * sn + p.y * c) + float2(0.5);
        }
        if (kind == 4u) {
            uv = float2(
                uv.x * a.y + uv.y * a.z + a.w,
                uv.x * b.x + uv.y * b.y + b.z
            );
        }
        if (kind == 6u) {
            let value = a.y + a.z * tc_stretch_wave(uint(b.y + 0.5), wgsl_select(a.w + time*b.x, (time+a.w)*b.x, uint(b.y + 0.5) == 5u));
            if (abs(value) > 1.0e-6) {
                uv = (uv - float2(0.5)) / value + float2(0.5);
            }
        }
        if (kind == 5u) {
            let now = a.w + time * b.x;
            let wave = float2(
                sin((now + (world_pos.x + world_pos.y) * 0.0009765625) * 6.28318530718) * a.z,
                sin((now - world_pos.z * 0.0009765625) * 6.28318530718) * a.z
            );
            uv = uv + wave;
        }
    }
    return uv;
}

// materials/stage_animation.wgsl#generated_uv
float2 generated_uv(VertexIn input) {
    var uv = input.uv;
    if (material_tc_gen() == 1u) {
        uv = input.lightmap_uv;
    }
    if (material_tc_gen() == 2u) {
        uv = float2(
            dot(input.position, material.vector_s.xyz),
            dot(input.position, material.vector_t.xyz)
        );
    }
    if (material_tc_gen() == 3u) {

        let n = normalize(input.normal);
        let view = normalize(camera.camera_pos_time.xyz - input.position);
        let reflected = reflect(-view, n);

        uv = float2(0.5 - reflected.z * 0.5, 0.5 - reflected.y * 0.5);
    }

    return apply_tc_mods(uv, input.position);
}

// lighting/baked.wgsl#baked_additive_vertex_gain
float4 baked_additive_vertex_gain(float4 color, float packed_rgb) {
    let packed = uint(round(packed_rgb));
    let authored = float3(float((packed >> 16u) & 255u),
        float((packed >> 8u) & 255u), float(packed & 255u)) / 255.0;

    let gain = color.rgb / max(authored, float3(1.0 / 255.0));
    return float4(clamp(gain, float3(0.0), float3(1.0)), color.a);
}

float3 foliage_noise_position(float3 position, float4 wind, float variation) {
    let speed = length(wind.xy);
    if (speed <= 0.00001) { return position; }
    let direction = wind.xy / speed;
    let root_m = position.xz / 64.0;
    let advected = root_m - wind.zw;

    let broad = foliage_wind_noise.SampleLevel(foliage_wind_sampler, advected * 0.025, 0.0).r * 2.0 - 1.0;
    let detail_uv = advected * 0.075
        + float2(variation * 19.17, variation * 7.31)
        + position.y * float2(0.00017, 0.00011);
    let detail = foliage_wind_noise.SampleLevel(foliage_wind_sampler, detail_uv, 0.0).r * 2.0 - 1.0;

    let response = min(speed * 0.85, 1.4);
    let along = (0.5 + 1.8 * broad + 1.9 * detail) * response;
    let across = 0.75 * detail * response;
    let horizontal = direction * along + float2(-direction.y, direction.x) * across;
    return position + float3(horizontal.x, 0.25 * detail * response, horizontal.y);
}

float3 foliage_wind_position(float3 position, uint material_word, float4 wind) {
    if ((material_word & MATERIAL_FLAG_FOLIAGE_WIND) == 0u) { return position; }
    return foliage_noise_position(position, wind, 0.0);
}

[shader("vertex")]
MinimalVertexOut vs_world_minimal(VertexIn input) {
    var output: MinimalVertexOut;
    let world_position = foliage_wind_position(input.position, material_flags_w(), camera.foliage_wind);
    output.clip_position = project_position(world_position);
    output.uv = generated_uv(input);
    output.lightmap_uv = input.lightmap_uv;
    output.color = input.color;
    if ((material_flags_w() & MATERIAL_FLAG_BAKED_ADDITIVE) != 0u) { output.color = baked_additive_vertex_gain(input.color, input.lightmap_uv.x); }
    output.world_ao = float4(world_position, input.static_ao);
    return output;
}

[shader("fragment")]
float4 fs_world_minimal(MinimalVertexOut input) : SV_Target0 {
    if ((camera.render_flags.y & (3u << 24u)) != 0u) {
        return competitive_one_stage(input.uv);
    }
    if ((camera.render_flags.y & (1u << 23u)) != 0u) {
        return competitive_one_stage_lit(input.uv, input.lightmap_uv, input.color);
    }
    let encoded_tint = uses_legacy_constant_tint(material.header.w);
    var stage_color = float4(wgsl_select(material.color.rgb, float3(1.0), encoded_tint), material.color.a);
    if ((material_flags() & MATERIAL_FLAG_RGB_VERTEX) != 0u) {
        stage_color = float4(stage_color.rgb * input.color.rgb, stage_color.a);
    } else if ((material_flags() & MATERIAL_FLAG_RGB_ONE_MINUS_VERTEX) != 0u) {
        stage_color = float4(stage_color.rgb * (float3(1.0) - input.color.rgb), stage_color.a);
    }
    if ((material_flags() & MATERIAL_FLAG_ALPHA_VERTEX) != 0u) {
        stage_color.a = stage_color.a * input.color.a;
    } else if ((material_flags() & MATERIAL_FLAG_ALPHA_ONE_MINUS_VERTEX) != 0u) {
        stage_color.a = stage_color.a * (1.0 - input.color.a);
    }
    stage_color = apply_wave_gens(stage_color);
    if ((material_flags_w() & MATERIAL_FLAG_BAKED_ADDITIVE) != 0u) { stage_color = float4(stage_color.rgb * input.color.rgb, stage_color.a); }
    let wake_slope = vanilla_wake_slope(input.world_ao.xyz, material_flags_w(), material_flags(), material_tc_gen());
    var source_sample = base_texture.Sample(base_sampler, vanilla_wake_uv(input.uv, wake_slope));

    if ((material_flags() & MATERIAL_FLAG_EXPLICIT_LIGHTMAP) != 0u) { source_sample.a = 1.0; }
    var base: float4;
    if (encoded_modulation_stage()) {
        base = legacy_encoded_modulate(source_sample, stage_color);
    } else {
        base = legacy_constant_sample(source_sample, material.color.rgb, encoded_tint) * stage_color;
    }
    let mask_alpha = wgsl_select(base.a, source_sample.a * material.color.a,
        (material_flags() & MATERIAL_FLAG_MASK_TEXTURE_ALPHA) != 0u);
    if (ENABLE_ALPHA_TEST && material_alpha_rejects(mask_alpha)) {
        discard;
    }
    if ((material_flags() & MATERIAL_FLAG_IMPLICIT_LIGHTMAP) != 0u && input.lightmap_uv.x >= 0.0) {
        let lightmap_color = lightmap_texture.Sample(lightmap_sampler, input.lightmap_uv).rgb;
        base = float4(implicit_lightmap_rgb(base.rgb, lightmap_color), base.a);
    }
    if (ENABLE_STATIC_BSP_AO && (camera.render_flags.y & 1u) != 0u
        && (material_tc_gen() == 1u || (material_flags() & MATERIAL_FLAG_IMPLICIT_LIGHTMAP) != 0u || (material_flags() & MATERIAL_FLAG_VERTEX_LIT) != 0u)) {
        base = float4(base.rgb * clamp(input.world_ao.w, 0.0, 1.0), base.a);
    }
    var result = apply_jump_shade(base, input.world_ao.xyz);
    if (ENABLE_LEGACY_FOG) {
        result = apply_legacy_fog(result, input.world_ao.xyz);
    }
    return legacy_rgb_output(result);
}
