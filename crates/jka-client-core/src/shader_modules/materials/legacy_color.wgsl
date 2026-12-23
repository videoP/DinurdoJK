// Shared WGSL source fragments. Expanded at their original declaration positions by shader_source_codegen.rs.
// Sections may require declarations in the consumer; see shader_modules/README.md.

// @djk-section encoded_world_output
fn encoded_world_output(color: vec4<f32>) -> vec4<f32> {
    if (LEGACY_WORLD_ENCODED_BLEND) {
        return vec4<f32>(legacy_rgb_encode(color.rgb), color.a);
    }
    return color;
}
// @djk-endsection

// @djk-section legacy_rgb_output
fn legacy_rgb_output(color: vec4<f32>) -> vec4<f32> {
    // An encoded-modulation stage already applied its wave in encoded space.
    if ((material_flags() & MATERIAL_FLAG_LEGACY_SRGB) != 0u && !encoded_modulation_stage()) {
        let has_wave = (material_flags() & MATERIAL_FLAG_RGB_WAVE) != 0u && !jk2_encoded_wave();
        var wave = 1.0;
        if (has_wave) {
            wave = rgb_wave_glow(material.wave_funcs.x, material.wave_rgb, shader_stage_time());
        }
        let source = legacy_additive_source(color, wave, has_wave);
        if (LEGACY_WORLD_ENCODED_BLEND) {
            return vec4<f32>(legacy_rgb_encode(source.rgb), source.a);
        }
        return source;
    }
    return encoded_world_output(color);
}
// @djk-endsection

// @djk-section legacy_fog_output
fn legacy_fog_output(color: vec4<f32>, world_position: vec3<f32>, pixel_position: vec2<f32>, fog_row: f32) -> vec4<f32> {
    let shaded = legacy_rgb_output(apply_legacy_fog(color, world_position, fog_row));
    if (surface_fog.flags.z != 1.0 || surface_fog.flags.y < 0.0) {
        return shaded;
    }
    var fog = legacy_separate_fog(world_position, fog_row);
    if (fog.a <= 0.0) {
        return shaded;
    }
    if (legacy_fog.values.w >= 1.5) {
        fog = legacy_fog_dither_alpha(fog, pixel_position);
    }
    // This draw replaces the destination. Blend over its final shaded color
    // in the same display space as the legacy fog redraw.
    let encoded = select(legacy_rgb_encode(shaded.rgb), shaded.rgb, LEGACY_WORLD_ENCODED_BLEND);
    let fogged = mix(encoded, legacy_rgb_encode(fog.rgb), fog.a);
    return vec4<f32>(select(legacy_rgb_decode(fogged), fogged, LEGACY_WORLD_ENCODED_BLEND), shaded.a);
}
// @djk-endsection

// @djk-section uses_legacy_constant_tint
fn uses_legacy_constant_tint(flags_w: u32) -> bool {
    return LEGACY_WORLD_ENCODED_BLEND && !JK2_LEGACY_COLOR
        && (flags_w & MATERIAL_FLAG_LEGACY_CONSTANT_TINT) != 0u;
}
// @djk-endsection

// @djk-section encoded_modulation_stage
fn encoded_modulation_stage() -> bool {
    return (material_flags_w() & MATERIAL_FLAG_ENCODED_MODULATION) != 0u;
}
// @djk-endsection

// @djk-section legacy_encoded_modulate
fn legacy_encoded_modulate(encoded_texel: vec4<f32>, stage: vec4<f32>) -> vec4<f32> {
    let rgb = encoded_texel.rgb * clamp(stage.rgb, vec3<f32>(0.0), vec3<f32>(1.0));
    return vec4<f32>(legacy_rgb_decode(rgb), encoded_texel.a * stage.a);
}
// @djk-endsection

// @djk-section base_texel_linear
fn base_texel_linear(texel: vec4<f32>) -> vec4<f32> {
    if (encoded_modulation_stage()) {
        return vec4<f32>(legacy_rgb_decode(texel.rgb), texel.a);
    }
    return texel;
}

fn legacy_rgb_encode(value: vec3<f32>) -> vec3<f32> {
    let v = max(value, vec3<f32>(0.0));
    return select(1.055 * pow(v, vec3<f32>(1.0 / 2.4)) - vec3<f32>(0.055),
                  12.92 * v, v <= vec3<f32>(0.0031308));
}
fn legacy_rgb_decode(value: vec3<f32>) -> vec3<f32> {
    let v = max(value, vec3<f32>(0.0));
    return select(pow((v + vec3<f32>(0.055)) / 1.055, vec3<f32>(2.4)),
                  v / 12.92, v <= vec3<f32>(0.04045));
}
// JK2MV's fixed-function GL_DST_COLOR/GL_ZERO lightmap modulation works
// on encoded 8-bit color. WGPU's sRGB samplers return linear values, so only
// the JK2 variant re-encodes for this legacy multiply, then decodes once.
// In JKA this function specializes to the original single multiplication.
// JK2-only fast approximation of sRGB's transfer curve. The reference GL
// multiplication happened on encoded bytes; avoid six per-fragment pow()s.
// Max error (isolated curves) is below one encoded 8-bit step. JKA's shader
// specialization never enters this branch.
fn jk2_fast_encode(linear: vec3<f32>) -> vec3<f32> {
    let x = clamp(linear, vec3<f32>(0.0), vec3<f32>(1.0));
    let root = sqrt(x);
    let fourth = sqrt(root);
    let eighth = sqrt(fourth);
    let high = 0.662002687 * root + 0.684122060 * fourth
        - 0.323583601 * eighth - 0.022541147 * x;
    return select(high, 12.92 * x, x <= vec3<f32>(0.0031308));
}
fn jk2_fast_decode(encoded: vec3<f32>) -> vec3<f32> {
    let x = clamp(encoded, vec3<f32>(0.0), vec3<f32>(1.0));
    let high = 0.000945259493 + x * (0.032443209706 + x * (
        0.516486173775 + x * (0.700847650651 + x * (
        -0.409055501740 + x * (0.207285015737 - x * 0.048960661348)))));
    return select(high, x / 12.92, x <= vec3<f32>(0.04045));
}
fn implicit_lightmap_rgb(diffuse: vec3<f32>, lightmap: vec3<f32>) -> vec3<f32> {
    if (JK2_LEGACY_COLOR) {
        return jk2_fast_decode(jk2_fast_encode(diffuse) * jk2_fast_encode(lightmap));
    }
    return diffuse * lightmap;
}
// @djk-endsection

// @djk-section classic_three_stage_rgb
fn classic_three_stage_rgb(input: VertexOut, shaded_base: vec4<f32>) -> vec4<f32> {
    if (material.deform_move_vector.w > 1.5) { return opaque_stack_rgb(input, shaded_base); }
    let wake_uv = vanilla_wake_uv(input.uv, vanilla_wake_slope(input.world_position, material.header.w, material.header.z, material.header.x));
    // 0: base diffuse; 2: baked lightmap; 5: stage-three overlay (non-sky).
    let diffuse = textureSample(base_texture, base_sampler, wake_uv).rgb;
    let lightmap = textureSample(lightmap_texture, lightmap_sampler, input.lightmap_uv).rgb;
    let overlay_sample = textureSample(sky_rt, sky_sampler, wake_uv);
    // alphaGen vertex multiplies the authored image alpha, not replaces it.
    let vertex_alpha = clamp(input.color.a * overlay_sample.a, 0.0, 1.0);
    let encoded = mix(
        legacy_rgb_encode(diffuse) * legacy_rgb_encode(lightmap),
        legacy_rgb_encode(overlay_sample.rgb), vertex_alpha);
    // Runtime sun/cloud shadow, static AO and dynamic-light adjustments from
    // the normal world pipeline should not disappear when stages are fused.
    // Apply their delta to the legacy-composited result, attenuated by the
    // authored overlay coverage. With no extra lights, this is exactly mode 12.
    let original_base = diffuse * lightmap;
    let extra_lighting = (shaded_base.rgb - original_base) * (1.0 - vertex_alpha);
    return vec4<f32>(max(legacy_rgb_decode(encoded) + extra_lighting,
        vec3<f32>(0.0)), 1.0);
}
// @djk-endsection

// @djk-section competitive_one_stage
fn competitive_one_stage(uv: vec2<f32>) -> vec4<f32> {
    let flat = (camera.render_flags.y & (1u << 25u)) != 0u;
    var sample_color = vec4<f32>(1.0);
    if (!flat || ENABLE_ALPHA_TEST) {
        sample_color = base_texel_linear(textureSample(base_texture, base_sampler, uv));
    }
    if (ENABLE_ALPHA_TEST && material_alpha_rejects(sample_color.a * material.color.a)) {
        discard;
    }
    if (flat) {
        return vec4<f32>(0.72, 0.78, 0.81, 1.0);
    }
    return vec4<f32>(sample_color.rgb, sample_color.a * material.color.a);
}

// Experimental cheap world path: strip secondary material stages while still
// sampling the BSP baked lightmap. This is distinct from the existing unlit
// `competitive_one_stage` path. The normal classic lighting controls remain
// authoritative: r_fullbright, r_vertexLight and r_lightmap.
fn competitive_one_stage_lit(uv: vec2<f32>, lm_uv: vec2<f32>, vertex_color: vec4<f32>) -> vec4<f32> {
    let texel = base_texel_linear(textureSample(base_texture, base_sampler, uv));
    let alpha = texel.a * material.color.a;
    if (ENABLE_ALPHA_TEST && material_alpha_rejects(alpha)) {
        discard;
    }
    let classic = select(0u, camera.render_flags.z, ENABLE_CLASSIC_RENDER_FLAGS);
    let fullbright = (classic & CLASSIC_FULLBRIGHT) != 0u;
    let vertex_lit = (classic & CLASSIC_VERTEX_LIGHT) != 0u;
    let debug_lightmap = (classic & CLASSIC_LIGHTMAP_ONLY) != 0u;
    let flags = material_flags();
    let has_lightmap = (flags & (MATERIAL_FLAG_IMPLICIT_LIGHTMAP | MATERIAL_FLAG_HAS_LIGHTMAP)) != 0u;
    var light = vec3<f32>(1.0);
    if (!fullbright) {
        if (vertex_lit) {
            light = select(vertex_color.rgb, vec3<f32>(1.0), debug_lightmap);
        } else if (has_lightmap && lm_uv.x >= 0.0) {
            light = textureSample(lightmap_texture, lightmap_sampler, lm_uv).rgb;
        } else if ((flags & MATERIAL_FLAG_VERTEX_LIT) != 0u) {
            // Maps with LIGHTMAP_BY_VERTEX have no lightmap texture.
            light = vertex_color.rgb;
        }
    }
    // An authored first stage can itself be $lightmap; avoid multiplying its
    // lightmap texel twice. The stripped shader intentionally omits later
    // special-material stages, but must not fabricate a double-darkened face.
    let source_is_lightmap = (flags & MATERIAL_FLAG_EXPLICIT_LIGHTMAP) != 0u;
    if (debug_lightmap) {
        return vec4<f32>(light, alpha);
    }
    return vec4<f32>(texel.rgb * select(light, vec3<f32>(1.0), source_is_lightmap), alpha);
}
// @djk-endsection

// @djk-section legacy_constant_sample
fn legacy_constant_sample(texel: vec4<f32>, rgb: vec3<f32>, encoded_tint: bool) -> vec4<f32> {
    if (encoded_tint) {
        let tint = floor(clamp(rgb, vec3<f32>(0.0), vec3<f32>(1.0)) * 255.0) / 255.0;
        return vec4<f32>(legacy_rgb_decode(legacy_rgb_encode(texel.rgb) * tint), texel.a);
    }
    return texel;
}
// @djk-endsection
