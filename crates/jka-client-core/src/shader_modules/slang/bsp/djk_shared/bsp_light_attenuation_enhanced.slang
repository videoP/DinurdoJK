#include "bsp_light_attenuation_begin.slang"
    if ((light.shadow.w >= 0.5)) {
        
        
        
        let x = distance_to_light / radius;
        if ((lighting_settings.map_minlight.w > 0.5)) {
            
            
            
            let x2 = x * x;
            let window = clamp(1.0 - x2 * x2, 0.0, 1.0);
            return window * window * (0.25 / (0.25 + x2)) * 2.04;
        }
        return max(1.0 - x * x, 0.0);
    }
#include "bsp_light_attenuation_end.slang"
