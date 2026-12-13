
struct Marched {
    float4 color;
    float front_depth;
    float2 velocity;
    float scene_view_z;
    float shadow_length;
};
Marched make_Marched(float4 a0, float a1, float2 a2, float a3, float a4) { Marched result; result.color = a0; result.front_depth = a1; result.velocity = a2; result.scene_view_z = a3; result.shadow_length = a4; return result; }
