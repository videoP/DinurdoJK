// Shared WGSL source fragments. Expanded at their original declaration positions by shader_source_codegen.rs.
// Sections may require declarations in the consumer; see shader_modules/README.md.

// @djk-section tc_stretch_wave
fn tc_stretch_wave(kind: u32, phase: f32) -> f32 {
    let x = fract(phase);
    if (kind == 0u) { return sin(x * 6.28318530718); }
    if (kind == 1u) { return select(select(2.0 - 4.0*x, 4.0*x - 4.0, x >= 0.75), 4.0*x, x < 0.25); }
    if (kind == 2u) { return select(-1.0, 1.0, x < 0.5); }
    if (kind == 3u) { return x; }
    if (kind == 4u) { return 1.0 - x; }
    // Stable noise approximation for GF_NOISE, where the reference uses a LUT.
    let n0 = floor(phase);
    let t = fract(phase);
    let a = fract(sin(n0 * 127.1) * 43758.5453) * 2.0 - 1.0;
    let b = fract(sin((n0 + 1.0) * 127.1) * 43758.5453) * 2.0 - 1.0;
    return mix(a, b, t*t*(3.0 - 2.0*t));
}
// @djk-endsection

// @djk-section material_tc_gen
fn material_tc_gen() -> u32 {
    if (MATERIAL_KEY_TC_GEN != 4294967295u) {
        return MATERIAL_KEY_TC_GEN;
    }
    return material.header.x;
}
// @djk-endsection

// @djk-section wave_noise
fn wave_noise(t: f32) -> f32 {
    let i = floor(t);
    let u = fract(t);
    let s = u * u * (3.0 - 2.0 * u);
    let a = fract(sin(i * 127.1) * 43758.5453) * 2.0 - 1.0;
    let b = fract(sin((i + 1.0) * 127.1) * 43758.5453) * 2.0 - 1.0;
    return mix(a, b, s);
}

fn wave_value(func: u32, p: vec4<f32>, time: f32) -> f32 {
    let x = fract(p.z + time * p.w);
    var v = 0.0;
    if (func == 0u) {
        v = sin(x * 6.28318530718);
    } else if (func == 1u) {
        v = select(select(2.0 - 4.0 * x, 4.0 * x - 4.0, x >= 0.75), 4.0 * x, x < 0.25);
    } else if (func == 2u) {
        v = select(-1.0, 1.0, x < 0.5);
    } else if (func == 3u) {
        v = x;
    } else if (func == 4u) {
        v = 1.0 - x;
    } else {
        v = wave_noise((time + p.z) * p.w);
    }
    return p.x + v * p.y;
}
// jk2mv/OpenJK RB_CalcWaveColor: non-noise waves are scaled by tr.identityLight
// before the 0..1 clamp (render_flags.y bits 17/18 = overbright output on).
fn rgb_wave_glow(func: u32, p: vec4<f32>, time: f32) -> f32 {
    var v = wave_value(func, p, time);
    if (func < 5u && (camera.render_flags.y & (131072u | 262144u)) != 0u) {
        v = v * 0.5;
    }
    return clamp(v, 0.0, 1.0);
}
// Bit 19: JK2 encoded color. The glow byte multiplies the encoded texel, so
// with sRGB-decoded textures the equivalent linear multiplier is decode(glow).
fn jk2_encoded_wave() -> bool {
    return (camera.render_flags.y & 524288u) != 0u;
}
fn rgb_wave_color(func: u32, p: vec4<f32>, time: f32) -> f32 {
    let g = rgb_wave_glow(func, p, time);
    if (jk2_encoded_wave()) {
        return select(pow((g + 0.055) / 1.055, 2.4), g / 12.92, g <= 0.04045);
    }
    return g;
}
// @djk-endsection

// @djk-section shader_stage_time
fn shader_stage_time() -> f32 {
    let elapsed = camera.camera_pos_time.w - material.params.w;
    return select(elapsed, min(elapsed, material.vector_t.w), material.vector_t.w > 0.0);
}
// @djk-endsection

// @djk-section apply_wave_gens
fn apply_wave_gens(color: vec4<f32>) -> vec4<f32> {
    var out = color;
    let time = shader_stage_time();
    if ((material_flags() & MATERIAL_FLAG_RGB_WAVE) != 0u) {
        let g = rgb_wave_color(material.wave_funcs.x, material.wave_rgb, time);
        out = vec4<f32>(vec3<f32>(g), out.a);
    }
    if ((material_flags() & MATERIAL_FLAG_ALPHA_WAVE) != 0u) {
        out.a = clamp(wave_value(material.wave_funcs.y, material.wave_alpha, time), 0.0, 1.0);
    }
    return out;
}
// @djk-endsection

// @djk-section apply_tc_mods
fn apply_tc_mods(base_uv: vec2<f32>, world_pos: vec3<f32>) -> vec2<f32> {
    var uv = base_uv;
    let time = shader_stage_time();
    for (var i = 0u; i < 4u; i = i + 1u) {
        if (i >= material.header.y) {
            break;
        }
        let a = material.mods[i * 2u];
        let b = material.mods[i * 2u + 1u];
        let kind = u32(a.x + 0.5);
        if (kind == 1u) {
            // TaystJK RB_CalcScrollTexCoords wraps the offset before later tcMods.
            // This matters when rotate follows scroll: a whole-texture offset
            // cannot be discarded after the rotation.
            let scroll = a.yz * time;
            uv = uv + scroll - floor(scroll);
        }
        if (kind == 2u) {
            uv = uv * a.yz;
        }
        if (kind == 3u) {
            // TaystJK RB_CalcRotateTexCoords negates degrees-per-second.
            let radians = -a.y * time * 0.017453292519943295;
            let c = cos(radians);
            let sn = sin(radians);
            let p = uv - vec2<f32>(0.5);
            uv = vec2<f32>(p.x * c - p.y * sn, p.x * sn + p.y * c) + vec2<f32>(0.5);
        }
        if (kind == 4u) {
            uv = vec2<f32>(
                uv.x * a.y + uv.y * a.z + a.w,
                uv.x * b.x + uv.y * b.y + b.z
            );
        }
        if (kind == 6u) {
            let value = a.y + a.z * tc_stretch_wave(u32(b.y + 0.5), select(a.w + time*b.x, (time+a.w)*b.x, u32(b.y + 0.5) == 5u));
            if (abs(value) > 1.0e-6) {
                uv = (uv - vec2<f32>(0.5)) / value + vec2<f32>(0.5);
            }
        }
        if (kind == 5u) {
            let now = a.w + time * b.x;
            let wave = vec2<f32>(
                sin((now + (world_pos.x + world_pos.y) * 0.0009765625) * 6.28318530718) * a.z,
                sin((now - world_pos.z * 0.0009765625) * 6.28318530718) * a.z
            );
            uv = uv + wave;
        }
    }
    return uv;
}
// @djk-endsection

// @djk-section generated_uv
fn generated_uv(input: VertexIn) -> vec2<f32> {
    var uv = input.uv;
    if (material_tc_gen() == 1u) {
        uv = input.lightmap_uv;
    }
    if (material_tc_gen() == 2u) {
        uv = vec2<f32>(
            dot(input.position, material.vector_s.xyz),
            dot(input.position, material.vector_t.xyz)
        );
    }
    if (material_tc_gen() == 3u) {
        // Q3/JKA sphere-style environment mapping: view direction reflected by
        // the surface normal. Coordinates are in this renderer's transformed
        // [x,z,-y] space, so use render-space Y/Z for the two lookup axes.
        let n = normalize(input.normal);
        let view = normalize(camera.camera_pos_time.xyz - input.position);
        let reflected = reflect(-view, n);
        // OpenJK computes s from JKA Y and t from JKA Z. The renderer uses
        // [x,z,-y], therefore JKA Y = -render Z and JKA Z = render Y.
        uv = vec2<f32>(0.5 - reflected.z * 0.5, 0.5 - reflected.y * 0.5);
    }

    return apply_tc_mods(uv, input.position);
}
// @djk-endsection
