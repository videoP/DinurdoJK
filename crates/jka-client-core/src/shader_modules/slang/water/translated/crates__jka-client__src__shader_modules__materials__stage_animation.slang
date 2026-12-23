// WP04 translated source fragment: crates/jka-client-core/src/shader_modules/materials/stage_animation.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.




float tc_stretch_wave(uint kind, float phase) {
    let x = frac(phase);
    if (kind == 0u) { return sin(x * 6.28318530718); }
    if (kind == 1u) { return select(x < 0.25, 4.0*x, select(x >= 0.75, 4.0*x - 4.0, 2.0 - 4.0*x)); }
    if (kind == 2u) { return select(x < 0.5, 1.0, -1.0); }
    if (kind == 3u) { return x; }
    if (kind == 4u) { return 1.0 - x; }
    
    let n0 = floor(phase);
    let t = frac(phase);
    let a = frac(sin(n0 * 127.1) * 43758.5453) * 2.0 - 1.0;
    let b = frac(sin((n0 + 1.0) * 127.1) * 43758.5453) * 2.0 - 1.0;
    return lerp(a, b, t*t*(3.0 - 2.0*t));
}



uint material_tc_gen() {
    if (MATERIAL_KEY_TC_GEN != 4294967295u) {
        return MATERIAL_KEY_TC_GEN;
    }
    return material.header.x;
}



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
        v = select(x < 0.25, 4.0 * x, select(x >= 0.75, 4.0 * x - 4.0, 2.0 - 4.0 * x));
    } else if (func == 2u) {
        v = select(x < 0.5, 1.0, -1.0);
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
        return select(g <= 0.04045, g / 12.92, pow((g + 0.055) / 1.055, 2.4));
    }
    return g;
}



float shader_stage_time() {
    let elapsed = camera.camera_pos_time.w - material.params.w;
    return select(material.vector_t.w > 0.0, min(elapsed, material.vector_t.w), elapsed);
}



float4 apply_wave_gens(float4 color) {
    var wp_out = color;
    let time = shader_stage_time();
    if ((material_flags() & MATERIAL_FLAG_RGB_WAVE) != 0u) {
        let g = rgb_wave_color(material.wave_funcs.x, material.wave_rgb, time);
        wp_out = float4(float3(g), wp_out.a);
    }
    if ((material_flags() & MATERIAL_FLAG_ALPHA_WAVE) != 0u) {
        wp_out.a = clamp(wave_value(material.wave_funcs.y, material.wave_alpha, time), 0.0, 1.0);
    }
    return wp_out;
}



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
            let value = a.y + a.z * tc_stretch_wave(uint(b.y + 0.5), select(uint(b.y + 0.5) == 5u, (time+a.w)*b.x, a.w + time*b.x));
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



float2 generated_uv(VertexIn wp_input) {
    var uv = wp_input.uv;
    if (material_tc_gen() == 1u) {
        uv = wp_input.lightmap_uv;
    }
    if (material_tc_gen() == 2u) {
        uv = float2(
            dot(wp_input.position, material.vector_s.xyz),
            dot(wp_input.position, material.vector_t.xyz)
        );
    }
    if (material_tc_gen() == 3u) {
        
        
        
        let n = normalize(wp_input.normal);
        let view = normalize(camera.camera_pos_time.xyz - wp_input.position);
        let reflected = reflect(-view, n);
        
        
        uv = float2(0.5 - reflected.z * 0.5, 0.5 - reflected.y * 0.5);
    }

    return apply_tc_mods(uv, wp_input.position);
}



