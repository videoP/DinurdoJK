#ifndef ENABLE_DYNAMIC_LIGHT_DEBUG
#define ENABLE_DYNAMIC_LIGHT_DEBUG 1
#endif
struct Camera {
    column_major float4x4 view_proj;
    float4 camera_pos_time;
    float4 clip_plane;
    uint4 render_flags;
    float4 camera_forward;
    column_major float4x4 unjittered_view_proj;
    column_major float4x4 previous_unjittered_view_proj;
    float4 jump_shade;
    float4 foliage_wind;

};
