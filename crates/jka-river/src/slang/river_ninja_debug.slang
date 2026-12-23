// Read-only probe of the contact and Ninja resources used by this tick.
// Buffer layouts mirror GpuTrack and jka_ninja::RiverWakeDebug/HashParams.

struct Track {
    float4 origin;
    float4 previous;
    float4 mins;
    float4 maxs;
    float4 velocity;
    float4 previous_velocity;
    uint4 ids;
};

struct ContactControls {
    float4 extent;
    uint4 count;
};

struct HashParams {
    uint4 dims;
    uint4 counts;
    float4 factors;
};

struct Stroke {
    float4 position;
    float4 previous;
    float4 velocity;
    float radius;
    uint admitted;
    uint2 padding;
};

[[vk::binding(0, 0)]] ConstantBuffer<ContactControls> native : register(b0, space0);

[[vk::binding(1, 0)]] Texture2DArray<float4> state : register(t1, space0);

[[vk::binding(2, 0)]] StructuredBuffer<Track> tracks : register(t2, space0);

uint djk_length_tracks() { uint n, stride; tracks.GetDimensions(n,stride); return n; }

[[vk::binding(3, 0)]] StructuredBuffer<uint> flags : register(t3, space0);

uint djk_length_flags() { uint n, stride; flags.GetDimensions(n,stride); return n; }

[[vk::binding(4, 0)]] ConstantBuffer<uint4> selection : register(b4, space0);

[[vk::binding(5, 0)]] RWStructuredBuffer<float4> result : register(u5, space0);

uint djk_length_result() { uint n, stride; result.GetDimensions(n,stride); return n; }

[[vk::binding(6, 0)]] ConstantBuffer<HashParams> hash : register(b6, space0);

[[vk::binding(7, 0)]] StructuredBuffer<Stroke> strokes : register(t7, space0);

uint djk_length_strokes() { uint n, stride; strokes.GetDimensions(n,stride); return n; }

[[vk::binding(8, 0)]] StructuredBuffer<uint> global_list : register(t8, space0);

uint djk_length_global_list() { uint n, stride; global_list.GetDimensions(n,stride); return n; }

[[vk::binding(9, 0)]] StructuredBuffer<uint> neighbors : register(t9, space0);

uint djk_length_neighbors() { uint n, stride; neighbors.GetDimensions(n,stride); return n; }

[[vk::binding(10, 0)]] Texture2D<float4> painter_before : register(t10, space0);

[[vk::binding(11, 0)]] Texture2D<float4> painter_after : register(t11, space0);

[[vk::binding(12, 0)]] Texture2D<float4> velocity_density : register(t12, space0);

[[vk::binding(13, 0)]] Texture2D<float4> pressure : register(t13, space0);

[shader("compute")]
[numthreads(1, 1, 1)]
void probe_contacts() {
    var contacts = 0u;
    for (var i = 0u; i < native.count.x; i++) {
        contacts += uint(flags[i] != 0u);
    }
    var index = selection.x;
    var subject_contacts = 0u;
    for (var i = selection.x; i < selection.x + selection.y; i++) {
        if (flags[i] != 0u) {
            if (subject_contacts == 0u) { index = i; }
            subject_contacts++;
        }
    }
    let track = tracks[index];
    let dims = textureDimensions(state, 0);
    let cell = native.extent.xy / float2(dims);
    let at = int2(floor((track.origin.xy + 0.5 * native.extent.xy) / cell));
    var reason = 0u;
    var depth = 0.0;
    var height = 0.0;
    if (all(at >= int2(0)) && all(at < int2(dims))) {
        depth = textureLoad(state, at, 1, 0).x;
        height = textureLoad(state, at, 0, 0).x;
        reason = 1u;
        if (depth > 1e-5) {
            reason = 4u;
            if (height < track.mins.z) { reason = 2u; }
            if (height > track.maxs.z) { reason = 3u; }
        }
    }
    result[0] = float4(float(contacts), float(subject_contacts), float(index), float(reason));
    result[1] = float4(float2(at), depth, height);
}

uint base_at(uint2 at) {
    return (at.y * hash.dims.x + at.x) * (1u + hash.dims.w);
}

int2 center(float2 uv, uint2 dims) {
    return int2(clamp(floor(uv * float2(dims)), float2(0.0), float2(dims - 1u)));
}

bool finite3(float3 value) {
    return all((asuint(value) & uint3(0x7f800000u)) != uint3(0x7f800000u));
}

// Count the selected cell's candidates before its capacity limit. The
// stored counts/IDs below are read from HashGrid2, independently of this.
uint selected_cell_overflow(uint2 at, uint stored) {
    let u = (float2(at) + 0.5) / float2(hash.dims.xy);
    let factor = float(max(hash.dims.x, hash.dims.y)) / hash.factors.x;
    var candidates = 0u;
    for (var i = 0u; i < stored; i++) {
        let s = strokes[global_list[i + 1u]];
        let ua = u - s.position.xy;
        let ba = s.previous.xy - s.position.xy;
        let denom = dot(ba, ba);
        var h = djk_select(0.0, 1.0, dot(ua, ba) > 0.0);
        if (denom != 0.0) { h = clamp(dot(ua, ba) / denom, 0.0, 1.0); }
        let d = length(ua - ba * h);
        let q = round((d - s.radius) * factor) / factor;
        candidates += uint(q < 2.0 * s.radius);
    }
    return candidates - min(candidates, hash.dims.w);
}

[shader("compute")]
[numthreads(1, 1, 1)]
void probe_solver() {
    let index = uint(result[0].z);
    let s = strokes[index];
    var admitted = 0u;
    var passed = 0u;
    for (var i = 0u; i < hash.counts.x; i++) {
        let valid = strokes[i].admitted != 0u;
        admitted += uint(valid);
        passed += uint(valid && (hash.counts.y == 0u || flags[i] != 0u));
    }
    let stored = min(global_list[0], hash.dims.z);
    result[2] = float4(float(hash.counts.x), float(admitted), float(passed), float(stored));
    result[10].w = float(global_list[0] - stored);
    var occupied = 0u;
    var full = 0u;
    for (var i = 0u; i < hash.dims.x * hash.dims.y; i++) {
        let count = neighbors[i * (1u + hash.dims.w)];
        occupied += uint(count != 0u);
        full += uint(count == hash.dims.w);
    }
    result[3] = float4(float2(hash.dims.xy), float(occupied), float(full));
    result[5] = s.position;
    result[6] = float4(s.velocity.xyz, s.previous.z);
    result[4].z = s.radius;
    let uv = s.position.xy;
    if (any(uv <= float2(0.0)) || any(uv >= float2(1.0))) { return; }
    let at = uint2(center(uv, hash.dims.xy));
    let base = base_at(at);
    let count = neighbors[base];
    var listed = false;
    for (var i = 0u; i < count; i++) {
        listed = listed || neighbors[base + 1u + i] == index;
    }
    result[4] = float4(float(count), float(uint(listed)), s.radius, float(selected_cell_overflow(at, stored)));


    let dims = textureDimensions(painter_after, 0);
    let mid = center(uv, dims);
    var before = float4(0.0);
    var after = float4(0.0);
    var delta = float4(0.0);
    var sum = float3(0.0);
    for (var y = -2; y <= 2; y++) {
        for (var x = -2; x <= 2; x++) {
            let p = mid + int2(x, y);
            if (any(p < int2(0)) || any(p >= int2(dims))) { continue; }
            let a = textureLoad(painter_before, p, 0).xyz;
            let b = textureLoad(painter_after, p, 0).xyz;
            if (!finite3(a) || !finite3(b)) { delta.w += 1.0; continue; }
            before = float4(max(before.xyz, abs(a)), before.w + float(uint(a.z > 0.0)));
            after = float4(max(after.xyz, abs(b)), after.w + float(uint(b.z > 0.0)));
            delta = float4(max(delta.xyz, abs(b - a)), delta.w);
            sum += abs(b);
        }
    }
    result[7] = before;
    result[8] = after;
    result[9] = delta;
    result[10] = float4(sum, result[10].w);
    result[11] = textureLoad(velocity_density, center(uv, textureDimensions(velocity_density, 0)), 0);
    result[12] = textureLoad(pressure, center(uv, textureDimensions(pressure, 0)), 0);
}
