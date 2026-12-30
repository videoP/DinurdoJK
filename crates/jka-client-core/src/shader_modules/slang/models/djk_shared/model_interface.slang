// Shared model family: model interface.
#include "model_camera.slang"
#if DJK_MODEL_SKINNED
#if !DJK_MODEL_GLASS

[[vk::binding(3, 1)]] Texture2D<float4> normal_texture : register(t3, space1);
// ModelPbr::rmo_map: R roughness, G metalness, B occlusion.
[[vk::binding(4, 1)]] Texture2D<float4> rmo_texture : register(t4, space1);
#if !DJK_MODEL_ENCODED

[[vk::binding(0, 3)]] Texture2D<float4> gore_damage : register(t0, space3);
[[vk::binding(1, 3)]] Texture2D<float4> gore_detail : register(t1, space3);
[[vk::binding(2, 3)]] Texture2D<float4> gore_metallic : register(t2, space3);
[[vk::binding(3, 3)]] SamplerState gore_sampler : register(s3, space3);
[[vk::binding(10, 3)]] TextureCube<float4> gore_reflection_probe : register(t10, space3);
[[vk::binding(11, 3)]] SamplerState gore_clamp_sampler : register(s11, space3);
#endif
#endif
#endif
#include "model_lighting_interface.slang"
#include "model_vertex_interface.slang"
#if !DJK_MODEL_GLASS
#if !DJK_MODEL_ENCODED

[[vk::binding(1, 0)]] Texture2D<float4> foliage_wind_noise : register(t1, space0);
[[vk::binding(2, 0)]] SamplerState foliage_wind_sampler : register(s2, space0);
#endif
#endif
#include "model_weather_interface.slang"
#if DJK_MODEL_GLASS

#ifndef DJK_LEGACY_ENCODED_BLEND
#define DJK_LEGACY_ENCODED_BLEND false
#endif
static const bool LEGACY_ENCODED_BLEND = DJK_LEGACY_ENCODED_BLEND;
#else
#if DJK_MODEL_ENCODED
static const bool LEGACY_ENCODED_BLEND = true;
#else
static const bool LEGACY_ENCODED_BLEND = false;
#endif
#endif
#include "model_lighting_resources.slang"
