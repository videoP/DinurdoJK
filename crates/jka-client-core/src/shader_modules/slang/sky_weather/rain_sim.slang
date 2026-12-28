// Ponlai rain with JK map collision and two indirect draw lists.
#include "djk_shared/rain_particle.slang"
#include "djk_shared/helpers__hash_u32_0124b01ad4ef.slang"
struct RainSimUniform {
    float4 eye;            // xyz camera, w scene time (seconds)
    float4 wind;           // XZ velocity in game units per second, z frame step
    float4 collision_uv;   // min render X/Z, inverse map width/depth
    float4 contact_grid;  // local water and inline model grid: origin XZ, step, side
    float4 impact;        // Water ripple lifetime, visible splash toggle, Ponlai amount, units/m
    uint4 counts;         // active particles, heightfield width/height, splash subset
    float4 water_info;     // volume count, use water field
    float4 water_min[32]; // water volume minimum corners (render space)
    float4 water_max[32]; // water volume maximum corners; y is the surface
    float4 centres[4];
    float4 phases[4];

};

[[vk::binding(0, 0)]] RWStructuredBuffer<RainParticle> particles;
[[vk::binding(1, 0)]] ConstantBuffer<RainSimUniform> sim;
[[vk::binding(2, 0)]] Texture2D<float4> collision_height;
[[vk::binding(3, 0)]] RWStructuredBuffer<uint> visible;
[[vk::binding(4, 0)]] RWStructuredBuffer<uint> draws;

// Real outlines of the promoted water surfaces (OceanMasks). A water volume's
// box is only the bounding rectangle of its water, so a ring around a dry
// island must not catch rain over the hollow. `water_min[i].w` is the volume's
// slot + 1, 0 meaning "the whole box is water".
struct WaterMasks {
    float4 ranges[32];      // first triangle, triangle count
    float4 bounds[32];      // min xz, max xz for tile lookup
    uint4 tiles[32];       // 2-bit 8x8 exact accelerator
    float4 triangles[1024];  // per triangle: a.xy b.xy / c.xy

};
[[vk::binding(5, 0)]] ConstantBuffer<WaterMasks> water_masks;
[[vk::binding(6, 0)]] Texture2D<float4> water_height_field;
[[vk::binding(7, 0)]] Texture2D<float4> rain_contacts;

float4 local_contact(float2 xz) {
    let none = float4(-1.0e20, 0.0, 1.0, 0.0);
    if (sim.contact_grid.w <= 0.0) return none;
    let p = (xz - sim.contact_grid.xy) / sim.contact_grid.z;
    if (any(p < 0.0) || any(p >= sim.contact_grid.w)) return none;
    var hit = rain_contacts.Load(int3(int2(p), 0));
    if (hit.x < -1.0e19) return none;
    let offset = (frac(p) - 0.5) * sim.contact_grid.z;
    hit.x -= dot(hit.yw, offset) / max(abs(hit.z), 0.001);
    return hit;
}

#include "djk_shared/weather_column.slang"
float4 collision_field(float3 position, out float scale) {
    scale = 1.0;
    let width = sim.counts.y;
    let height = sim.counts.z;
    let unmapped = float4(-1.0e20, -1.0e20, 0.0, 0.0);
    if (width == 0u || height == 0u) {
        return unmapped;
    }

    let uv = (position.xz - sim.collision_uv.xy) * sim.collision_uv.zw;
    if (any(uv <= float2(0.0)) || any(uv >= float2(1.0))) {
        return unmapped;
    }

    let pixel_u = min(
        uint2(uv * float2(float(width), float(height))),
        uint2(width - 1u, height - 1u)
    );
    let t = collision_height.Load(int3(int2(pixel_u), 0));
    let column = weather_column(collision_height, t, uv * float2(width, height), width);
    scale = column.y;
    return float4(column.x, t.y, weather_scores(t));
}

// Whether the xz point lies on the slot's outline; same test and 0.75 unit
// growth as ocean_mask_contains in bsp.wgsl. Slots below zero are unmasked.
bool water_mask_contains(int slot, float2 p) {
    if (slot < 0 || slot >= 32) {
        return true;
    }
    let range = water_masks.ranges[slot];
    let triangle_count = uint(range.y);
    if (triangle_count == 0u) {
        return true;
    }
    let bounds = water_masks.bounds[slot];
    if (any(p < bounds.xy) || any(p > bounds.zw)) {
        return false;
    }
    let tile_xy = uint2(clamp(
        floor((p - bounds.xy) / max(bounds.zw - bounds.xy, float2(1.0e-4)) * 8.0),
        float2(0.0), float2(7.0)));
    let tile = tile_xy.y * 8u + tile_xy.x;
    let code = (water_masks.tiles[slot][tile >> 4u] >> ((tile & 15u) * 2u)) & 3u;
    if (code == 1u) { return false; }
    if (code == 2u) { return true; }
    let first = uint(range.x);
    let tolerance = 0.75;
    for (var i = 0u; i < triangle_count; i = i + 1u) {
        let t0 = water_masks.triangles[(first + i) * 2u];
        let t1 = water_masks.triangles[(first + i) * 2u + 1u];
        let a = t0.xy;
        let b = t0.zw;
        let c = t1.xy;
        let lo = min(a, min(b, c)) - float2(tolerance);
        let hi = max(a, max(b, c)) + float2(tolerance);
        if (any(p < lo) || any(p > hi)) {
            continue;
        }
        let ab = b - a;
        let bc = c - b;
        let ca = a - c;
        let e0 = (ab.x * (p.y - a.y) - ab.y * (p.x - a.x)) / max(length(ab), 1.0e-4);
        let e1 = (bc.x * (p.y - b.y) - bc.y * (p.x - b.x)) / max(length(bc), 1.0e-4);
        let e2 = (ca.x * (p.y - c.y) - ca.y * (p.x - c.x)) / max(length(ca), 1.0e-4);
        if ((e0 >= -tolerance && e1 >= -tolerance && e2 >= -tolerance)
            || (e0 <= tolerance && e1 <= tolerance && e2 <= tolerance)) {
            return true;
        }
    }
    return false;
}

// O(1) A/B path. The field stores [bottom_y, top_y, 0, 0] in the same XZ
// grid as collision_height. It is rebuilt on the CPU only when promoted water
// changes, never per frame.
float water_surface_from_field(float3 position, float columnTop) {
    let width = sim.counts.y;
    let height = sim.counts.z;
    if (width == 0u || height == 0u) {
        return -1.0e20;
    }
    let uv = (position.xz - sim.collision_uv.xy) * sim.collision_uv.zw;
    if (any(uv <= float2(0.0)) || any(uv >= float2(1.0))) {
        return -1.0e20;
    }
    let pixel_u = min(
        uint2(uv * float2(float(width), float(height))),
        uint2(width - 1u, height - 1u)
    );
    let water = water_height_field.Load(int3(int2(int(pixel_u.x), int(pixel_u.y)), 0));
    if (water.y > -1.0e19 && columnTop >= water.x && position.y <= water.y) {
        return water.y;
    }
    return -1.0e20;
}

// Legacy A path: top of the water volume this position is inside, or -1e20.
float water_surface_containing(float3 position, float columnTop) {
    let count = min(uint(sim.water_info.x), 32u);
    for (var i = 0u; i < count; i = i + 1u) {
        let lo = sim.water_min[i].xyz;
        let hi = sim.water_max[i].xyz;
        if (position.x >= lo.x && position.x <= hi.x
            && position.z >= lo.z && position.z <= hi.z
            && columnTop >= lo.y && position.y <= hi.y
            && water_mask_contains(int(round(sim.water_min[i].w)) - 1, position.xz)) {
            return hi.y;
        }
    }
    return -1.0e20;
}

#include "djk_shared/ponlai_drops.slang"

// One stationary hit per water lane. Near-camera streaks and the other
// splash windows never change the density of the normal field.
void updateWaterHit(uint index, RainParticle drop) {
    if (index % 8u != WATER_HIT_LANE) return;
    let slot = RAIN_IMPACT_BASE + index / 8u;
    var hit = particles[slot];
    let age = sim.eye.w - hit.misc.x;
    if (hit.position_state.w == 2.0 && age >= 0.0 && age < sim.impact.x) {
        hit.velocity_age.w = age;
    } else if (drop.position_state.w == 2.0 && drop.misc.w >= 2.0
               && drop.velocity_age.w <= sim.wind.z + 0.01) {
        // Capture only fresh contacts. The analytic trajectory is re-evaluated
        // using the current gust, which cannot reconstruct an earlier landing.
        hit = drop;
        hit.misc.x = sim.eye.w - drop.velocity_age.w;
    } else {
        hit.position_state.w = 0.0;
    }
    particles[slot] = hit;
}

[shader("compute")]
[numthreads(128, 1, 1)]
void cs_main(uint3 global_id : SV_DispatchThreadID) {
    let index = global_id.x;
    if (index >= sim.counts.x) return;
    let drop = ponlaiDrop(index);
    if (sim.impact.x > 0.0) updateWaterHit(index, drop);
    particles[index] = drop;
    uint slot;
    if (drop.position_state.w == 1.0) {
        InterlockedAdd(draws[1], 1u, slot);
        visible[slot] = index;
    } else if (drop.position_state.w == 2.0 && sim.impact.y > 0.5) {
        InterlockedAdd(draws[5], 1u, slot);
        visible[RAIN_IMPACT_BASE + slot] = index;
    }
}
