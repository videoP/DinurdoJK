// `Frame` in renderer/ao_fields/pass.rs, and the receiver texel both AO field passes agree on.
struct AoFrame {
    float4x4 view_proj;
    float4x4 inverse_view_proj;
    // Target size in pixels; then, for ao_world.slang only, the shader time and whether baked AO is on.
    float4 size;
};
// Full-resolution pixels per target pixel, whose first one it stands for (render_defined sets 2).
#ifndef DJK_STEP
#define DJK_STEP 1
#endif
[[vk::binding(0, 0)]] ConstantBuffer<AoFrame> frame : register(b0, space0);

float3 world_at(int2 pixel, float d) {
    let q = clamp(pixel, int2(0), int2(frame.size.xy) - int2(1));
    let uv = (float2(q) + 0.5) / frame.size.xy;
    let h = mul(float4(uv * float2(2.0, -2.0) + float2(-1.0, 1.0), d, 1.0), frame.inverse_view_proj);
    return h.xyz / h.w;
}

// Octahedral, 16 bits a component.
uint pack_normal(float3 n) {
    let p = n.xy / (abs(n.x) + abs(n.y) + abs(n.z));
    let folded = (1.0 - abs(p.yx)) * float2(p.x >= 0.0 ? 1.0 : -1.0, p.y >= 0.0 ? 1.0 : -1.0);
    let e = uint2(round(clamp((n.z < 0.0 ? folded : p) * 0.5 + 0.5, 0.0, 1.0) * 65535.0));
    return e.x | (e.y << 16u);
}

float3 unpack_normal(uint packed) {
    let e = float2(float(packed & 0xffffu), float(packed >> 16u)) / 65535.0 * 2.0 - 1.0;
    var n = float3(e, 1.0 - abs(e.x) - abs(e.y));
    let t = max(-n.z, 0.0);
    n.x += n.x >= 0.0 ? -t : t;
    n.y += n.y >= 0.0 ? -t : t;
    return normalize(n);
}
