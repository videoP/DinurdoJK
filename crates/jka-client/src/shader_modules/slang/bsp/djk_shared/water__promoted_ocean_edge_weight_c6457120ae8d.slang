

float promoted_ocean_edge_weight(float3 position, float2 mesh_center) {
if ((floor(ocean.appearance_a.w) < 0.5 || ocean.authored_plane.w < 0.5)) { return 1.0; }
    
    
    let radius = ocean.appearance_c.w;
    if ((radius <= 0.0)) { return 1.0; }
    
    
    
    let seam_cell = min(max(ocean.wind_motion.w, 1.0), radius / max(ocean.authored_plane.y, 1.0));
    let seam_fade = max(seam_cell * 2.0, 1.0);
    let outer_distance = radius - max(abs(position.x-mesh_center.x),
        abs(position.z-mesh_center.y));
    return smoothstep(0.0, seam_fade, outer_distance);
}


float4 sample_ocean_displacement(float3 position, bool is_ocean, float2 mesh_center) {
if ((!is_ocean)) {
        return float4(0.0);
    }
    let edge_weight = promoted_ocean_edge_weight(position, mesh_center);
    if ((edge_weight <= 0.0)) { return float4(0.0); }
    let units_per_meter = max(ocean.ocean_info.z, 0.001);
    let camera_distance_m = distance(position, camera.camera_pos_time.xyz) / units_per_meter;
    
    
    let distance_factor = min(exp(-(camera_distance_m - 150.0) * 0.007), 1.0);
    let world_m = position.xz / units_per_meter;
    var displacement_m = float3(0.0);
    var crest_scale = 1.0;
    
    
    
    
    
    var medium_weight = 0.0;
    var far_weight = 0.0;
    if ((ocean.appearance_c.y > 0.5)) {
        let half_cells = djk_select(128.0, max(ocean.authored_plane.y,1.0), ocean.authored_plane.w > 0.5);
        let base_spacing = ocean.appearance_c.z;
        let square_radius = max(abs(position.x-mesh_center.x),abs(position.z-mesh_center.y));
        let near_seam = half_cells * base_spacing * 2.0;
        let middle_seam = half_cells * base_spacing * 4.0;
        
        medium_weight = smoothstep(near_seam,near_seam+base_spacing*16.0,square_radius);
        far_weight = smoothstep(middle_seam,middle_seam+base_spacing*32.0,square_radius);
    }
    if (ocean.map_scales[0].z > 0.0) {
    for (var i = 0u; i < 3u; i = i + 1u) {
        let scale = ocean.map_scales[i];
        let uv=world_m * float2(1.0,-1.0) * scale.xy;
        float4 djk_sample = (float4)0;
        
        
        
        if ((far_weight >= 1.0)) {
            djk_sample=textureSampleLevel(ocean_displacement_far,ocean_sampler,uv,int(i),0.0);
        } else if ((medium_weight >= 1.0 && far_weight <= 0.0)) {
            djk_sample=textureSampleLevel(ocean_displacement_medium,ocean_sampler,uv,int(i),0.0);
        } else if ((medium_weight <= 0.0)) {
            djk_sample=textureSampleLevel(ocean_displacement,ocean_sampler,uv,int(i),0.0);
        } else {
            let medium=textureSampleLevel(ocean_displacement_medium,ocean_sampler,uv,int(i),0.0);
            if ((far_weight > 0.0)) {
                let far=textureSampleLevel(ocean_displacement_far,ocean_sampler,uv,int(i),0.0);
                djk_sample=lerp(medium,far,far_weight);
            } else {
                let live=textureSampleLevel(ocean_displacement,ocean_sampler,uv,int(i),0.0);
                djk_sample=lerp(live,medium,medium_weight);
            }
        }
        displacement_m += djk_sample.xyz * float3(1.0,1.0,-1.0) * scale.z;
        if (djk_sample.w < 0.0) { crest_scale = -djk_sample.w; }
    }
    }
    displacement_m.x *= ocean.swell_motion.z;
    displacement_m.z *= ocean.swell_motion.z;
    let phase = dot(world_m, ocean.swell.xy) * ocean.swell.z - ocean.swell_motion.x * ocean.swell_motion.w;
    let horizontal = ocean.swell.w * ocean.swell_motion.y * cos(phase) * crest_scale;
    displacement_m += float3(ocean.swell.x * horizontal, ocean.swell.w * sin(phase), ocean.swell.y * horizontal);
    let coastal=sample_coastal(position);
    
    
    displacement_m=lerp(displacement_m,float3(0.0,coastal.field.x/units_per_meter,0.0),coastal.field.w);
    
    
    let interaction = sample_ocean_interaction(position);
    displacement_m.y += interaction.x / units_per_meter;
    
    
    if ((ocean.hybrid_eye.y > 0.5)) {
        let eye_distance_m = distance(position.xz, camera.camera_pos_time.xz) / units_per_meter;
        displacement_m.y += ocean.hybrid_eye.x * (1.0 - smoothstep(0.0, 60.0, eye_distance_m));
    }
    
    
    return float4(displacement_m * distance_factor * edge_weight,
        displacement_m.y * edge_weight);
}
