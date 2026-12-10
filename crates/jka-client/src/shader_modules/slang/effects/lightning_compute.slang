// Live on Vulkan. Keep in step with renderer/models/lightning_compute.wgsl, the
// other-backend path, and with arc_point in lightning_gpu.rs (CPU light probes).
// Cosmetic, map-geometry-aware Force Lightning. No gameplay decisions or GPU readback.
// One invocation owns an entire conductor; branches share its traced endpoints.
struct Camera {
    column_major float4x4 view_proj;
    float4 camera_pos_time;
    float4 clip_plane;
    uint4 render_flags;
    float4 camera_forward;
};
struct BvhNode {
    float4 minimum;
    float4 maximum;
    // x=left, y=right, z=first sorted triangle, w=count (0 = interior)
    uint4 node_data;
};
struct Triangle { float4 a; float4 b; float4 c; };
struct Sprite {
    float4 origin;
    float4 left;
    float4 up;
    float4 color;
};
struct Bolt {
    float4 start;
    float4 end;
    // radius, chaos, seed, quantized fx time
    float4 shape;
    float4 rgba;
};
struct Params { uint count; uint first_sprite; uint node_count; uint triangle_count; };

[[vk::binding(0, 0)]] ConstantBuffer<Camera> camera : register(b0, space0);
[[vk::binding(0, 1)]] StructuredBuffer<BvhNode> nodes : register(t0, space1);
[[vk::binding(1, 1)]] StructuredBuffer<Triangle> triangles : register(t1, space1);
[[vk::binding(2, 1)]] StructuredBuffer<Bolt> bolts : register(t2, space1);
[[vk::binding(3, 1)]] RWStructuredBuffer<Sprite> sprites : register(u3, space1);
[[vk::binding(4, 1)]] ConstantBuffer<Params> params : register(b4, space1);

static const uint SEG = 24u;
static const uint BRANCH = 12u;
static const uint BRANCHES = 2u;
static const uint SPARK = 8u;
static const uint STRIDE = SEG * 3u + BRANCH * BRANCHES + SPARK + 1u;
static const float PI = 3.14159265359;

float rnd(float v) { return frac(sin(v * 127.1 + 78.233) * 43758.5453); }
float3 safe_normalize(float3 v, float3 backup) {
    return dot(v, v) > 0.000001 ? v * rsqrt(max(dot(v, v), 0.000001)) : backup;
}
float3 basis(float3 dir) {
    return safe_normalize(cross(dir, abs(dir.y) > 0.90 ? float3(0.0, 0.0, 1.0) : float3(0.0, 1.0, 0.0)), float3(1.0, 0.0, 0.0));
}
struct Hit { float distance; float3 normal; bool valid; };
bool slab(float3 a, float3 inv, float3 lo, float3 hi, float max_distance) {
    let t0 = (lo - a) * inv;
    let t1 = (hi - a) * inv;
    let minimum = min(t0, t1);
    let maximum = max(t0, t1);
    return max(max(minimum.x, minimum.y), max(minimum.z, 0.0)) <=
        min(min(maximum.x, maximum.y), min(maximum.z, max_distance));
}
Hit collide(float3 a, float3 b) {
    let delta = b - a;
    let segment_length = length(delta);
    Hit result;
    result.distance = segment_length;
    result.normal = float3(0.0, 1.0, 0.0);
    result.valid = false;
    if (segment_length < 0.01 || params.node_count == 0u) { return result; }
    let dir = delta / segment_length;
    let inv = float3(1.0) / select(abs(dir) > float3(0.00001), dir, float3(0.00001));
    uint stack[48];
    var top = 1u;
    stack[0] = 0u;
    var visits = 0u;
    // Bounding both stack and visits makes worst-case GPU cost predictable.
    for (;;) {
        if (top == 0u || visits >= 320u) { break; }
        visits += 1u;
        top -= 1u;
        let index = stack[top];
        if (index >= params.node_count) { continue; }
        let n = nodes[index];
        if (!slab(a, inv, n.minimum.xyz, n.maximum.xyz, result.distance)) { continue; }
        if (n.node_data.w != 0u) {
            for (var i = 0u; i < n.node_data.w; i++) {
                let ti = n.node_data.z + i;
                if (ti >= params.triangle_count) { break; }
                let tri = triangles[ti];
                let e1 = tri.b.xyz - tri.a.xyz;
                let e2 = tri.c.xyz - tri.a.xyz;
                let p = cross(dir, e2);
                let det = dot(e1, p);
                if (abs(det) < 0.000001) { continue; }
                let invdet = 1.0 / det;
                let t = a - tri.a.xyz;
                let u = dot(t, p) * invdet;
                if (u < 0.0 || u > 1.0) { continue; }
                let q = cross(t, e1);
                let v = dot(dir, q) * invdet;
                if (v < 0.0 || u + v > 1.0) { continue; }
                let hit_dist = dot(e2, q) * invdet;
                if (hit_dist > 0.035 && hit_dist < result.distance - 0.01) {
                    result.distance = hit_dist;
                    result.normal = safe_normalize(cross(e1, e2), float3(0.0, 1.0, 0.0));
                    if (dot(result.normal, dir) > 0.0) { result.normal *= -1.0; }
                    result.valid = true;
                }
            }
        } else if (top + 2u <= 48u) {
            stack[top] = n.node_data.x;
            stack[top + 1u] = n.node_data.y;
            top += 2u;
        }
    }
    return result;
}
// A lightning channel is a piecewise-angular, fractal displacement field.
// Three broad anchor bends, eight medium bends and an independent node crackle
// share a stable FX tick.
float2 noise2(float value, float key) {
    return float2(rnd(value * 17.71 + key), rnd(value * 23.19 + key + 3.7)) * 2.0 - 1.0;
}
float2 large_anchor(uint anchor_index, float key) {
    if (anchor_index == 0u || anchor_index >= 3u) { return float2(0.0); }
    return noise2(float(anchor_index) * 3.17, key + 2.3);
}
float3 arc(float3 a, float3 b, uint index, float seed, float clock, float power) {
    if (index == 0u) { return a; }
    if (index >= SEG) { return b; }
    let t = float(index) / float(SEG);
    let ray = b - a;
    let length_world = length(ray);
    let direction = safe_normalize(ray, float3(1.0, 0.0, 0.0));
    let right = basis(direction);
    let other = cross(direction, right);
    let key = seed * 31.79 + floor(clock * 34.0) * 113.17;
    let interval = t * 3.0;
    let anchor_index = min(uint(floor(interval)), 2u);
    let broad = lerp(large_anchor(anchor_index, key), large_anchor(anchor_index + 1u, key), frac(interval));
    // Linear intervals are intentional: sharp direction changes at the anchors.
    let medium_interval = float(index) / 3.0;
    let medium_index = floor(medium_interval);
    let medium = lerp(noise2(medium_index, key + 17.9),
                      noise2(medium_index + 1.0, key + 17.9), frac(medium_interval));
    let sharp = noise2(float(index) * 1.41, key + 53.7);
    let envelope = pow(max(sin(PI * t), 0.0), 0.50);
    let amplitude = min(length_world * 0.24 + 2.0, 53.0) * power;
    let displacement = (broad * 0.68 + medium * 0.33 + sharp * 0.22) * amplitude * envelope;
    return lerp(a, b, t) + (right * displacement.x + other * displacement.y);
}
Sprite make_sprite(float4 origin, float4 left, float4 up, float4 color) {
    Sprite s;
    s.origin = origin;
    s.left = left;
    s.up = up;
    s.color = color;
    return s;
}
Sprite hidden() {
    return make_sprite(float4(0.0), float4(0.0), float4(0.0), float4(0.0));
}
Sprite ribbon(float3 a, float3 b, float radius, float3 rgb, float opacity, float layer) {
    let center = 0.5 * (a + b);
    let view = safe_normalize(camera.camera_pos_time.xyz - center, float3(0.0, 0.0, 1.0));
    let axis = safe_normalize(b - a, float3(0.0, 1.0, 0.0));
    // Small overlap hides hard rectangular caps at sharp changes in tangent.
    let overlap = min(radius * 0.28, length(b - a) * 0.11);
    var side = cross(axis, view);
    if (dot(side, side) < 0.00001) { side = basis(axis); }
    side = safe_normalize(side, float3(1.0, 0.0, 0.0));
    return make_sprite(float4(center, -layer), float4(side * radius, 0.0),
                       float4((a - b) * 0.5 - axis * overlap, 0.0), float4(rgb, opacity));
}
Sprite flash(float3 position, float radius, float3 rgb, float opacity) {
    let eye = safe_normalize(camera.camera_pos_time.xyz - position, float3(0.0, 0.0, 1.0));
    let right = basis(eye);
    return make_sprite(float4(position, -5.0), float4(right * radius, 0.0),
        float4(cross(eye, right) * radius, 0.0), float4(rgb, opacity));
}

// Every output slot is overwritten every dispatch, including collapsed arcs.
// Otherwise a prior frame's sprite survives when an arc collides early.
[shader("compute")]
[numthreads(1, 1, 1)]
void main(uint3 id : SV_DispatchThreadID) {
    let bid = id.x;
    if (bid >= params.count) { return; }
    let bolt = bolts[bid];
    let base = params.first_sprite + bid * STRIDE;
    let source = bolt.start.xyz;
    let endpoint = bolt.end.xyz;
    let thick = max(bolt.shape.x, 0.15);
    let tint = float3(0.10, 0.32, 1.0) * max(bolt.rgba.rgb, float3(0.3));
    let inner = float3(0.40, 0.75, 1.0);
    let white_core = float3(0.75, 0.91, 1.0);
    let clock = bolt.shape.w;
    let seed = bolt.shape.z;
    let pulse = 0.78 + 0.22 * rnd(seed * 13.19 + floor(clock * 34.0) * 5.31);
    var previous = source;
    var strike = endpoint;
    var normal = float3(0.0, 1.0, 0.0);
    var incoming = safe_normalize(endpoint - source, float3(0.0, 0.0, 1.0));
    var contact = false;
    var trunk_live = true;
    var contact_step = SEG + 1u;
    float3 history[25];
    history[0] = source;
    for (var i = 0u; i < SEG; i++) {
        var next_point = previous;
        var visible = false;
        if (trunk_live) {
            let goal = arc(source, endpoint, i + 1u, seed, clock, 1.0);
            let edge = goal - previous;
            let hit = collide(previous, goal);
            next_point = goal;
            if (hit.valid) {
                next_point = previous + safe_normalize(edge, incoming) * hit.distance;
                strike = next_point;
                normal = hit.normal;
                contact = true;
                contact_step = i + 1u;
                trunk_live = false;
            }
            incoming = safe_normalize(next_point - previous, incoming);
            visible = distance(previous, next_point) > 0.04;
        }
        history[i + 1u] = next_point;
        if (!visible) {
            sprites[base + i] = hidden();
            sprites[base + SEG + i] = hidden();
            sprites[base + SEG * 2u + i] = hidden();
        } else {
            let position = (float(i) + 0.5) / float(SEG);
            let taper = 0.50 + 0.50 * pow(max(sin(PI * position), 0.0), 0.45);
            let strength = bolt.rgba.a * pulse;
            // Broad faint scattering field, saturated blue plasma, fine hot filament.
            sprites[base + i] = ribbon(previous, next_point, thick * 2.9 * taper, tint, strength * 0.075, 1.0);
            sprites[base + SEG + i] = ribbon(previous, next_point, thick * 0.75 * taper, inner, strength * 0.48, 2.0);
            sprites[base + SEG * 2u + i] = ribbon(previous, next_point, thick * 0.13 * taper, white_core, strength * 0.62, 3.0);
        }
        previous = next_point;
    }
    if (!contact) {
        let ray = safe_normalize(endpoint - source, float3(0.0, 0.0, 1.0));
        let terminal = collide(endpoint - ray * 1.5, endpoint + ray * 2.5);
        if (terminal.valid) {
            contact = true;
            strike = endpoint;
            normal = terminal.normal;
        }
    }
    // Two true forks, each born on a different point of the parent trunk.
    let trunk_direction = safe_normalize(endpoint - source, float3(0.0, 0.0, 1.0));
    let lateral = basis(trunk_direction);
    let vertical = cross(trunk_direction, lateral);
    for (var fork_id = 0u; fork_id < BRANCHES; fork_id++) {
        let attach = fork_id == 1u ? 15u : 7u;
        let fork_begin = history[attach];
        let available = attach < contact_step && (!contact || distance(fork_begin, strike) > 2.0);
        let polarity = rnd(seed + float(fork_id) * 17.7) > 0.5 ? 1.0 : -1.0;
        let diversion = min(length(endpoint - source) * 0.19 + 3.0, 43.0);
        let branch_end = lerp(fork_begin, strike, fork_id == 1u ? 0.57 : 0.38)
             + lateral * polarity * diversion
             + vertical * (rnd(seed * 7.7 + float(fork_id) * 9.1) * 2.0 - 1.0) * diversion * 0.62;
        var fork_previous = fork_begin;
        var branch_live = available;
        // Gate entire fork per FX frame to avoid a static, symmetrical tree.
        if (rnd(floor(clock * 34.0) * 2.71 + seed + float(fork_id) * 14.11) < 0.14) {
            branch_live = false;
        }
        for (var j = 0u; j < BRANCH; j++) {
            let slot = base + SEG * 3u + fork_id * BRANCH + j;
            if (!branch_live) { sprites[slot] = hidden(); continue; }
            let goal = arc(fork_begin, branch_end, (j + 1u) * 2u, seed + float(fork_id) * 31.0 + 19.0, clock, 0.47);
            let hit = collide(fork_previous, goal);
            var next_point = goal;
            if (hit.valid) {
                next_point = fork_previous + safe_normalize(goal - fork_previous, trunk_direction) * hit.distance;
                branch_live = false;
            }
            if (distance(next_point, fork_previous) < 0.05) {
                sprites[slot] = hidden();
            } else {
                let fade = 1.0 - float(j) / float(BRANCH);
                sprites[slot] = ribbon(fork_previous, next_point, thick * 0.24 * fade + 0.04,
                                       tint * 1.45, bolt.rgba.a * pulse * 0.35 * fade, 2.0);
            }
            fork_previous = next_point;
        }
    }
    // Four short, 2-link surface crawls from the actual solid-BSP contact.
    let t1 = safe_normalize(cross(normal, incoming), basis(normal));
    let t2 = safe_normalize(cross(normal, t1), basis(normal));
    for (var arm = 0u; arm < 4u; arm++) {
        let angle = float(arm) * 2.39996 + seed;
        let tangent = t1 * cos(angle) + t2 * sin(angle);
        let sideways = safe_normalize(cross(normal, tangent), t1);
        let length_arm = (3.5 + 7.0 * rnd(seed + float(arm) * 9.1)) * (arm < 2u ? 1.0 : 0.6);
        let start_pos = strike + normal * 0.45;
        let halfway = start_pos + tangent * length_arm * 0.48 + sideways * (rnd(seed + float(arm) * 4.3) - 0.5) * 3.0;
        let final_pos = start_pos + tangent * length_arm + sideways * (rnd(seed + float(arm) * 6.7) - 0.5) * 4.0;
        var crawl_previous = start_pos;
        for (var j = 0u; j < 2u; j++) {
            let slot = base + SEG * 3u + BRANCH * BRANCHES + arm * 2u + j;
            if (!contact) { sprites[slot] = hidden(); continue; }
            let goal = j == 1u ? final_pos : halfway;
            let hit = collide(crawl_previous, goal);
            let edge = goal - crawl_previous;
            let next_point = hit.valid ? crawl_previous + safe_normalize(edge, tangent) * hit.distance : goal;
            sprites[slot] = ribbon(crawl_previous, next_point, thick * 0.13,
                tint * 1.7, bolt.rgba.a * pulse * 0.40 * (1.0 - float(j) * 0.36), 2.0);
            crawl_previous = next_point;
        }
    }
    if (contact) {
        sprites[base + STRIDE - 1u] = flash(strike, thick * 6.0, inner, bolt.rgba.a * pulse * 0.28);
    } else {
        sprites[base + STRIDE - 1u] = hidden();
    }
}
