// Keep the main path in step with arc_point in lightning_gpu.rs (CPU light probes).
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
    // start.w carries the selected style.
    float4 start;
    // end.w is the relative output offset (Storm reserves 24 extra links).
    float4 end;
    // radius, chaos, seed, quantized fx time
    float4 shape;
    float4 rgba;
    // xyz surface normal, w = 0 free, 1 solid, 2 metal, 3 water, 4 player.
    float4 contact;
    float4 tips[3]; // xyz endpoints, w material for individual surface hits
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
// Visual references: glsl-studies vfx_palette 09/06 and thermal 10/08.
// Keep the large bends coherent while the much smaller kinks re-strike.
float3 leader(float3 a, float3 b, uint index, float seed, float clock, uint style) {
    if (index >= SEG) { return b; }
    if (style == 7u) { return lerp(a,b,float(index)/float(SEG)); }
    let dir = safe_normalize(b - a, float3(1,0,0));
    let right = basis(dir);
    let other = cross(dir, right);
    let i = float(index);
    let t = i / float(SEG);
    let phase = clock * 4.0 + seed;
    let bend = right * sin(t * 8.0 + phase) + other * cos(t * 11.0 - phase);
    let tick = floor(clock * 19.0) + seed;
    let crackle = right * sin(i * (i * 1.79 + 2.71) + tick * 3.7)
        + other * cos(i * (i * 2.43 - 3.21) - tick * 2.3);
    var offset = bend * 0.065;
    if (style == 3u) { offset = bend * 0.44 - other * 0.48 + crackle * 0.34; }
    if (style == 4u) { offset = bend * 0.27 + crackle * 0.23; }
    if (style == 5u) { offset = bend * 0.35 + crackle * 0.035; }
    if (style == 8u) { offset = bend * 0.31 + crackle * 0.12; }
    return lerp(a,b,t) + offset * min(length(b-a)*0.105,42.0) * sqrt(sin(PI*t));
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

// One quad carries all three radial bands. Extend in the image plane so
// even an end-on link has a round footprint without moving its depth cap.
Sprite strand(float3 a, float3 b, float width, float3 tint, float gain, float heat) {
    let center = 0.5 * (a+b);
    let eye = safe_normalize(camera.camera_pos_time.xyz-center, float3(0,0,1));
    let halfEdge = (a-b)*0.5;
    let side = cross(halfEdge, eye);
    let radius = max(0.05, width) * 15.0;
    let across = safe_normalize(side, basis(eye));
    let along = cross(eye, across);
    return make_sprite(float4(center, -6.0), float4(across*radius, length(side)/radius),
        float4(halfEdge + along*radius, 0.0), float4(tint*gain, heat));
}

// Keep a common transverse axis at every joint. Otherwise the texture
// tears at the boundary between the camera-facing quads.
Sprite electroLink(float3 a, float3 b, float3 across, float seconds,
                   float3 gain, uint index, uint count) {
    return make_sprite(float4((a+b)*0.5,-7.0), float4(across,seconds),
        float4((a-b)*0.5,float(index)/float(count)), float4(gain,1.0/float(count)));
}

// Every output slot is overwritten every dispatch, including collapsed arcs.
// Otherwise a prior frame's sprite survives when an arc collides early.
[shader("compute")]
[numthreads(1, 1, 1)]
void main(uint3 id : SV_DispatchThreadID) {
    let bid = id.x;
    if (bid >= params.count) { return; }
    let bolt = bolts[bid];
    let base = params.first_sprite + uint(bolt.end.w);
    let source = bolt.start.xyz;
    let endpoint = bolt.end.xyz;
    let style = uint(bolt.start.w);
    let modern = style >= 3u;
    let thick = max(bolt.shape.x, 0.15);
    var tint = float3(0.10, 0.32, 1.0) * max(bolt.rgba.rgb, float3(0.3));
    if (style == 3u) { tint = float3(0.055, 0.36, 1.0); }
    if (style == 4u) { tint = float3(0.37, 0.115, 1.0); }
    if (style == 5u) { tint = float3(1.0, 0.23, 0.026); }
    if (style == 6u) { tint = float3(0.02, 0.65, 1.0); }
    if (style == 7u) { tint = float3(0.83, 0.32, 1.0); }
    if (style == 8u) { tint = float3(0.26, 0.29, 1.0); }
    let inner = modern ? lerp(tint, float3(1.0), 0.24) : float3(0.40, 0.75, 1.0);
    let white_core = float3(0.75, 0.91, 1.0);
    let clock = bolt.shape.w;
    let seed = bolt.shape.z;
    let width = clamp(0.26 + thick * 0.063, 0.28, 0.72);
    let energy = bolt.rgba.a * clamp(max(bolt.rgba.r, max(bolt.rgba.g, bolt.rgba.b)), 0.55, 1.0);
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
            let goal = modern ? leader(source, endpoint, i + 1u, seed, clock, style)
                              : arc(source, endpoint, i + 1u, seed, clock, 1.0);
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
        // Electro needs the actual hit distance before normalizing its UVs.
        if (style >= 7u) { previous = next_point; continue; }
        if (modern) {
            let t = (float(i)+0.5)/float(SEG);
            let surge = exp(5.5*(cos(8.0*t - 12.0*clock)-1.0));
            let taper = style == 4u ? 1.0 - 0.58*t : 1.0;
            let size = (style == 6u ? 1.72 : 1.0) * width * taper * (1.0 + 0.48*surge);
            let heat = style == 5u ? 0.38 + 0.48*surge : 0.87;
            let gain = energy * taper * (0.73 + 0.78*surge);
            sprites[base+i] = visible ? strand(previous, next_point, size, tint, gain, heat) : hidden();
        } else if (!visible) {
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
    // A curved leader can reach a different wall before the CPU's chosen
    // endpoint. Never project a player or water reaction onto that wall.
    var kind = uint(bolt.contact.w);
    if (contact && distance(strike, endpoint) > 1.5) { kind = 1u; }
    if (kind != 0u && !contact) {
        contact = true;
        normal = kind == 4u ? -incoming : safe_normalize(bolt.contact.xyz, -incoming);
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
    let trunk_direction = safe_normalize(endpoint - source, float3(0.0, 0.0, 1.0));
    let lateral = basis(trunk_direction);
    let vertical = cross(trunk_direction, lateral);
    // Reuse the original two extra layers + two forks (72 slots). This
    // leaves the contact sparks at exactly the same offsets for every style.
    let span = length(strike-source);
    let steps = min(contact_step, SEG);
    let surfaceFan = style == 8u && bolt.contact.w >= 1.0 && bolt.contact.w <= 3.0;
    float3 roots[4];
    float3 normals[4];
    uint materials[4];
    if (style >= 7u) {
        let eye = safe_normalize(camera.camera_pos_time.xyz-(source+strike)*0.5, vertical);
        let transverse = cross(trunk_direction,eye);
        let across = safe_normalize(transverse, lateral);
        // Foreshorten the canvas when looking down a cast so its near
        // edge does not turn into a screen-wide sheet of glow.
        // Looking down the cast, retain a small visible core on body-bound
        // strands. Bound the extra width near the hand and on long casts.
        let core = kind == 4u ? min(span*0.32, 60.0) : 0.0;
        let projected = max(span * max(length(transverse), 0.12), core);
        if (style == 7u) {
            // Direct port on one 16:9 canvas. The stock additive stage
            // composites the shader's black background into the world.
            sprites[base] = electroLink(source,strike,across*projected*(9.0/32.0),clock,float3(1.0),0u,1u);
            for (var i = 1u; i < SEG*4u; i++) { sprites[base+i] = hidden(); }
        } else {
            // Each surface strand has its own destination and clipping.
            // The first arm uses the same leader as the CPU light probes.
            let scale = min(span, 370.0);
            for (var arm = 0u; arm < 4u; arm++) {
                let f = float(arm);
                let phase = f*2.39996 + seed;
                let gain = arm == 0u ? float3(0.64,0.93,1.0) : float3(0.32,0.52,0.88);
                let radius = min(scale,projected) * (arm == 0u ? 0.20 : 0.115);
                let tip = bolt.tips[max(arm,1u)-1u];
                let tipDelta = (kind == 4u && arm != 0u) ? tip.xyz - strike : float3(0.0);
                let separate = surfaceFan && arm != 0u;
                var target = separate ? tip.xyz : strike + tipDelta;
                var face = separate ? bolt.contact.xyz : normal;
                var mat = separate ? uint(tip.w) : kind;
                var links = steps;
                if (separate) {
                    links = SEG;
                    var last = source;
                    for (var k = 1u; k <= SEG; k++) {
                        let goal = leader(source, target, k, phase, clock, style);
                        let hit = collide(last, goal);
                        if (hit.valid) {
                            target = last + safe_normalize(goal-last, incoming)*hit.distance;
                            if (distance(target, tip.xyz) > 1.5) { mat = 1u; }
                            face = hit.normal;
                            history[k] = target;
                            links = k;
                            break;
                        }
                        history[k] = goal;
                        last = goal;
                    }
                    // Brush traces stop slightly short of the rendered mesh.
                    // Recover the local plane when a tip lands on a step or
                    // an adjacent wall. Water may only have a liquid sheet.
                    if (mat == 3u) {
                        face = float3(0.0, 1.0, 0.0);
                    } else if (links == SEG) {
                        let ray = safe_normalize(target-source,incoming);
                        let terminal = collide(target-ray*1.5,target+ray*2.5);
                        if (terminal.valid) { face = terminal.normal; }
                    }
                }
                roots[arm] = target;
                normals[arm] = face;
                materials[arm] = mat;
                var p = source;
                for (var j = 0u; j < SEG; j++) {
                    let slot = base+arm*SEG+j;
                    if (j >= links) { sprites[slot] = hidden(); continue; }
                    let t = float(j+1u)/float(links);
                    let angle = phase + 1.7*sin(6.0*t+clock*3.0+f);
                    let envelope = max(sin(PI*t),0.0);
                    let spread = 0.063 + 0.035*sin(13.0*t-clock*5.0+phase);
                    let offset = lateral*cos(angle)+vertical*sin(angle);
                    let q = history[j+1u] + offset * (arm == 0u || separate ? 0.0 : scale*envelope*spread)
                        + tipDelta*smoothstep(0.26, 1.0, t);
                    sprites[slot] = electroLink(p,q,across*radius,clock+3.73*f,gain*energy,j,links);
                    p = q;
                }
            }
        }
    } else if (style == 3u || style == 4u) {
        let corona = style == 4u;
        for (var arm = 0u; arm < 9u; arm++) {
            let f = float(arm);
            let age = frac(clock * (2.1 + 0.11*f) + f*0.618 + seed);
            let angle = f*2.39996 + seed + 0.52*sin(clock*5.0+f);
            let side = lateral*cos(angle) + vertical*sin(angle);
            let anchor = corona ? arm % 2u : uint((f + 0.5)*float(steps)*0.097);
            let root = history[anchor];
            let spread = corona ? 0.14 + 0.15*rnd(f) : 0.055 + 0.095*rnd(f);
            let reach = corona ? 0.16 + 0.32*rnd(f+3.0) : 0.075 + 0.14*rnd(f+3.0);
            let scale = min(span, 360.0);
            let ray = (side*spread + trunk_direction*reach)*scale;
            let front = corona ? smoothstep(0.0,0.4,age) : 1.0;
            let amp = corona ? 1.0-smoothstep(0.52,1.0,age) : 0.65+0.35*cos(clock*13.0+f);
            var p = root;
            var live = anchor < steps;
            for (var j = 0u; j < 8u; j++) {
                let slot = base+SEG+arm*8u+j;
                let u = float(j+1u)/8.0;
                if (!live || u > front + 0.1) { sprites[slot] = hidden(); continue; }
                let kink = noise2(float(j)+f*11.0, floor(clock*14.0)+seed);
                let goal = root + u*ray + (lateral*kink.x + vertical*kink.y)*scale*(corona ? 0.032 : 0.018);
                let hit = collide(p, goal);
                let q = hit.valid ? p+safe_normalize(goal-p, trunk_direction)*hit.distance : goal;
                let fade = (1.0-0.86*u) * amp * smoothstep(u-0.13,u+0.05,front);
                sprites[slot] = strand(p,q,width*(0.73-0.43*u),tint,energy*fade*0.84,0.48);
                live = !hit.valid;
                p = q;
            }
        }
    } else if (style == 5u || style == 6u) {
        // Wind around the actual clipped guide in 3D, pinching back to its
        // endpoints. Counter-rotating sheaths carry the channel's pulse.
        let coil = style == 5u;
        let links = 36u;
        for (var wire = 0u; wire < 2u; wire++) {
            var p = source;
            let f = float(wire);
            for (var j = 0u; j < links; j++) {
                let slot = base+SEG+wire*links+j;
                let t = float(j+1u)/float(links);
                let guide = t*float(steps);
                let node = min(uint(guide), steps-1u);
                let center = lerp(history[node], history[node+1u], guide-float(node));
                let wave = t*8.0-clock*12.0;
                let surge = exp(5.5*(cos(wave)-1.0));
                let angle = coil ? 31.4*t - clock*7.0 + PI*f
                    : (wire == 1u ? -2.1 : 1.6)*wave + 2.4*f + 0.27*sin(2.0*wave+f);
                let radius = coil ? 4.3 : (6.0+3.1*f)*(1.0-0.41*surge);
                let envelope = min(1.0,span/95.0)*smoothstep(0.0,0.2,sin(PI*t));
                let q = center + (lateral*cos(angle)+vertical*sin(angle))*radius*envelope;
                let hot = 0.5+0.5*cos(angle+1.7*f);
                let gain = energy*(0.12+0.28*hot+0.27*surge);
                sprites[slot] = strand(p,q,width*0.56,tint,gain,coil ? 0.12 : 0.42);
                p = q;
            }
        }
    }
    // Original compute style has two independent forks.
    for (var fork_id = 0u; fork_id < (modern ? 0u : BRANCHES); fork_id++) {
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
    if (style == 8u) {
        // 4 x (six links, a point flash, a spark) + one shared impact pool.
        let first = base + 4u*SEG;
        if (!contact) {
            for (var i = 0u; i < 33u; i++) { sprites[first+i] = hidden(); }
            return;
        }
        let body = kind == 4u;
        let tick = floor(clock*21.0);
        for (var arm = 0u; arm < 4u; arm++) {
            let water = materials[arm] == 3u;
            let metal = materials[arm] == 2u;
            let hue = water ? float3(0.045,0.68,1.0) : float3(0.30,0.32,1.0);
            let face = normals[arm];
            let axis = basis(face);
            let second = cross(face,axis);
            let slot = first+arm*8u;
            let f = float(arm);
            let key = seed+f*17.9;
            let a = f*2.39996 + seed + 0.65*sin(clock*11.0+f);
            let radial = axis*cos(a)+second*sin(a);
            let side = cross(face,radial);
            let reach = (water ? 25.0 : (metal ? 13.0 : 6.0))*(0.58+0.42*rnd(key+tick));
            let root = roots[arm] + face*(body ? 0.0 : 0.68);
            let goal = body ? (arm == 3u ? strike : bolt.tips[min(arm,2u)].xyz) : root+reach*radial;
            var p = root;
            var live = distance(goal,root) > 0.6;
            for (var j = 0u; j < 6u; j++) {
                if (!live) { sprites[slot+j] = hidden(); continue; }
                let u = float(j+1u)/6.0;
                let jitter = noise2(float(j)+key,tick);
                let lift = body ? 3.0 + jitter.x*1.8 : 0.0;
                let bend = jitter.y*(body ? 2.6 : reach*0.15);
                let dest = lerp(root,goal,u) + sin(PI*u)*(face*lift+side*bend);
                let hit = collide(p,dest);
                let q = hit.valid ? p + safe_normalize(dest-p,radial)*hit.distance : dest;
                let fade = body ? 0.76 : 1.0-0.85*u;
                sprites[slot+j] = strand(p,q,(water ? 0.40 : 0.30)*fade,hue,energy*fade,0.70);
                p = q;
                live = !hit.valid;
            }
            // A camera-facing impact disc cuts through the floor, leaving
            // a sharp half-moon. Lay each pool on its own contact plane.
            let pool = water ? 16.0 : 10.0;
            sprites[slot+6u] = body ? flash(root,7.5,hue*energy*0.48,energy)
                : make_sprite(float4(root,-5.0),float4(axis*pool,0.0),
                    float4(second*pool,0.0),float4(hue*energy*0.62,energy));
            let age = frac(clock*4.0+f*0.25);
            let velocity = radial*(12.0+14.0*rnd(key)) + face*(9.0+14.0*rnd(key+1.0));
            let spark = root + velocity*age - float3(0,12,0)*age*age;
            sprites[slot+7u] = metal
                ? strand(spark,spark+velocity*0.14,0.27,float3(1.0,0.42,0.08),energy*(1.0-age),0.55)
                : hidden();
        }
        sprites[first+32u] = body ? flash(strike+normal*0.65,17.0,
            float3(0.30,0.32,1.0)*energy*(0.64+0.24*rnd(tick+seed)),energy) : hidden();
        return;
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
            sprites[slot] = modern
                ? strand(crawl_previous, next_point, width*0.53, tint, energy*(0.49-0.21*float(j)), 0.65)
                : ribbon(crawl_previous, next_point, thick * 0.13,
                    tint * 1.7, bolt.rgba.a * pulse * 0.40 * (1.0 - float(j) * 0.36), 2.0);
            crawl_previous = next_point;
        }
    }
    if (style == 7u && !contact) {
        sprites[base + STRIDE - 1u] = hidden();
    } else if (modern) {
        sprites[base + STRIDE - 1u] = flash(contact ? strike + normal*0.35 : source,
            style == 4u ? 23.0 : 15.0, inner * energy * 0.65, energy);
    } else if (contact) {
        sprites[base + STRIDE - 1u] = flash(strike, thick * 6.0, inner, bolt.rgba.a * pulse * 0.28);
    } else {
        sprites[base + STRIDE - 1u] = hidden();
    }
}
