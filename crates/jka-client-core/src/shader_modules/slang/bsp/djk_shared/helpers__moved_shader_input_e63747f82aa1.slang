

// `deformVertexes` wave, bulge, normal and move in authored order (Rust `VertexDeforms::gpu_ops`):
// two lanes per step, shape.w = kind + 8 * waveform, 0 ends the list.
VertexIn moved_shader_input(VertexIn original) {
    var input = original;
    let time = shader_stage_time();
    for (uint step = 0u; step < 3u; step++) {
        let shape = material.deform_ops[2u * step];
        let code = uint(shape.w);
        if (code == 0u) { break; }
        let kind = code & 7u;
        if (kind == 2u) {
            // Cheap stand-in for JKA's 4D noise: a steady wobble with a different phase per vertex.
            let p = input.position;
            let phase = frac(float3(dot(p, float3(0.131, 0.217, 0.343)), dot(p, float3(0.373, 0.119, 0.241)),
                dot(p, float3(0.227, 0.359, 0.103)))) * 6.28318530718;
            let wobble = sin(phase + time * shape.y * float3(3.14, 2.73, 3.55));
            input.normal = normalize(input.normal + 0.5 * shape.x * wobble);
            continue;
        }
        var wave = material.deform_ops[2u * step + 1u];
        if (kind == 1u) {
            // JKA x + y + z in render coordinates.
            wave.z += (input.position.x + input.position.y - input.position.z) * shape.x + input.uv.x * shape.y;
        }
        let scale = wave_value(code >> 3u, wave, time);
        input.position += djk_select(shape.xyz, input.normal, kind == 1u) * scale;
    }
    return input;
}
