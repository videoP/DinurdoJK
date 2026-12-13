// WP04 source candidate, offline assembled before translation.
// Direct declaration candidate; host composition must be matched
#include "../translated/wp04_compat.slang"




struct RiverSprayView {
    float3 position;
    float3 right;
    float3 up;
    float3 forward;
    float m00;
    float m11;
    float aspect;
};
#include "djk_shared/water__RiverSprayControls_f3dcc59c65a5.slang"
[[vk::binding(1, 0)]] Texture2DArray<float4> water : register(t1, space0); 
[[vk::binding(2, 0)]] Texture2D<float4> normal_grid : register(t2, space0);
#include "djk_shared/helpers__declarations_ef177320a5f0.slang"

static int river_spray_thread = (int)0;
static int river_spray_det = (int)0;
static int river_spray_nondet = (int)0;
#include "djk_shared/water__river_spray_rand_det_b110d26ca79e.slang"


