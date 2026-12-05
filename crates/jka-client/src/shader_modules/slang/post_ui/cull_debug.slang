struct Camera {float4 view_proj[4];float4 camera_pos_time;};
[[vk::binding(0, 0)]] ConstantBuffer<Camera> camera : register(b0, space0);
[[vk::binding(0, 1)]] StructuredBuffer<uint> rejection_reason : register(t0, space1);
struct VertexIn {[[vk::location(0)]] float3 position:POSITION;};
struct VertexOut {float4 clip_position:SV_Position;[[vk::location(0)]] nointerpolation uint reason:TEXCOORD0;};
[shader("vertex")] VertexOut vs_main(VertexIn input,uint cull_index:SV_InstanceID) {
    VertexOut o; o.clip_position=camera.view_proj[0]*input.position.x+camera.view_proj[1]*input.position.y+camera.view_proj[2]*input.position.z+camera.view_proj[3];o.reason=rejection_reason[cull_index];return o;
}
float4 rejection_overlay(VertexOut input, bool hiz_only) {
    // 0 = visible, 1 = frustum rejected, 2 = Hi-Z rejected,
    // 3 = PVS rejected, 4 = snapshot areamask rejected.
    if (input.reason < 1u || input.reason > 4u || (hiz_only && input.reason != 2u)) {
        discard;
    }
    // Every reason owns disjoint 2x2 dots in an 8x8 screen-space tile.
    // This is replacement color, not alpha accumulation: thousands of x-ray
    // layers cannot wash out the scene, or hide the other rejection colors.
    // One reason covers at most 1/16 of the image; all four cover at most 1/4.
    uint2 cell = (uint2(input.clip_position.xy) / 2u) % 4u;
    uint lane = input.reason - 1u;
    if (cell.x != lane || cell.y != lane) {
        discard;
    }
    if (input.reason == 1u) {
        return float4(1.0, 0.12, 0.04, 1.0);
    }
    if (input.reason == 2u) {
        return float4(1.0, 0.08, 0.82, 1.0);
    }
    if (input.reason == 3u) {
        return float4(0.05, 0.86, 1.0, 1.0);
    }
    if (input.reason == 4u) {
        return float4(1.0, 0.86, 0.08, 1.0);
    }
    // Unknown rejection reasons should never occur. Return fully transparent
    // instead of ending the function with `discard`; FXC requires an explicit
    // return on every syntactic control-flow path for a value-returning entry point.
    return float4(0.0);
}

[shader("fragment")] float4 fs_main(VertexOut input):SV_Target0 {
    return rejection_overlay(input, false);
}

[shader("fragment")] float4 fs_hiz_main(VertexOut input):SV_Target0 {
    return rejection_overlay(input, true);
}
