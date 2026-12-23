// WP05 source port; offline compiler/reflection and runtime parity pending.
// Reference: renderer/environment/blue_water_sky_cached.wgsl::sky_mask

// Cached Blue Water sky through JKA's BSP sky admission, including portals.
// Each face is independent (JKA-style mixed resolution). Direction comes
// from inverse VP, not sky polygon positions, so portal camera turns stay exact.
struct CachedSkyCamera {
    column_major float4x4 view_projection;
    column_major float4x4 inverse_view_projection;
    float4 viewport;

};[[vk::binding(0, 0)]] ConstantBuffer<CachedSkyCamera> host;

[shader("vertex")]
float4 sky_mask([[vk::location(0)]] float3 position : TEXCOORD0) : SV_Position {
    var clip = mul(host.view_projection, float4(position, 1.0));
    clip.z = 0.0;
    return clip;
}