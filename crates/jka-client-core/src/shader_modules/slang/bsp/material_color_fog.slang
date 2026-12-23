// Direct source port of the named shared WGSL sections.
#include "abi.slang"

// materials/world_interface.wgsl#material_flags
uint material_flags() {
    return (material.header.z & ~MATERIAL_KEY_FLAGS_MASK) | (MATERIAL_KEY_FLAGS & MATERIAL_KEY_FLAGS_MASK);
}
uint material_flags_w() {
    return (material.header.w & ~MATERIAL_KEY_FLAGS_W_MASK) | (MATERIAL_KEY_FLAGS_W & MATERIAL_KEY_FLAGS_W_MASK);
}

// materials/world_interface.wgsl#material_alpha_rejects
bool material_alpha_rejects(float alpha) {
    let cutoff = material.params.x;
    if (MATERIAL_KEY_ALPHA_FUNC == 1u) {
        return false;
    }
    if (MATERIAL_KEY_ALPHA_FUNC == 2u) {
        return alpha < cutoff;
    }
    if (MATERIAL_KEY_ALPHA_FUNC == 3u) {
        return alpha >= -cutoff;
    }
    return (cutoff > 0.0 && alpha < cutoff) || (cutoff < 0.0 && alpha >= -cutoff);
}

// materials/stage_animation.wgsl#material_tc_gen
uint material_tc_gen() {
    if (MATERIAL_KEY_TC_GEN != 4294967295u) {
        return MATERIAL_KEY_TC_GEN;
    }
    return material.header.x;
}

// materials/stage_animation.wgsl#tc_stretch_wave
float tc_stretch_wave(uint kind, float phase) {
    let x = frac(phase);
    if (kind == 0u) { return sin(x * 6.28318530718); }
    if (kind == 1u) { return wgsl_select(wgsl_select(2.0 - 4.0*x, 4.0*x - 4.0, x >= 0.75), 4.0*x, x < 0.25); }
    if (kind == 2u) { return wgsl_select(-1.0, 1.0, x < 0.5); }
    if (kind == 3u) { return x; }
    if (kind == 4u) { return 1.0 - x; }

    let n0 = floor(phase);
    let t = frac(phase);
    let a = frac(sin(n0 * 127.1) * 43758.5453) * 2.0 - 1.0;
    let b = frac(sin((n0 + 1.0) * 127.1) * 43758.5453) * 2.0 - 1.0;
    return lerp(a, b, t*t*(3.0 - 2.0*t));
}

// materials/stage_animation.wgsl#wave_noise
float wave_noise(float t) {
    let i = floor(t);
    let u = frac(t);
    let s = u * u * (3.0 - 2.0 * u);
    let a = frac(sin(i * 127.1) * 43758.5453) * 2.0 - 1.0;
    let b = frac(sin((i + 1.0) * 127.1) * 43758.5453) * 2.0 - 1.0;
    return lerp(a, b, s);
}

float wave_value(uint func, float4 p, float time) {
    let x = frac(p.z + time * p.w);
    var v = 0.0;
    if (func == 0u) {
        v = sin(x * 6.28318530718);
    } else if (func == 1u) {
        v = wgsl_select(wgsl_select(2.0 - 4.0 * x, 4.0 * x - 4.0, x >= 0.75), 4.0 * x, x < 0.25);
    } else if (func == 2u) {
        v = wgsl_select(-1.0, 1.0, x < 0.5);
    } else if (func == 3u) {
        v = x;
    } else if (func == 4u) {
        v = 1.0 - x;
    } else {
        v = wave_noise((time + p.z) * p.w);
    }
    return p.x + v * p.y;
}

float rgb_wave_glow(uint func, float4 p, float time) {
    var v = wave_value(func, p, time);
    if (func < 5u && (camera.render_flags.y & (131072u | 262144u)) != 0u) {
        v = v * 0.5;
    }
    return clamp(v, 0.0, 1.0);
}

bool jk2_encoded_wave() {
    return (camera.render_flags.y & 524288u) != 0u;
}
float rgb_wave_color(uint func, float4 p, float time) {
    let g = rgb_wave_glow(func, p, time);
    if (jk2_encoded_wave()) {
        return wgsl_select(pow((g + 0.055) / 1.055, 2.4), g / 12.92, g <= 0.04045);
    }
    return g;
}

// materials/stage_animation.wgsl#shader_stage_time
float shader_stage_time() {
    let elapsed = camera.camera_pos_time.w - material.params.w;
    return wgsl_select(elapsed, min(elapsed, material.vector_t.w), material.vector_t.w > 0.0);
}

// materials/stage_animation.wgsl#apply_wave_gens
float4 apply_wave_gens(float4 color) {
    var result_color = color;
    let time = shader_stage_time();
    if ((material_flags() & MATERIAL_FLAG_RGB_WAVE) != 0u) {
        let g = rgb_wave_color(material.wave_funcs.x, material.wave_rgb, time);
        result_color = float4(float3(g), result_color.a);
    }
    if ((material_flags() & MATERIAL_FLAG_ALPHA_WAVE) != 0u) {
        result_color.a = clamp(wave_value(material.wave_funcs.y, material.wave_alpha, time), 0.0, 1.0);
    }
    return result_color;
}

// materials/legacy_color.wgsl#base_texel_linear
float4 base_texel_linear(float4 texel) {
    if (encoded_modulation_stage()) {
        return float4(legacy_rgb_decode(texel.rgb), texel.a);
    }
    return texel;
}

float3 legacy_rgb_encode(float3 value) {
    let v = max(value, float3(0.0));
    return wgsl_select(1.055 * pow(v, float3(1.0 / 2.4)) - float3(0.055),
                  12.92 * v, v <= float3(0.0031308));
}
float3 legacy_rgb_decode(float3 value) {
    let v = max(value, float3(0.0));
    return wgsl_select(pow((v + float3(0.055)) / 1.055, float3(2.4)),
                  v / 12.92, v <= float3(0.04045));
}

float3 jk2_fast_encode(float3 linear) {
    let x = clamp(linear, float3(0.0), float3(1.0));
    let root = sqrt(x);
    let fourth = sqrt(root);
    let eighth = sqrt(fourth);
    let high = 0.662002687 * root + 0.684122060 * fourth
        - 0.323583601 * eighth - 0.022541147 * x;
    return wgsl_select(high, 12.92 * x, x <= float3(0.0031308));
}
float3 jk2_fast_decode(float3 encoded) {
    let x = clamp(encoded, float3(0.0), float3(1.0));
    let high = 0.000945259493 + x * (0.032443209706 + x * (
        0.516486173775 + x * (0.700847650651 + x * (
        -0.409055501740 + x * (0.207285015737 - x * 0.048960661348)))));
    return wgsl_select(high, x / 12.92, x <= float3(0.04045));
}
float3 implicit_lightmap_rgb(float3 diffuse, float3 lightmap) {
    if (JK2_LEGACY_COLOR) {
        return jk2_fast_decode(jk2_fast_encode(diffuse) * jk2_fast_encode(lightmap));
    }
    return diffuse * lightmap;
}

// materials/legacy_color.wgsl#encoded_world_output
float4 encoded_world_output(float4 color) {
    if (LEGACY_WORLD_ENCODED_BLEND) {
        return float4(legacy_rgb_encode(color.rgb), color.a);
    }
    return color;
}

// materials/legacy_color.wgsl#uses_legacy_constant_tint
bool uses_legacy_constant_tint(uint flags_w) {
    return LEGACY_WORLD_ENCODED_BLEND && !JK2_LEGACY_COLOR
        && (flags_w & MATERIAL_FLAG_LEGACY_CONSTANT_TINT) != 0u;
}

// materials/legacy_color.wgsl#encoded_modulation_stage
bool encoded_modulation_stage() {
    return (material_flags_w() & MATERIAL_FLAG_ENCODED_MODULATION) != 0u;
}

// materials/legacy_color.wgsl#legacy_encoded_modulate
float4 legacy_encoded_modulate(float4 encoded_texel, float4 stage) {
    let rgb = encoded_texel.rgb * clamp(stage.rgb, float3(0.0), float3(1.0));
    return float4(legacy_rgb_decode(rgb), encoded_texel.a * stage.a);
}

// materials/legacy_color.wgsl#legacy_constant_sample
float4 legacy_constant_sample(float4 texel, float3 rgb, bool encoded_tint) {
    if (encoded_tint) {
        let tint = floor(clamp(rgb, float3(0.0), float3(1.0)) * 255.0) / 255.0;
        return float4(legacy_rgb_decode(legacy_rgb_encode(texel.rgb) * tint), texel.a);
    }
    return texel;
}

// materials/additive.wgsl#legacy_additive_source
float4 legacy_additive_source(float4 source, float waveform, bool has_wave) {
    if (!has_wave) {
        return source;
    }
    if (waveform <= 0.0) {
        return float4(float3(0.0), source.a);
    }

    let texel_linear = max(source.rgb / waveform, float3(0.0));
    let vertex_wave_byte = round(clamp(waveform, 0.0, 1.0) * 255.0) / 255.0;
    return float4(legacy_rgb_decode(legacy_rgb_encode(texel_linear) * vertex_wave_byte), source.a);
}

// materials/legacy_color.wgsl#legacy_rgb_output
float4 legacy_rgb_output(float4 color) {

    if ((material_flags() & MATERIAL_FLAG_LEGACY_SRGB) != 0u && !encoded_modulation_stage()) {
        let has_wave = (material_flags() & MATERIAL_FLAG_RGB_WAVE) != 0u && !jk2_encoded_wave();
        var wave = 1.0;
        if (has_wave) {
            wave = rgb_wave_glow(material.wave_funcs.x, material.wave_rgb, shader_stage_time());
        }
        let source = legacy_additive_source(color, wave, has_wave);
        if (LEGACY_WORLD_ENCODED_BLEND) {
            return float4(legacy_rgb_encode(source.rgb), source.a);
        }
        return source;
    }
    return encoded_world_output(color);
}

// materials/legacy_color.wgsl#competitive_one_stage
float4 competitive_one_stage(float2 uv) {
    let flat = (camera.render_flags.y & (1u << 25u)) != 0u;
    var sample_color = float4(1.0);
    if (!flat || ENABLE_ALPHA_TEST) {
        sample_color = base_texel_linear(base_texture.Sample(base_sampler, uv));
    }
    if (ENABLE_ALPHA_TEST && material_alpha_rejects(sample_color.a * material.color.a)) {
        discard;
    }
    if (flat) {
        return float4(0.72, 0.78, 0.81, 1.0);
    }
    return float4(sample_color.rgb, sample_color.a * material.color.a);
}

float4 competitive_one_stage_lit(float2 uv, float2 lm_uv, float4 vertex_color) {
    let texel = base_texel_linear(base_texture.Sample(base_sampler, uv));
    let alpha = texel.a * material.color.a;
    if (ENABLE_ALPHA_TEST && material_alpha_rejects(alpha)) {
        discard;
    }
    let classic = wgsl_select(0u, camera.render_flags.z, ENABLE_CLASSIC_RENDER_FLAGS);
    let fullbright = (classic & CLASSIC_FULLBRIGHT) != 0u;
    let vertex_lit = (classic & CLASSIC_VERTEX_LIGHT) != 0u;
    let debug_lightmap = (classic & CLASSIC_LIGHTMAP_ONLY) != 0u;
    let flags = material_flags();
    let has_lightmap = (flags & (MATERIAL_FLAG_IMPLICIT_LIGHTMAP | MATERIAL_FLAG_HAS_LIGHTMAP)) != 0u;
    var light = float3(1.0);
    if (!fullbright) {
        if (vertex_lit) {
            light = wgsl_select(vertex_color.rgb, float3(1.0), debug_lightmap);
        } else if (has_lightmap && lm_uv.x >= 0.0) {
            light = lightmap_texture.Sample(lightmap_sampler, lm_uv).rgb;
        } else if ((flags & MATERIAL_FLAG_VERTEX_LIT) != 0u) {

            light = vertex_color.rgb;
        }
    }

    let source_is_lightmap = (flags & MATERIAL_FLAG_EXPLICIT_LIGHTMAP) != 0u;
    if (debug_lightmap) {
        return float4(light, alpha);
    }
    return float4(texel.rgb * wgsl_select(light, float3(1.0), source_is_lightmap), alpha);
}

// lighting/world_fog.wgsl#legacy_srgb_channel_to_linear
float legacy_srgb_channel_to_linear(float value) {
    let c = clamp(value, 0.0, 1.0);
    return wgsl_select(c / 12.92, pow((c + 0.055) / 1.055, 2.4), c > 0.04045);
}

float3 legacy_authored_fog_color(float3 color) {

    return float3(
        legacy_srgb_channel_to_linear(color.r),
        legacy_srgb_channel_to_linear(color.g),
        legacy_srgb_channel_to_linear(color.b)
    );
}

float openjk_fog_texel_alpha(float texel_x) {

    let x = clamp(texel_x, 0.0, 255.0);
    let table_index = floor(clamp(x / 32.0, 0.0, 1.0) * 255.0);
    let table_value = sqrt(table_index / 255.0);
    return floor(table_value * 255.0) / 255.0;
}

float openjk_global_fog_alpha(float forward_normalized) {

    let texel = max(forward_normalized, 0.0) * 32.0;
    let x0 = floor(texel);
    let frac_x = frac(texel);
    let a0 = openjk_fog_texel_alpha(x0);
    let a1 = openjk_fog_texel_alpha(x0 + 1.0);
    return lerp(a0, a1, frac_x);
}

float4 apply_jump_shade(float4 color, float3 world_position) {
    if (!ENABLE_JUMP_SHADE || camera.jump_shade.w <= 0.0
        || (material_flags() & MATERIAL_FLAG_OPAQUE_STAGE) == 0u) {
        return color;
    }

    let facet = cross(ddx(world_position), ddy(world_position));
    if (abs(facet.y) <= 0.71 * length(facet)) {
        return color;
    }
    let line = camera.jump_shade.x;
    var tint: float3;
    var strength = camera.jump_shade.w;
    if (world_position.y < line) {

        let depth = line - world_position.y;
        let range = camera.jump_shade.z;
        if (depth <= range) {
            let t = depth / range;
            tint = float3(min(t * 2.0, 1.0), min((1.0 - t) * 2.0, 1.0), 0.0);
        } else if ((int(floor((depth - range) / 16.0)) & 1) == 0) {
            tint = float3(1.0, 0.0, 0.0);
        } else {
            tint = float3(1.0, 0.45, 0.75);
        }
    } else {

        let above_start = line + 1.0;
        let apex = camera.jump_shade.y;
        if (world_position.y <= above_start || world_position.y > apex) {
            return color;
        }
        let u = clamp((world_position.y - above_start) / max(apex - above_start, 1.0), 0.0, 1.0);
        tint = lerp(float3(0.0, 0.0, 0.35), float3(0.0, 0.7, 0.9), u);
        strength = strength * 0.85;
    }
    return float4(lerp(color.rgb, tint, strength), color.a);
}

float2 local_fog_ray_box(float3 origin, float3 direction, float3 mins, float3 maxs) {
    var entry = 0.0;
    var exit = 1.0e30;
    for (var axis = 0u; axis < 3u; axis = axis + 1u) {
        let d = direction[axis];
        if (abs(d) < 1.0e-6) {
            if (origin[axis] < mins[axis] || origin[axis] > maxs[axis]) {
                return float2(1.0, 0.0);
            }
        } else {
            let t0 = (mins[axis] - origin[axis]) / d;
            let t1 = (maxs[axis] - origin[axis]) / d;
            entry = max(entry, min(t0, t1));
            exit = min(exit, max(t0, t1));
        }
    }
    return float2(entry, exit);
}

float local_brush_fog_distance(float3 world_position) {
    let delta = world_position - camera.camera_pos_time.xyz;
    let distance_to_surface = length(delta);
    if (legacy_fog.local_fog_count.x == 0u || distance_to_surface < 0.00001) {
        return distance_to_surface;
    }
    let dir = delta / distance_to_surface;
    let requested_color = legacy_authored_fog_color(surface_fog.color_depth.rgb);
    var matched = false;
    var fogged_length = 0.0;
    for (var index = 0u; index < min(legacy_fog.local_fog_count.x, 16u); index = index + 1u) {
        let fog = legacy_fog.local_fogs[index];
        if (abs(fog.color_depth.w - surface_fog.color_depth.w) > 0.01
            || any(abs(fog.color_depth.rgb - requested_color) > float3(0.001))) {
            continue;
        }
        matched = true;
        let interval = local_fog_ray_box(camera.camera_pos_time.xyz, dir, fog.mins.xyz, fog.maxs.xyz);
        fogged_length = max(fogged_length,
            max(min(interval.y, distance_to_surface) - max(interval.x, 0.0), 0.0));
    }
    return wgsl_select(distance_to_surface, fogged_length, matched);
}

// lighting/world_fog.wgsl#legacy_fog_dither_alpha
float4 legacy_fog_dither_alpha(float4 fog, float2 pixel_position) {
    if (fog.a <= 0.0 || fog.a >= 1.0) {
        return fog;
    }
    const float bayer4[16] = {
         0.0,  8.0,  2.0, 10.0,
        12.0,  4.0, 14.0,  6.0,
         3.0, 11.0,  1.0,  9.0,
        15.0,  7.0, 13.0,  5.0
    };
    let x = uint(pixel_position.x) & 3u;
    let y = uint(pixel_position.y) & 3u;
    let ordered = (bayer4[y * 4u + x] + 0.5) / 16.0 - 0.5;
    let fog_luma = clamp(dot(fog.rgb, float3(0.2126, 0.7152, 0.0722)), 0.0, 1.0);
    let assumed_scene_luma = 0.15;
    let result_luma = lerp(assumed_scene_luma, fog_luma, fog.a);
    let dark_lsb = 1.0 / (255.0 * 12.92);
    let bright_lsb = 2.275 / 255.0;
    let linear_lsb = lerp(dark_lsb, bright_lsb, sqrt(result_luma));
    let color_span = max(abs(fog_luma - assumed_scene_luma), 0.12);
    let alpha_jitter = ordered * linear_lsb / color_span;
    return float4(fog.rgb, clamp(fog.a + alpha_jitter, 0.0, 1.0));
}

// bsp.wgsl::apply_legacy_fog
#ifdef DJK_LEAN_FOG
float4 apply_legacy_fog(float4 color, float3 world_position) {
    let has_map_fog = surface_fog.color_depth.a > 0.0;
    let has_override = legacy_fog.values.y > 0.001;
    let map_has_authored_fog = legacy_fog.values.z > 0.5;
    let drawfog_mode = legacy_fog.values.w;
    if (legacy_fog.values.x < 0.5) {
        return color;
    }

    if (drawfog_mode < 1.5) {
        return color;
    }

    if (drawfog_mode >= 1.5 && map_has_authored_fog && has_map_fog) {
        return color;
    }

    if (map_has_authored_fog && !has_map_fog) {
        return color;
    }
    if (!map_has_authored_fog && !has_override) {
        return color;
    }

    var fog_color = wgsl_select(
        asfloat(legacy_fog.local_fog_count.yzw),
        legacy_authored_fog_color(surface_fog.color_depth.rgb),
        has_map_fog
    );

    if (surface_fog.flags.y > 1.5) {
        fog_color = float3(1.0);
    } else if (surface_fog.flags.y > 0.5) {
        fog_color = float3(0.0);
    }
    let authored_depth = wgsl_select(1024.0, surface_fog.color_depth.a, has_map_fog);
    let radial_distance = distance(camera.camera_pos_time.xyz, world_position);
    let radial_normalized = radial_distance / max(authored_depth, 0.001);
    var local_normalized = radial_normalized;
    if (has_map_fog && surface_fog.flags.x < 0.5) {
        local_normalized = local_brush_fog_distance(world_position) / max(authored_depth, 0.001);
    }
    let camera_forward = normalize(camera.camera_forward.xyz);
    let forward_distance = max(
        dot(world_position - camera.camera_pos_time.xyz, camera_forward),
        0.0
    );
    let forward_normalized = forward_distance / max(authored_depth, 0.001);
    let authored_scale = wgsl_select(1.0, legacy_fog.values.y, has_override);

    let global_map_amount = 1.0 - exp(
        -5.5412635 * authored_scale * forward_normalized * forward_normalized
    );
    let local_map_amount = sqrt(clamp(local_normalized * authored_scale, 0.0, 1.0));
    let map_amount = wgsl_select(
        local_map_amount,
        clamp(global_map_amount, 0.0, 1.0),
        surface_fog.flags.x > 0.5
    );

    let manual_amount = 1.0 - exp(-radial_normalized * legacy_fog.values.y * 0.26);
    let amount = wgsl_select(
        clamp(manual_amount, 0.0, 1.0),
        map_amount,
        has_map_fog
    );
    return float4(lerp(color.rgb, fog_color, amount), color.a);
}
#else
float4 apply_legacy_fog(float4 color, float3 world_position) {
    let has_map_fog = surface_fog.color_depth.a > 0.0;
    let has_override = legacy_fog.values.y > 0.001;
    let map_has_authored_fog = legacy_fog.values.z > 0.5;
    let drawfog_mode = legacy_fog.values.w;
    if (legacy_fog.values.x < 0.5) {
        return color;
    }

    if (surface_fog.flags.z > 1.5 || surface_fog.flags.y < -0.5) {

        if (surface_fog.flags.x > 0.5 && surface_fog.flags.y >= -0.5) {
            return color;
        }
        if ((map_has_authored_fog && !has_map_fog)
            || (!map_has_authored_fog && !has_override)) {
            return color;
        }
        let fog = legacy_fog_color_amount(world_position);
        return float4(color.rgb * (1.0 - fog.a), color.a);
    }

    if (drawfog_mode < 1.5) {
        return color;
    }

    if (drawfog_mode >= 1.5
        && map_has_authored_fog
        && has_map_fog) {
        return color;
    }

    if (map_has_authored_fog && !has_map_fog) {
        return color;
    }
    if (!map_has_authored_fog && !has_override) {
        return color;
    }

    var fog_color = wgsl_select(
        asfloat(legacy_fog.local_fog_count.yzw),
        legacy_authored_fog_color(surface_fog.color_depth.rgb),
        has_map_fog
    );

    if (surface_fog.flags.y > 1.5) {
        fog_color = float3(1.0);
    } else if (surface_fog.flags.y > 0.5) {
        fog_color = float3(0.0);
    }
    let authored_depth = wgsl_select(1024.0, surface_fog.color_depth.a, has_map_fog);
    let radial_distance = distance(camera.camera_pos_time.xyz, world_position);
    let radial_normalized = radial_distance / max(authored_depth, 0.001);
    var local_normalized = radial_normalized;
    if (has_map_fog && surface_fog.flags.x < 0.5) {
        local_normalized = local_brush_fog_distance(world_position) / max(authored_depth, 0.001);
    }
    let camera_forward = normalize(camera.camera_forward.xyz);
    let forward_distance = max(
        dot(world_position - camera.camera_pos_time.xyz, camera_forward),
        0.0
    );
    let forward_normalized = forward_distance / max(authored_depth, 0.001);
    let authored_scale = wgsl_select(1.0, legacy_fog.values.y, has_override);

    let global_map_amount = 1.0 - exp(
        -5.5412635 * authored_scale * forward_normalized * forward_normalized
    );
    let local_map_amount = sqrt(clamp(local_normalized * authored_scale, 0.0, 1.0));
    let map_amount = wgsl_select(
        local_map_amount,
        clamp(global_map_amount, 0.0, 1.0),
        surface_fog.flags.x > 0.5
    );

    let manual_amount = 1.0 - exp(-radial_normalized * legacy_fog.values.y * 0.26);
    let amount = wgsl_select(
        clamp(manual_amount, 0.0, 1.0),
        map_amount,
        has_map_fog
    );
    return float4(lerp(color.rgb, fog_color, amount), color.a);
}
#endif

// bsp.wgsl::legacy_separate_fog
#ifdef DJK_LEAN_FOG
float4 legacy_separate_fog(float3 world_position) {
    let has_map_fog = surface_fog.color_depth.a > 0.0;
    let has_override = legacy_fog.values.y > 0.001;
    let map_has_authored_fog = legacy_fog.values.z > 0.5;
    let drawfog_mode = legacy_fog.values.w;
    if (legacy_fog.values.x < 0.5 || drawfog_mode < 0.5) {
        return float4(0.0);
    }
    if (map_has_authored_fog && !has_map_fog) {
        return float4(0.0);
    }
    if (!map_has_authored_fog && !has_override) {
        return float4(0.0);
    }

    let geometry = surface_fog.flags.x < 0.5 || surface_fog.flags.w < 0.5;
    let legacy1_geometry = drawfog_mode < 1.5 && geometry;
    let legacy2_geometry = drawfog_mode >= 1.5
        && map_has_authored_fog
        && has_map_fog
        && geometry;
    let separate_pass = legacy1_geometry || legacy2_geometry;
    if (!separate_pass) {
        return float4(0.0);
    }

    let fog_color = wgsl_select(
        asfloat(legacy_fog.local_fog_count.yzw),
        legacy_authored_fog_color(surface_fog.color_depth.rgb),
        has_map_fog
    );
    let authored_depth = wgsl_select(1024.0, surface_fog.color_depth.a, has_map_fog);
    let radial_distance = distance(camera.camera_pos_time.xyz, world_position);
    let radial_normalized = radial_distance / max(authored_depth, 0.001);
    var local_normalized = radial_normalized;
    if (has_map_fog && surface_fog.flags.x < 0.5) {
        local_normalized = local_brush_fog_distance(world_position) / max(authored_depth, 0.001);
    }
    let camera_forward = normalize(camera.camera_forward.xyz);
    let forward_distance = max(
        dot(world_position - camera.camera_pos_time.xyz, camera_forward),
        0.0
    );
    let forward_normalized = forward_distance / max(authored_depth, 0.001);
    let authored_scale = wgsl_select(1.0, legacy_fog.values.y, has_override);

    var amount = 0.0;
    if (has_map_fog) {
        if (surface_fog.flags.x > 0.5) {
            if (drawfog_mode >= 1.5) {

                let scaled = forward_normalized * authored_scale;
                amount = clamp(1.0 - exp(-5.5412635 * scaled * scaled), 0.0, 1.0);
            } else {

                amount = openjk_global_fog_alpha(forward_normalized * authored_scale);
            }
        } else {

            amount = sqrt(clamp(local_normalized * authored_scale, 0.0, 1.0));
        }
    } else {
        amount = clamp(
            1.0 - exp(-radial_normalized * legacy_fog.values.y * 0.26),
            0.0,
            1.0
        );
    }
    return float4(fog_color, amount);
}
#else
float4 legacy_separate_fog(float3 world_position) {
    let has_map_fog = surface_fog.color_depth.a > 0.0;
    let has_override = legacy_fog.values.y > 0.001;
    let map_has_authored_fog = legacy_fog.values.z > 0.5;
    let drawfog_mode = legacy_fog.values.w;
    if (legacy_fog.values.x < 0.5 || drawfog_mode < 0.5) {
        return float4(0.0);
    }

    if (surface_fog.flags.z > 1.5) {
        return float4(0.0);
    }
    if (map_has_authored_fog && !has_map_fog) {
        return float4(0.0);
    }
    if (!map_has_authored_fog && !has_override) {
        return float4(0.0);
    }

    let geometry = surface_fog.flags.x < 0.5 || surface_fog.flags.w < 0.5;
    let legacy1_geometry = drawfog_mode < 1.5 && geometry;
    let legacy2_geometry = drawfog_mode >= 1.5
        && map_has_authored_fog
        && has_map_fog
        && geometry;
    let separate_pass = legacy1_geometry || legacy2_geometry;
    if (!separate_pass) {
        return float4(0.0);
    }
    return legacy_fog_color_amount(world_position);
}
#endif

// bsp.wgsl::legacy_fog_color_amount
float4 legacy_fog_color_amount(float3 world_position) {
    let has_map_fog = surface_fog.color_depth.a > 0.0;
    let has_override = legacy_fog.values.y > 0.001;
    let drawfog_mode = legacy_fog.values.w;
    let fog_color = wgsl_select(
        asfloat(legacy_fog.local_fog_count.yzw),
        legacy_authored_fog_color(surface_fog.color_depth.rgb),
        has_map_fog
    );
    let authored_depth = wgsl_select(1024.0, surface_fog.color_depth.a, has_map_fog);
    let radial_distance = distance(camera.camera_pos_time.xyz, world_position);
    let radial_normalized = radial_distance / max(authored_depth, 0.001);
    var local_normalized = radial_normalized;
    if (has_map_fog && surface_fog.flags.x < 0.5) {
        local_normalized = local_brush_fog_distance(world_position) / max(authored_depth, 0.001);
    }
    let camera_forward = normalize(camera.camera_forward.xyz);
    let forward_distance = max(
        dot(world_position - camera.camera_pos_time.xyz, camera_forward),
        0.0
    );
    let forward_normalized = forward_distance / max(authored_depth, 0.001);
    let authored_scale = wgsl_select(1.0, legacy_fog.values.y, has_override);

    var amount = 0.0;
    if (has_map_fog) {
        if (surface_fog.flags.x > 0.5) {
            if (drawfog_mode >= 1.5) {

                let scaled = forward_normalized * authored_scale;
                amount = clamp(1.0 - exp(-5.5412635 * scaled * scaled), 0.0, 1.0);
            } else {

                amount = openjk_global_fog_alpha(forward_normalized * authored_scale);
            }
        } else {

            amount = sqrt(clamp(local_normalized * authored_scale, 0.0, 1.0));
        }
    } else {
        amount = clamp(
            1.0 - exp(-radial_normalized * legacy_fog.values.y * 0.26),
            0.0,
            1.0
        );
    }
    return float4(fog_color, amount);
}

// vanilla_water_wake.wgsl::vanilla_wake_slope
float2 vanilla_wake_slope(float3 position, uint flags_w, uint flags_z, uint tcgen) {
    if ((flags_w & MATERIAL_FLAG_VANILLA_WATER_WAKE) == 0u ||
       (flags_z & MATERIAL_FLAG_EXPLICIT_LIGHTMAP) != 0u || tcgen == 1u ||
       vanilla_wake_planes.info.w <= 0.0) { return float2(0.0); }
    let uv = (position.xz - vanilla_wake_planes.info.xy) * vanilla_wake_planes.info.z;
    if (any(uv <= float2(0.0)) || any(uv >= float2(1.0))) { return float2(0.0); }
    let edge = min(min(uv.x, 1.0-uv.x), min(uv.y, 1.0-uv.y));
    for (var layer = 0u; layer < uint(vanilla_wake_planes.info.w); layer++) {
        if (abs(position.y - vanilla_wake_planes.planes[layer].x) <= 2.0) {
            return vanilla_wake_atlas.SampleLevel(base_sampler, float3(uv, float(int(layer))), 0.0).rg * smoothstep(0.0, 0.08, edge);
        }
    }
    return float2(0.0);
}

// vanilla_water_wake.wgsl::vanilla_wake_uv
float2 vanilla_wake_uv(float2 uv, float2 slope) {
    return uv + slope * 0.12;
}

// vanilla_water_wake.wgsl::vanilla_wake_normal
float3 vanilla_wake_normal(float3 normal, float2 slope) {
    if (all(slope == float2(0.0))) { return normal; }
    return normalize(normal + float3(slope.x, 0.0, slope.y) * sign(normal.y));
}
