#include "bsp_fog_separate_begin.slang"
    if ((surface_fog.flags.z > 1.5)) {
        return float4(0.0);
    }
#include "bsp_fog_separate_end.slang"
#include "bsp_fog_amount.slang"
