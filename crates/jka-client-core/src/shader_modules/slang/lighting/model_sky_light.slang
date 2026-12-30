// The relit sky's light on models: the diffuse light of its CubeUV atlas on six axes, then the direct key
// (renderer/environment/model_sky_light.rs).
struct Params {
    float4 atlas;     // texel size, widest mip
    float4 direct;    // radiance, strength
    float4 direction; // toward the light, isolation
};
[[vk::binding(0, 0)]] RWStructuredBuffer<float4> model_sky;
[[vk::binding(1, 0)]] ConstantBuffer<Params> params;
[[vk::binding(2, 0)]] Texture2D<float4> atlas;
[[vk::binding(3, 0)]] SamplerState atlas_sampler;

// environment.wgsl cube_uv_texel at roughness 1 (the atlas's most blurred level, mip -2: 16 px faces), along an axis:
// the middle of its face.
float2 diffuse_texel(uint face) {
    float2 uv = float2(8.0 + float(face % 3) * 16.0, 8.0 + float(face / 3) * 16.0);
    uv.x += 6.0 * 3.0 * 16.0;
    uv.y += 4.0 * (exp2(params.atlas.z) - 16.0);
    return uv;
}

[shader("compute")]
[numthreads(1, 1, 1)]
void main() {
    // +X -X +Y -Y +Z -Z
    const uint faces[6] = { 0, 3, 1, 4, 2, 5 };
    for (uint axis = 0; axis < 6; axis++) {
        float3 mean = atlas.SampleLevel(atlas_sampler, diffuse_texel(faces[axis]) * params.atlas.xy, 0.0).rgb;
        model_sky[axis] = float4(mean * 0.5, 0.0);
    }
    model_sky[6] = params.direct;
    model_sky[7] = params.direction;
}
