

bool surface_deformation_should_discard(float3 world_position, uint material_word, float3 world_normal, uint shell_kind, float shell_coverage, float2 pixel_position, bool allow_shell) {
if ((shell_kind == 0u)) { return false; }
    if ((ninja_snow_composite_mode())) { return true; }
    if ((surface_deformation.header.y == FOOTPRINT_MODE_NINJA)) {
        return !allow_shell || surface_deformation.snowflow_header.y == 0u ||
            !is_authored_snow(material_word) || normalize(world_normal).y <= 0.25 ||
            ninja_snow_weight(world_position) <= 0.0;
    }
    if ((!allow_shell || surface_deformation.header.y != FOOTPRINT_MODE_3D ||
        !is_authored_snow(material_word) || normalize(world_normal).y <= 0.25 ||
        snowflow_falloff(world_position.xz) <= 0.0)) { return true; }
    
    
    
    
    
    return false;
}


float4 shade_snowflow_state(float3 world_position, float4 color) {
let weight = snowflow_falloff(world_position.xz);
    if ((weight <= 0.001)) { return color; }

    
    
    
    let d_uv = snowflow_uv(world_position.xz);
    let center = snowflow_sample_uv(d_uv);
    if ((max(max(center.r, center.g), center.b) < 0.00001)) { return color; }
    let ddx_w = ddx(world_position);
    let ddy_w = ddy(world_position);
    let footprint_min = max(min(length(ddx_w.xz), length(ddy_w.xz)), 1e-4);
    let deform_texel = surface_deformation.snowflow_params.w;
    let step = max(deform_texel * 2.0, footprint_min * 1.4);
    let e_uv = step / surface_deformation.snowflow_params.z;
    let dx_a = snowflow_sample_uv(d_uv + float2(e_uv, 0.0));
    let dx_b = snowflow_sample_uv(d_uv - float2(e_uv, 0.0));
    let dz_a = snowflow_sample_uv(d_uv + float2(0.0, e_uv));
    let dz_b = snowflow_sample_uv(d_uv - float2(0.0, e_uv));
    let wide = clamp(footprint_min / (deform_texel * 4.0), 0.0, 1.0) * 0.8;
    let state = lerp(center, (center + dx_a + dx_b + dz_a + dz_b) * 0.2, wide);

    let metres_per_unit = surface_deformation.snowflow_params2.x;
    let deform_depth = state.r * metres_per_unit * weight;
    let deform_berm = state.g * metres_per_unit * weight;
    let compression = clamp(state.b, 0.0, 1.0) * weight;

    
    
    var rgb = color.rgb;
    
    
    
    let trough_dark = clamp(deform_depth * 1.15 + compression * 0.20, 0.0, 1.0);
    rgb *= lerp(float3(1.0), float3(0.84, 0.87, 0.92), trough_dark * 0.40);
    if ((deform_berm > 0.002)) {
        let loose = clamp(deform_berm * 5.0, 0.0, 1.0);
        rgb *= lerp(float3(1.0), float3(1.047, 1.040, 1.021), loose * 0.55);
        
        
        
        
        
        let slope_x = ((dx_a.g - dx_a.r) - (dx_b.g - dx_b.r)) / max(2.0 * step, 1e-4);
        let slope_z = ((dz_a.g - dz_a.r) - (dz_b.g - dz_b.r)) / max(2.0 * step, 1e-4);
        let berm_slope = smoothstep(0.06, 0.62, length(float2(slope_x, slope_z))) * weight;
        rgb *= lerp(float3(1.0), float3(0.72, 0.77, 0.86), berm_slope * 0.68);

        
        let inner_berm = clamp(loose * (deform_depth * 2.2 + compression * 0.9), 0.0, 1.0);
        rgb *= lerp(float3(1.0), float3(0.86, 0.89, 0.94), inner_berm * 0.34);
        let world_m = world_position.xz * metres_per_unit;
        let chunk = snowflow_noise2(world_m * 34.0) * 0.5 + 0.5;
        rgb *= 1.0 - loose * 0.10 * chunk;
    }
    
    rgb *= lerp(float3(1.0), float3(0.725, 0.751, 0.799), compression * 0.85);
    let ao = 1.0 - clamp(deform_depth * 1.9, 0.0, 1.0) * 0.38;
    let cave_tint = lerp(float3(1.0), float3(0.55,0.72,1.0), (1.0-ao)*0.95);
    rgb *= ao * cave_tint;
    return float4(rgb, color.a);
}


float4 shade_surface_deformation(float3 world_position, float3 world_normal, uint material_word, uint tc_gen, uint shell_kind, float shell_darkness, float4 color) {
if ((tc_gen == 1u)) { return color; }
    if ((surface_deformation.header.y == FOOTPRINT_MODE_2D)) {
        if ((!is_authored_snow(material_word))) { return color; }
        return shade_stock_2d_footprints(world_position, color);
    }
    if ((surface_deformation.header.y == FOOTPRINT_MODE_3D && is_authored_snow(material_word))) {
        
        
        
        
        return shade_stock_2d_footprints(world_position, shade_snowflow_state(world_position, color));
    }
    return color;
}


float2 vanilla_wake_slope(float3 position, uint flags_w, uint flags_z, uint tcgen) {
if ((flags_w & MATERIAL_FLAG_VANILLA_WATER_WAKE) == 0u ||
       (flags_z & MATERIAL_FLAG_EXPLICIT_LIGHTMAP) != 0u || tcgen == 1u ||
       vanilla_wake_planes.info.w <= 0.0) { return float2(0.0); }
    let uv = (position.xz - vanilla_wake_planes.info.xy) * vanilla_wake_planes.info.z;
    if (any(uv <= float2(0.0)) || any(uv >= float2(1.0))) { return float2(0.0); }
    let edge = min(min(uv.x, 1.0-uv.x), min(uv.y, 1.0-uv.y));
    for (var layer = 0u; layer < uint(vanilla_wake_planes.info.w); layer++) {
        if (abs(position.y - vanilla_wake_planes.planes[layer].x) <= 2.0) {
            return textureSampleLevel(vanilla_wake_atlas, base_sampler, uv, int(layer), 0.0).rg * smoothstep(0.0, 0.08, edge);
        }
    }
    return float2(0.0);
}


float2 vanilla_wake_uv(float2 uv, float2 slope) {
return uv + slope * 0.12;
}
