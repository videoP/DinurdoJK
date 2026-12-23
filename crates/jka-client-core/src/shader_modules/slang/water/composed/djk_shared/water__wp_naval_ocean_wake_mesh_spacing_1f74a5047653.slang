






float wp_naval_ocean_wake_mesh_spacing(float2 xz) {
    let off = xz - wp_naval_ocean_wake_wake.torpedo.zw;
    if (wp_naval_ocean_wake_wake.shading[3].w > 0.5) {
        let range = length(off);
        return range * max(wp_naval_ocean_wake_wake.field.w, wp_naval_ocean_wake_wake.bow.w * range);
    }
    let reach = max(abs(off.x), abs(off.y));
    if (reach >= wp_naval_ocean_wake_MESH_REACH) {
        return max(wp_naval_ocean_wake_wake.bow.w, 2.0 * wp_naval_ocean_wake_wake.field.w * length(off));
    }
    let half = wp_naval_ocean_wake_MESH_REACH * exp2(-floor(log2(wp_naval_ocean_wake_MESH_REACH / max(reach, 1e-3))));
    return max(wp_naval_ocean_wake_wake.bow.w, wp_naval_ocean_wake_wake.field.w * half * (1.0 + smoothstep(0.6, 0.85, reach / half)));
}
[[vk::binding(6, 1)]] Texture2D<float4> wp_naval_ocean_wake_wake_display_a : register(t6, space1);
[[vk::binding(7, 1)]] Texture2D<float4> wp_naval_ocean_wake_wake_display_b : register(t7, space1);
[[vk::binding(8, 1)]] SamplerState wp_naval_ocean_wake_wake_sampler : register(s8, space1);
[[vk::binding(9, 1)]] Texture2D<float4> wp_naval_ocean_wake_trail_atlas : register(t9, space1);
[[vk::binding(10, 1)]] Texture2D<float4> wp_naval_ocean_wake_torpedo_field : register(t10, space1);



float wp_naval_ocean_wake_edge_fade(float2 uv) {
    return smoothstep(0.0, wp_naval_ocean_wake_EDGE_FADE, uv.x) * smoothstep(0.0, wp_naval_ocean_wake_EDGE_FADE, 1.0 - uv.x) * smoothstep(0.0, wp_naval_ocean_wake_EDGE_FADE, uv.y)
        * smoothstep(0.0, wp_naval_ocean_wake_EDGE_FADE, 1.0 - uv.y);
}



float4 wp_naval_ocean_wake_wake_field(float2 xz) {
    let size = max(wp_naval_ocean_wake_wake.field.z, 1.0);
    let uv_a = (xz - wp_naval_ocean_wake_wake.field_origins.xy) / size + 0.5;
    let uv_b = (xz - wp_naval_ocean_wake_wake.field_origins.zw) / size + 0.5;
    let a = wp_sample_level(wp_naval_ocean_wake_wake_display_a, wp_naval_ocean_wake_wake_sampler, uv_a, 0.0) * wp_naval_ocean_wake_edge_fade(uv_a);
    let b = wp_sample_level(wp_naval_ocean_wake_wake_display_b, wp_naval_ocean_wake_wake_sampler, uv_b, 0.0) * wp_naval_ocean_wake_edge_fade(uv_b);
    return a * wp_naval_ocean_wake_wake.field.x + b * wp_naval_ocean_wake_wake.field.y;
}



struct wp_naval_ocean_wake_BowWaveSample {
    float height;
    float2 slope;
    float foam;
    float bubbles;
    float young;
    float variance;
};static const float wp_naval_ocean_wake_BOW_ENTRANCE = 0.3;
