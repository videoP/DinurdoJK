// WP04 translated source fragment: vendor/blue-water-sea-and-sky/clouds/shaders/post.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.



struct PostUniforms {
    float4x4 inverse_projection;
    float4x4 camera_world;
    float haze_strength;
    float haze_height;
    float haze_ceiling;
    float lightning;
    float grey;
    float padding_a;
    float padding_b;
    float padding_c;
    float3 bolt_direction;
    float spare;
    float3 forward;
    float spare_too;
};[[vk::binding(0, 0)]] ConstantBuffer<PostUniforms> post : register(b0, space0);
[[vk::binding(0, 2)]] Texture2D<float4> scene_color : register(t0, space2);

[[vk::binding(1, 2)]] Texture2D<float> scene_depth : register(t1, space2);


