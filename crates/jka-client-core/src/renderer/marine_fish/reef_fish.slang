// The authored reef fish (import_reef_fish.py): baked swim loops, skinned in the vertex stage and lit
// with the pack's colour, normal and roughness. Positions are map units.
// DJK_ROW_MAJOR
#include "full_compat.slang"
#include "tidewater_reef_receiver.slang"

struct Frame {
    float4x4 vp;
    float4 eye; // w = time modulo 60 seconds
    float4 sun; // w = 1 for an 8-bit scene target
    float4 light;
};

struct Bone { uint2 x; uint2 y; uint2 z; }; // 3x4 half floats, by row

struct Input {
    [[vk::location(0)]] float3 p : TEXCOORD0;
    [[vk::location(1)]] float4 n : TEXCOORD1;
    [[vk::location(2)]] float2 uv : TEXCOORD2;
    [[vk::location(3)]] uint4 joints : TEXCOORD3;
    [[vk::location(4)]] float4 weights : TEXCOORD4;
    [[vk::location(5)]] float4 pos : TEXCOORD5;  // position, body length in metres
    [[vk::location(6)]] float4 q : TEXCOORD6;
    [[vk::location(7)]] float4 swim : TEXCOORD7; // loop time 0..1, first matrix, turning bend, texture layer
    [[vk::location(8)]] float4 fade : TEXCOORD8; // LOD fade, fading out, joints, frames
    [[vk::location(9)]] float4 motion : TEXCOORD9; // secondary phase, first, frames, weight
};

struct Vary {
    float4 clip : SV_Position;
    [[vk::location(0)]] float3 world : TEXCOORD0;
    [[vk::location(1)]] float3 normal : TEXCOORD1;
    [[vk::location(2)]] float3 uv : TEXCOORD2;
    [[vk::location(3)]] nointerpolation float2 fade : TEXCOORD3;
};

[[vk::binding(0, 0)]] ConstantBuffer<Frame> frame : register(b0, space0);
[[vk::binding(1, 0)]] StructuredBuffer<Bone> bones : register(t1, space0);
[[vk::binding(2, 0)]] Texture2DArray<float4> albedoMap : register(t2, space0);
[[vk::binding(3, 0)]] Texture2DArray<float4> normalMap : register(t3, space0);
[[vk::binding(4, 0)]] SamplerState mapSampler : register(s4, space0);

[[vk::binding(5, 0)]] Texture2DArray<float4> glowMap : register(t5, space0);

static const float ROUGHNESS = 0.6;
float fifth(float x) { return x * x * x * x * x; }

float3 rotate(float4 q, float3 v) { return v + 2.0 * cross(q.xyz, cross(q.xyz, v) + q.w * v); }

float4 halves(uint2 v) {
    return float4(f16tof32(v.x & 65535u), f16tof32(v.x >> 16), f16tof32(v.y & 65535u), f16tof32(v.y >> 16));
}

bool fadedOut(Vary i) {
    let p = uint2(i.clip.xy);
    let x0 = p.x & 1u; let x1 = (p.x >> 1u) & 1u;
    let y0 = p.y & 1u; let y1 = (p.y >> 1u) & 1u;
    let v = ((x0 ^ y0) << 3u) | (y0 << 2u) | ((x1 ^ y1) << 1u) | y1;
    let n = (float(v) + 0.5) / 16.0;
    if (i.fade.y > 0.5) { return n < i.fade.x; }
    return n >= i.fade.x;
}

// The baked swim: position in body lengths before the instance's turn, scale and place, and the normal.
struct Pose { float3 p; float3 n; };
Pose swim(Input v) {
    let frames = uint(v.fade.w);
    let at = frac(v.swim.x) * v.fade.w;
    let first = min(uint(at), frames - 1u);
    let blend = at - float(first);
    let joints = uint(v.fade.z);
    let a = uint(v.swim.y) + first * joints;
    let b = uint(v.swim.y) + ((first + 1u) % frames) * joints;
    let altFrames = uint(v.motion.z);
    let altTime = frac(v.motion.x) * v.motion.z;
    let alt = min(uint(altTime), altFrames - 1u);
    let c = uint(v.motion.y) + alt * joints;
    let d = uint(v.motion.y) + ((alt + 1u) % altFrames) * joints;
    float4 x = 0.0, y = 0.0, z = 0.0;
    for (int k = 0; k < 4; k++) {
        let w = v.weights[k];
        if (w <= 0.0) { continue; }
        let p = bones[a + v.joints[k]];
        let n = bones[b + v.joints[k]];
        let weight = w * (1.0 - v.motion.w);
        x += lerp(halves(p.x), halves(n.x), blend) * weight;
        y += lerp(halves(p.y), halves(n.y), blend) * weight;
        z += lerp(halves(p.z), halves(n.z), blend) * weight;
        if (v.motion.w > 0.0) {
            let u = bones[c + v.joints[k]];
            let t = bones[d + v.joints[k]];
            let q = w * v.motion.w;
            x += lerp(halves(u.x), halves(t.x), frac(altTime)) * q;
            y += lerp(halves(u.y), halves(t.y), frac(altTime)) * q;
            z += lerp(halves(u.z), halves(t.z), frac(altTime)) * q;
        }
    }
    let local = float4(v.p, 1.0);
    var p = float3(dot(x, local), dot(y, local), dot(z, local));
    // Bend the body into a turn on top of the authored swim (head at +0.5 z, tail at -0.5).
    let u = clamp(0.5 - p.z, 0.0, 1.0);
    p.x += v.swim.z * u * u;
    Pose o;
    o.p = p;
    o.n = normalize(float3(dot(x.xyz, v.n.xyz), dot(y.xyz, v.n.xyz), dot(z.xyz, v.n.xyz)));
    return o;
}

[shader("vertex")]
Vary vs(Input v) {
    let pose = swim(v);
    Vary o = (Vary)0;
    o.world = v.pos.xyz + rotate(v.q, pose.p * v.pos.w * 40.0);
    o.clip = mul(float4(o.world, 1.0), frame.vp);
    o.normal = rotate(v.q, pose.n);
    o.uv = float3(v.uv, v.swim.w);
    o.fade = v.fade.xy;
    return o;
}

// The shadow map (tw_fish_shadow.slang). Here `frame` holds eye = window centre (x, z), its height, 1 / width in
// metres; sun = slope (x, z), water plane in map units.
struct ShadowVary {
    float4 clip : SV_Position;
    [[vk::location(0)]] float3 uv : TEXCOORD0;
    [[vk::location(1)]] float3 at : TEXCOORD1; // stored height, coverage, stored height of the bed (life_shadows.slang)
};

[shader("vertex")]
ShadowVary vs_shadow(Input v) {
    let world = v.pos.xyz + rotate(v.q, swim(v).p * v.pos.w * 40.0);
    let P = float3(world.x, world.y - frame.sun.z, world.z) / 40.0;
    let rise = P.y - frame.eye.z;
    let at = (P.xz - frame.sun.xy * rise - frame.eye.xy) * frame.eye.w;
    ShadowVary o = (ShadowVary)0;
    o.clip = float4(at.x * 2.0, at.y * -2.0, 0.5, 1.0);
    o.uv = float3(v.uv, v.swim.w);
    let height = clamp(rise + 32.0, 0.0, 64.0);
    o.at = float3(height, v.fade.x, max(height - v.fade.y, 0.0)); // fade.y: metres down to the bed
    return o;
}

[shader("fragment")]
float4 fs_shadow(ShadowVary i) : SV_Target0 {
    // glow.a is the opacity of jelly bells
    let coverage = i.at.y * glowMap.Sample(mapSampler, i.uv).a;
    if (albedoMap.Sample(mapSampler, i.uv).a < 0.5) { discard; }
    return float4(coverage, coverage * i.at.x, coverage * i.at.z, 0.0);
}

[shader("fragment")]
float4 fs_wire(Vary i) : SV_Target0 {
    if (fadedOut(i)) { discard; }
    return float4(0.3, 1.0, 0.45, 1.0);
}

[shader("fragment")]
float4 fs(Vary i) : SV_Target0 {
    reefPrepare(i.world);
    let glow = glowMap.Sample(mapSampler, i.uv);
    let albedo = albedoMap.Sample(mapSampler, i.uv);
    let bump = normalMap.Sample(mapSampler, i.uv).xy * 2.0 - 1.0;
    let px = ddx(i.world); let py = ddy(i.world);
    let tx = ddx(i.uv.xy); let ty = ddy(i.uv.xy);
    // Screen-door coverage lets the background show through jelly bells in
    // the opaque school pass without sorting overlapping instances.
    if (glow.a < 0.999 && frac(dot(floor(i.clip.xy),float2(0.75487766,0.56984029))) > glow.a) { discard; }
    if (albedo.a < 0.5 || fadedOut(i)) { discard; }
    let V = normalize(frame.eye.xyz - i.world);
    var N = normalize(i.normal);
    N = djk_select(-N, N, dot(N, V) >= 0.0);
    // Tangent frame from the screen derivatives; the maps are glTF's (+Y towards decreasing v).
    let cy = cross(py, N); let cx = cross(N, px);
    let side = djk_select(-1.0, 1.0, dot(px, cy) >= 0.0);
    let T = (cy * tx.x + cx * ty.x) * side;
    let B = (cy * tx.y + cx * ty.y) * side;
    let scale = 1.0 / sqrt(max(max(dot(T, T), dot(B, B)), 1e-20));
    N = normalize(T * (scale * bump.x) - B * (scale * bump.y) + N * sqrt(max(1.0 - dot(bump, bump), 0.05)));
    let L = normalize(frame.sun.xyz);
    // glTF metallic-roughness with the pack's factors: metal 0, roughness 0.6. 38 % of the light is ambient.
    let nl = max(dot(N, L), 0.0);
    let nv = clamp(dot(N, V), 1e-3, 1.0);
    let H = normalize(L + V);
    let nh = max(dot(N, H), 0.0);
    let a2 = ROUGHNESS * ROUGHNESS * ROUGHNESS * ROUGHNESS;
    let d = nh * nh * (a2 - 1.0) + 1.0;
    let visibility = 0.5 / (nl * sqrt(a2 + (1.0 - a2) * nv * nv) + nv * sqrt(a2 + (1.0 - a2) * nl * nl));
    let sun = nl * a2 / (d * d) * visibility * lerp(0.04, 1.0, fifth(1.0 - max(dot(V, H), 0.0)));
    let up = 0.5 + 0.5 * reflect(-V, N).y;
    let sky = up * lerp(0.04, 1.0 - ROUGHNESS, fifth(1.0 - nv));
    // The water above dims and tints the sun and the sky by depth, as on the corals; the dive lamps add to it.
    let direct = 0.62 * reefDirect(i.world, N);
    let ambient = 0.38 * reefAmbient(i.world, N);
    let rgb = frame.light.rgb * (albedo.rgb * (ambient + direct * nl) + direct * sun + ambient * sky)
        + albedo.rgb * reef_tw::lamp(i.world, N);
    let pulse = 1.1 + 0.25 * sin(frame.eye.w * 2.0943951 + i.uv.z + i.uv.y * 4.0);
    var color = max(rgb + glow.rgb * pulse, float3(0.0));
    if (frame.sun.w > 0.5) { color = reef_tw::twHighlightRolloff(color); }
    return float4(color, 1.0);
}
