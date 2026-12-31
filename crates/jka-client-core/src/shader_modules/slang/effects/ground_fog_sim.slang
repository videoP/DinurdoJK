// Fluid simulation of the ground fog (r_groundFogDensity): port of
// AtSaturn's CC0 Godot "ground fog", fog/fog_trail.gdshader, a shallow-water step in
// one pass. fog_mask.gdshader's camera, which looks up from under the ground at the
// body meshes, is replaced by gf_mask_*: every limb is a capsule, and the lowest
// surface over each texel is kept (Min blending). Lengths are map units.

struct FogSim {
    float4 window; // xy render-space x/z corner, z side, w seconds
    float4 scroll; // window movement (xy) and wind drift (zw) since the last step, uv
    uint4 counts;  // brushes, bursts, z fog height in metres (float bits)
    float4 brushes_from[64]; // xy previous uv, z radius (uv), w strength
    float4 brushes_to[64];   // xy uv, zw velocity through the fog (uv/s)
    float4 bursts[8];        // xy uv, z ring radius (uv), w strength
};

[[vk::binding(0, 0)]] ConstantBuffer<FogSim> gf;

static const float METRE = 1.0 / 0.0254; // map units
static const float NO_BODY = 2000.0;

// --- lowest body surface -------------------------------------------------------

struct Limb {
    float4 a; // xyz render-space x, height over the base, z; w radius
    float4 b; // xyz as a; w 1 = the box between a and b, else a capsule
};
[[vk::binding(1, 0)]] StructuredBuffer<Limb> gf_limbs;

struct MaskOut {
    float4 position : SV_Position;
    [[vk::location(0)]] float2 xz : TEXCOORD0;
    [[vk::location(1)]] nointerpolation uint limb : TEXCOORD1;
};

[shader("vertex")]
MaskOut gf_mask_vs(uint vertex_index : SV_VulkanVertexID, uint instance_index : SV_VulkanInstanceID) {
    float2 corners[6] = {
        float2(0.0, 0.0), float2(1.0, 0.0), float2(0.0, 1.0),
        float2(1.0, 0.0), float2(1.0, 1.0), float2(0.0, 1.0)};
    Limb limb = gf_limbs[instance_index];
    float2 low = min(limb.a.xz, limb.b.xz) - limb.a.w;
    float2 high = max(limb.a.xz, limb.b.xz) + limb.a.w;
    MaskOut o;
    o.xz = lerp(low, high, corners[vertex_index]);
    float2 uv = (o.xz - gf.window.xy) / gf.window.z;
    o.position = float4(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.0, 1.0);
    o.limb = instance_index;
    return o;
}

float sphere_bottom(float3 centre, float radius, float2 xz) {
    float2 d = xz - centre.xz;
    float inside = radius * radius - dot(d, d);
    return inside > 0.0 ? centre.y - sqrt(inside) : NO_BODY;
}

[shader("fragment")]
float4 gf_mask_fs(MaskOut input) : SV_Target0 {
    Limb limb = gf_limbs[input.limb];
    if (limb.b.w > 0.5) { return float4(min(limb.a.y, limb.b.y), 0.0, 0.0, 0.0); }
    float3 axis = limb.b.xyz - limb.a.xyz;
    float t = saturate(dot(input.xz - limb.a.xz, axis.xz) / max(dot(axis.xz, axis.xz), 1e-4));
    float bottom = min(sphere_bottom(limb.a.xyz + axis * t, limb.a.w, input.xz),
        min(sphere_bottom(limb.a.xyz, limb.a.w, input.xz), sphere_bottom(limb.b.xyz, limb.a.w, input.xz)));
    if (bottom >= NO_BODY) { discard; }
    return float4(bottom, 0.0, 0.0, 0.0);
}

// --- shallow water step --------------------------------------------------------

// R = carved fog (0 = rest level, 1 = cleared, < 0 = piled up), GB = velocity in uv/s,
// A = how much of the fog is there: it fades out before a cell gets another floor.
[[vk::binding(2, 0)]] Texture2D<float4> gf_state;
[[vk::binding(3, 0)]] Texture2D<float4> gf_ground;  // r height over the base, g < 0 its floor is about to change; repeats every window
[[vk::binding(4, 0)]] Texture2D<float> gf_bodies;
[[vk::binding(5, 0)]] SamplerState gf_clamp;
[[vk::binding(6, 0)]] SamplerState gf_repeat;

// ground_fog.gd exports and fog_trail.gdshader defaults, metres and seconds.
static const float SIZE_M = 48.0;
static const float LEAVE = 0.3; // LEAVE_TIME in ground_fog.rs
static const float ENTER = 1.0;
static const float REFILL_SPEED = 0.0;
static const float VELOCITY_DAMPING = 0.8;
static const float WAVE_SPEED = 1.5 / SIZE_M;
static const float DIFFUSION = 0.2;
static const float VORTICITY = 1.0 / SIZE_M;
static const float MASK_SOFTNESS = 0.2;
static const float FOOTPRINT_SPREAD = 0.3 / SIZE_M; // upstream .2
static const float CARVE_SPEED = 14.0;
static const float INJECT_RATE = 6.0;
static const float DRAG = 0.6;
static const float PUSH_SPEED = 2.0 / SIZE_M; // upstream 1, for a slower walk
static const float PUSH_REACH = 1.3 / SIZE_M; // upstream 1
// Host: a body on the move also thins the fog this far around it, fully from a walk up.
static const float WAKE_REACH = 1.3 / SIZE_M;
static const float WAKE_RATE = 12.0;
static const float WALK_SPEED = 3.0 / SIZE_M;
static const float BURST_SPEED = 1.2 / SIZE_M; // upstream 3: too wide a hole for jumps this frequent
static const float BURST_WIDTH = 0.4 / SIZE_M;
// Host: wind carries fresh fog into a body sooner than these rates clear it, so they rise
// with the fog's speed: it doubles them at WIND_DOUBLES, and adds WIND_PUSH of itself to
// the shove aside. Still air is as above.
static const float WIND_DOUBLES = 6.0 / SIZE_M;
static const float WIND_PUSH = 0.25;

struct SimOut {
    float4 position : SV_Position;
    [[vk::location(0)]] float2 uv : TEXCOORD0;
};

[shader("vertex")]
SimOut gf_sim_vs(uint vertex_index : SV_VulkanVertexID) {
    SimOut o;
    o.uv = float2(float((vertex_index << 1u) & 2u), float(vertex_index & 2u));
    o.position = float4(o.uv.x * 2.0 - 1.0, 1.0 - o.uv.y * 2.0, 0.0, 1.0);
    return o;
}

// Outside the window the fog is untouched.
float3 prev(float2 uv) {
    if (any(uv < float2(0.0, 0.0)) || any(uv > float2(1.0, 1.0))) { return float3(0.0, 0.0, 0.0); }
    return gf_state.SampleLevel(gf_clamp, uv, 0.0).rgb;
}

// The window only moves by whole cells, and the wind carries nothing of this.
float shown(float2 uv, float dt) {
    float2 before = uv + gf.scroll.xy;
    bool known = all(before > float2(0.0, 0.0)) && all(before < float2(1.0, 1.0));
    float last = known ? gf_state.SampleLevel(gf_clamp, before, 0.0).a : 1.0;
    uint width, height;
    gf_ground.GetDimensions(width, height);
    int2 cell = int2(floor((gf.window.xy / gf.window.z + uv) * float2(float(width), float(height))));
    float open = gf_ground.Load(int3(cell & int2(int(width) - 1, int(height) - 1), 0)).g;
    return saturate(last + (open < 0.0 ? -dt / LEAVE : dt / ENTER));
}

// How deep a body reaches under the fog top, metres.
float dip_at(float2 uv) {
    float bottom = gf_bodies.SampleLevel(gf_clamp, uv, 0.0);
    float ground = gf_ground.SampleLevel(gf_repeat, gf.window.xy / gf.window.z + uv, 0.0).r;
    return (ground - bottom) / METRE + asfloat(gf.counts.z);
}

[shader("fragment")]
float4 gf_sim_fs(SimOut input) : SV_Target0 {
    float2 uv = input.uv;
    float dt = gf.window.w;
    uint width, height;
    gf_state.GetDimensions(width, height);
    float2 px = 1.0 / float2(float(width), float(height));
    // Host: the wind carries the fog, and with it the trails in it.
    float2 base = uv + gf.scroll.xy - gf.scroll.zw;
    float2 vel = prev(base).gb;
    float3 nl = prev(base - float2(px.x, 0.0));
    float3 nr = prev(base + float2(px.x, 0.0));
    float3 nd = prev(base - float2(0.0, px.y));
    float3 nu = prev(base + float2(0.0, px.y));
    float div = (nr.g - nl.g) / (2.0 * px.x) + (nu.b - nd.b) / (2.0 * px.y);
    // Gradient of carved is minus the gradient of height.
    float2 grad_carved = float2(nr.r - nl.r, nu.r - nd.r) / (2.0 * px);
    float curl = (nr.b - nl.b) / (2.0 * px.x) - (nu.g - nd.g) / (2.0 * px.y);
    // Curl at the four neighbours, with a wider stencil.
    float2 r2 = prev(base + float2(2.0 * px.x, 0.0)).gb;
    float2 l2 = prev(base - float2(2.0 * px.x, 0.0)).gb;
    float2 u2 = prev(base + float2(0.0, 2.0 * px.y)).gb;
    float2 d2 = prev(base - float2(0.0, 2.0 * px.y)).gb;
    float2 ru = prev(base + px).gb;
    float2 rd = prev(base + float2(px.x, -px.y)).gb;
    float2 lu = prev(base + float2(-px.x, px.y)).gb;
    float2 ld = prev(base - px).gb;
    float2 inv2 = 1.0 / (2.0 * px);
    float curl_r = (r2.y - vel.y) * inv2.x - (ru.x - rd.x) * inv2.y;
    float curl_l = (vel.y - l2.y) * inv2.x - (lu.x - ld.x) * inv2.y;
    float curl_u = (ru.y - lu.y) * inv2.x - (u2.x - vel.x) * inv2.y;
    float curl_d = (rd.y - ld.y) * inv2.x - (vel.x - d2.x) * inv2.y;
    // Vorticity confinement: spins the flow around the stronger eddies.
    float2 grad_curl = float2(abs(curl_r) - abs(curl_l), abs(curl_u) - abs(curl_d));
    float2 n_curl = grad_curl / max(length(grad_curl), 1e-5);
    float2 confinement = VORTICITY * float2(n_curl.y, -n_curl.x) * curl;

    // Semi-Lagrangian advection plus a little blur.
    float2 src = base - vel * dt;
    float3 here = prev(src);
    float3 around = (prev(src + float2(px.x, 0.0)) + prev(src - float2(px.x, 0.0))
        + prev(src + float2(0.0, px.y)) + prev(src - float2(0.0, px.y))) * 0.25;
    float3 s = lerp(here, around, DIFFUSION);

    // Continuity: spreading flow thins the fog, converging flow piles it up.
    float h = 1.0 - s.r;
    float carved = 1.0 - max(h - h * div * dt, 0.0);
    carved *= exp(-REFILL_SPEED * dt);
    // Pressure: the fog runs from high to low.
    float2 v = (s.gb + (WAVE_SPEED * WAVE_SPEED * grad_carved + confinement) * dt) * exp(-VELOCITY_DAMPING * dt);

    float flow = length(gf.scroll.zw) / max(dt, 1e-4); // uv/s
    float hurry = 1.0 + flow / WIND_DOUBLES;
    float push = PUSH_SPEED + WIND_PUSH * flow;
    float carve_k = 1.0 - exp(-CARVE_SPEED * hurry * dt);
    float inject_k = 1.0 - exp(-INJECT_RATE * hurry * dt);
    float wake_k = 1.0 - exp(-WAKE_RATE * hurry * dt);

    // The deepest dip in a small ring gives the footprint a soft margin.
    float dip = dip_at(uv);
    for (int i = 0; i < 8; i++) {
        float a = float(i) * 0.785398;
        dip = max(dip, dip_at(uv + float2(cos(a), sin(a)) * FOOTPRINT_SPREAD) - MASK_SOFTNESS * 0.5);
    }
    carved = lerp(carved, 1.0, smoothstep(0.0, MASK_SOFTNESS, dip) * carve_k);

    uint brushes = min(gf.counts.x, 64u);
    for (uint i = 0u; i < brushes; i++) {
        float4 f = gf.brushes_from[i];
        float4 to = gf.brushes_to[i];
        float2 ab = to.xy - f.xy;
        float t = saturate(dot(uv - f.xy, ab) / max(dot(ab, ab), 1e-8));
        float2 offset = uv - (f.xy + ab * t);
        // Reaches past the footprint, so the fog around the body moves too.
        float m = (1.0 - smoothstep(f.z, f.z * 2.0 + PUSH_REACH, length(offset))) * f.w;
        // Dragged along with the body and shoved out as fast as it moves.
        float body_speed = length(to.zw);
        m *= smoothstep(0.0, WAVE_SPEED, body_speed);
        float wake = (1.0 - smoothstep(f.z, f.z + WAKE_REACH, length(offset))) * f.w * smoothstep(0.0, WALK_SPEED, body_speed);
        carved = lerp(carved, 1.0, wake * wake_k);
        float2 outward = offset / max(length(offset), 1e-5);
        v = lerp(v, to.zw * DRAG + outward * min(body_speed, push), m * inject_k);
    }

    float burst_k = 1.0 - exp(-12.0 * dt);
    uint bursts = min(gf.counts.y, 8u);
    for (uint i = 0u; i < bursts; i++) {
        float4 b = gf.bursts[i];
        float2 offset = uv - b.xy;
        float d = length(offset);
        float across = (d - b.z) / BURST_WIDTH;
        v = lerp(v, offset / max(d, 1e-5) * BURST_SPEED, exp(-across * across) * b.w * burst_k);
        carved = lerp(carved, 1.0, (1.0 - smoothstep(b.z * 0.4, max(b.z, 1e-5), d)) * b.w * burst_k);
    }

    v *= min(1.0, 0.5 / max(length(v), 1e-5));
    return float4(clamp(carved, -1.0, 1.0), v, shown(uv, dt));
}
