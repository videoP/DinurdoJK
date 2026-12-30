// r_aoDebug 3 over models: the AO channel of their `_rmo` map, where the model is the visible surface.
// Separate from ghoul2_skin.slang so it does not change the shader cache of ordinary models.
// DJK_SAMPLES (renderer/models/ao_debug.rs) is set only when the scene depth is multisampled.
#define DJK_MODEL_SKINNED 1
#define DJK_MODEL_ENCODED 0
#define DJK_MODEL_GLASS 0
#include "djk_shared/model_surface_family.slang"

// Clear of the gore and motion bindings in this group.
#ifdef DJK_SAMPLES
[[vk::binding(20, 3)]] Texture2DMS<float> ao_debug_depth : register(t20, space3);
#else
[[vk::binding(20, 3)]] Texture2D<float> ao_debug_depth : register(t20, space3);
#endif

// `WHITE` in ao_fields/ao_world.slang.
static const float AO_DEBUG_WHITE = 0.8;

[shader("fragment")]
float4 fs_ao_debug(VertexOut input) : SV_Target0 {
    let pixel = int2(input.clip_position.xy);
    let slope = fwidth(input.clip_position.z);
    let occlusion = clamp(rmo_texture.Sample(base_sampler, input.uv).b, 0.0, 1.0);
#ifdef DJK_SAMPLES
    var seen = 0.0;
    for (var i = 0u; i < DJK_SAMPLES; i++) { seen = max(seen, ao_debug_depth.Load(pixel, int(i))); }
#else
    let seen = ao_debug_depth.Load(int3(pixel, 0));
#endif
    // Something else is in front here, or the surface was cut away.
    if (abs(seen - input.clip_position.z) > slope + seen * 0.002) { discard; }
    return float4(float3(occlusion * AO_DEBUG_WHITE), 1.0);
}
