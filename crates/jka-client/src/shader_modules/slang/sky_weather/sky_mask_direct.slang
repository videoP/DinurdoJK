// WP05 source port; offline compiler/reflection and runtime parity pending.
// Reference: renderer/environment/blue_water_sky_direct.wgsl::sky_mask
// Direct BSP sky: original Blue Water dome radiance and celestial atmosphere.
// The only changes from vendor/blue-water-sea-and-sky/sky/shaders/dome.wgsl
// are the BSP sky vertex mask and per-fragment view ray reconstructed from
// screen position. Native clouds continue using the original offscreen path.

struct HostCamera {
    column_major float4x4 view_projection;

};[[vk::binding(0, 0)]] ConstantBuffer<HostCamera> host;

[shader("vertex")]
float4 sky_mask([[vk::location(0)]] float3 position : TEXCOORD0) : SV_Position {
    var clip = mul(host.view_projection, float4(position, 1.0));
    clip.z = 0.0;
    return clip;
}