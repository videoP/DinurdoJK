// What the tornado carries round itself: boards, shingles, sheet metal and straw, drawn as solid boxes before its
// picture (tornado_march.slang), which then hides what is inside or behind it. Ported from "what rides round the
// funnel" of web/debris.js in "Tornado (three.js)", Copyright (c) 2026 crossps, MIT, without the pieces only seen from
// inside the eye. Not in the original: those that fly low out over the smoke, and the light, which is this sky's.
// DJK_TORNADO_STORM
[[vk::binding(7, 0)]] ConstantBuffer<DjkWaterGrade> water_grade;
[[vk::binding(8, 0)]] Texture3D<float4> water_grade_lut;
// DJK_WATER_GRADE

struct Piece {
    float4 position : SV_Position;
    [[vk::location(0)]] float3 at : TEXCOORD0;      // metres from the foot
    [[vk::location(1)]] nointerpolation float3 normal : TEXCOORD1;
    [[vk::location(2)]] nointerpolation float4 color : TEXCOORD2; // w height above the ground
};

float4 random(uint n) {
    uint4 v = uint4(n, n ^ 0x9e3779b9u, n + 0x7f4a7c15u, n * 31u) * 1664525u + 1013904223u;
    v.x += v.y * v.w; v.y += v.z * v.x; v.z += v.x * v.y; v.w += v.y * v.z;
    v ^= v >> 16u;
    v.x += v.y * v.w; v.y += v.z * v.x; v.z += v.x * v.y; v.w += v.y * v.z;
    return float4(v >> 8u) / 16777216.0;
}
float3 turned(float4 q, float3 v) { return v + 2.0 * cross(q.xyz, cross(q.xyz, v) + q.w * v); }

[shader("vertex")]
Piece vs_main(uint vertex : SV_VertexID, uint index : SV_InstanceID) {
    Piece piece;
    piece.position = float4(2.0, 2.0, 2.0, 1.0);
    piece.at = float3(0.0);
    piece.normal = float3(0.0, 1.0, 0.0);
    piece.color = float4(0.0);
    float shown = (1.0 - params.tint.w) * smoothstep(0.55, 1.0, params.to_sun.w);
    if (shown <= 0.01) { return piece; }
    float4 a = random(index * 4u), b = random(index * 4u + 1u), c = random(index * 4u + 2u), e = random(index * 4u + 3u);

    // The original's materials, and a third of it clods of earth.
    static const float3 COLORS[7] = { float3(0.36, 0.062, 0.035), float3(0.72, 0.68, 0.60), float3(0.115, 0.09, 0.085),
        float3(0.40, 0.37, 0.34), float3(0.28, 0.18, 0.10), float3(0.50, 0.36, 0.12), float3(0.09, 0.11, 0.03) };
    uint kind = min(uint(c.x * 10.0), 9u);
    float big = c.y < 0.045 ? 2.6 : 1.0;
    float3 size;
    float3 color;
    if (kind > 6u) {
        size = (0.25 + 0.9 * e.x * e.x) * float3(1.0, 0.7, 0.8) * big;
        color = float3(0.24, 0.16, 0.10) * (0.6 + 0.6 * e.y);
    } else {
        color = COLORS[kind];
        if (kind == 2u) { size = float3(0.45 * big, 0.03, 0.34 * big); }
        else if (kind == 3u) { size = float3((0.8 + e.x) * big, 0.025, (0.5 + e.y * 0.5) * big); }
        else if (kind > 4u) { size = float3(0.25 + e.x * 0.5, 0.08 + e.y * 0.2, 0.1 + e.z * 0.3); }
        else { size = float3((0.6 + e.x * 2.1) * big, 0.05 + e.y * 0.04, 0.09 + e.z * 0.16); }
    }

    // A third of them ride in the shell, a third churn low in the skirt, a third fly out over the smoke.
    uint ride = index % 6u;
    float time = params.debris.x;
    float H = ride < 2u ? 312.0 : ride < 4u ? 48.0 : 70.0;
    float start = ride < 2u ? 6.0 + pow(a.z, 1.5) * 300.0 : ride < 4u ? pow(a.z, 1.8) * 46.0 : a.z * a.z * 64.0;
    float y = fmod(start + time * 22.0 * (0.18 + 0.55 * b.x) * (ride < 2u ? 1.0 : 0.3), H) + 0.6;
    float ends = ride < 2u ? smoothstep(0.0, 6.0, y) * (1.0 - smoothstep(H - 24.0, H, y)) : 1.0 - smoothstep(H - 10.0, H, y);
    float h = shape_height(y);
    float Ro = outer_radius(h) * params.pose.x;
    float s2 = a.y * a.y;
    float r = ride < 2u ? lerp(Ro * 0.86, Ro * 1.22 + 9.0, s2) : ride < 4u ? lerp(Ro * 0.7, Ro * 1.75 + 26.0, s2)
        : lerp(Ro * 1.1, max(params.smoke.x, Ro * 2.5), s2);
    float angle = a.x * 6.2831853 - time * 0.5 * (1.05 + 0.75 * b.y) * pow(72.0 / max(r, 30.0), 0.55)
        + sin(time * (0.8 + b.w) + b.x * 19.0) * 0.07;
    float3 p;
    p.xz = axis_at(h) + float2(cos(angle), sin(angle) * params.pose.w) * r;
    float up = max(y + sin(time * (1.3 + b.z * 2.0) + b.w * 40.0) * (0.8 + y * 0.012), 0.3);
    float ground = up < GROUND_TOP ? ground_at(p.xz) : 0.0;
    p.y = ground + up * (GROUND_TOP - ground) / GROUND_TOP;

    float away = distance(p, params.eye.xyz);
    float scale = ends * shown * smoothstep(7.0, 15.0, away);
    if (scale < 0.02) { return piece; }
    // Never thinner than the picture can show.
    size = max(size, min(away * params.eye.w * 0.4, 1.2)) * scale;
    float3 axis = normalize(b.xyz - 0.5 + 1e-3);
    float turn = time * (1.5 + 7.0 * b.w) + b.x * 30.0;
    float4 q = float4(axis * sin(turn * 0.5), cos(turn * 0.5));

    static const float2 CORNERS[6] = { float2(-0.5, -0.5), float2(0.5, -0.5), float2(0.5, 0.5), float2(-0.5, -0.5), float2(0.5, 0.5), float2(-0.5, 0.5) };
    uint face = vertex / 6u;
    float side = (face & 1u) != 0u ? 0.5 : -0.5;
    float2 corner = CORNERS[vertex % 6u];
    float3 local, normal;
    if (face < 2u) { local = float3(side, corner); normal = float3(side * 2.0, 0.0, 0.0); }
    else if (face < 4u) { local = float3(corner.x, side, corner.y); normal = float3(0.0, side * 2.0, 0.0); }
    else { local = float3(corner, side); normal = float3(0.0, 0.0, side * 2.0); }
    piece.at = p + turned(q, local * size);
    piece.normal = turned(q, normal);
    piece.color = float4(color, up);
    float3 world = params.eye_world.xyz + (piece.at - params.eye.xyz) * params.eye_world.w;
    piece.position = mul(float4(world, 1.0), params.view_projection);
    return piece;
}

[shader("fragment")]
float4 fs_main(Piece piece) : SV_Target0 {
    Key key = key_light();
    float3 n = normalize(piece.normal);
    float3 rd = piece.at - params.eye.xyz;
    float t = max(length(rd), 1e-3);
    // The storm's own air dims what flies in it.
    float3 light = piece.color.rgb * (key.sky * (0.62 + 0.34 * n.y) + key.light * (0.318 * 0.6 * max(dot(n, key.toward), 0.0) + 0.012));
    light *= 0.6 + 0.4 * smoothstep(0.0, 1.1, piece.color.w);
    float3 haze = greyed(haze_toward(rd / t), params.sun.w > 0.5 ? 0.5 * key.sunny : 1.0);
    light = lerp(light, haze * 0.85, 1.0 - exp(-t / 6500.0));
    return float4(djkWaterGrade(max(light, 0.0), float3(0.0), 1.0, clamp_linear), 1.0);
}
