#ifndef DJK_EFFECTS_PACKING
#define DJK_EFFECTS_PACKING
// WGSL's low lane occupies bits 0..15, high lane bits 16..31.
uint pack2x16float(float2 v) {
    return (f32tof16(v.x) & 0xffffu) | ((f32tof16(v.y) & 0xffffu) << 16u);
}
float2 unpack2x16float(uint v) {
    return float2(f16tof32(v & 0xffffu), f16tof32(v >> 16u));
}
uint pack4x8unorm(float4 v) {
    uint4 b = uint4(round(clamp(v, 0.0, 1.0) * 255.0));
    return b.x | (b.y << 8u) | (b.z << 16u) | (b.w << 24u);
}
float4 unpack4x8unorm(uint v) {
    return float4(v & 255u, (v >> 8u) & 255u, (v >> 16u) & 255u, v >> 24u) / 255.0;
}
#endif
