// WP03 source port; original WGSL remains authoritative until validation.
#include "abi.slang"
struct Camera {
    float4 view_proj[4];
    float4 camera_pos_time;
};

struct CullRecord {
    float4 minimum;
    float4 maximum;
    uint4 draw;
    uint4 compact;
    float4 face_plane;
};

struct DrawIndexedIndirectArgs {
    uint index_count;
    uint instance_count;
    uint first_index;
    int base_vertex;
    uint first_instance;
};

struct CullSettings {
    uint4 viewport_mips_flags;
    uint4 active_compaction;
};

[[vk::binding(0, 0)]] ConstantBuffer<Camera> camera : register(b0, space0);
[[vk::binding(0, 1)]] StructuredBuffer<CullRecord> records : register(t0, space1);
[[vk::binding(1, 1)]] RWStructuredBuffer<DrawIndexedIndirectArgs> draws : register(u1, space1);
[[vk::binding(2, 1)]] Texture2D<float> hi_z : register(t2, space1);
[[vk::binding(3, 1)]] ConstantBuffer<CullSettings> settings : register(b3, space1);
[[vk::binding(4, 1)]] StructuredBuffer<uint> active_indices : register(t4, space1);
[[vk::binding(5, 1)]] RWStructuredBuffer<DrawIndexedIndirectArgs> compact_draws : register(u5, space1);
[[vk::binding(6, 1)]] RWStructuredBuffer<uint> compact_counts : register(u6, space1);
[[vk::binding(7, 1)]] RWStructuredBuffer<uint> debug_reasons : register(u7, space1);
[[vk::binding(8, 1)]] RWStructuredBuffer<uint> debug_counts : register(u8, space1);
[[vk::binding(9, 1)]] RWStructuredBuffer<DrawIndexedIndirectArgs> early_draws : register(u9, space1);

// An active entry is a cull record index with its Hi-Z occluder class on top
// (visibility/pvs.rs): 0 never occludes, 1..3 = 1 + the culling side it is drawn with.
uint record_index(uint entry) { return entry & 0x3fffffffu; }
uint occluder_class(uint entry) { return entry >> 30u; }

float3 corner(CullRecord record, uint index) {
    return float3(
        select((index & 1u) != 0u, record.maximum.x, record.minimum.x),
        select((index & 2u) != 0u, record.maximum.y, record.minimum.y),
        select((index & 4u) != 0u, record.maximum.z, record.minimum.z));
}

// Face culling on the packed draw as a whole: eligible only when every BSP
// surface in that draw shares one plane. Bit 6 toggles r_facePlaneCull.
bool outside_face_plane(CullRecord record) {
    if ((settings.viewport_mips_flags.w & 64u) == 0u ||
        (record.draw.w & 1u) != 0u ||
        all(record.face_plane.xyz == float3(0.0))) {
        return false;
    }
    return dot(camera.camera_pos_time.xyz, record.face_plane.xyz)
        < record.face_plane.w - 8.0;
}

bool outside_frustum(CullRecord record) {
    var all_left = true;
    var all_right = true;
    var all_below = true;
    var all_above = true;
    var all_near = true;
    var all_far = true;
    for (uint i = 0u; i < 8u; i += 1u) {
        let p = project(camera.view_proj, float4(corner(record, i), 1.0));
        all_left = all_left && (p.x < -p.w);
        all_right = all_right && (p.x > p.w);
        all_below = all_below && (p.y < -p.w);
        all_above = all_above && (p.y > p.w);
        all_near = all_near && (p.z < 0.0);
        all_far = all_far && (p.z > p.w);
    }
    return all_left || all_right || all_below || all_above || all_near || all_far;
}

// Hi-Z occlusion test against the power-of-two depth pyramid.
//
// Same scheme as Bevy's two-phase occlusion culling: project the AABB, pick the
// pyramid level whose texels are at least as large as the footprint, and load
// the (at most 2x2) texels it touches. Depth is the reversed-Z hardware depth
// (near -> 1, far -> 0) and the pyramid stores the MINIMUM (farthest) value, so
// the box is hidden when even its nearest point is farther than the farthest
// occluder anywhere in its footprint.
bool occluded_by_hiz(CullRecord record) {
    if (record.draw.z != 0u || (settings.viewport_mips_flags.w & 1u) == 0u) {
        return false;
    }

    var uv_min = float2(1.0, 1.0);
    var uv_max = float2(0.0, 0.0);
    // Reversed-Z: the largest corner depth is the nearest point of the box.
    var nearest_depth = 0.0;
    for (uint i = 0u; i < 8u; i += 1u) {
        let p = project(camera.view_proj, float4(corner(record, i), 1.0));
        // A corner at or behind the eye makes the screen rectangle unbounded.
        if (p.w <= 0.0001) {
            return false;
        }
        let inv_w = 1.0 / p.w;
        let uv = float2(p.x * inv_w * 0.5 + 0.5, 0.5 - p.y * inv_w * 0.5);
        uv_min = min(uv_min, uv);
        uv_max = max(uv_max, uv);
        nearest_depth = max(nearest_depth, p.z * inv_w);
    }
    // A box crossing the near plane is clipped there; no fragment is nearer.
    nearest_depth = min(nearest_depth, 1.0);

    uv_min = clamp(uv_min, float2(0.0), float2(1.0));
    uv_max = clamp(uv_max, float2(0.0), float2(1.0));
    let base_dims = float2(dimensions(hi_z, 0));
    let texel_span = max(
        (uv_max.x - uv_min.x) * base_dims.x,
        (uv_max.y - uv_min.y) * base_dims.y);
    let max_mip = max(settings.viewport_mips_flags.z, 1u) - 1u;
    let mip = min(uint(max(0.0, ceil(log2(max(texel_span, 1.0))))), max_mip);
    let dims = dimensions(hi_z, mip);
    let max_coord = max(dims, uint2(1u)) - uint2(1u);

    // The level's texels are at least as large as the footprint, so the four
    // corner texels cover every texel the rectangle can touch.
    let s0 = min(uint2(uv_min * float2(dims)), max_coord);
    let s1 = min(uint2(float2(uv_max.x, uv_min.y) * float2(dims)), max_coord);
    let s2 = min(uint2(float2(uv_min.x, uv_max.y) * float2(dims)), max_coord);
    let s3 = min(uint2(uv_max * float2(dims)), max_coord);
    let occluder_depth = min(
        min(hi_z.Load(int3(int2(s0), int(mip))), hi_z.Load(int3(int2(s1), int(mip)))),
        min(hi_z.Load(int3(int2(s2), int(mip))), hi_z.Load(int3(int2(s3), int(mip)))));

    // Depth is ~near/distance, so a relative margin is a relative distance
    // margin. It absorbs the rounding difference between this matrix multiply
    // and the rasteriser's. An undrawn region reads 0 and never culls.
    return nearest_depth < occluder_depth * 0.9998;
}

// draw.w bits: 0 inline mover, 1 explicitly absent, 2 static models/ shader,
// 3 transparent stage, bits 5..7 = resolved blend bucket (0 none,
// 1 multiply, 2 additive, 3 alpha composite, 4 other), bit 8 = water, bit 9 = force-sight-only.
// Viewport flags: bit1 hide inline, bit2 hide static models/ shaders,
// bit3 omit transparent, bit4 omit opaque/masked, bit5 fast sky,
// bit7 hide Force-Sight-only materials when seeing is inactive,
// bits 8..11 probe 0..8.
bool excluded_inline(CullRecord record) {
    let flags = settings.viewport_mips_flags.w;
    return (record.draw.w & 2u) != 0u ||
        (((flags & 128u) != 0u) && ((record.draw.w & 512u) != 0u)) ||
        (((flags & 2u) != 0u) && ((record.draw.w & 1u) != 0u)) ||
        (((flags & 4u) != 0u) && ((record.draw.w & 4u) != 0u)) ||
        (((flags & 8u) != 0u) && ((record.draw.w & 8u) != 0u)) ||
        (((flags & 16u) != 0u) && ((record.draw.w & 8u) == 0u) && record.draw.z == 0u) ||
        (((flags & 32u) != 0u) && record.draw.z != 0u) ||
        (((flags >> 8u) >= 3u) && ((flags >> 8u) <= 6u) &&
         (((record.draw.w >> 5u) & 7u) == ((flags >> 8u) - 2u))) ||
        (((flags >> 8u) == 7u) && ((record.draw.w & 256u) != 0u) &&
         (((record.draw.w >> 5u) & 7u) == 2u)) ||
        (((flags >> 8u) == 8u) && ((record.draw.w & 256u) == 0u) &&
         (((record.draw.w >> 5u) & 7u) == 2u));
}

[shader("compute")] [numthreads(64, 1, 1)]
void cs_main(uint3 gid : SV_DispatchThreadID) {
    let active_index = gid.x;
    if (active_index >= settings.active_compaction.x || active_index >= countOf(active_indices)) {
        return;
    }
    let index = record_index(active_indices[active_index]);
    if (index >= countOf(records) || index >= countOf(draws)) {
        return;
    }

    let record = records[index];
    var reason = 0u;
    var visible = true;
    // Sky draw records are a background domain. Their authored BSP brush bounds
    // can extend beyond the distanceCull-limited projection far plane, but the
    // sky vertex path renders them at far depth. Match the CPU submission path
    // by exempting sky from geometric frustum rejection; otherwise GPU-driven
    // culling can zero instance_count before the sky vertex shader ever runs.
    if (excluded_inline(record)) {
        visible = false;
        reason = 3u;
    } else if (outside_face_plane(record)) {
        visible = false;
        reason = 3u;
    } else if (record.draw.z == 0u && outside_frustum(record)) {
        visible = false;
        reason = 1u;
    } else if (occluded_by_hiz(record)) {
        visible = false;
        reason = 2u;
    }

    // Diagnostics are deliberately dormant in the normal path. When enabled,
    // record the first rejection stage and count it without changing culling.
    if (settings.active_compaction.w != 0u) {
        debug_reasons[index] = reason;
        uint ignored; InterlockedAdd(debug_counts[reason], 1u, ignored);
    }

    let selected_draw = record.draw.xy;
    if (visible) {
        draws[index].index_count = selected_draw.x;
        draws[index].instance_count = 1u;
        draws[index].first_index = selected_draw.y;
        draws[index].base_vertex = 0;
        draws[index].first_instance = 0u;

        if (settings.active_compaction.z != 0u && record.compact.z != 0u) {
            let group_index = record.compact.x;
            if (group_index < settings.active_compaction.y && group_index < countOf(compact_counts)) {
                uint slot; InterlockedAdd(compact_counts[group_index], 1u, slot);
                let output_index = record.compact.y + slot;
                if (output_index < countOf(compact_draws)) {
                    compact_draws[output_index].index_count = selected_draw.x;
                    compact_draws[output_index].instance_count = 1u;
                    compact_draws[output_index].first_index = selected_draw.y;
                    compact_draws[output_index].base_vertex = 0;
                    compact_draws[output_index].first_instance = 0u;
                }
            }
        }
    } else {
        // instance_count doubles as last-frame visibility: the early Hi-Z
        // prepass of the next frame draws exactly the batches left at 1.
        draws[index].index_count = 0u;
        draws[index].instance_count = 0u;
        draws[index].first_index = selected_draw.y;
        draws[index].base_vertex = 0;
        draws[index].first_instance = 0u;
    }
}

// Early Hi-Z phase: build the draw lists for the occluder prepass from what was
// visible last frame (`instance_count` was left at 1 by `cs_main`) and still
// passes the frustum. No Hi-Z test here: there is no pyramid yet. Each culling
// side has its own third of `early_draws`, packed from its start, and its count
// in the last three `compact_counts`, so the CPU records one draw per side.
[shader("compute")] [numthreads(64, 1, 1)]
void cs_early(uint3 gid : SV_DispatchThreadID) {
    let active_index = gid.x;
    if (active_index >= settings.active_compaction.x || active_index >= countOf(active_indices)) {
        return;
    }
    let entry = active_indices[active_index];
    let index = record_index(entry);
    let side = occluder_class(entry);
    if (side == 0u || index >= countOf(records) || index >= countOf(draws)) {
        return;
    }

    let record = records[index];
    let draw_it = !excluded_inline(record)
        && draws[index].instance_count != 0u
        && record.draw.z == 0u
        && !outside_face_plane(record)
        && !outside_frustum(record);
    if (!draw_it) {
        return;
    }
    let capacity = countOf(early_draws) / 3u;
    uint slot; InterlockedAdd(compact_counts[countOf(compact_counts) - 4u + side], 1u, slot);
    if (slot >= capacity) {
        return;
    }
    let output_index = (side - 1u) * capacity + slot;
    early_draws[output_index].index_count = record.draw.x;
    early_draws[output_index].instance_count = 1u;
    early_draws[output_index].first_index = record.draw.y;
    early_draws[output_index].base_vertex = 0;
    early_draws[output_index].first_instance = 0u;
}

