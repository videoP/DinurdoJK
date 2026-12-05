// WP04 translated source fragment: crates/jka-water/src/river/secondary_common.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.




struct RiverSprayParticle {
    float4 position_age;
    float4 velocity_lifetime;
    float4 size;
    float4 misc;
    int4 state;
};
static const int RIVER_SPRAY_DO_RECYCLE = 1;
static const int RIVER_SPRAY_DO_REJECTION = 2;



float3 river_spray_rand3(int s1, int s2, int s3, int s4) {
    let packed = s4 | asint(asuint(s3) << 16u);
    var v = asuint(int3(s1, s2, packed)) * 1664525u + 1013904223u;
    v.x += v.y * v.z; v.y += v.z * v.x; v.z += v.x * v.y;
    v.x += v.y * v.z; v.y += v.z * v.x; v.z += v.x * v.y;
    return float3((v >> uint3(8u)) & uint3(0x00ffffffu)) / 16777216.0;
}
float4 river_spray_rand4(int s1, int s2, int s3, int s4) {
    var v = asuint(int4(s4, s1, s2, s3)) * 1664525u + 1013904223u;
    v.x += v.y * v.w; v.y += v.z * v.x; v.z += v.x * v.y; v.w += v.y * v.z;
    v.x += v.y * v.w; v.y += v.z * v.x; v.z += v.x * v.y; v.w += v.y * v.z;
    return float4((v >> uint4(8u)) & uint4(0x00ffffffu)) / 16777216.0;
}



float river_spray_alpha(float normalized_age) {
    var lut = RIVER_SPRAY_ALPHA_LUT;
    let last = RIVER_SPRAY_ALPHA_COUNT - 1u;
    let t = saturate(normalized_age) * float(last);
    let a = min(uint(floor(t)), last);
    let b = min(a + 1u, last);
    return lerp(lut[a], lut[b], frac(t));
}
float river_spray_size_scale(float normalized_age) {
    var lut = RIVER_SPRAY_SIZE_LUT;
    let last = RIVER_SPRAY_SIZE_COUNT - 1u;
    let t = saturate(normalized_age) * float(last);
    let a = min(uint(floor(t)), last);
    let b = min(a + 1u, last);
    return lerp(lut[a], lut[b], frac(t));
}


bool river_spray_finite3(float3 v) {
    return all((asuint(v) & uint3(0x7f800000u)) != uint3(0x7f800000u));
}


