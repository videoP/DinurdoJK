// Fills only the pixels the world left at the far plane (reversed-Z depth 0).
// The colour is the pipeline's blend constant, so no bindings are needed.

[shader("vertex")]
float4 vs_main(uint index : SV_VertexID) : SV_Position {
    float2 uv = float2(float((index << 1) & 2), float(index & 2));
    return float4(uv * float2(2.0, -2.0) + float2(-1.0, 1.0), 0.0, 1.0);
}

[shader("fragment")]
float4 fs_main() : SV_Target {
    return float4(1.0, 1.0, 1.0, 1.0);
}
