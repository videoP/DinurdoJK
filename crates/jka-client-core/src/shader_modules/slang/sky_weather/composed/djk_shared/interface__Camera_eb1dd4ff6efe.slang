
struct Camera {
    row_major float4x4 view_proj;
    float4 camera_pos_time;
    float4 clip_plane;
    uint4 render_flags;
    float4 camera_forward;
    row_major float4x4 unjittered_view_proj;
    row_major float4x4 previous_unjittered_view_proj;
    float4 jump_shade;
    float4 foliage_wind;
};
