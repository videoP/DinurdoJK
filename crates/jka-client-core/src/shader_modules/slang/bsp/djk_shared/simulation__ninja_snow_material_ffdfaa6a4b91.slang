

NinjaSnowShading ninja_snow_material(float3 position, float3 normal, float3 eye, float3 direction) {
return djk_make_NinjaSnowShading(float3(1.0), normal, 1.0);
}


float ninja_snow_overlay_cover(uint material_word, float3 position, float3 normal) { return 0.0; }


bool ninja_snow_receiver_active(uint shell_kind, uint material_word, uint tc_gen, uint flags) {
if ((!is_authored_snow(material_word) || tc_gen == 1u)) { return false; }
    if ((ninja_snow_composite_mode())) {
        return shell_kind == 0u && surface_deformation.snowflow_header.z != 0u && ((flags & MATERIAL_FLAG_OPAQUE_STAGE) != 0u || (material_word & MATERIAL_FLAG_REVERSE_LIGHTMAP_DIFFUSE) != 0u) && (flags & MATERIAL_FLAG_EXPLICIT_LIGHTMAP) == 0u;
    }
    return shell_kind == 1u && surface_deformation.header.y == FOOTPRINT_MODE_NINJA
        && surface_deformation.snowflow_header.y != 0u;
}


float4 ninja_snow_apply_albedo(float4 base, NinjaSnowShading snow) {
return float4(lerp(base.rgb * snow.color_scale, snow.color, snow.cover), base.a);
}


bool xz_inside_bounds(float2 position, float4 bounds) {
return position.x >= bounds.x && position.y >= bounds.y && position.x <= bounds.z && position.y <= bounds.w;
}


float3x3 footprint_basis(LegacyStampGpu stamp) {
let n = normalize(stamp.normal_depth.xyz);
    var forward = stamp.forward_half_length.xyz - n * dot(stamp.forward_half_length.xyz, n);
    if ((dot(forward, forward) < 1e-5)) {
        let helper = djk_select(float3(1.0,0.0,0.0), float3(0.0,0.0,1.0), abs(n.x) > 0.8);
        forward = cross(n, helper);
    }
    forward = normalize(forward);
    return float3x3(normalize(cross(n, forward)), forward, n);
}


float4 sample_stock_footprint(uint kind, float2 uv) {
if ((kind == 0u)) { return textureSampleLevel(stock_footstep_l, stock_footstep_sampler, uv, 0.0); }
    return textureSampleLevel(stock_footstep_r, stock_footstep_sampler, uv, 0.0);
}


float4 shade_stock_2d_footprints(float3 world_position, float4 color) {
if ((surface_deformation.header.x == 0u || !xz_inside_bounds(world_position.xz, surface_deformation.legacy_bounds))) {
        return color;
    }
    var out_color = color;
    let count = min(surface_deformation.header.x, MAX_SURFACE_DEFORMATION_STAMPS);
    let available = surface_deformation.header.z;
    for (var i = 0u; i < count; i = i + 1u) {
        let stamp = surface_deformation.stamps[i];
        let coarse = world_position.xz - stamp.position_half_width.xz;
        if ((abs(coarse.x) > 8.5 || abs(coarse.y) > 12.5 || abs(world_position.y - stamp.position_half_width.y) > 5.0)) { continue; }
        let kind = min(stamp.foot_kind.x, 1u);
        if (((available & (1u << kind)) == 0u)) { continue; }
        let basis = footprint_basis(stamp);
        let delta = world_position - stamp.position_half_width.xyz;
        if ((abs(dot(delta, basis[2])) > 3.0)) { continue; }
        let local = float2(dot(delta,basis[0]), dot(delta,basis[1])) / JKA_MARK_RADIUS;
        if ((abs(local.x) > 1.0 || abs(local.y) > 1.0)) { continue; }
        let mark = sample_stock_footprint(kind, float2(0.5 + local.x*0.5, 0.5 - local.y*0.5));
        let blend_mode = (surface_deformation.header.w >> (kind * 4u)) & 0x0fu;
        if ((blend_mode == 1u)) { out_color = float4(out_color.rgb * mark.rgb, out_color.a); }
        else if ((blend_mode == 2u)) { out_color = float4(out_color.rgb * (float3(1.0)-mark.rgb), out_color.a); }
        else if ((blend_mode == 3u)) { out_color = float4(out_color.rgb + mark.rgb, out_color.a); }
        else { out_color = float4(lerp(out_color.rgb, mark.rgb, clamp(mark.a,0.0,1.0)), out_color.a); }
    }
    return out_color;
}
