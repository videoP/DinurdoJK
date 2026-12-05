// WP04 translated source fragment: crates/jka-client/src/shader_modules/geometry/world_vertex.wgsl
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



VertexIn moved_shader_input(VertexIn original) {
    var wp_input = original;
    let scale = wave_value(material.wave_funcs.z, material.deform_move_wave, shader_stage_time());
    wp_input.position += material.deform_move_vector.xyz * scale;
    return wp_input;
}



struct VertexIn {
    [[vk::location(0)]] float3 position : TEXCOORD0;
    [[vk::location(1)]] float2 uv : TEXCOORD1;
    [[vk::location(2)]] float2 lightmap_uv : TEXCOORD2;
    [[vk::location(5)]] float3 normal : TEXCOORD5;
    [[vk::location(3)]] float4 color : TEXCOORD3;
};



