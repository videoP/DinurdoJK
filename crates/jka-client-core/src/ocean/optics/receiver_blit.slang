// The optics capture's receiver output (the scene with wave caustics on it) back onto the scene, for an
// eye below the surface.
[[vk::binding(0, 0)]] Texture2D<float4> color;

[shader("vertex")]
float4 vs_main(uint id : SV_VertexID) : SV_Position {
    float2 xy = float2(float((id << 1) & 2), float(id & 2));
    return float4(xy * 2.0 - 1.0, 0.0, 1.0);
}

[shader("fragment")]
float4 fs_main(float4 p : SV_Position) : SV_Target0 {
    return color.Load(int3(int2(p.xy), 0));
}
