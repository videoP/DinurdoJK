#include "bsp_opaque_stack_blend.slang"

float4 opaque_stack_rgb(VertexOut input, float4 shaded_base) {
    // r_lightmap shows the base alone; later stages never drew over it.
    if (ENABLE_CLASSIC_RENDER_FLAGS && (camera.render_flags.z & CLASSIC_LIGHTMAP_ONLY) != 0u) {
        return shaded_base;
    }
    // Heat replay: only the emitting stages, over black.
    let heat = surface_fog.flags.y < -0.5;
    var sky_gain = float3(1.0);
    if (ENABLE_BAKED_SUN_RELIGHT && (!ENABLE_CLASSIC_RENDER_FLAGS || camera.render_flags.z == 0u)
        && input.lightmap_uv.x >= 0.0 && (lighting_settings.baked_sun_debug_mode.w & (1u << 7u)) != 0u
        && ((additive_stage1.header.w | additive_stage2.header.w) & MATERIAL_FLAG_SKY_OVERLAY) != 0u) {
        sky_gain = relit_environment_overlay_gain(input.lightmap_uv, input.world_position, input.world_normal);
    }
    let raw_uv = additive_untransform_uv(input.uv, djk_value_material());
    var color = legacy_rgb_encode(shaded_base.rgb);
    if (heat) { color = float3(0.0); }
    let uv1 = additive_transform_uv(raw_uv, djk_value_additive_stage1());
    float4 texel1 = float4(0.0);
    if ((additive_stage1.header.w & MATERIAL_FLAG_ADDITIVE_CLAMP) != 0u) {
        texel1 = textureSample(sky_rt, additive_clamp_sampler, uv1);
    } else {
        texel1 = textureSample(sky_rt, detail_sampler, uv1);
    }
    if (!heat || additive_stage1.deform_move_vector.z > 0.5) {
        color = opaque_stack_blend(color, texel1, djk_value_additive_stage1(), input.color,
            (additive_stage1.header.w & MATERIAL_FLAG_SKY_OVERLAY) != 0u, sky_gain);
    }
    if (material.deform_move_vector.w > 2.5) {
        let uv2 = additive_transform_uv(raw_uv, djk_value_additive_stage2());
        float4 texel2 = float4(0.0);
        if ((additive_stage2.header.w & MATERIAL_FLAG_ADDITIVE_CLAMP) != 0u) {
            texel2 = textureSample(sky_bk, additive_clamp_sampler, uv2);
        } else {
            texel2 = textureSample(sky_bk, detail_sampler, uv2);
        }
        if (!heat || additive_stage2.deform_move_vector.z > 0.5) {
            color = opaque_stack_blend(color, texel2, djk_value_additive_stage2(), input.color,
            (additive_stage2.header.w & MATERIAL_FLAG_SKY_OVERLAY) != 0u, sky_gain);
        }
    }
    return float4(legacy_rgb_decode(color), 1.0);
}
