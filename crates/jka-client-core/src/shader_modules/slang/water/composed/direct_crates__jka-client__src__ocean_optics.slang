// WP04 source candidate, offline assembled before translation.
// Direct declaration candidate; host composition must be matched
#include "../translated/wp04_compat.slang"
#include "djk_shared/atmosphere__SkyFogRegion_0690fadc3900.slang"
COLOR_DECLARATION
[[vk::binding(1, 0)]] SamplerState scene_sampler : register(s1, space0);
DEPTH_DECLARATION
[[vk::binding(3, 0)]] ConstantBuffer<Optics> optics : register(b3, space0);
#include "djk_shared/helpers__declarations_6111da799c27.slang"



[[vk::binding(0, 1)]] Texture2DArray<float4> wave_displacement : register(t0, space1);
[[vk::binding(1, 1)]] Texture2DArray<float4> wave_normal : register(t1, space1);
[[vk::binding(2, 1)]] SamplerState wave_sampler : register(s2, space1);
[[vk::binding(3, 1)]] ConstantBuffer<OceanRenderSettings> ocean : register(b3, space1);






static const float CAUSTIC_RECEIVER_MARGIN = 0.75;


static const bool JKA_HYBRID_WAVE = false;



static const bool JKA_SUBMERGED_FOG = false;
#include "djk_shared/water__jka_wave_height_623993caa68e.slang"










static const uint OCEAN_MAX_SPANS = 8u;
static float2 g_spans[OCEAN_MAX_SPANS] = (float2[OCEAN_MAX_SPANS])0;
static uint g_span_count = (uint)0;
static float g_eye_depth = (float)0;



static const float MASK_DRY_DEPTH = 128.0;
#include "djk_shared/screen__note_eye_depth_3c97cf8c1c13.slang"

static const int MASK_FINE_AXIS = 32;
#include "djk_shared/helpers__mask_segment_class_cf956e7c0399.slang"
#include "djk_shared/screen__capture_sample_6d4dbb38d891.slang"

OpticalSample capture_pixel(float4 p) {
    let pixel = int2(p.xy);
    let uv = p.xy / float2(wp_dims(scene_color));
    CAPTURE_BODY
}
#include "djk_shared/helpers__fs_capture_301d8d06059f.slang"


