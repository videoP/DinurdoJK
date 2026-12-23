
[shader("fragment")]
float4 fs_main(VertexOutput input) : SV_Target0 {
    let texel = sprite_texture.Sample(sprite_sampler, input.uv);

    if (input.alpha_cutoff > 0.0 && texel.a * input.color.a < input.alpha_cutoff) {
        discard;
    }
    if (input.alpha_cutoff < 0.0 && texel.a * input.color.a >= -input.alpha_cutoff) {
        discard;
    }
    return texel * input.color;
}
