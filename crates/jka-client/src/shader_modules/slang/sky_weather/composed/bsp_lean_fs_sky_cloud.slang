// WP05 composed source translation; no native compiler/reflection results yet.
// Origin: sky_weather.bsp_lean.wgsl.fs_sky_cloud
// Original upstream licenses apply (vendor/blue-water-sea-and-sky/LICENSE and shader notices).
// Matrices: transposed Slang representation, row_major ABI; WGSL M*v = mul(v,M).
typedef float4 DjkArray_float4_8[8];
#include "djk_shared/simulation__SkyCloudOut_60f6b38e5863.slang"

[[vk::binding(0, 1)]] Texture2D<float4> base_texture;

[[vk::binding(1, 1)]] SamplerState base_sampler;
#include "djk_shared/materials__Material_620f86f64d48.slang"

[[vk::binding(4, 1)]] ConstantBuffer<Material> material;

#ifndef DJK_MATERIAL_KEY_ALPHA_FUNC
#define DJK_MATERIAL_KEY_ALPHA_FUNC 0u
#endif
static const uint MATERIAL_KEY_ALPHA_FUNC = DJK_MATERIAL_KEY_ALPHA_FUNC;
#include "djk_shared/materials__material_alpha_rejects_c3eb74e2f123.slang"
#include "djk_shared/lighting__LightingSettings_ab4bcbf679da.slang"

[[vk::binding(2, 2)]] ConstantBuffer<LightingSettings> lighting_settings;
#include "djk_shared/screen__vanilla_sky_night_tone_02c14ed11a36.slang"

[shader("fragment")]
float4 fs_sky_cloud(SkyCloudOut input) : SV_Target0 {
    let base = base_texture.Sample(base_sampler, input.uv) * input.color;
    if (material_alpha_rejects(base.a)) {
        discard;
    }
    return vanilla_sky_night_tone(base);
}
