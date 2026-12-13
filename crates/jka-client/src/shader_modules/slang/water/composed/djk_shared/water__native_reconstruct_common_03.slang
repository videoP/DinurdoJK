    let dim = int2(wp_dims(reduced_color));
    let loc = wp_input.clip.xy / wp_naval_camera_camera.viewport.xy * float2(dim) - 0.5;
    let origin = int2(floor(loc));
    let fraction = frac(loc);
    var result = float3(0.0);
    var weight = 0.0;
    var nearest = float3(0.0);
    var nearest_weight = -1.0;
    var glitter = float4(0.0);
    var transfer = float3(0.0);
    for (var j = 0; j < 2; j++) {
        for (var i = 0; i < 2; i++) {
            let coord = clamp(origin + int2(i,j), int2(0), dim-1);
            let sample_color = wp_load(reduced_color, coord, 0);
            let sample_z = wp_load(reduced_depth, coord, 0);
            let k = select(i == 1, fraction.x, 1.0 - fraction.x) *
                    select(j == 1, fraction.y, 1.0 - fraction.y);
            
            let agreement = exp(-abs(wp_input.clip.z - sample_z) * 600.0);
            let w = k * sample_color.a * agreement;
            result += sample_color.rgb * w;
            glitter += wp_load(reduced_glitter, coord, 0) * w;
            transfer += wp_load(reduced_transfer, coord, 0).rgb * w;
            weight += w;
            if (w > nearest_weight) { nearest_weight = w; nearest = sample_color.rgb; }
        }
    }
    if (weight <= 1e-6) {
        
        
        
        var candidate_distance = 1000.0;
        for (var j = -2; j <= 2; j++) {
            for (var i = -2; i <= 2; i++) {
                let coord = clamp(origin + int2(i,j), int2(0), dim-1);
                let color = wp_load(reduced_color, coord, 0);
                let metric = length(float2(float(i), float(j)) - fraction);
                if (color.a > 0.5 && metric < candidate_distance) {
                    candidate_distance = metric;
                    nearest = color.rgb;
                }
            }
        }
        if (candidate_distance >= 1000.0) {
            return float4(wp_load(scene_color, clamp(int2(wp_input.clip.xy), int2(0), int2(wp_naval_camera_camera.viewport.xy)-1), 0).rgb, 1.0);
        }
        return float4(nearest, 1.0);
    }
    
    let mean = glitter / weight;
    let glint = wp_naval_ocean_reflection_luminance_ceiling(mean.rgb * wp_naval_ocean_reflection_glitter_glints(wp_input.grid, pixel_area, mean.a, wp_naval_ocean_waves_waves.wind.z),
        sky_env.light_intensity * GLINT_PEAK);
    return float4(result / weight + transfer / weight * glint, 1.0);
}





[shader("fragment")]
[[vk::location(0)]] float4 motion(VertexOut wp_input) : SV_Target0 {
    return wp_naval_motion_motion_response(lerp(0.3, 1.0, smoothstep(0.0, 0.3, surface.weather.x)));
}
#include "water__JkaWaterBoundary_555c9bde7c66.slang"
#include "water__jka_water_is_admitted_exterior_207b43b5af21.slang"



static const float JKA_WATER_COVER_REACH = 2048.0;
#include "water__jka_water_covered_75cc9664874b.slang"


