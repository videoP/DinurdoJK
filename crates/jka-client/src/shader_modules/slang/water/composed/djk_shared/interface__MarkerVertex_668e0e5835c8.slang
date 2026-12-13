











struct MarkerVertex {
    float4 clip : SV_Position;
    [[vk::location(0)]] float4 color : TEXCOORD0;
    [[vk::location(1)]] float2 sample_grid : TEXCOORD1;
};











[shader("vertex")]
MarkerVertex marker_vertex(uint vertex_id : SV_VertexID) {
    var wp_out: MarkerVertex = (MarkerVertex)0;
    let sample_grid = wp_naval_camera_camera.position.xz;
    let ray_forward = wp_naval_camera_view_ray(float2(0.0, 0.0)).xz;
    let forward = select(length(ray_forward) > 0.00001, ray_forward / max(length(ray_forward), 0.00001), float2(1.0, 0.0));
    let display_grid = sample_grid + forward * 2.5; 

    
    let raw = jka_hybrid_displacement(sample_grid, wp_naval_ocean_wake_mesh_spacing(sample_grid));
    let raw_height = raw.y + wp_naval_ocean_wake_wake_height(sample_grid);

    
    
    
    var unmoved_grid = sample_grid;
    for (var step: uint = 0u; step < 3u; step = step + 1u) {
        let d = jka_hybrid_displacement(unmoved_grid, wp_naval_ocean_wake_mesh_spacing(unmoved_grid));
        unmoved_grid = sample_grid - d.xz;
    }
    let sampled = jka_hybrid_displacement(unmoved_grid, wp_naval_ocean_wake_mesh_spacing(unmoved_grid));
    let wave_height = sampled.y + wp_naval_ocean_wake_wake_height(unmoved_grid);

    
    
    var probe_grid = sample_grid;
    var probe_d = jka_hybrid_displacement(probe_grid, wp_naval_ocean_wake_mesh_spacing(probe_grid));
    for (var step: uint = 0u; step < 6u; step = step + 1u) {
        probe_grid = sample_grid - probe_d.xz;
        probe_d = jka_hybrid_displacement(probe_grid, wp_naval_ocean_wake_mesh_spacing(probe_grid));
    }
    let probe_height = probe_d.y;
    let eye_height = wp_naval_camera_camera.position.y;
    let at = float3(display_grid.x, 0.0, display_grid.y);
    let series = vertex_id / 6u;
    var a: float3 = (float3)0;
    var b: float3 = (float3)0;
    var color: float4 = (float4)0;
    if (series == 0u) {
        a = at + float3(0.0, eye_height, 0.0);
        b = at + float3(0.0, wave_height, 0.0);
        color = float4(1.0, 0.06, 0.06, 1.0);
    } else if (series == 1u) {
        a = at + float3(-0.33, wave_height, 0.0);
        b = at + float3( 0.33, wave_height, 0.0);
        color = float4(1.0, 0.95, 0.07, 1.0);
    } else if (series == 2u) {
        a = at + float3(-0.22, raw_height, 0.0);
        b = at + float3( 0.22, raw_height, 0.0);
        color = float4(1.0, 0.44, 0.02, 1.0);
    } else if (series == 3u) {
        a = at + float3(-0.27, probe_height, 0.0);
        b = at + float3( 0.27, probe_height, 0.0);
        color = float4(1.0, 0.05, 0.98, 1.0);
    } else if (series == 4u) {
        a = at + float3(-0.30, 0.0, 0.0);
        b = at + float3( 0.30, 0.0, 0.0);
        color = float4(0.05, 0.91, 1.0, 1.0);
    } else {
        a = at + float3(-0.25, eye_height, 0.0);
        b = at + float3( 0.25, eye_height, 0.0);
        color = select(wave_height > eye_height, float4(0.05, 1.0, 0.20, 1.0), float4(1.0, 0.05, 0.05, 1.0));
    }

    
    
    let clip_a = wp_naval_camera_world_to_clip(a);
    let clip_b = wp_naval_camera_world_to_clip(b);
    let pa = clip_a.xy / max(clip_a.w, 0.00001);
    let pb = clip_b.xy / max(clip_b.w, 0.00001);
    let delta = pb - pa;
    let tangent = select(dot(delta, delta) > 1e-8, delta / max(length(delta), 1e-4), float2(0.0, 1.0));
    let perpendicular = float2(-tangent.y, tangent.x);
    let half_width = float2(5.0 / max(wp_naval_camera_camera.viewport.x, 1.0),
                              5.0 / max(wp_naval_camera_camera.viewport.y, 1.0));
    let corner = vertex_id % 6u;
    let at_b = corner == 1u || corner == 2u || corner == 4u;
    let side = select(corner == 2u || corner == 4u || corner == 5u, 1.0, -1.0);
    var clip = select(at_b, clip_b, clip_a);
    
    clip = float4(clip.xy + perpendicular * half_width * side * clip.w, clip.z, clip.w);
    if (clip_a.w <= 0.0 || clip_b.w <= 0.0) {
        clip = float4(-10.0, -10.0, 0.0, 1.0);
    }
    wp_out.clip = clip;
    wp_out.color = color;
    wp_out.sample_grid = sample_grid;
    return wp_out;
}

[shader("fragment")]
[[vk::location(0)]] float4 marker_fragment(MarkerVertex wp_input) : SV_Target0 {
    
    if (!jka_water_contains(wp_input.sample_grid)) { discard; }
    return wp_input.color;
}
