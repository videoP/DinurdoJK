

float2 generated_uv(VertexIn input) {
var uv = input.uv;
    if ((material_tc_gen() == 1u)) {
        uv = input.lightmap_uv;
    }
    if ((material_tc_gen() == 2u)) {
        uv = float2(
            dot(input.position, material.vector_s.xyz),
            dot(input.position, material.vector_t.xyz)
        );
    }
    if ((material_tc_gen() == 3u)) {
        
        
        
        let n = normalize(input.normal);
        let view = normalize(camera.camera_pos_time.xyz - input.position);
        let reflected = reflect(-view, n);
        
        
        uv = float2(0.5 - reflected.z * 0.5, 0.5 - reflected.y * 0.5);
    }

    return apply_tc_mods(uv, input.position);
}
