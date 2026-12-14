

// Ordinary world entries never see clipmap vertices: only the reserved
// ocean PSO (vs_ocean*) and its wireframe overlay use ocean_world_vertex.
VertexOut world_vertex(VertexIn input, uint instance_index, uint legacy_dlight_surface_id) {
VertexOut output = (VertexOut)0;
    
    
    let allow_shell = !ENABLE_PLANAR_REFLECTIONS || camera.render_flags.x == 0u;
    let source_position = input.position;
    let source_normal = input.normal;
    var deformation = float4(source_position, 0.0);
    if ((ENABLE_SURFACE_DEFORMATION)) {
        deformation = deform_surface_deformation_vertex(
            source_position,
            source_normal,
            material_flags_w(),
            instance_index,
            allow_shell
        );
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
    if ((ENABLE_VOXEL_GI && voxel_gi.origin_enabled.w > 4.5)) {
        
        output.sky_dir_ao = float4(0.0,0.0,0.0,input.static_ao);
    }
    output.world_position = world_position;
    output.world_normal = normalize(source_normal);
    if ((ENABLE_SURFACE_DEFORMATION)) {
        output.world_normal = surface_deformation_vertex_normal(
            source_position, source_normal, material_flags_w(), instance_index, allow_shell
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
    output.shell_coverage = deformation.w;
    output.ocean_wave_height = 0.0;
    output.ocean_uv_m = deformation.xz / max(ocean.ocean_info.z, 0.001);
    
    
    output.ocean_vertex = 0.0;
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


VertexOut ocean_world_vertex(VertexIn input, uint instance_index, uint legacy_dlight_surface_id) {
VertexOut output = (VertexOut)0;
    
    
    let allow_shell = !ENABLE_PLANAR_REFLECTIONS || camera.render_flags.x == 0u;
    let ocean_vertex = is_ocean_vertex(input);
    var source_position = input.position;
    var source_normal = input.normal;
    var ocean_grid_center = float2(0.0);
    if ((ocean_vertex)) {
        ocean_grid_center = ocean_clipmap_center(input);
        source_position = ocean_clipmap_position(input);
        source_normal = float3(0.0, 1.0, 0.0);
    }
    var deformation = float4(source_position, 0.0);
    if ((ENABLE_SURFACE_DEFORMATION)) {
        deformation = deform_surface_deformation_vertex(
            source_position,
            source_normal,
            material_flags_w(),
            instance_index,
            allow_shell
        );
    }
    let ocean_sample = sample_ocean_displacement(deformation.xyz, ocean_vertex, ocean_grid_center);
    let ocean_displacement_m = ocean_sample.xyz;
    let world_position = foliage_wind_position(
        deformation.xyz + ocean_displacement_m * max(ocean.ocean_info.z, 0.001),
        material_flags_w(), camera.foliage_wind);
    output.clip_position = mul(float4(world_position, 1.0), camera.view_proj);
    if ((ocean_vertex && output.clip_position.w > 0.0)) {
        
        
        
        
        
        output.clip_position.z = max(output.clip_position.z, output.clip_position.w * 0.000001);
    }
    output.uv = float2(0.0);
    if ((!ocean_vertex)) {
        output.uv = generated_uv(input);
    }
    output.lightmap_uv = input.lightmap_uv;
    output.color = input.color;
    if (((material_flags_w() & MATERIAL_FLAG_BAKED_ADDITIVE) != 0u)) {
        output.color = baked_additive_vertex_gain(input.color, input.lightmap_uv.x);
    }
    output.sky_dir_ao = float4(world_position - camera.camera_pos_time.xyz, input.static_ao);
    if ((ENABLE_VOXEL_GI && voxel_gi.origin_enabled.w > 4.5)) {
        
        output.sky_dir_ao = float4(0.0,0.0,0.0,input.static_ao);
    }
    output.world_position = world_position;
    output.world_normal = normalize(source_normal);
    if ((ENABLE_SURFACE_DEFORMATION)) {
        output.world_normal = surface_deformation_vertex_normal(
            source_position, source_normal, material_flags_w(), instance_index, allow_shell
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
    output.shell_coverage = deformation.w;
    output.ocean_wave_height = ocean_sample.w;
    output.ocean_uv_m = deformation.xz / max(ocean.ocean_info.z, 0.001);
    
    
    let ocean_mask_slot = djk_select(input.color.a, ocean.spray_planes[0].z, ocean.authored_plane.w > 0.5);
    output.ocean_vertex = djk_select(0.0, 2.0 + ocean_mask_slot, ocean_vertex);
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
