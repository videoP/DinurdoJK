// WP05 source port; offline compiler/reflection and runtime parity pending.
// Reference: bsp.wgsl::fs_sky_outer; sky geometry, legacy color, dynamic diagnostic, Star Nest helpers
#ifndef ENABLE_SKY_DEBUG
#define ENABLE_SKY_DEBUG 1
#endif
#include "djk_shared/interface__Camera_b80155991f5f.slang"
#include "djk_shared/lighting__LightingSettings_bd9a9ff923e0.slang"
[[vk::binding(0, 0)]] ConstantBuffer<Camera> camera;
[[vk::binding(5, 1)]] Texture2D<float4> sky_rt;
[[vk::binding(6, 1)]] Texture2D<float4> sky_bk;
[[vk::binding(7, 1)]] Texture2D<float4> sky_lf;
[[vk::binding(8, 1)]] Texture2D<float4> sky_ft;
[[vk::binding(9, 1)]] Texture2D<float4> sky_up;
[[vk::binding(10, 1)]] Texture2D<float4> sky_dn;
[[vk::binding(11, 1)]] SamplerState sky_sampler;
[[vk::binding(2, 2)]] ConstantBuffer<LightingSettings> lighting_settings;
#include "djk_shared/helpers__jk2_fast_encode_a40d604e003e.slang"
#include "djk_shared/lighting__outer_sky_identity_light_47707133e722.slang"
bool ocean_connected_sky_below_horizon(float direction_z) {
    return (camera.render_flags.y & 65536u) != 0u && direction_z < 0.0;
}

[shader("fragment")]
float4 fs_sky_outer(VertexOut input) : SV_Target0 {
    if ((ENABLE_DYNAMIC_LIGHT_DEBUG && dynamic_light_debug_enabled())) {
        return float4(0.012, 0.012, 0.012, 1.0);
    }
    let direction = float3(input.sky_dir_ao.x, -input.sky_dir_ao.z, input.sky_dir_ao.y);
    if (ocean_connected_sky_below_horizon(direction.z)) {
        return float4(0.0, 0.0, 0.0, 1.0);
    }
    if (ENABLE_SKY_DEBUG) {
        let probe = (camera.render_flags.y >> 8u) & 3u;
        if (probe != 0u) { return sample_sky_cost_probe(direction, probe); }
        if ((camera.render_flags.y & 2u) != 0u) {
            return experimental_star_nest_sky(normalize(direction));
        }
    }
    return sample_outer_sky(direction);
}

