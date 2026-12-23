#include "djk_shared/helpers__DjkArray_float4_8_d9a9a0e62662.slang"
typedef uint2 DjkArray_uint2_6[6];
#include "djk_shared/helpers__make_DjkArray_uint2_6_651b557a2f5c.slang"
#include "djk_shared/simulation__SkyCloudOut_60f6b38e5863.slang"
#include "djk_shared/helpers__sky_box_direction_a54aea45b054.slang"
#include "djk_shared/interface__Camera_eb1dd4ff6efe.slang"

[[vk::binding(0, 0)]] ConstantBuffer<Camera> camera;
#include "djk_shared/helpers__sky_box_clip_fd7a9e5351c2.slang"
#include "djk_shared/materials__Material_620f86f64d48.slang"

[[vk::binding(4, 1)]] ConstantBuffer<Material> material;
#include "djk_shared/materials__shader_stage_time_27f2f3f677f3.slang"
#include "djk_shared/simulation__sky_cloud_uv_1f0f2038e96e.slang"

#ifndef DJK_MATERIAL_KEY_FLAGS_MASK
#define DJK_MATERIAL_KEY_FLAGS_MASK 0u
#endif
static const uint MATERIAL_KEY_FLAGS_MASK = DJK_MATERIAL_KEY_FLAGS_MASK;

#ifndef DJK_MATERIAL_KEY_FLAGS
#define DJK_MATERIAL_KEY_FLAGS 0u
#endif
static const uint MATERIAL_KEY_FLAGS = DJK_MATERIAL_KEY_FLAGS;
#include "djk_shared/materials__material_flags_603b55652790.slang"

static const uint MATERIAL_FLAG_RGB_VERTEX = 0x00000001u;

static const uint MATERIAL_FLAG_RGB_ONE_MINUS_VERTEX = 0x00080000u;

static const uint MATERIAL_FLAG_ALPHA_VERTEX = 0x00100000u;

static const uint MATERIAL_FLAG_ALPHA_ONE_MINUS_VERTEX = 0x00200000u;

static const uint MATERIAL_FLAG_RGB_WAVE = 0x08000000u;
#include "djk_shared/water__wave_noise_32528a71dd7e.slang"

static const uint MATERIAL_FLAG_ALPHA_WAVE = 0x10000000u;
#include "djk_shared/water__apply_wave_gens_6e379c1c813c.slang"
#include "djk_shared/simulation__vs_sky_cloud_5d45aba4f7fe.slang"
