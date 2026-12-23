
float3 env_radiance(Texture2D<float4> atlas, SamplerState atlas_sampler, SkyEnvironment env, float3 direction, float roughness) {
    return env_radiance_and_clear(atlas, atlas_sampler, env, direction, roughness).rgb;
}
