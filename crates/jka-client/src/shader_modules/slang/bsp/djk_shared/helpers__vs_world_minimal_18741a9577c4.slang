

[shader("vertex")]
MinimalVertexOut vs_world_minimal(VertexIn input) {
MinimalVertexOut output = (MinimalVertexOut)0;
    let world_position = foliage_wind_position(input.position, material_flags_w(), camera.foliage_wind);
    output.clip_position = mul(float4(world_position, 1.0), camera.view_proj);
    output.uv = generated_uv(input);
    output.lightmap_uv = input.lightmap_uv;
    output.color = input.color;
    if (((material_flags_w() & MATERIAL_FLAG_BAKED_ADDITIVE) != 0u)) { output.color = baked_additive_vertex_gain(input.color, input.lightmap_uv.x); }
    if (((material_flags_w() & MATERIAL_FLAG_WORLD_SPECULAR_ALPHA) != 0u)) {
        output.color.a = world_specular_alpha(world_position, input.normal, camera.camera_pos_time.xyz);
    }
    output.world_ao = float4(world_position, input.static_ao);
    return output;
}
