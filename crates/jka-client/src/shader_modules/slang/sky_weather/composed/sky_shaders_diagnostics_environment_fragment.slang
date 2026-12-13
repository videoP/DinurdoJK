// WP05 composed source translation; no native compiler/reflection results yet.
// Origin: sky_weather.sky.shaders.diagnostics.wgsl.environment_fragment
// Original upstream licenses apply (vendor/blue-water-sea-and-sky/LICENSE and shader notices).
// Matrices: transposed Slang representation, row_major ABI; WGSL M*v = mul(v,M).


struct VertexOut {
    float4 position : SV_Position;
};
#include "djk_shared/interface__Diagnostics_7aab123b0292.slang"

[[vk::binding(0, 2)]] ConstantBuffer<Diagnostics> diagnostics;
#include "djk_shared/interface__SkyEnvironment_66e9ff1fee45.slang"

static const float CUBEUV_R1 = 0.8;

static const float CUBEUV_R0 = 1.0;

static const float CUBEUV_M1 = -1.0;

static const float CUBEUV_M0 = -2.0;

static const float CUBEUV_R4 = 0.4;

static const float CUBEUV_M4 = 2.0;

static const float CUBEUV_R5 = 0.305;

static const float CUBEUV_M5 = 3.0;

static const float CUBEUV_R6 = 0.21;

static const float CUBEUV_M6 = 4.0;
#include "djk_shared/materials__cube_uv_roughness_to_mip_eb4bab556597.slang"
#include "djk_shared/materials__cube_uv_face_70aa88027d7c.slang"

static const float CUBEUV_MIN_MIP_LEVEL = 4.0;
#include "djk_shared/materials__cube_uv_face_uv_be678cf44818.slang"

static const float CUBEUV_MIN_TILE_SIZE = 16.0;
#include "djk_shared/materials__cube_uv_texel_6638ad65243a.slang"
#include "djk_shared/lighting__env_radiance_and_clear_15efaca32cbb.slang"
#include "djk_shared/lighting__env_radiance_b2c6753c03dd.slang"

[[vk::binding(0, 3)]] Texture2D<float4> environment_atlas;

[[vk::binding(1, 3)]] SamplerState environment_sampler;

[[vk::binding(2, 3)]] ConstantBuffer<SkyEnvironment> environment_uniforms;

[shader("fragment")]
float4 environment_fragment(VertexOut djk_in) : SV_Target0 {
    let local = (djk_in.position.xy - diagnostics.origin) / diagnostics.tile;
    let azimuth = (local.x - 0.5) * 6.283185307179586 + diagnostics.centre_azimuth;
    let elevation = (0.5 - local.y) * 3.141592653589793;
    let direction = float3(sin(azimuth) * cos(elevation), sin(elevation), cos(azimuth) * cos(elevation));
    return float4(env_radiance(environment_atlas, environment_sampler, environment_uniforms, direction, diagnostics.roughness), 1.0);
}
