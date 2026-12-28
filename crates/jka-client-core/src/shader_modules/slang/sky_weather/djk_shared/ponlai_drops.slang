// Adapted from Ponlai packages/render/weather/RainDrops.ts. See vendor/ponlai/LICENSE.
// Copyright (c) 2026 Hubery, Anderson Mancini and Sunag
// Copyright (c) 2010-2026 three.js authors
// SPDX-License-Identifier: MIT

// The map's rain column gives roof cover. Inline objects and actual water outlines
// contribute their own contact heights. A negative contact normal marks water.
float2 ponlaiReceiver(float3 p, float columnTop) {
    float scale;
    let cover = collision_field(p, scale).x;
    let contact = local_contact(p.xz);
    float water = -1.0e20;
    if (sim.water_info.x > 0.0) {
        if (sim.water_info.y > 0.5) water = water_surface_from_field(p, columnTop);
        else water = water_surface_containing(p, columnTop);
    }
    if (contact.x >= max(cover, water)) return float2(contact.x, contact.z < 0.0 ? 2.0 : 1.0);
    return water >= cover ? float2(water, 3.0) : float2(cover, 0.0);
}

// One of the splash-only lanes covers the whole impact atlas at the old
// middle-distance density. The other lanes keep their view-dependent LOD.
static const uint WATER_HIT_LANE = 5u;

RainParticle ponlaiDrop(uint index) {
    RainParticle result;
    result.position_state = float4(0.0);
    result.velocity_age = float4(0.0);
    result.misc = float4(0.0);
    let seed = index * 8u + 17u;
    if (hash01(seed + 4u) > sim.impact.z) return result;

    let slot = index % 8u;
    let cascade = slot == 0u ? 0u : (slot < 3u ? 1u : (slot < 5u ? 2u : 3u));
    let waterLane = sim.impact.x > 0.0 && slot == WATER_HIT_LANE;
    var centre = sim.centres[cascade];
    var phase = sim.phases[cascade];
    if (waterLane) {
        // Keep the 36 m horizontal period and use the 30 m mid-window fall
        // period. Twice as many samples in twice the height preserves flux.
        // Camera rotation cannot shift the window away from nearby water.
        centre.xyz = sim.eye.xyz - float3(0.0, 5.0 * sim.impact.w, 0.0);
        phase.zw = sim.phases[1].zw;
    }
    let extent = float3(centre.w, phase.w, centre.w);
    let tenths = 72.0 + min(floor(hash01(seed + 3u) * 31.0), 30.0);
    let fall = tenths * 0.1 * sim.impact.w;
    let drift = sim.wind.xy * 0.8;
    let randomPos = float3(hash01(seed), hash01(seed + 1u), hash01(seed + 2u));
    let offset = float3(phase.x, -frac(tenths * phase.z), phase.y);
    let rel = frac(randomPos + offset - centre.xyz / extent + 0.5) - 0.5;
    let pos = centre.xyz + rel * extent;
    let across = 2.0 * max(abs(rel.x), abs(rel.z));
    let fade = (1.0 - smoothstep(0.72, 1.0, max(across, 2.0 * abs(rel.y))))
        * smoothstep(0.8, 2.0, length(pos - sim.eye.xyz) / sim.impact.w);
    let sizeSeed = hash01(seed + 5u);
    let glint = hash01(seed + 6u);
    let impacts = index < sim.counts.w && (waterLane || across < 1.0 - sizeSeed * 0.4);
    let drawn = cascade != 3u && fade > 0.004;
    if (!drawn && !impacts) return result;

    // Reconstruct the first impact along the wind-leaning path. The analytical
    // fall continues below the receiver, giving an age without a second buffer.
    let top = centre.y + 0.5 * phase.w;
    let path = float3(-drift.x / fall, 1.0, -drift.y / fall);
    let span = top - pos.y;
    if (all(drift == float2(0.0))) {
        // A vertical drop may already have passed through a shallow pool.
        let surface = ponlaiReceiver(pos, top);
        if (surface.x > pos.y) {
            let age = (surface.x - pos.y) / fall;
            if (top >= surface.x && impacts && age < (surface.y >= 2.0 ? 0.16 : 0.26)) {
                result.position_state = float4(pos.x, surface.x, pos.z, 2.0);
                result.velocity_age = float4(0.0, 1.0, 0.0, age);
                result.misc = float4(0.0, glint, hash01(seed + 7u), surface.y);
            }
            return result;
        }
    } else {
        if (top < ponlaiReceiver(pos + path * span, top).x) return result;
        float above = span;
        [loop] for (int i = 1; i <= 20; ++i) {
            let h = span * (1.0 - float(i) * 0.05);
            let surface = ponlaiReceiver(pos + path * h, pos.y + h);
            if (pos.y + h < surface.x) {
                if (!impacts || h > fall * 0.26) return result;
                float below = h;
                float2 hit = surface;
                [unroll] for (int b = 0; b < 5; ++b) {
                    let mid = (below + above) * 0.5;
                    let receiver = ponlaiReceiver(pos + path * mid, pos.y + mid);
                    if (pos.y + mid < receiver.x) {
                        below = mid;
                        hit = receiver;
                    } else above = mid;
                }
                let age = above / fall;
                if (age >= (hit.y >= 2.0 ? 0.16 : 0.26)) return result;
                let location = pos + path * above;
                result.position_state = float4(location.x, hit.x, location.z, 2.0);
                result.velocity_age = float4(0.0, 1.0, 0.0, age);
                result.misc = float4(0.0, glint, hash01(seed + 7u), hit.y);
                return result;
            }
            above = h;
        }
    }
    if (drawn) {
        result.position_state = float4(pos, 1.0);
        result.velocity_age = float4(drift.x, -fall, drift.y, fade);
        result.misc = float4(0.0, sizeSeed, glint, 0.0);
    }
    return result;
}
