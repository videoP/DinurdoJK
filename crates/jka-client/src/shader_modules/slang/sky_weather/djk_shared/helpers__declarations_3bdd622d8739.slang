
// CombineVolumetricFog for the Ninja fog volume (UE 5.6 HeightFogPixelShader.usf,
// r.VolumetricFog.UpsampleJitterMultiplier 0): a trilinear lookup of the
// integrated volume, composited as scene * transmittance + in-scattering.
// Prefixed by ninja_fog_volume_common.wgsl.


[[vk::binding(1, 0)]] Texture3D<float4> nv_integrated;
