// WP04 translated source fragment: crates/blue-water-gpu/src/eye_height.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.


struct EyeParams {
    float4 eye;
    float4 swell[2];
};[[vk::binding(0, 0)]] ConstantBuffer<EyeParams> probe : register(b0, space0);
[[vk::binding(1, 0)]] RWStructuredBuffer<float4> result : register(u1, space0);

float3 jka_native_raw_offset(float2 grid, float spacing) {
    var base = float3(0.0);
    if (probe.swell[1].z > 0.0) {
        base = displacement(grid, spacing) * probe.swell[1].z;
    }
    let amplitude = probe.swell[0].w * shore_at(grid).scales.w;
    if (amplitude <= 0.0) { return base; }
    let phase = dot(grid, probe.swell[0].xy) * probe.swell[0].z
        - probe.swell[1].x * probe.swell[1].w;
    let horizontal = amplitude * probe.swell[1].y * cos(phase);
    return base + float3(probe.swell[0].x * horizontal,
        amplitude * sin(phase), probe.swell[0].y * horizontal);
}

float3 jka_native_offset(float2 grid, float spacing) {
    let raw = jka_native_raw_offset(grid, spacing);
    let scale = jka_crest_scale(probe.swell[0], probe.swell[1], probe.eye.w);
    return raw * float3(scale, 1.0, scale);
}

[shader("compute")]
[numthreads(1, 1, 1)]
void main() {
    let target_xz = probe.eye.xy;
    let spacing = probe.eye.z;
    var grid = target_xz;
    var d = jka_native_offset(grid, spacing);
    for (var i = 0u; i < 6u; i = i + 1u) {
        grid = target_xz - d.xz;
        d = jka_native_offset(grid, spacing);
    }
    let residual = length(grid + d.xz - target_xz);
    result[1] = float4(d.y, residual, 1.0, 0.0);
}


