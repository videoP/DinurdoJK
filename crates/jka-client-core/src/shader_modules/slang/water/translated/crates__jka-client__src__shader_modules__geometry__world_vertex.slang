// WP04 translated source fragment: crates/jka-client-core/src/shader_modules/geometry/world_vertex.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.




struct VertexIn {
    [[vk::location(0)]] float3 position : TEXCOORD0;
    [[vk::location(1)]] float2 uv : TEXCOORD1;
    [[vk::location(2)]] float2 lightmap_uv : TEXCOORD2;
    [[vk::location(5)]] float3 normal : TEXCOORD5;
    [[vk::location(3)]] float4 color : TEXCOORD3;
    [[vk::location(4)]] float static_ao : TEXCOORD4;
};



VertexIn autosprite_input(VertexIn original) {
    var wp_input = original;
    if (original.normal.z == -1337.0) {
        let right = normalize(float3(
            camera.unjittered_view_proj[0].x,
            camera.unjittered_view_proj[1].x,
            camera.unjittered_view_proj[2].x));
        let up = normalize(float3(
            camera.unjittered_view_proj[0].y,
            camera.unjittered_view_proj[1].y,
            camera.unjittered_view_proj[2].y));
        wp_input.position = original.position + right * original.normal.x + up * original.normal.y;
        wp_input.normal = -normalize(camera.camera_forward.xyz);
    }
    return wp_input;
}

float3 billboard_oct_decode(float2 e) {
    var n = float3(e, 1.0 - abs(e.x) - abs(e.y));
    if (n.z < 0.0) {
        n.x = (1.0 - abs(e.y)) * select(e.x >= 0.0, 1.0, -1.0);
        n.y = (1.0 - abs(e.x)) * select(e.y >= 0.0, 1.0, -1.0);
    }
    return normalize(n);
}

VertexIn autosprite2_input(VertexIn original) {
    var wp_input = original;
    var major = original.normal;
    var half_width = original.lightmap_uv.x;
    var prepared = original.lightmap_uv.y == -1337.0;
    
    
    if (!prepared && original.normal.z > 2048.0) {
        major = billboard_oct_decode(original.normal.xy);
        half_width = original.normal.z - 8192.0;
        prepared = true;
    }
    if (prepared) {
        let minor = cross(major, camera.camera_forward.xyz);
        let length_sq = dot(minor, minor);
        if (length_sq > 0.000001) {
            wp_input.position = original.position + minor * (half_width * rsqrt(length_sq));
            wp_input.normal = normalize(cross(major, minor));
        } else {
            wp_input.normal = normalize(major);
        }
    }
    return wp_input;
}



// `deformVertexes` wave, bulge, normal and move in authored order (Rust `VertexDeforms::gpu_ops`):
// two lanes per step, shape.w = kind + 8 * waveform, 0 ends the list.
VertexIn moved_shader_input(VertexIn original) {
    var wp_input = original;
    let time = shader_stage_time();
    for (uint step = 0u; step < 3u; step++) {
        let shape = material.deform_ops[2u * step];
        let code = uint(shape.w);
        if (code == 0u) { break; }
        let kind = code & 7u;
        if (kind == 2u) {
            // Cheap stand-in for JKA's 4D noise: a steady wobble with a different phase per vertex.
            let p = wp_input.position;
            let phase = frac(float3(dot(p, float3(0.131, 0.217, 0.343)), dot(p, float3(0.373, 0.119, 0.241)),
                dot(p, float3(0.227, 0.359, 0.103)))) * 6.28318530718;
            let wobble = sin(phase + time * shape.y * float3(3.14, 2.73, 3.55));
            wp_input.normal = normalize(wp_input.normal + 0.5 * shape.x * wobble);
            continue;
        }
        var wave = material.deform_ops[2u * step + 1u];
        if (kind == 1u) {
            // JKA x + y + z in render coordinates.
            wave.z += (wp_input.position.x + wp_input.position.y - wp_input.position.z) * shape.x + wp_input.uv.x * shape.y;
        }
        let scale = wave_value(code >> 3u, wave, time);
        wp_input.position += djk_select(shape.xyz, wp_input.normal, kind == 1u) * scale;
    }
    return wp_input;
}



struct VertexIn {
    [[vk::location(0)]] float3 position : TEXCOORD0;
    [[vk::location(1)]] float2 uv : TEXCOORD1;
    [[vk::location(2)]] float2 lightmap_uv : TEXCOORD2;
    [[vk::location(5)]] float3 normal : TEXCOORD5;
    [[vk::location(3)]] float4 color : TEXCOORD3;
};



