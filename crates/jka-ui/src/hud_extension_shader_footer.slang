
// Stable entry points; extension code never owns texture or vertex bindings.
[shader("fragment")] float4 fs_main(HudVertexOutput input) : SV_Target0 {
    return hud_compensate(hud_pixel(input.uv) * input.tint);
}
