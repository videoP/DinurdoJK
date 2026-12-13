

float4 competitive_one_stage(float2 uv) {
let djk_flat = (camera.render_flags.y & (1u << 25u)) != 0u;
    var sample_color = float4(1.0);
    if ((!djk_flat || ENABLE_ALPHA_TEST)) {
        sample_color = base_texel_linear(textureSample(base_texture, base_sampler, uv));
    }
    if ((ENABLE_ALPHA_TEST && material_alpha_rejects(sample_color.a * material.color.a))) {
        discard;
    }
    if ((djk_flat)) {
        return float4(0.72, 0.78, 0.81, 1.0);
    }
    return float4(sample_color.rgb, sample_color.a * material.color.a);
}


float4 competitive_one_stage_lit(float2 uv, float2 lm_uv, float4 vertex_color) {
let texel = base_texel_linear(textureSample(base_texture, base_sampler, uv));
    let alpha = texel.a * material.color.a;
    if ((ENABLE_ALPHA_TEST && material_alpha_rejects(alpha))) {
        discard;
    }
    let classic = djk_select(0u, camera.render_flags.z, ENABLE_CLASSIC_RENDER_FLAGS);
    let fullbright = (classic & CLASSIC_FULLBRIGHT) != 0u;
    let vertex_lit = (classic & CLASSIC_VERTEX_LIGHT) != 0u;
    let debug_lightmap = (classic & CLASSIC_LIGHTMAP_ONLY) != 0u;
    let flags = material_flags();
    let has_lightmap = (flags & (MATERIAL_FLAG_IMPLICIT_LIGHTMAP | MATERIAL_FLAG_HAS_LIGHTMAP)) != 0u;
    var light = float3(1.0);
    if ((!fullbright)) {
        if ((vertex_lit)) {
            light = djk_select(vertex_color.rgb, float3(1.0), debug_lightmap);
        } else if ((has_lightmap && lm_uv.x >= 0.0)) {
            light = textureSample(lightmap_texture, lightmap_sampler, lm_uv).rgb;
        } else if (((flags & MATERIAL_FLAG_VERTEX_LIT) != 0u)) {
            
            light = vertex_color.rgb;
        }
    }
    
    
    
    let source_is_lightmap = (flags & MATERIAL_FLAG_EXPLICIT_LIGHTMAP) != 0u;
    if ((debug_lightmap)) {
        return float4(light, alpha);
    }
    return float4(texel.rgb * djk_select(light, float3(1.0), source_is_lightmap), alpha);
}
