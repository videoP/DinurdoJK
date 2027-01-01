

VertexOut world_vertex(VertexIn input, uint instance_index, uint legacy_dlight_surface_id) {
VertexOut output = (VertexOut)0;
    
    
    let allow_shell = !ENABLE_PLANAR_REFLECTIONS || camera.render_flags.x == 0u;
    var deformation = float4(input.position, 0.0);
    if ((ENABLE_SURFACE_DEFORMATION)) {
        deformation = deform_surface_deformation_vertex(
            input.position,
            input.normal,
            material_flags_w(),
            instance_index,
            allow_shell
        );
    }
    if (ENABLE_DEEP_SNOW && allow_shell && deep_snow_flagged(material_flags_w())) {
        deformation = float4(deep_snow_vertex(input.position, material_flags_w(), instance_index), 0.0);
    }
    let world_position = foliage_wind_position(deformation.xyz, material_flags_w(), camera.foliage_wind);
    output.clip_position = mul(float4(world_position, 1.0), camera.view_proj);
    output.uv = generated_uv(input);
    output.lightmap_uv = input.lightmap_uv;
    output.color = input.color;
    if (((material_flags_w() & MATERIAL_FLAG_BAKED_ADDITIVE) != 0u)) {
        output.color = baked_additive_vertex_gain(input.color, input.lightmap_uv.x);
    }
    output.sky_dir_ao = float4(world_position - camera.camera_pos_time.xyz, input.static_ao);
    output.world_position = world_position;
    output.world_normal = normalize(input.normal);
    if ((ENABLE_SURFACE_DEFORMATION)) {
        output.world_normal = surface_deformation_vertex_normal(
            input.position, input.normal, material_flags_w(), instance_index, allow_shell
        );
    }
    if (((material_flags_w() & MATERIAL_FLAG_WORLD_SPECULAR_ALPHA) != 0u)) {
        output.color.a = world_specular_alpha(world_position, output.world_normal, camera.camera_pos_time.xyz);
    }
    output.baked_sun_fit = float4(0.0);
    if ((ENABLE_BAKED_SUN_RELIGHT && instance_index == 0u)) {
        let surface_count = djk_length_legacy_dlight_surface_masks() / 5u;
        if ((legacy_dlight_surface_id < surface_count)) {
            let base = surface_count + legacy_dlight_surface_id * 4u;
            output.baked_sun_fit = asfloat(uint4(
                legacy_dlight_surface_masks[base], legacy_dlight_surface_masks[base + 1u],
                legacy_dlight_surface_masks[base + 2u], legacy_dlight_surface_masks[base + 3u]));
        }
    }
    output.vertex_dlight = transient_vertex_dlight(world_position, output.world_normal);
    output.shell_kind = djk_select(0u, 1u, instance_index != 0u);
    if (ENABLE_DEEP_SNOW && deep_snow_flagged(material_flags_w())) { output.shell_kind = instance_index >> 9u; }
    output.shell_coverage = deformation.w;
    let vertex_lightgrid = sample_vertex_static_lightgrid(world_position, output.world_normal);
    output.pbr_lightgrid_direction = vertex_lightgrid.direction;
    output.pbr_lightgrid_lighting = vertex_lightgrid.lighting;
    
    
    
    
    
    var legacy_dlight_bits = 0u;
    if ((ENABLE_LEGACY_DLIGHTS)) {
        legacy_dlight_bits = 0xffffffffu;
        if ((instance_index == 0u && legacy_dlight_surface_id != 0xffffffffu)) {
            if ((legacy_dlight_surface_id < djk_length_legacy_dlight_surface_masks())) {
                legacy_dlight_bits = legacy_dlight_surface_masks[legacy_dlight_surface_id];
            } else {
                legacy_dlight_bits = 0u;
            }
        }
    }
    output.legacy_dlight_bits = legacy_dlight_bits;
    return output;
}
