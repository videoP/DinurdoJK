// WP05 composed source translation; no native compiler/reflection results yet.
// Origin: sky_weather.renderer.environment.blue_water_scene.wgsl.model_sky_light
// Original upstream licenses apply (vendor/blue-water-sea-and-sky/LICENSE and shader notices).
// Matrices: transposed Slang representation, row_major ABI; WGSL M*v = mul(v,M).
typedef float3 DjkArray_float3_6[6];
DjkArray_float3_6 make_DjkArray_float3_6(float3 a0, float3 a1, float3 a2, float3 a3, float3 a4, float3 a5) { DjkArray_float3_6 result = {a0, a1, a2, a3, a4, a5}; return result; }

[[vk::binding(0, 0)]] RWStructuredBuffer<float4> model_sky;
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

static const float PI = 3.141592653589793;

float3 env_irradiance(Texture2D<float4> atlas, SamplerState atlas_sampler, SkyEnvironment env, float3 normal) {
    return env_radiance(atlas, atlas_sampler, env, normal, 1.0) * PI;
}

[[vk::binding(0, 1)]] Texture2D<float4> env_map;

[[vk::binding(1, 1)]] SamplerState env_sampler;

[[vk::binding(2, 1)]] ConstantBuffer<SkyEnvironment> env;

struct Params {
    float4 strength;
    float4 moon;
    float4 gain;
};

[[vk::binding(1, 0)]] ConstantBuffer<Params> params;

[shader("compute")]
[numthreads(6, 1, 1)]
void model_sky_light(uint i : SV_GroupIndex) {
 var axes=make_DjkArray_float3_6(float3(1.,0.,0.),float3(-1.,0.,0.),float3(0.,1.,0.),float3(0.,-1.,0.),float3(0.,0.,1.),float3(0.,0.,-1.));
 model_sky[i]=float4(env_irradiance(env_map,env_sampler,env,axes[i])/3.14159265*0.5,0.);
 if (i==0u) {
  let moon=params.strength.y>0.5;
  let color=select(moon, float3(0.70,0.82,1.)*params.moon.w, env.light_color*env.light_intensity);
  let direction=select(moon, params.moon.xyz, env.light_direction);

  let day_t=clamp((select(moon, -1., direction.y)+0.10)/0.30,0.,1.);
  let day=day_t*day_t*(3.-2.*day_t);
  let fade=select(params.gain.x<0.5, 1., 1.-day);
  model_sky[6]=float4(color*0.2,params.strength.x*fade);
  model_sky[7]=float4(direction,params.strength.z);
 }
}
