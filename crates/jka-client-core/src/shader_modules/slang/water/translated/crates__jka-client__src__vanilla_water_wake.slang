// WP04 translated source fragment: crates/jka-client-core/src/vanilla_water_wake.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.

struct VanillaWakePlanes {
    float4 info;
    float4 planes[8];
};
[[vk::binding(3, 0)]] Texture2DArray<float4> vanilla_wake_atlas : register(t3, space0);
[[vk::binding(4, 0)]] ConstantBuffer<VanillaWakePlanes> vanilla_wake_planes : register(b4, space0);

float2 vanilla_wake_slope(float3 position, uint flags_w, uint flags_z, uint tcgen) {
    if ((flags_w & MATERIAL_FLAG_VANILLA_WATER_WAKE) == 0u ||
       (flags_z & MATERIAL_FLAG_EXPLICIT_LIGHTMAP) != 0u || tcgen == 1u ||
       vanilla_wake_planes.info.w <= 0.0) { return float2(0.0); }
    let uv = (position.xz - vanilla_wake_planes.info.xy) * vanilla_wake_planes.info.z;
    if (any(uv <= float2(0.0)) || any(uv >= float2(1.0))) { return float2(0.0); }
    let edge = min(min(uv.x, 1.0-uv.x), min(uv.y, 1.0-uv.y));
    for (var layer = 0u; layer < uint(vanilla_wake_planes.info.w); layer++) {
        if (abs(position.y - vanilla_wake_planes.planes[layer].x) <= 2.0) {
            return wp_sample_level(vanilla_wake_atlas, base_sampler, uv, int(layer), 0.0).rg * smoothstep(0.0, 0.08, edge);
        }
    }
    return float2(0.0);
}


float2 vanilla_wake_uv(float2 uv, float2 slope) {
    return uv + slope * 0.12;
}
float3 vanilla_wake_normal(float3 normal, float2 slope) {
    if (all(slope == float2(0.0))) { return normal; }
    return normalize(normal + float3(slope.x, 0.0, slope.y) * sign(normal.y));
}


