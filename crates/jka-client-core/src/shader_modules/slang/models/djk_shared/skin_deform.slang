// deformVertexes wave, bulge, normal and move on a skinned draw, in authored order, in JKA model
// space after skinning (Rust `VertexDeforms::gpu_ops_at`: same lanes as the world's
// `moved_shader_input`, with the frame time already folded into the phase).
float skin_deform_wave(uint func, float4 wave) {
    let x = frac(wave.z);
    var v = 0.0;
    if (func == 0u) {
        v = sin(x * 6.28318530718);
    } else if (func == 1u) {
        v = x < 0.25 ? 4.0 * x : (x < 0.75 ? 2.0 - 4.0 * x : 4.0 * x - 4.0);
    } else if (func == 2u) {
        v = x < 0.5 ? 1.0 : -1.0;
    } else if (func == 3u) {
        v = x;
    } else if (func == 4u) {
        v = 1.0 - x;
    } else {
        let t = wave.z * wave.w;
        let u = frac(t);
        let a = frac(sin(floor(t) * 127.1) * 43758.5453) * 2.0 - 1.0;
        let b = frac(sin((floor(t) + 1.0) * 127.1) * 43758.5453) * 2.0 - 1.0;
        v = lerp(a, b, u * u * (3.0 - 2.0 * u));
    }
    return wave.x + v * wave.y;
}

void skin_deform(uint draw_index, float2 uv, inout float3 position, inout float3 normal) {
    for (uint step = 0u; step < 3u; step++) {
        let shape = skin_draws[draw_index].deform_ops[2u * step];
        let code = uint(shape.w);
        if (code == 0u) { break; }
        let kind = code & 7u;
        if (kind == 2u) {
            // Cheap stand-in for JKA's 4D noise: a steady wobble with a different phase per vertex.
            let phase = frac(float3(dot(position, float3(0.131, 0.217, 0.343)), dot(position, float3(0.373, 0.119, 0.241)),
                dot(position, float3(0.227, 0.359, 0.103)))) * 6.28318530718;
            normal = normalize(normalize(normal) + 0.5 * shape.x * sin(phase + shape.y * float3(3.14, 2.73, 3.55)));
            continue;
        }
        var wave = skin_draws[draw_index].deform_ops[2u * step + 1u];
        if (kind == 1u) {
            wave.z += (position.x + position.y + position.z) * shape.x + uv.x * shape.y;
            position += normalize(normal) * skin_deform_wave(code >> 3u, wave);
        } else {
            // The lane holds a renderer-axis vector (x, z, -y).
            position += float3(shape.x, -shape.z, shape.y) * skin_deform_wave(code >> 3u, wave);
        }
    }
}
