// Screen coverage, reprojection and a-trous filtering from Wicked Engine's
// surfel_coverageCS.hlsl and surfel_denoiseCS.hlsl.
const COVERAGE_GROUP_SIZE: u32 = 16u;
const COVERAGE_SUBTILE_SIZE: u32 = 8u;
const COVERAGE_LDS_SURFELS: u32 = 128u;
const COVERAGE_REFRESH_PERIOD: u32 = 8u;
const COVERAGE_SKIP_MIN_DEPTH: f32 = 100.0;
const COVERAGE_DISOCCLUSION: f32 = 0.05;
const COVERAGE_TEMPORAL_BLEND: f32 = 0.2;
const COVERAGE_TEMPORAL_REJECT: f32 = 4.0;
const ATROUS_KERNEL = array<f32, 5>(0.0625, 0.25, 0.375, 0.25, 0.0625);
const DENOISE_NORMAL_POWER: f32 = 32.0;
const DENOISE_DEPTH_SCALE: f32 = 0.05;

struct ScreenParams {
    previous_view_projection: mat4x4<f32>,
    // For a perspective camera clip.w is linear view depth.
    current_depth_row: vec4<f32>,
    scale: vec4<f32>, // x = upstream world units per JKA map unit
    controls: vec4<u32>, // x = history valid, y = force refresh, z = stats frame
}

@group(0) @binding(19) var history_src: texture_2d<f32>;
@group(0) @binding(20) var history_dst: texture_storage_2d<rg11b10ufloat, write>;
@group(0) @binding(21) var<storage, read_write> history_depth: array<f32>;
@group(0) @binding(22) var<uniform> screen_params: ScreenParams;
@group(0) @binding(23) var filter_src: texture_2d<f32>;
@group(0) @binding(24) var filter_dst: texture_storage_2d<rg11b10ufloat, write>;
@group(0) @binding(25) var<uniform> filter_stride: vec4<u32>;
@group(0) @binding(26) var<storage, read_write> filter_guides: array<vec4<f32>>;
@group(0) @binding(27) var history_sampler: sampler;
@group(0) @binding(28) var forward_light: texture_storage_3d<rgba16float, write>;
@group(0) @binding(29) var forward_receiver: texture_storage_3d<rgba16float, write>;

fn half_index(pixel: vec2<u32>) -> u32 {
    return pixel.x + pixel.y * frame.screen.z;
}

fn full_index(pixel: vec2<u32>) -> u32 {
    return pixel.x + pixel.y * frame.screen.x;
}

fn linear_depth(receiver: Receiver) -> f32 {
    return dot(screen_params.current_depth_row, vec4<f32>(receiver.position_valid.xyz, 1.0));
}

fn reproject_history(position: vec3<f32>) -> vec4<f32> {
    if screen_params.controls.x == 0u { return vec4<f32>(0); }

    // Receivers belong to the static BSP prepass. Projecting their present
    // position with the previous camera gives the static-surface motion
    // vector's previous UV directly, independently of the motion-blur clock.
    let previous = screen_params.previous_view_projection * vec4<f32>(position, 1.0);
    if previous.w <= 0.0 { return vec4<f32>(0); }
    let uv = previous.xy / previous.w * vec2<f32>(0.5, -0.5) + 0.5;
    if !all(uv >= vec2<f32>(0)) || !all(uv <= vec2<f32>(1)) { return vec4<f32>(0); }

    let pixel = min(vec2<u32>(uv * vec2<f32>(frame.screen.xy)), frame.screen.xy - vec2<u32>(1));
    let expected_z = previous.w * screen_params.scale.x;
    let stored_z = history_depth[full_index(pixel)];
    if abs(expected_z - stored_z) > expected_z * COVERAGE_DISOCCLUSION {
        return vec4<f32>(0);
    }

    let history = textureSampleLevel(history_src, history_sampler, uv, 0.0).xyz;
    if any((bitcast<vec3<u32>>(history) & vec3<u32>(0x7f800000u)) == vec3<u32>(0x7f800000u)) {
        return vec4<f32>(0);
    }
    return vec4<f32>(history, 1.0);
}

fn history_blend_alpha(fresh: vec3<f32>, history: vec4<f32>) -> f32 {
    if history.w == 0.0 { return 1.0; }
    let fresh_luma = dot(fresh, LUMA);
    let relative_error = abs(dot(history.xyz, LUMA) - fresh_luma) / (fresh_luma + 0.01);
    return mix(COVERAGE_TEMPORAL_BLEND, 1.0, sat(relative_error * COVERAGE_TEMPORAL_REJECT));
}

var<workgroup> subtile_refresh: array<atomic<u32>, 4>;
var<workgroup> base_cell_min: atomic<u32>;
var<workgroup> base_cell_max: atomic<u32>;
var<workgroup> cached_ids: array<u32, COVERAGE_LDS_SURFELS>;
var<workgroup> cached_surfels: array<PackedSurfel, COVERAGE_LDS_SURFELS>;

fn gather_surfel(p: vec3<f32>, n: vec3<f32>, id: u32, surfel: PackedSurfel,
    accum: ptr<function, Gathered>) -> u32 {
    let delta = p - surfel.position;
    let radius = unpack_radius(surfel.radius);
    let dist2 = dot(delta, delta);
    if dist2 >= sq(radius) { return 0u; }
    let normal = normalize(unpack_normal(surfel.normal));
    let dot_n = dot(n, normal);
    if dot_n <= 0.0 { return 0u; }

    let props = atomicLoad(&states[id].properties);
    if (props & (1u << 17u)) == 0u { atomicOr(&states[id].properties, 1u << 17u); }
    (*accum).coverage_nearest.x += sat(dot_n) * radial_weight(dist2, radius);
    if dot_n > 0.5 {
        (*accum).coverage_nearest.y = min((*accum).coverage_nearest.y, dist2);
    }

    var weight = geometry_weight(delta, normal, radius, dist2, dot_n) * sat(f32(props & 255u) / 64.0);
    if weight <= 0.0 { return 0u; }
    weight *= visibility_weight(id, normal, delta, sqrt(dist2));
    let sh = unpack_sh(surfel.radiance);
    (*accum).irradiance_weight += vec4<f32>(max(vec3<f32>(0), sh_irradiance(sh, n)), 1.0) * weight;
    return select(0u, 1u, weight > 0.0);
}

struct CoverageResult {
    receiver: bool,
    refreshed: bool,
    near: bool,
    shared_count: u32,
    candidates: u32,
    base_candidates: u32,
    history_valid: bool,
    history_blended: bool,
    contributors: u32,
}

fn gather_coverage(gid: vec3<u32>, local: vec3<u32>, lane: u32) -> CoverageResult {
    if lane < 4u { atomicStore(&subtile_refresh[lane], 0u); }
    if lane == 0u {
        atomicStore(&base_cell_min, 0xffffffffu);
        atomicStore(&base_cell_max, 0u);
    }
    workgroupBarrier();

    let in_bounds = all(gid.xy < frame.screen.zw);
    let subtile = local.x / COVERAGE_SUBTILE_SIZE + 2u * (local.y / COVERAGE_SUBTILE_SIZE);
    var receiver: Receiver;
    var history = vec4<f32>(0);
    var depth = 0.0;
    if in_bounds {
        receiver = receivers[full_index(gid.xy * 2u)];
        if receiver.position_valid.w > 0.0 {
            depth = linear_depth(receiver);
            history = reproject_history(receiver.position_valid.xyz);
            if history.w == 0.0 || depth < COVERAGE_SKIP_MIN_DEPTH {
                atomicOr(&subtile_refresh[subtile], 1u);
            }
        }
    }
    workgroupBarrier();

    let subtile_id = gid.xy / COVERAGE_SUBTILE_SIZE;
    let hash = (subtile_id.x * 73856093u) ^ (subtile_id.y * 19349663u);
    let refresh = screen_params.controls.y != 0u
        || ((hash + frame.counts.y) % COVERAGE_REFRESH_PERIOD) == 0u
        || atomicLoad(&subtile_refresh[subtile]) != 0u;
    let valid = in_bounds && receiver.position_valid.w > 0.0;
    var level = 0u;
    if valid && refresh {
        let p = receiver.position_valid.xyz;
        level = level_at(p);
        let cell = cell_index(cell_of(p, level), level);
        atomicMin(&base_cell_min, cell);
        atomicMax(&base_cell_max, cell);
    }
    workgroupBarrier();

    let shared_cell = atomicLoad(&base_cell_min);
    var cached_count = 0u;
    if shared_cell == atomicLoad(&base_cell_max) {
        cached_count = min(atomicLoad(&grid[shared_cell].count), COVERAGE_LDS_SURFELS);
        if lane < cached_count {
            let id = cell_ids[grid[shared_cell].offset + lane];
            cached_ids[lane] = id;
            cached_surfels[lane] = surfels[id];
        }
    }
    // WGSL requires all 256 lanes to reach the cooperative load barrier,
    // including sky, out-of-bounds and history-only lanes.
    workgroupBarrier();

    if !in_bounds { return CoverageResult(); }
    let index = half_index(gid.xy);
    let pixel = vec2<i32>(gid.xy);
    filter_guides[index] = vec4<f32>(receiver.normal.xyz, depth);
    if !valid {
        coverage_output[index] = vec4<f32>(0);
        textureStore(history_dst, pixel, vec4<f32>(0));
        return CoverageResult();
    }
    if !refresh {
        coverage_output[index] = vec4<f32>(0);
        textureStore(history_dst, pixel, history);
        return CoverageResult(true, false, false, 0u, 0u, 0u, true, false, 0u);
    }

    let p = receiver.position_valid.xyz;
    let n = receiver.normal.xyz;
    var accum = Gathered(vec4<f32>(0), vec4<f32>(0, 1e30, 0, 0));
    var candidates = 0u;
    var base_candidates = 0u;
    var contributors = 0u;
    for (var l = level - min(level, 1u); l <= min(level + 1u, 7u); l++) {
        let cell = cell_index(cell_of(p, l), l);
        let count = atomicLoad(&grid[cell].count);
        let offset = grid[cell].offset;
        candidates += count;
        base_candidates += select(0u, count, l == level);
        let prefix = select(0u, cached_count, l == level);
        for (var i = 0u; i < prefix; i++) {
            contributors += gather_surfel(p, n, cached_ids[i], cached_surfels[i], &accum);
        }
        for (var i = prefix; i < count; i++) {
            let id = cell_ids[offset + i];
            contributors += gather_surfel(p, n, id, surfels[id], &accum);
        }
    }
    var fresh = vec3<f32>(0);
    if accum.irradiance_weight.w > 0.0 {
        fresh = accum.irradiance_weight.xyz / (PI * accum.irradiance_weight.w);
    }
    let alpha = history_blend_alpha(fresh, history);
    let blended = alpha < 1.0;
    textureStore(history_dst, pixel, vec4<f32>(select(fresh, mix(history.xyz, fresh, alpha), blended), 1.0));
    coverage_output[index] = vec4<f32>(accum.coverage_nearest.xy, 1.0, 0.0);
    return CoverageResult(true, true, depth < COVERAGE_SKIP_MIN_DEPTH, cached_count, candidates,
        base_candidates, history.w != 0.0, blended, contributors);
}

@compute @workgroup_size(COVERAGE_GROUP_SIZE, COVERAGE_GROUP_SIZE)
fn gather_receivers(
    @builtin(global_invocation_id) gid: vec3<u32>,
    @builtin(local_invocation_id) local: vec3<u32>,
    @builtin(local_invocation_index) lane: u32,
) {
    _ = gather_coverage(gid, local, lane);
}

struct CoverageGroupStats {
    receivers: vec4<u32>, // valid, history-only reuse, near, gathered with shared records
    candidates: vec4<u32>, // all, base level, from shared memory, workgroup flags
    temporal: vec4<u32>, // fresh with valid history, blended, positive-weight candidates, padding
}

@group(0) @binding(30) var<storage, read_write> coverage_stats: array<CoverageGroupStats>;
var<workgroup> stats_totals: array<atomic<u32>, 10>;

@compute @workgroup_size(COVERAGE_GROUP_SIZE, COVERAGE_GROUP_SIZE)
fn inspect_coverage(
    @builtin(global_invocation_id) gid: vec3<u32>,
    @builtin(local_invocation_id) local: vec3<u32>,
    @builtin(local_invocation_index) lane: u32,
    @builtin(workgroup_id) group: vec3<u32>,
    @builtin(num_workgroups) groups: vec3<u32>,
) {
    if lane < 10u { atomicStore(&stats_totals[lane], 0u); }
    // gather_coverage opens with a full workgroup barrier.
    let sample_stats = gather_coverage(gid, local, lane);
    if sample_stats.receiver {
        atomicAdd(&stats_totals[0], 1u);
        if sample_stats.refreshed {
            if sample_stats.near { atomicAdd(&stats_totals[2], 1u); }
            if sample_stats.shared_count != 0u { atomicAdd(&stats_totals[3], 1u); }
            atomicAdd(&stats_totals[4], sample_stats.candidates);
            atomicAdd(&stats_totals[5], sample_stats.base_candidates);
            atomicAdd(&stats_totals[6], sample_stats.shared_count);
            if sample_stats.history_valid { atomicAdd(&stats_totals[7], 1u); }
            if sample_stats.history_blended { atomicAdd(&stats_totals[8], 1u); }
            atomicAdd(&stats_totals[9], sample_stats.contributors);
        } else {
            atomicAdd(&stats_totals[1], 1u);
        }
    }
    workgroupBarrier();
    if lane == 0u {
        let index = group.x + (group.y + screen_params.controls.z * groups.y) * groups.x;
        let valid = atomicLoad(&stats_totals[0]);
        let reused = atomicLoad(&stats_totals[1]);
        let shared_receivers = atomicLoad(&stats_totals[3]);
        let flags = select(0u, 1u, valid > reused) | select(0u, 2u, shared_receivers != 0u);
        coverage_stats[index] = CoverageGroupStats(
            vec4<u32>(valid, reused, atomicLoad(&stats_totals[2]), shared_receivers),
            vec4<u32>(atomicLoad(&stats_totals[4]), atomicLoad(&stats_totals[5]), atomicLoad(&stats_totals[6]), flags),
            vec4<u32>(atomicLoad(&stats_totals[7]), atomicLoad(&stats_totals[8]), atomicLoad(&stats_totals[9]), 0u),
        );
    }
}

@compute @workgroup_size(8, 8)
fn denoise(@builtin(global_invocation_id) gid: vec3<u32>) {
    if any(gid.xy >= frame.screen.zw) { return; }
    let center = filter_guides[half_index(gid.xy)];
    let pixel = vec2<i32>(gid.xy);
    if center.w == 0.0 {
        textureStore(filter_dst, pixel, textureLoad(filter_src, pixel, 0));
        return;
    }
    let center_z = center.w;
    let stride = i32(filter_stride.x);
    var color = vec3<f32>(0);
    var weight_sum = 0.0;
    for (var y = -2; y <= 2; y++) {
        for (var x = -2; x <= 2; x++) {
            let tap = vec2<i32>(gid.xy) + vec2<i32>(x, y) * stride;
            if any(tap < vec2<i32>(0)) || any(tap >= vec2<i32>(frame.screen.zw)) { continue; }
            let guide = filter_guides[half_index(vec2<u32>(tap))];
            if guide.w == 0.0 { continue; }
            let normal_weight = pow(sat(dot(center.xyz, guide.xyz)), DENOISE_NORMAL_POWER);
            let depth_weight = exp(-abs(center_z - guide.w) / (DENOISE_DEPTH_SCALE * center_z + 1e-3));
            let weight = ATROUS_KERNEL[x + 2] * ATROUS_KERNEL[y + 2] * normal_weight * depth_weight;
            color += textureLoad(filter_src, tap, 0).xyz * weight;
            weight_sum += weight;
        }
    }
    if weight_sum > 0.0 {
        textureStore(filter_dst, pixel, vec4<f32>(color / weight_sum, 1.0));
    } else {
        textureStore(filter_dst, pixel, textureLoad(filter_src, pixel, 0));
    }
}

// Existing BSP upsampler. Save linear depth for the next coverage pass while
// reconstructing the full-size irradiance expected by the receiver binding.
fn resolve_pixel(pixel: vec2<u32>, index: u32, receiver: Receiver) -> vec4<f32> {
    if receiver.position_valid.w <= 0.0 {
        history_depth[index] = 0.0;
        return vec4<f32>(0);
    }
    history_depth[index] = linear_depth(receiver);
    let pixel_low = pixel / 2u;
    let one = vec2<u32>(1u);
    let footprint = one + (pixel & one);
    if all(footprint == one) {
        return vec4<f32>(textureLoad(filter_src, vec2<i32>(pixel_low), 0).xyz * PI, 1.0);
    }
    let p = receiver.position_valid.xyz;
    let n = receiver.normal.xyz;
    let tolerance = max(0.5, distance(p, frame.camera_scale.xyz) / (frame.projection.x * frame.projection.y));
    var light = vec3<f32>(0);
    var total_weight = 0.0;
    for (var y = 0u; y < footprint.y; y++) {
        for (var x = 0u; x < footprint.x; x++) {
            let tap = min(pixel_low + vec2<u32>(x, y), frame.screen.zw - one);
            let other = receivers[full_index(tap * 2u)];
            if other.position_valid.w <= 0.0 { continue; }
            let normal_weight = sat((dot(n, other.normal.xyz) - 0.8) * 5.0);
            let plane_weight = sat(1.0 - abs(dot(n, other.position_valid.xyz - p)) / tolerance);
            let weight = normal_weight * plane_weight;
            light += textureLoad(filter_src, vec2<i32>(tap), 0).xyz * weight;
            total_weight += weight;
        }
    }
    if total_weight > WEIGHT_EPSILON {
        return vec4<f32>(light * (PI / total_weight), 1.0);
    } else {
        let g = sample_cache(p, n, false).irradiance_weight;
        return vec4<f32>(g.xyz * PI, select(0.0, 1.0, g.w > 0.0));
    }
}

@compute @workgroup_size(8, 8)
fn resolve_irradiance(@builtin(global_invocation_id) gid: vec3<u32>) {
    if any(gid.xy >= frame.screen.xy) { return; }
    let index = full_index(gid.xy);
    resolved[index] = resolve_pixel(gid.xy, index, receivers[index]);
}

// Equivalent to the shared RC forward pack. Shaded surfels write its images
// directly, so there is no full-resolution irradiance buffer round trip.
@compute @workgroup_size(8, 8)
fn resolve_forward(@builtin(global_invocation_id) gid: vec3<u32>) {
    if any(gid.xy >= frame.screen.xy) { return; }
    let index = full_index(gid.xy);
    let receiver = receivers[index];
    let irradiance = resolve_pixel(gid.xy, index, receiver);
    let relative = receiver.position_valid.xyz - frame.camera_scale.xyz;
    let texel = vec3<i32>(vec2<i32>(gid.xy), 0);
    if irradiance.w <= 0.0 || !all(abs(relative) <= vec3<f32>(65504.0)) {
        textureStore(forward_light, texel, vec4<f32>(0));
        textureStore(forward_receiver, texel, vec4<f32>(0));
        return;
    }
    textureStore(forward_light, texel, vec4<f32>(clamp(irradiance.xyz, vec3<f32>(0), vec3<f32>(65504.0)), 1.0));
    textureStore(forward_receiver, texel, vec4<f32>(relative, 1.0));
}
