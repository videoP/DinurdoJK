// Precomputed light transport for the live world lane (r_rcTransport): the
// passes that trace rays. Appended to rc_trace_bake_cached_generated.slang
// (live_transport.rs), whose hit, material, lamp and patch helpers they use.
//
// Technique: Enlighten style precomputed radiosity. Geometry is reduced to
// surface patches; every receiver stores form factors to the patches it sees,
// traced once per map (Rasmus Barr, "Real-Time Global Illumination", parts 1-3).
// A lighting change then only relights patches and sums the stored factors.
struct TlParams {
    uint4 range;    // first item, item count, links per item, rays per item
    uint4 info;     // x 0 patches / 1 receivers, y patch count, z 1 sun / 2 lamps
    float4 settings; // x normal bias, y trace distance
    float4 sun;
};
struct TlReceiver { float4 position_layer; float4 normal_xy; };
[[vk::binding(19, 1)]] ConstantBuffer<TlParams> tl : register(b19, space1);
[[vk::binding(20, 1)]] StructuredBuffer<TlReceiver> tl_receivers : register(t20, space1);
// Per item: patch or sky bin << 14 | form factor (14 bit); 0 ends the list.
[[vk::binding(21, 1)]] RWStructuredBuffer<uint> tl_link_words : register(u21, space1);
// Per patch: [0].x sun visibility * cosine / pi, [1] lamp irradiance / pi, [2] albedo
// and in w a bit for each of the first 16 patch points that is not buried.
[[vk::binding(22, 1)]] RWStructuredBuffer<float4> tl_light : register(u22, space1);
// Two halves of patch radiosity / pi followed by 32 sky bins.
[[vk::binding(23, 1)]] RWStructuredBuffer<uint2> tl_radiosity : register(u23, space1);

// At least the most rays an item traces, so the table never fills.
static const uint TL_SLOTS = 512u;

[shader("compute")]
[numthreads(32, 1, 1)]
void tl_links(uint3 id : SV_DispatchThreadID) {
    if (id.x >= tl.range.y) return;
    uint index = tl.range.x + id.x;
    uint capacity = tl.range.z;
    uint rays = tl.range.w;
    uint base = index * capacity;
    for (uint clear = 0u; clear < capacity; clear++) tl_link_words[base + clear] = 0u;
    bool is_patch = tl.info.x == 0u;
    float3 n;
    float3 position = float3(0.0);
    if (is_patch) { n = transport_normal(index); }
    else { TlReceiver item = tl_receivers[index]; n = item.normal_xy.xyz; position = item.position_layer.xyz; }
    if (dot(n, n) < 0.25) return;
    float3 axis = abs(n.z) > 0.9 ? float3(1.0, 0.0, 0.0) : float3(0.0, 0.0, 1.0);
    float3 tangent = normalize(cross(axis, n));
    float3 bitangent = cross(n, tangent);
    trace_cull_mask = 0x01u;
    float rotation = float(bake_hash(index ^ (is_patch ? 0u : 0x5bd1e995u))) * (1.0 / 4294967296.0);
    // Open addressing table: (item + 1) << 10 | hits. Items stay below 2^18.
    uint table[TL_SLOTS] = {};
    uint usable = 0u;
    uint linked = 0u;
    for (uint r = 0u; r < rays; r++) {
        float u = (float(r) + 0.5) / float(rays);
        float phi = 2.0 * PI * frac(rotation + float(r) * 0.61803398875);
        float3 dir = sqrt(u) * (cos(phi) * tangent + sin(phi) * bitangent) + sqrt(1.0 - u) * n;
        float3 origin = is_patch ? transport_point(index, r).position : position;
        RayIntersection hit = closest(origin + n * tl.settings.x, dir, 0.0, tl.settings.y);
        // Rays that start inside or behind other geometry see its back faces.
        if (hit.kind != 0u && bake_hit_backface(hit, dir)) continue;
        usable += 1u;
        uint item = hit.kind == 0u ? tl.info.y + transport_sky_bin(dir) : transport_hit_node(hit);
        if (item == NONE) continue;
        uint slot = bake_hash(item) & (TL_SLOTS - 1u);
        for (uint probe = 0u; probe < TL_SLOTS; probe++) {
            uint word = table[slot];
            if (word == 0u || (word >> 10u) == item + 1u) {
                table[slot] = word == 0u ? ((item + 1u) << 10u) | 1u : word + 1u;
                linked += 1u;
                break;
            }
            slot = (slot + 1u) & (TL_SLOTS - 1u);
        }
    }
    if (is_patch) {
        uint open = 0u;
        for (uint j = 0u; j < 16u; j++) {
            if (!transport_buried(transport_point(index, j).position, n, tl.settings.x, tl.settings.y)) open |= 1u << j;
        }
        tl_light[2u * tl.info.y + index].w = float(open);
    }
    // Buried: no light of its own, atlas luxels fill from their neighbours.
    if (usable * 4u < rays || linked == 0u) return;
    // Threshold sampling: factors of at least `unit_hits` hits are stored exactly.
    // A smaller one is kept with probability hits / unit_hits and then stored as
    // `unit_hits`, so the many small, distant patches keep their share of the light.
    // The walk goes in patch order: neighbouring patches are consecutive, so
    // every surface is represented evenly and nearby receivers agree.
    uint found = 0u;
    for (uint i = 0u; i < TL_SLOTS; i++) { if (table[i] != 0u) { table[found] = table[i]; found += 1u; } }
    for (uint gap = found / 2u; gap > 0u; gap /= 2u) {
        for (uint i = gap; i < found; i++) {
            uint word = table[i];
            uint j = i;
            while (j >= gap && table[j - gap] > word) { table[j] = table[j - gap]; j -= gap; }
            table[j] = word;
        }
    }
    uint histogram[64] = {};
    for (uint i = 0u; i < found; i++) histogram[min(table[i] & 1023u, 63u)] += 1u;
    uint large = 0u;
    for (uint i = 1u; i < 64u; i++) large += histogram[i];
    uint small_hits = 0u;
    uint unit_hits = 1u;
    while (unit_hits < 63u && large + (small_hits + unit_hits - 1u) / unit_hits > capacity) {
        large -= histogram[unit_hits];
        small_hits += histogram[unit_hits] * unit_hits;
        unit_hits += 1u;
    }
    float scale = 16383.0 / float(usable);
    uint running = bake_hash(index * 0x9e3779b9u + 1u) % unit_hits;
    uint count = 0u;
    for (uint i = 0u; i < found && count < capacity; i++) {
        uint hits = table[i] & 1023u;
        if (hits < unit_hits) {
            running += hits;
            if (running < unit_hits) continue;
            running -= unit_hits;
            hits = unit_hits;
        }
        uint weight = clamp(uint(float(hits) * scale + 0.5), 1u, 16383u);
        tl_link_words[base + count] = (((table[i] >> 10u) - 1u) << 14u) | weight;
        count += 1u;
    }
}

// Mean diffuse colour of each patch.
[shader("compute")]
[numthreads(64, 1, 1)]
void tl_albedo(uint3 id : SV_DispatchThreadID) {
    if (id.x >= tl.range.y) return;
    uint node = tl.range.x + id.x;
    uint t = scene[2u] + transport_meta[1u + transport_meta[0].x + node * 2u].w * 4u;
    uint material = scene[t + 3u];
    float3 sum = float3(0.0);
    if (material != NONE && material < scene[6u]) {
        uint a = scene[t] * 15u; uint b = scene[t + 1u] * 15u; uint c = scene[t + 2u] * 15u;
        uint m = scene[3u] + material * 8u;
        float3 tint = float3(asfloat(scene[m + 2u]), asfloat(scene[m + 3u]), asfloat(scene[m + 4u]));
        for (uint j = 0u; j < 32u; j++) {
            float2 bary = transport_point(node, j).bary;
            if (bary.x < 0.0) bary = float2(1.0 / 3.0);
            float2 uv = v2(a + 3u) * (1.0 - bary.x - bary.y) + v2(b + 3u) * bary.x + v2(c + 3u) * bary.y;
            float3 albedo = float3(1.0);
            if (scene[m] != NONE) albedo = sample_material(scene[m], uv);
            sum += clamp(albedo * tint, float3(0.0), float3(1.0));
        }
    }
    tl_light[2u * tl.info.y + node].xyz = sum * (1.0 / 32.0);
}

// Direct light of each patch. The sun is stored as visibility, so a colour
// change needs no rays; lamps are separate, so a moving sun does not retrace them.
[shader("compute")]
[numthreads(64, 1, 1)]
void tl_inject(uint3 id : SV_DispatchThreadID) {
    if (id.x >= tl.range.y) return;
    uint node = tl.range.x + id.x;
    uint taps = tl.range.w;
    bool lamps = tl.info.z == 2u;
    uint slot = (lamps ? tl.info.y : 0u) + node;
    float3 sum = float3(0.0);
    uint points = 0u;
    float3 n = transport_normal(node);
    if (tl_link_words[node * tl.range.z] != 0u) {
        trace_cull_mask = 0x01u;
        // Light over the visible points only (transport_buried).
        uint open = uint(tl_light[2u * tl.info.y + node].w) & ((1u << taps) - 1u);
        if (open == 0u) open = (1u << taps) - 1u;
        for (uint j = 0u; j < taps; j++) {
            if ((open & (1u << j)) == 0u) continue;
            points += 1u;
            float3 p = transport_point(node, j).position;
            if (lamps) {
                map_lamp_seed = bake_hash(node * 0x9e3779b9u + j);
                sum += map_lamp_irradiance(p, n);
            } else {
                sum += sun_or_moon(p, n, tl.sun, float3(1.0));
            }
        }
    }
    tl_light[slot] = float4(sum / (float(max(points, 1u)) * PI), 0.0);
}

// Mean radiance of each sky bin (transport_sky_bin: equal steps of y, equal area).
[shader("compute")]
[numthreads(32, 1, 1)]
void tl_sky(uint3 id : SV_DispatchThreadID) {
    if (id.x >= 32u) return;
    float3 sum = float3(0.0);
    if ((camera.counts.w & SKY) != 0u) {
        for (uint j = 0u; j < 64u; j++) {
            float2 cell = (float2(float(j % 8u), float(j / 8u)) + 0.5) * (1.0 / 8.0);
            float phi = (float(id.x % 8u) + cell.x) * (2.0 * PI / 8.0) - PI;
            float y = (float(id.x / 8u) + cell.y) * 0.5 - 1.0;
            float s = sqrt(max(0.0, 1.0 - y * y));
            sum += sky_radiance(float3(s * cos(phi), y, s * sin(phi)));
        }
    }
    float3 value = clamp(sum * (1.0 / 64.0), float3(0.0), float3(65504.0));
    uint2 word = uint2(f32tof16(value.r) | (f32tof16(value.g) << 16u), f32tof16(value.b));
    uint stride = tl.info.y + 32u;
    tl_radiosity[tl.info.y + id.x] = word;
    tl_radiosity[stride + tl.info.y + id.x] = word;
}
