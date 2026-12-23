// WP04 translated source fragment: crates/jka-client-core/src/shader_modules/geometry/world_model_camera.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.




struct Camera {
    float4x4 view_proj;
    float4 camera_pos_time;
    float4 clip_plane;
    uint4 render_flags;
    float4 camera_forward;
    float4x4 unjittered_view_proj;
    float4x4 previous_unjittered_view_proj;
    float4 jump_shade;
    float4 foliage_wind;
};



