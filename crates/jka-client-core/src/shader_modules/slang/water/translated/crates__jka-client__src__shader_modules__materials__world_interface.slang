// WP04 translated source fragment: crates/jka-client-core/src/shader_modules/materials/world_interface.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.




uint material_flags() {
    return (material.header.z & ~MATERIAL_KEY_FLAGS_MASK) | (MATERIAL_KEY_FLAGS & MATERIAL_KEY_FLAGS_MASK);
}
uint material_flags_w() {
    return (material.header.w & ~MATERIAL_KEY_FLAGS_W_MASK) | (MATERIAL_KEY_FLAGS_W & MATERIAL_KEY_FLAGS_W_MASK);
}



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



struct Material {
    uint4 header;
    float4 vector_s;
    float4 vector_t;
    float4 mods[8];
    float4 color;
    float4 params;
    float4 pbr_params0;
    float4 pbr_params1;
    float4 reflection_probe;
    float4 planar_plane;
    float4 wave_rgb;
    float4 wave_alpha;
    uint4 wave_funcs;
    float4 ocean_color;
    float4 ocean_material;
    float4 ocean_waves;
    float4 ocean_blend_color;
    float4 deform_move_vector;
    float4 deform_move_wave;
    float4 deform_ops[6];
};



