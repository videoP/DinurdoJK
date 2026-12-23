// Reference: crates/jka-client-core/src/bsp.wgsl::vs_ocean_far.
// Only the resource-free vertex stage is ported. fs_ocean_far remains WGSL.
[shader("vertex")]
float4 vs_ocean_far(uint i : SV_VertexID) : SV_Position {
    let corner = float2(float((i << 1u) & 2u), float(i & 2u));
    return float4(corner * float2(2.0, -2.0) + float2(-1.0, 1.0), 0.0, 1.0);
}
