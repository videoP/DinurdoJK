

#include "bsp_opaque_stack.slang"

float4 classic_three_stage_rgb(VertexOut input, float4 shaded_base) {
    if (material.deform_move_vector.w > 1.5) { return opaque_stack_rgb(input, shaded_base); }
let wake_uv = vanilla_wake_uv(input.uv, vanilla_wake_slope(input.world_position, material.header.w, material.header.z, material.header.x));
    
    let diffuse = textureSample(base_texture, base_sampler, wake_uv).rgb;
    let lightmap = textureSample(lightmap_texture, lightmap_sampler, input.lightmap_uv).rgb;
    let overlay_sample = textureSample(sky_rt, sky_sampler, wake_uv);
    
    let vertex_alpha = clamp(input.color.a * overlay_sample.a, 0.0, 1.0);
    let encoded = lerp(
        legacy_rgb_encode(diffuse) * legacy_rgb_encode(lightmap),
        legacy_rgb_encode(overlay_sample.rgb), vertex_alpha);
    
    
    
    
    let original_base = diffuse * lightmap;
    let extra_lighting = (shaded_base.rgb - original_base) * (1.0 - vertex_alpha);
    return float4(max(legacy_rgb_decode(encoded) + extra_lighting,
        float3(0.0)), 1.0);
}
