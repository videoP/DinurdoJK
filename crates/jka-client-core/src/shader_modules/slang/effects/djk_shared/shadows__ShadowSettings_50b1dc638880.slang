struct ShadowSettings {
    column_major float4x4 view_proj[4];
    float4 split_depths;
    float4 light_direction_enabled;
    float4 params;
    float4 camera_forward;
    float4 cascade_texel_sizes;
    float4 bevy_params;
};
[[vk::binding(0, 0)]] ConstantBuffer<CameraUniform> camera : register(b0, space0);
