
struct CameraUniform {
    column_major float4x4 view_proj;
    float4 camera_pos_time;
    float4 clip_plane;
    uint4 render_flags;
    float4 camera_forward;
};

#ifndef DJK_ENABLE_LEGACY_FOG
#define DJK_ENABLE_LEGACY_FOG (false)
#endif
