// Shared model family: model surface family.
#include "model_interface.slang"
#include "model_lighting.slang"
#include "model_fog.slang"
#include "model_wetness.slang"
#include "model_disintegration.slang"
#include "model_light_color.slang"
#include "model_surface_adapters.slang"
#include "model_legacy_blend.slang"
#include "model_surface.slang"
#if !DJK_MODEL_ENCODED

[shader("fragment")]
float4 fs_wireframe() : SV_Target0 {
    return float4(0.0, 1.0, 0.0, 1.0);
}
#include "model_foliage.slang"
#if DJK_MODEL_SKINNED
#include "model_ghoul2_vertex.slang"
#include "model_skin_gore.slang"
#else
#include "model_md3_vertex.slang"
#endif
#include "model_prepass.slang"
#endif
