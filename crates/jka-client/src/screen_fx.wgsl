// @djk-include ui/composite.wgsl#VertexIn

// @djk-include ui/composite.wgsl#VertexOut

@group(0) @binding(0) var effect_texture: texture_2d<f32>;
@group(0) @binding(1) var effect_sampler: sampler;

@vertex
// @djk-include ui/composite.wgsl#vs_main

@fragment
fn fs_main(input: VertexOut) -> @location(0) vec4<f32> {
    let texel = textureSampleLevel(effect_texture, effect_sampler, input.uv, 0.0) * input.color;
    if (input.alpha_test > 1.5 && input.alpha_test < 2.5 && texel.a < 0.5) { discard; }
    if (input.alpha_test > 2.5 && input.alpha_test < 3.5 && texel.a < 0.75) { discard; }
    if (input.alpha_test > 3.5 && input.alpha_test < 4.5 && texel.a <= 0.0) { discard; }
    if (input.alpha_test > 4.5 && texel.a >= 0.5) { discard; }
    return texel;
}
