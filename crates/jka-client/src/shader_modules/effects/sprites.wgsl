// Shared WGSL source fragments. Expanded at their original declaration positions by shader_source_codegen.rs.
// Sections may require declarations in the consumer; see shader_modules/README.md.

// @djk-section EntityLightingSettings
struct EntityLightingSettings {
    values: vec4<u32>,
    legacy_fog_color_depth: vec4<f32>,
    legacy_fog_params: vec4<f32>,
};
// @djk-endsection

// @djk-section VertexOutput
struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
    @location(2) alpha_cutoff: f32,
};
// @djk-endsection

// @djk-section fs_main
fn fs_main(input: VertexOutput) -> @location(0) vec4<f32> {
    let texel = textureSample(sprite_texture, sprite_sampler, input.uv);
    // AlphaFunc GE192/GE128/GT0 tests sampled alpha multiplied by vertex fade.
    // Discard *before* depth write: opaque One/Zero stages must not paint a quad.
    if input.alpha_cutoff > 0.0 && texel.a * input.color.a < input.alpha_cutoff {
        discard;
    }
    if input.alpha_cutoff < 0.0 && texel.a * input.color.a >= -input.alpha_cutoff {
        discard;
    }
    return texel * input.color;
}
// @djk-endsection
