// WP05 composed source translation; no native compiler/reflection results yet.
// Origin: sky_weather.sky.shaders.sky_mean.wgsl.main
// Original upstream licenses apply (vendor/blue-water-sea-and-sky/LICENSE and shader notices).
// Matrices: transposed Slang representation, row_major ABI; WGSL M*v = mul(v,M).


[[vk::binding(0, 1)]] RWStructuredBuffer<float4> sky_mean;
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

[[vk::binding(0, 0)]] Texture2D<float4> sky_atlas;

[[vk::binding(1, 0)]] SamplerState sky_sampler;

[[vk::binding(2, 0)]] ConstantBuffer<SkyEnvironment> sky_env;

[shader("compute")]
[numthreads(1, 1, 1)]
void main() {
    sky_mean[0] = env_radiance_and_clear(sky_atlas, sky_sampler, sky_env, float3(0.0, 1.0, 0.0), 1.0);
}
