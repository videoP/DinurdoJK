

VertexIn moved_shader_input(VertexIn original) {
var input = original;
    let scale = wave_value(material.wave_funcs.z, material.deform_move_wave, shader_stage_time());
    input.position += material.deform_move_vector.xyz * scale;
    return input;
}
