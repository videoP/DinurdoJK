#ifndef TW_UNDERWATER_WAVE_BINDINGS
#define TW_UNDERWATER_WAVE_BINDINGS
#include "tw_ocean_params.slang"
// WP1 bake layout. An integrator that combines this with uwMap hooks must remap the set.
#ifndef TW_WAVE_SET
#define TW_WAVE_SET 1
#endif
[[vk::binding(0, TW_WAVE_SET)]] Texture2DArray<float4> oceanDisplacement;
[[vk::binding(1, TW_WAVE_SET)]] Texture2DArray<float4> oceanDerivatives;
[[vk::binding(2, TW_WAVE_SET)]] ConstantBuffer<OceanParams> ocean;
#endif
