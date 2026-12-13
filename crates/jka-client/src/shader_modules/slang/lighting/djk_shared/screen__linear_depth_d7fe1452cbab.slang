

float linear_depth(Receiver receiver) {
return dot(screen_params.current_depth_row, float4(receiver.position_valid.xyz, 1.0));
}


float4 reproject_history(float3 position) {
if (screen_params.controls.x == 0u) { return float4(0); }

    
    
    
    let previous = mul(float4(position, 1.0), screen_params.previous_view_projection);
    if (previous.w <= 0.0) { return float4(0); }
    let uv = previous.xy / previous.w * float2(0.5, -0.5) + 0.5;
    if (!all(uv >= float2(0)) || !all(uv <= float2(1))) { return float4(0); }

    let pixel = min(uint2(uv * float2(frame.screen.xy)), frame.screen.xy - uint2(1));
    let expected_z = previous.w * screen_params.scale.x;
    let stored_z = history_depth[full_index(pixel)];
    if (abs(expected_z - stored_z) > expected_z * COVERAGE_DISOCCLUSION) {
        return float4(0);
    }

    let history = textureSampleLevel(history_src, history_sampler, uv, 0.0).xyz;
    if (any((asuint(history) & uint3(0x7f800000u)) == uint3(0x7f800000u))) {
        return float4(0);
    }
    return float4(history, 1.0);
}


float history_blend_alpha(float3 fresh, float4 history) {
if (history.w == 0.0) { return 1.0; }
    let fresh_luma = dot(fresh, LUMA);
    let relative_error = abs(dot(history.xyz, LUMA) - fresh_luma) / (fresh_luma + 0.01);
    return lerp(COVERAGE_TEMPORAL_BLEND, 1.0, sat(relative_error * COVERAGE_TEMPORAL_REJECT));
}


uint gather_surfel(float3 p, float3 n, uint id, PackedSurfel surfel, inout Gathered accum) {
let delta = p - surfel.position;
    let radius = unpack_radius(surfel.radius);
    let dist2 = dot(delta, delta);
    if (dist2 >= sq(radius)) { return 0u; }
    let normal = normalize(unpack_normal(surfel.normal));
    let dot_n = dot(n, normal);
    if (dot_n <= 0.0) { return 0u; }

    let props = states[id].properties;
    if ((props & (1u << 17u)) == 0u) { InterlockedOr(states[id].properties, 1u << 17u); }
    accum.coverage_nearest.x += sat(dot_n) * radial_weight(dist2, radius);
    if (dot_n > 0.5) {
        accum.coverage_nearest.y = min(accum.coverage_nearest.y, dist2);
    }

    var weight = geometry_weight(delta, normal, radius, dist2, dot_n) * sat(float(props & 255u) / 64.0);
    if (weight <= 0.0) { return 0u; }
    weight *= visibility_weight(id, normal, delta, sqrt(dist2));
    let sh = unpack_sh(surfel.radiance);
    accum.irradiance_weight += float4(max(float3(0), sh_irradiance(sh, n)), 1.0) * weight;
    return djk_select(0u, 1u, weight > 0.0);
}


CoverageResult gather_coverage(uint3 gid, uint3 local, uint lane) {
if (lane < 4u) { subtile_refresh[lane] = 0u; }
    if (lane == 0u) {
        base_cell_min = 0xffffffffu;
        base_cell_max = 0u;
    }
    GroupMemoryBarrierWithGroupSync();

    let in_bounds = all(gid.xy < frame.screen.zw);
    let subtile = local.x / COVERAGE_SUBTILE_SIZE + 2u * (local.y / COVERAGE_SUBTILE_SIZE);
    Receiver receiver = (Receiver)0;
    var history = float4(0);
    var depth = 0.0;
    if (in_bounds) {
        receiver = receivers[full_index(gid.xy * 2u)];
        if (receiver.position_valid.w > 0.0) {
            depth = linear_depth(receiver);
            history = reproject_history(receiver.position_valid.xyz);
            if (history.w == 0.0 || depth < COVERAGE_SKIP_MIN_DEPTH) {
                InterlockedOr(subtile_refresh[subtile], 1u);
            }
        }
    }
    GroupMemoryBarrierWithGroupSync();

    let subtile_id = gid.xy / COVERAGE_SUBTILE_SIZE;
    let hash = (subtile_id.x * 73856093u) ^ (subtile_id.y * 19349663u);
    let refresh = screen_params.controls.y != 0u
        || ((hash + frame.counts.y) % COVERAGE_REFRESH_PERIOD) == 0u
        || subtile_refresh[subtile] != 0u;
    let valid = in_bounds && receiver.position_valid.w > 0.0;
    var level = 0u;
    if (valid && refresh) {
        let p = receiver.position_valid.xyz;
        level = level_at(p);
        let cell = cell_index(cell_of(p, level), level);
        InterlockedMin(base_cell_min, cell);
        InterlockedMax(base_cell_max, cell);
    }
    GroupMemoryBarrierWithGroupSync();

    let shared_cell = base_cell_min;
    var cached_count = 0u;
    if (shared_cell == base_cell_max) {
        cached_count = min(grid[shared_cell].count, COVERAGE_LDS_SURFELS);
        if (lane < cached_count) {
            let id = cell_ids[grid[shared_cell].offset + lane];
            cached_ids[lane] = id;
            cached_surfels[lane] = surfels[id];
        }
    }
    
    
    GroupMemoryBarrierWithGroupSync();

    if (!in_bounds) { return (CoverageResult)0; }
    let index = half_index(gid.xy);
    let pixel = int2(gid.xy);
    filter_guides[index] = float4(receiver.normal.xyz, depth);
    if (!valid) {
        coverage_output[index] = float4(0);
        textureStore(history_dst, pixel, float4(0));
        return (CoverageResult)0;
    }
    if (!refresh) {
        coverage_output[index] = float4(0);
        textureStore(history_dst, pixel, history);
        return djk_make_CoverageResult(true, false, false, 0u, 0u, 0u, true, false, 0u);
    }

    let p = receiver.position_valid.xyz;
    let n = receiver.normal.xyz;
    var accum = djk_make_Gathered(float4(0), float4(0, 1e30, 0, 0));
    var candidates = 0u;
    var base_candidates = 0u;
    var contributors = 0u;
    for (var l = level - min(level, 1u); l <= min(level + 1u, 7u); l++) {
        let cell = cell_index(cell_of(p, l), l);
        let count = grid[cell].count;
        let offset = grid[cell].offset;
        candidates += count;
        base_candidates += djk_select(0u, count, l == level);
        let prefix = djk_select(0u, cached_count, l == level);
        for (var i = 0u; i < prefix; i++) {
            contributors += gather_surfel(p, n, cached_ids[i], cached_surfels[i], accum);
        }
        for (var i = prefix; i < count; i++) {
            let id = cell_ids[offset + i];
            contributors += gather_surfel(p, n, id, surfels[id], accum);
        }
    }
    var fresh = float3(0);
    if (accum.irradiance_weight.w > 0.0) {
        fresh = accum.irradiance_weight.xyz / (PI * accum.irradiance_weight.w);
    }
    let alpha = history_blend_alpha(fresh, history);
    let blended = alpha < 1.0;
    textureStore(history_dst, pixel, float4(djk_select(fresh, lerp(history.xyz, fresh, alpha), blended), 1.0));
    coverage_output[index] = float4(accum.coverage_nearest.xy, 1.0, 0.0);
    return djk_make_CoverageResult(true, true, depth < COVERAGE_SKIP_MIN_DEPTH, cached_count, candidates,
        base_candidates, history.w != 0.0, blended, contributors);
}


[shader("compute")]
[numthreads(16, 16, 1)]
void gather_receivers(uint3 gid : SV_DispatchThreadID, uint3 local : SV_GroupThreadID, uint lane : SV_GroupIndex) {
gather_coverage(gid, local, lane);
}


[shader("compute")]
[numthreads(16, 16, 1)]
void inspect_coverage(uint3 gid : SV_DispatchThreadID, uint3 local : SV_GroupThreadID, uint lane : SV_GroupIndex, uint3 group : SV_GroupID) {
let groups = WorkgroupCount();
    if (lane < 10u) { stats_totals[lane] = 0u; }
    
    let sample_stats = gather_coverage(gid, local, lane);
    if (sample_stats.receiver) {
        InterlockedAdd(stats_totals[0], 1u);
        if (sample_stats.refreshed) {
            if (sample_stats.near) { InterlockedAdd(stats_totals[2], 1u); }
            if (sample_stats.shared_count != 0u) { InterlockedAdd(stats_totals[3], 1u); }
            InterlockedAdd(stats_totals[4], sample_stats.candidates);
            InterlockedAdd(stats_totals[5], sample_stats.base_candidates);
            InterlockedAdd(stats_totals[6], sample_stats.shared_count);
            if (sample_stats.history_valid) { InterlockedAdd(stats_totals[7], 1u); }
            if (sample_stats.history_blended) { InterlockedAdd(stats_totals[8], 1u); }
            InterlockedAdd(stats_totals[9], sample_stats.contributors);
        } else {
            InterlockedAdd(stats_totals[1], 1u);
        }
    }
    GroupMemoryBarrierWithGroupSync();
    if (lane == 0u) {
        let index = group.x + (group.y + screen_params.controls.z * groups.y) * groups.x;
        let valid = stats_totals[0];
        let reused = stats_totals[1];
        let shared_receivers = stats_totals[3];
        let flags = djk_select(0u, 1u, valid > reused) | djk_select(0u, 2u, shared_receivers != 0u);
        coverage_stats[index] = djk_make_CoverageGroupStats(
            uint4(valid, reused, stats_totals[2], shared_receivers),
            uint4(stats_totals[4], stats_totals[5], stats_totals[6], flags),
            uint4(stats_totals[7], stats_totals[8], stats_totals[9], 0u)
        );
    }
}


[shader("compute")]
[numthreads(8, 8, 1)]
void denoise(uint3 gid : SV_DispatchThreadID) {
if (any(gid.xy >= frame.screen.zw)) { return; }
    let center = filter_guides[half_index(gid.xy)];
    let pixel = int2(gid.xy);
    if (center.w == 0.0) {
        textureStore(filter_dst, pixel, textureLoad(filter_src, pixel, 0));
        return;
    }
    let center_z = center.w;
    let stride = int(filter_stride.x);
    var color = float3(0);
    var weight_sum = 0.0;
    for (var y = -2; y <= 2; y++) {
        for (var x = -2; x <= 2; x++) {
            let tap = int2(gid.xy) + int2(x, y) * stride;
            if (any(tap < int2(0)) || any(tap >= int2(frame.screen.zw))) { continue; }
            let guide = filter_guides[half_index(uint2(tap))];
            if (guide.w == 0.0) { continue; }
            let normal_weight = pow(sat(dot(center.xyz, guide.xyz)), DENOISE_NORMAL_POWER);
            let depth_weight = exp(-abs(center_z - guide.w) / (DENOISE_DEPTH_SCALE * center_z + 1e-3));
            let weight = ATROUS_KERNEL[x + 2] * ATROUS_KERNEL[y + 2] * normal_weight * depth_weight;
            color += textureLoad(filter_src, tap, 0).xyz * weight;
            weight_sum += weight;
        }
    }
    if (weight_sum > 0.0) {
        textureStore(filter_dst, pixel, float4(color / weight_sum, 1.0));
    } else {
        textureStore(filter_dst, pixel, textureLoad(filter_src, pixel, 0));
    }
}


float4 resolve_pixel(uint2 pixel, uint index, Receiver receiver) {
if (receiver.position_valid.w <= 0.0) {
        history_depth[index] = 0.0;
        return float4(0);
    }
    history_depth[index] = linear_depth(receiver);
    let pixel_low = pixel / 2u;
    let one = uint2(1u);
    let footprint = one + (pixel & one);
    if (all(footprint == one)) {
        return float4(textureLoad(filter_src, int2(pixel_low), 0).xyz * PI, 1.0);
    }
    let p = receiver.position_valid.xyz;
    let n = receiver.normal.xyz;
    let tolerance = max(0.5, distance(p, frame.camera_scale.xyz) / (frame.projection.x * frame.projection.y));
    var light = float3(0);
    var total_weight = 0.0;
    for (var y = 0u; y < footprint.y; y++) {
        for (var x = 0u; x < footprint.x; x++) {
            let tap = min(pixel_low + uint2(x, y), frame.screen.zw - one);
            let other = receivers[full_index(tap * 2u)];
            if (other.position_valid.w <= 0.0) { continue; }
            let normal_weight = sat((dot(n, other.normal.xyz) - 0.8) * 5.0);
            let plane_weight = sat(1.0 - abs(dot(n, other.position_valid.xyz - p)) / tolerance);
            let weight = normal_weight * plane_weight;
            light += textureLoad(filter_src, int2(tap), 0).xyz * weight;
            total_weight += weight;
        }
    }
    if (total_weight > WEIGHT_EPSILON) {
        return float4(light * (PI / total_weight), 1.0);
    } else {
        let g = sample_cache(p, n, false).irradiance_weight;
        return float4(g.xyz * PI, djk_select(0.0, 1.0, g.w > 0.0));
    }
}


[shader("compute")]
[numthreads(8, 8, 1)]
void resolve_irradiance(uint3 gid : SV_DispatchThreadID) {
if (any(gid.xy >= frame.screen.xy)) { return; }
    let index = full_index(gid.xy);
    resolved[index] = resolve_pixel(gid.xy, index, receivers[index]);
}


[shader("compute")]
[numthreads(8, 8, 1)]
void resolve_forward(uint3 gid : SV_DispatchThreadID) {
if (any(gid.xy >= frame.screen.xy)) { return; }
    let index = full_index(gid.xy);
    let receiver = receivers[index];
    let irradiance = resolve_pixel(gid.xy, index, receiver);
    let relative = receiver.position_valid.xyz - frame.camera_scale.xyz;
    let texel = int3(int2(gid.xy), 0);
    if (irradiance.w <= 0.0 || !all(abs(relative) <= float3(65504.0))) {
        textureStore(forward_light, texel, float4(0));
        textureStore(forward_receiver, texel, float4(0));
        return;
    }
    textureStore(forward_light, texel, float4(clamp(irradiance.xyz, float3(0), float3(65504.0)), 1.0));
    textureStore(forward_receiver, texel, float4(relative, 1.0));
}
