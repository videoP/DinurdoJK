// Modern saber blade (r_modernSabers): one emissive beam per blade.
//
// The blade is a capsule found per pixel by the closest approach of the view
// ray to the blade axis, so it is one even, round tube from any angle: white in
// the middle, its own colour at the rim and a glow that falls off with
// distance. Nothing is brighter at the ends. LOOKS holds the falloff of each
// look, fitted to brightness profiles measured across blades in film stills.
// The flicker and the strands of the unstable looks are adapted from two
// glsl-studies scenes (MIT, (c) 2026 Goekay Aydogan): thermal 09, welding arc,
// and vfx_palette 06, arcane channeling beam.
struct Camera {
    column_major float4x4 view_proj;
    float4 camera_pos_time;
    float4 clip_plane;
    uint4 render_flags;
    float4 camera_forward;
};
struct EntityLightingSettings {
    uint4 values;
    float4 legacy_fog_color_depth;
    float4 legacy_fog_params;
};
#ifndef DJK_ENABLE_LEGACY_FOG
#define DJK_ENABLE_LEGACY_FOG 0
#endif
static const bool ENABLE_LEGACY_FOG = DJK_ENABLE_LEGACY_FOG != 0;
#ifndef DJK_FORCE_FOG_BLACK
#define DJK_FORCE_FOG_BLACK 0
#endif
static const bool FORCE_FOG_BLACK = DJK_FORCE_FOG_BLACK != 0;
[[vk::binding(0, 0)]] ConstantBuffer<Camera> camera : register(b0, space0);
[[vk::binding(2, 1)]] ConstantBuffer<EntityLightingSettings> entity_lighting : register(b2, space1);
// origin: blade middle, opacity (negative: black blade).
// left: half axis from the hilt to the tip, seed + 64 * look + 512 * (20 * flicker).
// up: glow radius three times (the batch bounds), core radius.
// color: linear blade colour, brightness.
#include "djk_shared/interface__InstanceIn_e855cf8278d6.slang"
struct VertexOut {
    float4 clip_position : SV_Position;
    [[vk::location(0)]] float3 world : TEXCOORD0;
    [[vk::location(1)]] nointerpolation float4 middle : TEXCOORD1;
    [[vk::location(2)]] nointerpolation float4 half_axis : TEXCOORD2;
    [[vk::location(3)]] nointerpolation float2 radii : TEXCOORD3;
    [[vk::location(4)]] nointerpolation float4 color : TEXCOORD4;
};

// Distances are in core radii, measured outward from the rim of the core.
struct Look {
    float heat;       // optical depth of the white light: how far white reaches to the rim
    float core_tint;  // blade colour in the middle
    float layer;      // full-colour layer: strength and gaussian width
    float layer_width;
    float glow;       // glow: strength and exponential width
    float glow_width;
    float flicker;    // times the stock flicker
    float unrest;     // ragged, crackling blade
    float tip;        // length of the rounded tip
    float taper;      // narrowing from the hilt to the tip
};
// Same order as SABER_STYLES in fx/system.rs.
static const uint LOOK_COUNT = 8;
static const Look LOOKS[LOOK_COUNT] = {
    { 0.7, 0.00, 0.50, 0.55, 0.45, 1.0, 1.0, 0.0, 3.6, 0.12 }, // Luke (ROTJ)
    { 0.7, 0.00, 0.00, 1.00, 0.45, 0.9, 1.2, 0.0, 2.4, 0.30 }, // Luke (ANH)
    { 4.0, 0.02, 0.00, 1.00, 0.70, 1.0, 1.0, 0.0, 3.8, 0.10 }, // Yoda / Qui-Gon
    { 9.0, 0.00, 0.40, 0.60, 0.72, 1.2, 1.0, 0.0, 5.0, 0.10 }, // Mace (ROTS)
    { 2.0, 0.12, 0.25, 0.60, 0.38, 2.8, 1.0, 0.0, 4.5, 0.10 }, // Maul (TPM)
    { 1.2, 0.18, 0.00, 1.00, 0.42, 0.9, 1.0, 0.3, 3.6, 0.10 }, // Rey
    { 1.5, 0.05, 0.00, 1.00, 0.62, 1.2, 1.0, 0.0, 3.6, 0.10 }, // Leia
    { 2.0, 0.02, 0.00, 1.00, 0.76, 1.3, 1.2, 1.0, 4.5, 0.10 }, // Kylo
};

[shader("vertex")]
VertexOut vs_main(InstanceIn input, uint vertex_index : SV_VulkanVertexID) {
    const float2 corners[6] = {
        float2(1.0, 1.0), float2(-1.0, 1.0), float2(1.0, -1.0),
        float2(1.0, -1.0), float2(-1.0, 1.0), float2(-1.0, -1.0) };
    let corner = corners[vertex_index % 6u];
    let eye = camera.camera_pos_time.xyz;
    let end = input.origin.xyz + input.left.xyz * corner.y;
    let other = input.origin.xyz - input.left.xyz * corner.y;
    let axis = normalize(input.left.xyz);
    let view = normalize(eye - end);
    var across = cross(axis, eye - input.origin.xyz);
    if (dot(across, across) < 1e-3) {
        across = cross(axis, abs(axis.y) > 0.9 ? float3(1.0, 0.0, 0.0) : float3(0.0, 1.0, 0.0));
    }
    across = normalize(across);
    var cap = cross(view, across);
    if (dot(cap, axis) * corner.y < 0.0) { cap = -cap; }
    // Seen along the blade, the near end's corona reaches past the far end.
    let reach = input.up.x * max(1.0, distance(eye, end) / max(distance(eye, other), 1.0));
    VertexOut o;
    o.world = end + (across * corner.x + cap) * reach;
    o.clip_position = mul(camera.view_proj, float4(o.world, 1.0));
    o.middle = input.origin;
    o.half_axis = input.left;
    o.radii = float2(input.up.x, input.up.w);
    o.color = input.color;
    return o;
}

float fog_amount(float3 p) {
    if (!ENABLE_LEGACY_FOG) { return 0.0; }
    let mode = entity_lighting.legacy_fog_params.x;
    if (mode < 0.5) { return 0.0; }
    let authored_depth = max(entity_lighting.legacy_fog_color_depth.a, 0.001);
    let scale = entity_lighting.legacy_fog_params.y;
    if (mode < 1.5) {
        let depth = max(dot(p - camera.camera_pos_time.xyz, normalize(camera.camera_forward.xyz)), 0.0);
        let scaled = depth / authored_depth * scale;
        return saturate(1.0 - exp(-5.5412635 * scaled * scaled));
    }
    return saturate(1.0 - exp(-distance(p, camera.camera_pos_time.xyz) / authored_depth * scale * 0.26));
}

float hash12(float2 p) {
    var q = frac(float3(p.x, p.y, p.x) * 0.1031);
    q += dot(q, q.yzx + 33.33);
    return frac((q.x + q.y) * q.z);
}
float value_noise(float2 p) {
    let i = floor(p);
    let f = frac(p);
    let u = f * f * (3.0 - 2.0 * f);
    return lerp(lerp(hash12(i), hash12(i + float2(1.0, 0.0)), u.x),
        lerp(hash12(i + float2(0.0, 1.0)), hash12(i + float2(1.0, 1.0)), u.x), u.y);
}

// Distance from a point outside a quarter ellipse (half axes a >= b) to it: a few steps
// towards the closest point, each along the local circle of curvature.
float ellipse_distance(float2 p, float a, float b) {
    var t = float2(0.7071);
    for (int i = 0; i < 3; i += 1) {
        let on = float2(a, b) * t;
        let centre = float2((a * a - b * b) * t.x * t.x * t.x / a, (b * b - a * a) * t.y * t.y * t.y / b);
        let r = on - centre;
        let q = p - centre;
        t = saturate((q * (length(r) / max(length(q), 1e-5)) + centre) / float2(a, b));
        t /= max(length(t), 1e-5);
    }
    return length(p - float2(a, b) * t);
}

// Premultiplied: the core covers what is behind it, the corona only adds.
[shader("fragment")]
float4 fs_unlit_fog_black(VertexOut input) : SV_Target0 {
    let eye = camera.camera_pos_time.xyz;
    // Small enough for the noise hash to stay exact.
    let steps = floor(input.half_axis.w / 512.0);
    let flicker = steps / 20.0;
    let packed_look = input.half_axis.w - 512.0 * steps;
    let look_index = uint(packed_look / 64.0);
    let look = LOOKS[min(look_index, LOOK_COUNT - 1u)];
    let t = fmod(camera.camera_pos_time.w, 1000.0) + packed_look - 64.0 * float(look_index);
    let ray = normalize(input.world - eye);
    let pixel_angle = length(ddx(ray) + ddy(ray)) * 0.7071;
    let half_length = max(length(input.half_axis.xyz), 1e-3);
    let axis = input.half_axis.xyz / half_length;
    let to_eye = eye - input.middle.xyz;
    let along = dot(axis, ray);
    // The tip is a long ellipsoid that ends where the round cap would.
    let radius = input.radii.y;
    let tip_length = clamp(look.tip * radius, radius, 2.0 * half_length + radius);
    let tip_start = half_length + radius - tip_length;
    // Closest approach of the ray and the blade axis.
    let foot = (dot(axis, to_eye) - dot(ray, to_eye) * along) / max(1.0 - along * along, 1e-4);
    var l = clamp(foot, -half_length, tip_start);
    var s = max(dot(input.middle.xyz + axis * l - eye, ray), 0.0);
    var d = length(eye + ray * s - input.middle.xyz - axis * l);
    if (foot > tip_start) {
        // Squeezed along the axis the tip is a sphere.
        let squeeze = radius / tip_length - 1.0;
        let from = eye - (input.middle.xyz + axis * tip_start);
        let from_s = from + axis * (dot(from, axis) * squeeze);
        let ray_s = ray + axis * (along * squeeze);
        s = max(-dot(from_s, ray_s) / dot(ray_s, ray_s), 0.0);
        let v = from_s + ray_s * s;
        let q_tip = length(v) / radius;
        d = q_tip * radius;
        if (q_tip > 1.0) {
            let on_ray = from + ray * s;
            let ahead = max(dot(on_ray, axis), 0.0);
            d = radius + ellipse_distance(float2(ahead, length(on_ray - axis * dot(on_ray, axis))), tip_length, radius);
        }
    }
    let p = eye + ray * s;
    let axial = dot(p - input.middle.xyz, axis);
    l = clamp(axial, -half_length, half_length);
    let offset = p - (input.middle.xyz + axis * l);
    let halo_radius = input.radii.x;
    if (d >= halo_radius) { discard; }

    // Units from the emitter, and the signed side of the axis in core radii.
    let u = l + half_length;
    let across = normalize(cross(axis, ray) + float3(1e-5, 0.0, 0.0));
    let pixel = s * pixel_angle;
    // CG_DoSaber's flicker at its own strength: the core's width jumps by up to 22.5%, the
    // glow's by about 8%. It rolls 90 times a second, where the stock blade rolls every frame.
    let roll = floor(90.0 * t);
    let core_jump = look.flicker * flicker * 0.225 * (2.0 * hash12(float2(roll, 17.0)) - 1.0);
    let glow_jump = look.flicker * flicker * 0.08 * (2.0 * hash12(float2(roll, 29.0)) - 1.0);
    // Fainter ripples of light run up the blade.
    var power = 1.0 + look.flicker * flicker * 0.12 * (value_noise(float2(0.35 * u - 48.0 * t, 9.0)) - 0.5);
    let taper = 1.0 - look.taper * u / (2.0 * half_length);
    var core_radius = input.radii.y * taper * (1.0 + core_jump);
    // The glow keeps to the even blade, also around a ragged one.
    let even_radius = core_radius;
    let side = dot(offset, across) / max(core_radius, 1e-3);
    var strands = 0.0;
    var spit = 0.0;
    if (look.unrest > 0.0) {
        // Seen along the blade the crackle crowds together and would read as fur.
        let resolved = look.unrest * min(flicker, 1.5) * saturate(1.6 - 2.0 * pixel / max(core_radius, 1e-3))
            * smoothstep(0.25, 0.75, sqrt(saturate(1.0 - along * along)));
        // Frantic, not flowing: two shapes that are rolled anew many times a second, out of
        // step with each other, over plasma that races to the tip.
        let edge = sign(side) * 7.0;
        let roll_a = 211.0 * hash12(float2(floor(31.0 * t), 1.0));
        let roll_b = 211.0 * hash12(float2(floor(19.0 * t + 0.37), 5.0));
        let ragged = 0.40 * value_noise(float2(1.1 * u + roll_a, edge + 20.0)) + 0.30 * value_noise(float2(2.6 * u + roll_b, edge + 40.0))
            + 0.30 * value_noise(float2(1.7 * u - 130.0 * t, edge + 60.0));
        core_radius *= 1.0 + 0.95 * resolved * (ragged - 0.48);
        power *= 1.0 + look.unrest * min(flicker, 1.5) * (0.30 * (hash12(float2(floor(31.0 * t), 11.0)) - 0.5) + 0.35 * (value_noise(float2(0.6 * u - 95.0 * t, 80.0)) - 0.5));
        // Short tongues that spit out of the edge.
        let tongue = value_noise(float2(1.9 * u + roll_a + 60.0, edge + 100.0));
        spit = 1.6 * resolved * tongue * tongue * tongue * tongue;
        // Plasma strands in the skin of the beam, carried from the emitter to the tip.
        let carried = value_noise(float2(0.45 * u - 60.0 * t, 0.9 * side + roll_b));
        for (int k = 0; k < 3; k += 1) {
            let phase = 2.0944 * float(k);
            let y = (1.35 + 0.35 * sin(0.21 * u + phase)) * sin((0.34 + 0.05 * float(k)) * u - (31.0 + 7.0 * float(k)) * t + phase + roll_b + 2.2 * carried);
            let gap = (side - y) / 0.5;
            strands += exp(-gap * gap);
        }
        strands *= (0.35 + 0.9 * carried) * resolved * smoothstep(0.0, 3.0, u) * smoothstep(half_length + 0.5, half_length - 2.0, axial);
    }
    // A blade thinner than a pixel keeps its light, not its width.
    let drawn_radius = max(core_radius, 0.8 * pixel);
    // The blade is a glowing cylinder, hottest along its axis. The view ray crosses less
    // of it towards the rim, so white rolls off there and leaves the blade's own colour.
    let q = d / drawn_radius;
    let inside = saturate(1.0 - q * q);
    let depth = inside * inside;
    let white = (1.0 - exp(-look.heat * depth)) / (1.0 - exp(-look.heat)) * (core_radius / drawn_radius);

    let tint = input.color.rgb;
    let black = input.middle.w < 0.0;
    let opacity = abs(input.middle.w);
    // The emitter shades its own hilt from the blade's light.
    let r = saturate((d - even_radius) / max(halo_radius - even_radius, 1e-3));
    let window = (1.0 - r * r) * (1.0 - r * r) * exp(-0.55 * max(-half_length - axial, 0.0));
    let out_radii = max(d - even_radius, 0.0) / max(input.radii.y * taper * (1.0 + glow_jump), 1e-3);
    let gap = out_radii / look.layer_width;
    let layer = look.layer * exp(-gap * gap) * window;
    var fall = layer + (look.glow * exp(-out_radii / look.glow_width) + 0.5 * strands * exp(-0.8 * out_radii) + spit * exp(-1.1 * out_radii)) * window;
    // Inside the blade its colour builds up to full strength just behind the rim.
    fall = 1.0 - (1.0 - min(fall, 1.0)) * exp(-4.0 * depth * window) + max(fall - 1.0, 0.0);
    var core = lerp(float3(1.0), tint, look.core_tint) * power;
    var corona = tint * fall * power;
    if (black) {
        // Dark blade: a black core inside a pale rim.
        core = float3(0.0);
        corona = float3(0.80, 0.84, 0.92) * fall * (1.0 - white);
    }
    let fog = fog_amount(p);
    let fog_color = FORCE_FOG_BLACK ? float3(0.0) : entity_lighting.legacy_fog_color_depth.rgb;
    // The colour layer covers part of the background, so it stays saturated over a bright one.
    let solid = opacity * saturate(max(white, 0.4 * min(layer, 1.0)));
    let light = input.color.a * opacity * (1.0 - fog);
    let rgb = (core * white + corona) * light + fog_color * fog * solid;
    return float4(rgb, solid);
}

[shader("fragment")]
float4 fs_wireframe() : SV_Target0 {
    return float4(0.0, 1.0, 0.0, 1.0);
}
