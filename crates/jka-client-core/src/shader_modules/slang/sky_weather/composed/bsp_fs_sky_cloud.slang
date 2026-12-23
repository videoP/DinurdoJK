// WP05 composed source translation; no native compiler/reflection results yet.
// Origin: sky_weather.bsp.wgsl.fs_sky_cloud
// Original upstream licenses apply (vendor/blue-water-sea-and-sky/LICENSE and shader notices).
// Matrices: transposed Slang representation, row_major ABI; WGSL M*v = mul(v,M).
typedef float4 DjkArray_float4_8[8];
#include "djk_shared/simulation__SkyCloudOut_5e6bfecfa07d.slang"
#include "djk_shared/interface__Camera_eb1dd4ff6efe.slang"

[[vk::binding(0, 0)]] ConstantBuffer<Camera> camera;

bool ocean_connected_sky_below_horizon(float direction_z) {
    return (camera.render_flags.y & 65536u) != 0u && direction_z < 0.0;
}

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
    if (ocean_connected_sky_below_horizon(input.direction_z)) { discard; }
    let base = base_texture.Sample(base_sampler, input.uv) * input.color;
    if (material_alpha_rejects(base.a)) {
        discard;
    }
    return vanilla_sky_night_tone(base);
}
