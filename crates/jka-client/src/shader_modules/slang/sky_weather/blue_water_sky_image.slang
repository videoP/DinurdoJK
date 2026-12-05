// WP05 source port; offline compiler/reflection and runtime parity pending.
// Reference: renderer/environment/blue_water_sky.wgsl (offscreen sky image)
struct HostCamera {
    column_major float4x4 view_projection;

};[[vk::binding(0, 0)]] ConstantBuffer<HostCamera> host;
[[vk::binding(1, 0)]] Texture2D<float4> sky_image;
[shader("vertex")]
float4 sky_mask([[vk::location(0)]] float3 position : TEXCOORD0) : SV_Position {
    var clip = mul(host.view_projection, float4(position, 1.0));
    clip.z = 0.0;
    return clip;
}
[shader("fragment")]
float4 sky_color(float4 pixel : SV_Position) : SV_Target0 {
    return sky_image.Load(int3(int2(pixel.xy), 0));
}
