// Shared WGSL source fragments. Expanded at their original declaration positions by shader_source_codegen.rs.
// Sections may require declarations in the consumer; see shader_modules/README.md.

// @djk-section legacy_additive_source
fn legacy_additive_source(source: vec4<f32>, waveform: f32, has_wave: bool) -> vec4<f32> {
    if (!has_wave) {
        return source;
    }
    if (waveform <= 0.0) {
        return vec4<f32>(vec3<f32>(0.0), source.a);
    }
    // Textures were sRGB-decoded by sampling and modulated by rgbGen wave.
    // Recover their linear sample, perform the legacy modulation in encoded
    // space with the reference 8-bit wave, then decode for WGPU blending.
    let texel_linear = max(source.rgb / waveform, vec3<f32>(0.0));
    let vertex_wave_byte = round(clamp(waveform, 0.0, 1.0) * 255.0) / 255.0;
    return vec4<f32>(legacy_rgb_decode(legacy_rgb_encode(texel_linear) * vertex_wave_byte), source.a);
}
// @djk-endsection

// @djk-section additive_time
fn additive_time(m: Material) -> f32 {
    let elapsed = camera.camera_pos_time.w - m.params.w;
    return select(elapsed, min(elapsed, m.vector_t.w), m.vector_t.w > 0.0);
}
fn additive_transform_uv(raw: vec2<f32>, m: Material) -> vec2<f32> {
    var uv = raw;
    let time = additive_time(m);
    for (var i = 0u; i < 4u; i = i + 1u) {
        if (i >= m.header.y) { break; }
        let a = m.mods[i * 2u];
        let b = m.mods[i * 2u + 1u];
        let kind = u32(a.x + 0.5);
        if (kind == 1u) {
            let scroll = a.yz * time;
            uv += scroll - floor(scroll);
        } else if (kind == 2u) {
            uv *= a.yz;
        } else if (kind == 3u) {
            let radians = -a.y * time * 0.017453292519943295;
            let c = cos(radians);
            let sn = sin(radians);
            let p = uv - vec2<f32>(0.5);
            uv = vec2<f32>(p.x * c - p.y * sn, p.x * sn + p.y * c) + vec2<f32>(0.5);
        } else if (kind == 4u) {
            uv = vec2<f32>(uv.x * a.y + uv.y * a.z + a.w,
                           uv.x * b.x + uv.y * b.y + b.z);
        }
    }
    return uv;
}
fn additive_untransform_uv(modified: vec2<f32>, m: Material) -> vec2<f32> {
    var uv = modified;
    let time = additive_time(m);
    for (var j = 0u; j < 4u; j = j + 1u) {
        if (j >= m.header.y) { break; }
        let i = m.header.y - 1u - j;
        let a = m.mods[i * 2u];
        let b = m.mods[i * 2u + 1u];
        let kind = u32(a.x + 0.5);
        if (kind == 1u) {
            let scroll = a.yz * time;
            uv -= scroll - floor(scroll);
        } else if (kind == 2u) {
            uv /= a.yz;
        } else if (kind == 3u) {
            let radians = a.y * time * 0.017453292519943295;
            let c = cos(radians);
            let sn = sin(radians);
            let p = uv - vec2<f32>(0.5);
            uv = vec2<f32>(p.x * c - p.y * sn, p.x * sn + p.y * c) + vec2<f32>(0.5);
        } else if (kind == 4u) {
            let determinant = a.y * b.y - a.z * b.x;
            let p = uv - vec2<f32>(a.w, b.z);
            uv = vec2<f32>((p.x * b.y - p.y * a.z) / determinant,
                           (p.y * a.y - p.x * b.x) / determinant);
        }
    }
    return uv;
}
// @djk-endsection

// @djk-section additive_vertex_output
fn additive_vertex_output(base: VertexOut, count: u32) -> AdditiveVertexOut {
    var out: AdditiveVertexOut;
    out.clip_position = base.clip_position;
    out.uv = base.uv;
    out.color = base.color;
    out.world_position = base.world_position;
    out.world_normal = base.world_normal;
    out.lightmap_uv = base.lightmap_uv;
    out.shell_kind = base.shell_kind;
    out.shell_fog = base.shell_fog;
    let raw_uv = additive_untransform_uv(base.uv, material);
    out.additive_uv1 = additive_transform_uv(raw_uv, additive_stage1);
    out.additive_uv2 = vec2<f32>(0.0);
    if (count == 3u) {
        out.additive_uv2 = additive_transform_uv(raw_uv, additive_stage2);
    }
    return out;
}
// @djk-endsection

// @djk-section additive_stage_tint
fn additive_stage_tint(m: Material, vertex_color: vec4<f32>, encoded_tint: bool) -> vec4<f32> {
    var color = vec4<f32>(select(m.color.rgb, vec3<f32>(1.0), encoded_tint), m.color.a);
    if ((m.header.z & MATERIAL_FLAG_RGB_VERTEX) != 0u) {
        color = vec4<f32>(color.rgb * vertex_color.rgb, color.a);
    } else if ((m.header.z & MATERIAL_FLAG_RGB_ONE_MINUS_VERTEX) != 0u) {
        color = vec4<f32>(color.rgb * (vec3<f32>(1.0) - vertex_color.rgb), color.a);
    }
    if ((m.header.z & MATERIAL_FLAG_ALPHA_VERTEX) != 0u) {
        color.a *= vertex_color.a;
    } else if ((m.header.z & MATERIAL_FLAG_ALPHA_ONE_MINUS_VERTEX) != 0u) {
        color.a *= (1.0 - vertex_color.a);
    }
    if ((m.header.z & MATERIAL_FLAG_RGB_WAVE) != 0u) {
        let wave = rgb_wave_color(m.wave_funcs.x, m.wave_rgb, additive_time(m));
        color = vec4<f32>(vec3<f32>(wave), color.a);
    }
    if ((m.header.z & MATERIAL_FLAG_ALPHA_WAVE) != 0u) {
        color.a = clamp(wave_value(m.wave_funcs.y, m.wave_alpha, additive_time(m)), 0.0, 1.0);
    }
    if ((m.header.w & MATERIAL_FLAG_BAKED_ADDITIVE) != 0u) { color = vec4<f32>(color.rgb * vertex_color.rgb, color.a); }
    return color;
}
// @djk-endsection

// @djk-section additive_weighted_sample
fn additive_weighted_sample(texel: vec4<f32>, m: Material, vertex_color: vec4<f32>, sky_gain: vec3<f32>, texel_encoded: bool) -> vec4<f32> {
    var sample: vec4<f32>;
    if ((m.header.w & MATERIAL_FLAG_ENCODED_MODULATION) != 0u) {
        // Vanilla source: stored texel bytes x rgbGen bytes (see legacy_encoded_modulate).
        var encoded = texel.rgb;
        if (!texel_encoded) { encoded = legacy_rgb_encode(texel.rgb); }
        let tint = additive_stage_tint(m, vertex_color, false);
        sample = vec4<f32>(encoded * clamp(tint.rgb, vec3<f32>(0.0), vec3<f32>(1.0)), texel.a * tint.a);
        let sky = (m.header.w & MATERIAL_FLAG_SKY_OVERLAY) != 0u;
        // The baked sky gain is modern linear light; apply it after decoding.
        if (sky || !LEGACY_WORLD_ENCODED_BLEND) {
            sample = vec4<f32>(legacy_rgb_decode(sample.rgb), sample.a);
            if (sky) { sample = vec4<f32>(sample.rgb * sky_gain, sample.a); }
            if (LEGACY_WORLD_ENCODED_BLEND) { sample = vec4<f32>(legacy_rgb_encode(sample.rgb), sample.a); }
        }
    } else {
    var linear_texel = texel;
    if (texel_encoded) { linear_texel = vec4<f32>(legacy_rgb_decode(texel.rgb), texel.a); }
    let encoded_tint = uses_legacy_constant_tint(m.header.w);
    sample = legacy_constant_sample(linear_texel, m.color.rgb, encoded_tint) * additive_stage_tint(m, vertex_color, encoded_tint);
    if ((m.header.z & MATERIAL_FLAG_LEGACY_SRGB) != 0u) {
        let has_wave = (m.header.z & MATERIAL_FLAG_RGB_WAVE) != 0u && !jk2_encoded_wave();
        var wave = 1.0;
        if (has_wave) {
            wave = rgb_wave_glow(m.wave_funcs.x, m.wave_rgb, additive_time(m));
        }
        sample = legacy_additive_source(sample, wave, has_wave);
    }
    if ((m.header.w & MATERIAL_FLAG_SKY_OVERLAY) != 0u) {
        sample = vec4<f32>(sample.rgb * sky_gain, sample.a);
    }
    // Encode EACH source before weighting/summing: E(a + b) differs from E(a) + E(b).
    if (LEGACY_WORLD_ENCODED_BLEND) {
        sample = vec4<f32>(legacy_rgb_encode(sample.rgb), sample.a);
    }
    }
    // Fixed hardware blend is ONE/ONE for every fused chain. Each authored
    // source blend retains its original factor: GL_ONE contributes raw color
    // and alpha; GL_SRC_ALPHA weights both by source alpha. The per-stage
    // uniform bit works for mixed chains without an additional PSO variant.
    let weight = select(sample.a, 1.0, (m.header.w & MATERIAL_FLAG_ADDITIVE_ONE) != 0u);
    return vec4<f32>(sample.rgb * weight, sample.a * weight);
}
fn additive_fused_contributions(input: AdditiveVertexOut, count: u32) -> vec4<f32> {
    var overlay_sky_gain = vec3<f32>(1.0);
    if (ENABLE_BAKED_SUN_RELIGHT && (!ENABLE_CLASSIC_RENDER_FLAGS || camera.render_flags.z == 0u)
        && input.lightmap_uv.x >= 0.0 && (lighting_settings.baked_sun_debug_mode.w & (1u << 7u)) != 0u
        && ((material.header.w | additive_stage1.header.w | additive_stage2.header.w) & MATERIAL_FLAG_SKY_OVERLAY) != 0u) {
        overlay_sky_gain = relit_environment_overlay_gain(input.lightmap_uv, input.world_position, input.world_normal);
    }
    let base = textureSample(base_texture, base_sampler, vanilla_wake_uv(input.uv, vanilla_wake_slope(input.world_position, material.header.w, material.header.z, material.header.x)));
    var total = additive_weighted_sample(base, material, input.color, overlay_sky_gain, encoded_modulation_stage());
    // Every companion shares the same primary inverse tcMods. Evaluate that
    // inverse once per fragment, then apply independent authored sibling tcMods.
    // Three-stage fusion previously recomputed the inverse twice; no sampling,
    // stage ordering, blending or shader permutation changes.
    let uv1 = vanilla_wake_uv(input.additive_uv1, vanilla_wake_slope(input.world_position, additive_stage1.header.w, additive_stage1.header.z, additive_stage1.header.x));
    if ((additive_stage1.header.w & MATERIAL_FLAG_ADDITIVE_CLAMP) != 0u) {
        total += additive_weighted_sample(textureSample(sky_rt, additive_clamp_sampler, uv1), additive_stage1, input.color, overlay_sky_gain, false);
    } else {
        total += additive_weighted_sample(textureSample(sky_rt, detail_sampler, uv1), additive_stage1, input.color, overlay_sky_gain, false);
    }
    if (count >= 3u) {
        let uv2 = vanilla_wake_uv(input.additive_uv2, vanilla_wake_slope(input.world_position, additive_stage2.header.w, additive_stage2.header.z, additive_stage2.header.x));
        if ((additive_stage2.header.w & MATERIAL_FLAG_ADDITIVE_CLAMP) != 0u) {
            total += additive_weighted_sample(textureSample(sky_bk, additive_clamp_sampler, uv2), additive_stage2, input.color, overlay_sky_gain, false);
        } else {
            total += additive_weighted_sample(textureSample(sky_bk, detail_sampler, uv2), additive_stage2, input.color, overlay_sky_gain, false);
        }
    }
    return total;
}
// @djk-endsection

// @djk-section opaque_stack_blend
// Mirrors slang/bsp/djk_shared/bsp_opaque_stack_blend.slang.
fn opaque_stack_factor(code: f32, source: vec4<f32>, destination: vec3<f32>) -> vec3<f32> {
    if (code < 0.5) { return vec3<f32>(0.0); }
    if (code < 1.5) { return vec3<f32>(1.0); }
    if (code < 2.5) { return source.rgb; }
    if (code < 3.5) { return vec3<f32>(1.0) - source.rgb; }
    if (code < 4.5) { return vec3<f32>(source.a); }
    if (code < 5.5) { return vec3<f32>(1.0 - source.a); }
    let covered = clamp(destination, vec3<f32>(0.0), vec3<f32>(1.0));
    if (code < 6.5) { return covered; }
    return vec3<f32>(1.0) - covered;
}
fn opaque_stack_blend(destination: vec3<f32>, texel: vec4<f32>, m: Material, vertex_color: vec4<f32>, sky: bool, sky_gain: vec3<f32>) -> vec3<f32> {
    let tint = additive_stage_tint(m, vertex_color, false);
    var rgb: vec3<f32>;
    if ((m.header.w & MATERIAL_FLAG_ENCODED_MODULATION) != 0u) {
        rgb = legacy_rgb_encode(texel.rgb) * clamp(tint.rgb, vec3<f32>(0.0), vec3<f32>(1.0));
    } else {
        rgb = legacy_rgb_encode(texel.rgb * tint.rgb);
    }
    if (sky) {
        rgb = legacy_rgb_encode(legacy_rgb_decode(rgb) * sky_gain);
    }
    let source = clamp(vec4<f32>(rgb, texel.a * tint.a), vec4<f32>(0.0), vec4<f32>(1.0));
    return max(source.rgb * opaque_stack_factor(m.deform_move_vector.x, source, destination)
        + destination * opaque_stack_factor(m.deform_move_vector.y, source, destination), vec3<f32>(0.0));
}
// @djk-endsection

// @djk-section opaque_stack_rgb
fn opaque_stack_rgb(input: VertexOut, shaded_base: vec4<f32>) -> vec4<f32> {
    // stock_footstep_sampler is additive_clamp_sampler's slot under the name the
    // shared surface code already uses; one entry point may not use both.
    // r_lightmap shows the base alone; later stages never drew over it.
    if (ENABLE_CLASSIC_RENDER_FLAGS && (camera.render_flags.z & CLASSIC_LIGHTMAP_ONLY) != 0u) {
        return shaded_base;
    }
    // Heat replay: only the emitting stages, over black.
    let heat = surface_fog.flags.y < -0.5;
    var sky_gain = vec3<f32>(1.0);
    if (ENABLE_BAKED_SUN_RELIGHT && (!ENABLE_CLASSIC_RENDER_FLAGS || camera.render_flags.z == 0u)
        && input.lightmap_uv.x >= 0.0 && (lighting_settings.baked_sun_debug_mode.w & (1u << 7u)) != 0u
        && ((additive_stage1.header.w | additive_stage2.header.w) & MATERIAL_FLAG_SKY_OVERLAY) != 0u) {
        sky_gain = relit_environment_overlay_gain(input.lightmap_uv, input.world_position, input.world_normal);
    }
    let raw_uv = additive_untransform_uv(input.uv, material);
    var color = legacy_rgb_encode(shaded_base.rgb);
    if (heat) { color = vec3<f32>(0.0); }
    let uv1 = additive_transform_uv(raw_uv, additive_stage1);
    var texel1: vec4<f32>;
    if ((additive_stage1.header.w & MATERIAL_FLAG_ADDITIVE_CLAMP) != 0u) {
        texel1 = textureSample(sky_rt, stock_footstep_sampler, uv1);
    } else {
        texel1 = textureSample(sky_rt, detail_sampler, uv1);
    }
    if (!heat || additive_stage1.deform_move_vector.z > 0.5) {
        color = opaque_stack_blend(color, texel1, additive_stage1, input.color,
            (additive_stage1.header.w & MATERIAL_FLAG_SKY_OVERLAY) != 0u, sky_gain);
    }
    if (material.deform_move_vector.w > 2.5) {
        let uv2 = additive_transform_uv(raw_uv, additive_stage2);
        var texel2: vec4<f32>;
        if ((additive_stage2.header.w & MATERIAL_FLAG_ADDITIVE_CLAMP) != 0u) {
            texel2 = textureSample(sky_bk, stock_footstep_sampler, uv2);
        } else {
            texel2 = textureSample(sky_bk, detail_sampler, uv2);
        }
        if (!heat || additive_stage2.deform_move_vector.z > 0.5) {
            color = opaque_stack_blend(color, texel2, additive_stage2, input.color,
            (additive_stage2.header.w & MATERIAL_FLAG_SKY_OVERLAY) != 0u, sky_gain);
        }
    }
    return vec4<f32>(legacy_rgb_decode(color), 1.0);
}
// @djk-endsection
