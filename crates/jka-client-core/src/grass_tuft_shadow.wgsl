// Tesseract tuft alpha-tested contact shadow, reusing the prepared color records.
// @djk-include lighting/shadow_sampling.wgsl#ShadowCaster
// @djk-include geometry/grass.wgsl#GrassGlobals
// @djk-include geometry/grass.wgsl#PreparedWords
// @djk-include geometry/grass.wgsl#VertexInput
// @djk-include geometry/grass.wgsl#tuft_transform
@group(0) @binding(0) var<uniform> shadow: ShadowCaster;
@group(1) @binding(0) var<storage, read> prepared_instances: PreparedWords;
@group(2) @binding(2) var noise_sampler: sampler;
@group(2) @binding(3) var<uniform> grass: GrassGlobals;
@group(2) @binding(4) var sprite: texture_2d<f32>;
@group(2) @binding(11) var<uniform> tuft_params: vec4<f32>;
struct ShadowOut {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};
@vertex fn vs_main(input: VertexInput) -> ShadowOut {
    let base = input.instance_index * 11u;
    let camera_crush = unpack2x16float(prepared_instances.words[base+4u]);
    let bend1 = unpack2x16float(prepared_instances.words[base+8u]);
    var out: ShadowOut;
    out.uv = input.uv;
    // Source near-shadow population is 75%; the existing JKA contact radius is 6m.
    if (camera_crush.x >= 6.0 || bend1.y > 0.75) {
        out.position = vec4<f32>(2.0, 2.0, 2.0, 1.0);
        return out;
    }
    let root = bitcast<vec3<f32>>(vec3<u32>(prepared_instances.words[base], prepared_instances.words[base+1u], prepared_instances.words[base+2u]));
    let height = bitcast<f32>(prepared_instances.words[base+3u] & 0xffffff00u) * grass.params.w;
    let turn = unpack2x16float(prepared_instances.words[base+6u]);
    let bend0 = unpack2x16float(prepared_instances.words[base+7u]);
    let fade = 1.0-smoothstep(4.0, 6.0, camera_crush.x);
    let offset = tuft_offset(input.position, height, tuft_params.y, bend1.y, bend1.x, camera_crush.x, turn, bend0) * fade;
    out.position = shadow.view_proj * vec4<f32>(root+offset, 1.0);
    return out;
}
@fragment fn fs_main(input: ShadowOut) {
    let a = textureSample(sprite, noise_sampler, tuft_sprite_uv(input.uv, textureDimensions(sprite))).a;
    if (select((a <= tuft_params.x), (a >= -tuft_params.x), (tuft_params.x < 0.0))) { discard; }
}
