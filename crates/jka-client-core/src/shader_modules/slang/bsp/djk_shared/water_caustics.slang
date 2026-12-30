// The map's water light on the world (water_caustic_light.slang).
#include "water_caustic_light.slang"
[[vk::binding(32, 3)]] Texture2D<float4> water_caustic_field : register(t32, space3);
[[vk::binding(33, 3)]] Texture2D<float4> water_caustic_fine : register(t33, space3);
[[vk::binding(34, 3)]] Texture2D<float4> water_caustic_broad : register(t34, space3);
[[vk::binding(35, 3)]] SamplerState water_caustic_sampler : register(s35, space3);
[[vk::binding(36, 3)]] ConstantBuffer<WaterCaustics> water_caustics : register(b36, space3);

static float3 water_caustic_dpdx = float3(0.0);
static float3 water_caustic_dpdy = float3(0.0);
// Call where every pixel still runs, before the two below.
void water_caustic_prepare(float3 world_position) {
    if (ENABLE_WATER_CAUSTICS) {
        water_caustic_dpdx = ddx(world_position);
        water_caustic_dpdy = ddy(world_position);
    }
}
// Light to add to the surface's own light (lightmap / vertex light units).
float3 water_caustic_light(float3 world_position, float3 normal) {
    if (!ENABLE_WATER_CAUSTICS) { return float3(0.0); }
    return waterCausticReflected(water_caustics, water_caustic_field, water_caustic_fine, water_caustic_broad,
        water_caustic_sampler, world_position, normal, water_caustic_dpdx, water_caustic_dpdy);
}
// Factor on the direct light of a surface in the water.
float water_caustic_bed(float3 world_position, float3 normal) {
    if (!ENABLE_WATER_CAUSTICS) { return 1.0; }
    return waterCausticBed(water_caustics, water_caustic_field, water_caustic_fine, water_caustic_broad,
        water_caustic_sampler, world_position, normal, water_caustic_dpdx, water_caustic_dpdy);
}
