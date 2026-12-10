// Carves the planar reflection area into the depth buffer (renderer/reflections/planar.rs).
[shader("vertex")]
float4 vs_main([[vk::location(0)]] float2 ndc : TEXCOORD0) : SV_Position {
    // Reversed-Z far plane: the carved area accepts every reflected fragment.
    return float4(ndc, 0.0, 1.0);
}

[shader("fragment")]
float4 fs_main() : SV_Target0 {
    return float4(0.0);
}
