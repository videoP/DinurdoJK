#include "bsp_fog_apply_begin.slang"
    if ((surface_fog.flags.z > 1.5 || surface_fog.flags.y < -0.5)) {
        
        
        
        
        if ((surface_fog.flags.x > 0.5 && surface_fog.flags.y >= -0.5)) {
            return color;
        }
        if (((map_has_authored_fog && !has_map_fog)
            || (!map_has_authored_fog && !has_override))) {
            return color;
        }
        let fog = legacy_fog_color_amount(world_position);
        return float4(color.rgb * (1.0 - fog.a), color.a);
    }
    
    
#include "bsp_fog_apply_end.slang"
