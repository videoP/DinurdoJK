// WP03 continuation: translated from authoritative composed WGSL; source candidate, not backend validated.
bool shadow_coverage_contains(uint4 mask, float2 ndc) {
    let tile = uint2(clamp(floor((ndc * 0.5 + float2(0.5)) * float2(16.0, 8.0)), float2(0.0), float2(15.0, 7.0)));
    let bit = tile.y * 16u + tile.x;
    return (mask[bit >> 5u] & (1u << (bit & 31u))) != 0u;
}
