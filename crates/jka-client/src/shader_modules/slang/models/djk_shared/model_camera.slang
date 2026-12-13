// Shared model family: model camera.
// WP02 standalone source candidate; derived from live WGSL and composed helpers.
// See RESULTS.md for origin, ABI and unverified backend status.
struct Camera {
    float4x4 view_proj;
    float4 camera_pos_time;
    float4 clip_plane;
    uint4 render_flags;
    float4 camera_forward;
    float4x4 unjittered_view_proj;
    float4x4 previous_unjittered_view_proj;
    float4 jump_shade;
    float4 foliage_wind;
};

#ifndef DJK_ENABLE_LEGACY_FOG
#define DJK_ENABLE_LEGACY_FOG false
#endif
static const bool ENABLE_LEGACY_FOG = DJK_ENABLE_LEGACY_FOG;

#ifndef DJK_FORCE_FOG_BLACK
#define DJK_FORCE_FOG_BLACK false
#endif
static const bool FORCE_FOG_BLACK = DJK_FORCE_FOG_BLACK;
#if !DJK_MODEL_SKINNED

#ifndef DJK_CAPTURE_OPAQUE_ALPHA
#define DJK_CAPTURE_OPAQUE_ALPHA false
#endif
static const bool CAPTURE_OPAQUE_ALPHA = DJK_CAPTURE_OPAQUE_ALPHA;
#endif

#ifndef DJK_SPEC_ERASE_DEPTH_TOLERANCE
#define DJK_SPEC_ERASE_DEPTH_TOLERANCE 0.0
#endif
static const float SPEC_ERASE_DEPTH_TOLERANCE = DJK_SPEC_ERASE_DEPTH_TOLERANCE;
#if DJK_MODEL_SKINNED

#ifndef DJK_ENABLE_SOURCE_MATERIAL
#define DJK_ENABLE_SOURCE_MATERIAL false
#endif
static const bool ENABLE_SOURCE_MATERIAL = DJK_ENABLE_SOURCE_MATERIAL;

struct BoneMatrix {
    float4 row0;
    float4 row1;
    float4 row2;
};
#include "skin_draw_layout.slang"
#endif

[[vk::binding(0, 0)]] ConstantBuffer<Camera> camera : register(b0, space0);
[[vk::binding(0, 1)]] Texture2D<float4> base_texture : register(t0, space1);
[[vk::binding(1, 1)]] SamplerState base_sampler : register(s1, space1);
