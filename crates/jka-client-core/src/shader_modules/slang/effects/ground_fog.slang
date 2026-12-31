// Ground fog (r_groundFogDensity), after AtSaturn's CC0 Godot
// "ground fog", fog/ground_fog.gdshader: the fluid state of ground_fog_sim.slang and
// scrolling noise shape a layer of fog that follows the ground around the player.
//
// Host changes: upstream draws the fog's top as a mesh and guesses the depth under it.
// Seen from low down that is a sheet with an outline. Here fog_bake_fs writes the layer
// into one texture after each fluid step, and fog_fs adds up the density along the view
// ray, one fetch per step, so the camera may be anywhere, also in the fog. The light is
// the map's own (the lightmap under the fog), the wind carries every noise layer, there are two turned
// wisp layers instead of one that repeats every 1.25 m, and ground under a roof has no
// fog. Lengths are metres unless named otherwise.

struct CloudView {
    column_major float4x4 view_proj;
    column_major float4x4 inv_view_proj;
    float4 camera; // xyz render position
};

struct FogDraw {
    float4 window;   // xy render-space x/z corner, z side (map units), w base height
    float4 player;   // xyz render position of the feet, w presence
    float4 hill_pan; // noise offsets of the two hill layers
    float4 cover_pan;// xy coverage offset, z detail clock (s)
    float4 wisp_pan; // offsets of the two wisp layers
    float4 shape;    // x density (1/m), y coverage 0..1, z height (m), w 1 = the map's light
    float4 light;    // rgb where the map's light is not used or not known
    float4 color;    // rgb
};

[[vk::binding(0, 0)]] ConstantBuffer<CloudView> view;
#ifdef DJK_MSAA
[[vk::binding(1, 0)]] Texture2DMS<float> scene_depth;
#else
[[vk::binding(1, 0)]] Texture2D<float> scene_depth;
#endif
[[vk::binding(2, 0)]] ConstantBuffer<FogDraw> fog;
[[vk::binding(3, 0)]] Texture2D<float4> disturbance; // R carved, GB velocity (uv/s), A shown
[[vk::binding(4, 0)]] Texture2D<float4> ground;      // r height over the base (map units), g open to the sky (< 0: about to change)
[[vk::binding(5, 0)]] Texture2D<float4> noise_texture; // r hills, g wisps
[[vk::binding(6, 0)]] SamplerState fog_clamp;
[[vk::binding(7, 0)]] SamplerState fog_repeat;
[[vk::binding(8, 0)]] Texture2D<float4> layer_texture; // r ground (m over the base), g thickness (m)
[[vk::binding(9, 0)]] Texture2D<float4> map_light;     // rgb linear light times a, a known (ground_fog_light.slang)

static const float M = 0.0254; // metres per map unit
static const uint GRID = 256u;
static const float SIZE_M = 48.0;
static const float RADIUS = 24.0;
static const float EDGE_SOFTNESS = 12.0;
static const float HILL_SCALE = 0.03;
static const float COVERAGE_SCALE = 0.03;
static const float WAKE_LIFT = 0.7; // upstream .4
static const float STREAK = 0.6;
static const float CAMERA_FADE = 1.5;
static const float DETAIL_STRENGTH = 0.8;
static const float DETAIL_CYCLE = 1.2;
// The fog thins out as it gets shallow and melts into the ground.
static const float GROUND_SOFTNESS = 0.3;
// Thickness between the banks, of the thickness in them, at full coverage.
static const float THIN = 0.45;
// The fog's underside, m over the layer's ground: the floor itself may lie a little lower
// (LEDGE_M), but a room under it must stay clear.
static const float2 UNDERSIDE = float2(-0.5, -0.2);
static const int STEPS = 32;
// Light between and on the billows, and the most the fog hides.
static const float2 SHADE = float2(0.8, 1.1);
static const float MOST = 0.92;
// Wisp layers (1/m), the second one turned by the 3-4-5 angle: as `ground_fog.rs`.
static const float2 WISP_SCALE = float2(0.2, 0.13);

struct FogQuad {
    float4 position : SV_Position;
    [[vk::location(0)]] float2 uv : TEXCOORD0;
};

[shader("vertex")]
FogQuad fog_vs(uint vertex_index : SV_VulkanVertexID) {
    FogQuad o;
    o.uv = float2(float((vertex_index << 1u) & 2u), float(vertex_index & 2u));
    o.position = float4(o.uv.x * 2.0 - 1.0, 1.0 - o.uv.y * 2.0, 0.0, 1.0);
    return o;
}

// --- the layer ------------------------------------------------------------------

// Higher than this over a cell within two cells: a ledge, not a slope.
static const float LEDGE_M = 0.3;
static const float NO_GROUND = -1999.0;

// Neighbours whose floors are this far apart (m) have no fog in between. The layer is
// read with bilinear filtering, which would hang a curtain of fog from one to the other.
static const float2 CLIFF_M = float2(0.45, 0.9);

// Drifts of snow and sand lean against the walls (walls.rs). The fog's top rises as they
// do, by half their height, or they stand out of it.
static const float DRIFT_M = 0.2;
// Not far away (m): flat rays step over so thin a rise and leave spikes on the wall.
static const float2 DRIFT_FADE = float2(6.0, 11.0);

// Ground (map units over the base) and openness of one cell, smoothed over the cells
// around it that belong to the same floor. The edge of a wall, ledge or prop takes the
// floor beside it, so that the fog reaches it instead of climbing it. z is 0 at a cliff,
// w the height of a drift here (m).
float4 floor_at(int2 cell) {
    float2 raw[49];
    for (int i = 0; i < 49; i++) {
        raw[i] = ground.Load(int3((cell + int2(i % 7 - 3, i / 7 - 3)) & int(GRID - 1u), 0)).rg;
    }
    // A missing floor (including submerged ground) cannot borrow a dry bank.
    if (raw[24].x <= NO_GROUND) { return float4(NO_GROUND, 0.0, 0.0, 0.0); }
    // The floor each of the nine cells takes: its own, or the lowest within two cells.
    float level[9];
    for (int n = 0; n < 9; n++) {
        int middle = (n / 3 + 2) * 7 + n % 3 + 2;
        float lowest = 1.0e6;
        for (int i = 0; i < 25; i++) {
            float y = raw[middle + (i / 5 - 2) * 7 + i % 5 - 2].x;
            if (y > NO_GROUND) { lowest = min(lowest, y); }
        }
        float own = raw[middle].x;
        level[n] = lowest > 1.0e5 ? 2.0 * NO_GROUND
            : own > NO_GROUND && own - lowest < LEDGE_M / M ? own : lowest;
    }
    if (level[4] < NO_GROUND) { return float4(NO_GROUND, 0.0, 0.0, 0.0); }
    float apart = 0.0;
    for (int n = 0; n < 9; n++) { apart = max(apart, abs(level[n] - level[4])); }
    float3 sum = float3(0.0);
    for (int i = 0; i < 25; i++) {
        int2 at = int2(i % 5 - 2, i / 5 - 2);
        float2 near = raw[24 + at.y * 7 + at.x];
        float weight = exp(-0.3 * float(dot(at, at))) * step(abs(near.x - level[4]), LEDGE_M / M);
        sum += float3(near.x, abs(near.y), 1.0) * weight;
    }
    // Cells inside a wall carry the height of the floor beside it, but no open sky. They
    // must not thin the fog in front of the wall: a third of open cells is enough.
    sum.y = min(3.0 * sum.y, sum.z);
    // The share of wall around: higher than a ledge, or the floor inside it. A third next
    // to a straight wall, a sixth one cell on.
    float2 wall = float2(0.0);
    for (int i = 0; i < 49; i++) {
        float2 at = float2(float(i % 7 - 3), float(i / 7 - 3));
        float2 near = raw[i];
        bool stands = near.x > NO_GROUND && ((near.x - level[4]) * M > LEDGE_M
            || (abs(near.x - level[4]) * M < LEDGE_M && abs(near.y) < 0.02));
        wall += float2(stands ? 1.0 : 0.0, 1.0) * exp(-0.2 * dot(at, at));
    }
    float level_ground = 1.0 - smoothstep(CLIFF_M.x, CLIFF_M.y, apart * M);
    return float4(sum.xy / max(sum.z, 1.0e-6), level_ground,
        DRIFT_M * saturate(3.0 * wall.x / wall.y) * level_ground * level_ground);
}

float carved(float2 uv) { return disturbance.SampleLevel(fog_clamp, uv, 0.0).r; }

[shader("fragment")]
float4 fog_bake_fs(FogQuad input) : SV_Target0 {
    float2 uv = input.uv;
    float2 xz = fog.window.xy + uv * fog.window.z;
    float4 here = floor_at(int2(floor(xz / fog.window.z * float(GRID))));

    // Noise hills, fluid state (carved or piled up, plus the raised rim), banks of
    // coverage and the edge of the sphere around the player.
    float4 sim = disturbance.SampleLevel(fog_clamp, uv, 0.0);
    float2 flow = -sim.gb * SIZE_M * STREAK;
    float e = 2.0 / float(GRID);
    float rim = abs(carved(uv + float2(e, 0.0)) - carved(uv - float2(e, 0.0)))
        + abs(carved(uv + float2(0.0, e)) - carved(uv - float2(0.0, e)));

    float2 metres = xz * M;
    float2 p = (metres + flow) * HILL_SCALE;
    float n = noise_texture.SampleLevel(fog_repeat, p + fog.hill_pan.xy, 0.0).r * 0.6
        + noise_texture.SampleLevel(fog_repeat, p * 1.7 + fog.hill_pan.zw, 0.0).r * 0.4;
    float hills = smoothstep(0.2, 0.8, n);
    float cover = noise_texture.SampleLevel(fog_repeat, metres * COVERAGE_SCALE + fog.cover_pan.xy, 0.0).r;
    float cutoff = lerp(0.95, 0.05, fog.shape.y);
    float bank = smoothstep(cutoff - 0.35, cutoff + 0.35, cover);
    float coverage = lerp(THIN * fog.shape.y, 1.0, bank);

    float dist = distance(float3(metres.x, (here.x + fog.window.w) * M, metres.y), fog.player.xyz * M);
    float edge = 1.0 - smoothstep(RADIUS - EDGE_SOFTNESS, RADIUS, dist);
    float amount = clamp(1.0 - sim.r, 0.0, 2.0) * edge * coverage * here.y * here.z * smoothstep(0.0, 1.0, sim.a);
    // Rim lift only where fog is left, or the gradient would fill the hole back in.
    float thick = fog.shape.z * amount * (lerp(0.4, 1.2, hills) + rim * WAKE_LIFT);
    // Only where there is fog: none in a hole that was pushed into it.
    thick += here.w * saturate(thick / 0.15) * (1.0 - smoothstep(DRIFT_FADE.x, DRIFT_FADE.y, dist));
    return float4(here.x * M, thick, 0.0, 0.0);
}

// --- the view through it ---------------------------------------------------------

// Nearest of the samples (reversed depth).
float device_depth(float2 uv) {
    uint width, height;
#ifdef DJK_MSAA
    uint samples;
    scene_depth.GetDimensions(width, height, samples);
#else
    scene_depth.GetDimensions(width, height);
#endif
    int2 size = int2(int(width), int(height));
    int2 pixel = clamp(int2(uv * float2(size)), int2(0, 0), size - 1);
#ifdef DJK_MSAA
    float nearest = 0.0;
    for (uint i = 0u; i < samples; i++) { nearest = max(nearest, scene_depth.Load(pixel, int(i))); }
    return nearest;
#else
    return scene_depth.Load(int3(pixel, 0));
#endif
}

// Density (0..1) at a point, from full at the ground to nothing at the top.
// x density, y height over the layer's top (m), z thickness.
float3 fog_at(float3 at, float t) {
    float2 here = layer_texture.SampleLevel(fog_clamp, at.xz / SIZE_M, 0.0).rg;
    float over = at.y - here.x;
    float k = saturate(1.0 - over / max(here.y, 0.01));
    return float3(k * k * (3.0 - 2.0 * k) * smoothstep(UNDERSIDE.x, UNDERSIDE.y, over) * smoothstep(0.0, GROUND_SOFTNESS, here.y) * smoothstep(0.0, CAMERA_FADE, t),
        over - here.y, here.y);
}

// One wisp layer dragged along the fluid's velocity (m/s). Two phases of the flow map:
// each starts over while the other is fully shown.
float wisp(float2 at, float2 velocity, float lod) {
    float p0 = frac(fog.cover_pan.z / DETAIL_CYCLE);
    float p1 = frac(p0 + 0.5);
    return lerp(noise_texture.SampleLevel(fog_repeat, at - velocity * p0 * DETAIL_CYCLE, lod).g,
        noise_texture.SampleLevel(fog_repeat, at - velocity * p1 * DETAIL_CYCLE, lod).g, abs(1.0 - 2.0 * p0));
}
float2 turned(float2 v) { return float2(0.8 * v.x - 0.6 * v.y, 0.6 * v.x + 0.8 * v.y); }

[shader("fragment")]
float4 fog_fs(FogQuad input) : SV_Target0 {
    // Metres from the window's corner and the base height.
    float3 corner = float3(fog.window.x, fog.window.w, fog.window.y);
    float3 eye = (view.camera.xyz - corner) * M;
    float depth = device_depth(input.uv);
    float4 hit = mul(view.inv_view_proj, float4(input.uv.x * 2.0 - 1.0, 1.0 - input.uv.y * 2.0, max(depth, 1.0e-5), 1.0));
    float3 ray = (hit.xyz / hit.w - view.camera.xyz) * M;
    float reach = length(ray);
    ray /= max(reach, 1.0e-6);
    if (depth <= 0.0) { reach = 1.0e6; }

    // The part of the ray within the fog's radius.
    float2 out_from = eye.xz - (fog.player.xz - fog.window.xy) * M;
    float a = max(dot(ray.xz, ray.xz), 1.0e-6);
    float b = dot(out_from, ray.xz);
    float inside = b * b - a * (dot(out_from, out_from) - RADIUS * RADIUS);
    if (inside <= 0.0) { discard; }
    float t = max((-b - sqrt(inside)) / a, 0.0);
    float end = min((-b + sqrt(inside)) / a, reach);
    if (end <= t) { discard; }

    // Above the fog the steps close in on its top; inside they follow its thickness.
    // Where a step lands only depends on the ray, so there is no noise and no banding.
    float descent = max(-ray.y, 0.0);
    float3 last = fog_at(eye + ray * t, t);
    float total = 0.0;
    float length_in = 0.0;
    float2 centre = float2(0.0);
    for (int i = 0; i < STEPS; i++) {
        float left = end - t;
        if (left < 0.01) { break; }
        float stride = last.y > 0.0
            ? max(min(last.y / max(descent, 0.05) * 0.7, left * 0.5), 0.05)
            : clamp(last.z * 0.25 / max(descent, 0.02), 0.05, 1.0);
        // Never short of steps before the surface, or the fog in front of it is lost.
        if (i > STEPS / 2) { stride = max(stride, left / float(STEPS - i)); }
        stride = min(stride, left);
        float3 next = fog_at(eye + ray * (t + stride), t + stride);
        // Went in: start again from where the ray crosses the top.
        if (last.y > 0.0 && next.y < 0.0) {
            stride *= last.y / (last.y - next.y);
            next = fog_at(eye + ray * (t + stride), t + stride);
            t += stride;
            last = float3(next.x, -1.0e-3, next.z);
            continue;
        }
        float amount = 0.5 * (last.x + next.x) * stride;
        total += amount;
        centre += (eye.xz + ray.xz * (t + 0.5 * stride)) * amount;
        if (amount > 0.0) { length_in += stride; }
        t += stride;
        last = next;
    }
    if (total <= 1.0e-4) { discard; }

    // Wisps where most of the fog on the ray is. A long way through it evens them out.
    float2 at = centre / total;
    float2 metres = at + fog.window.xy * M;
    float2 vel = disturbance.SampleLevel(fog_clamp, at / SIZE_M, 0.0).gb * SIZE_M;
    float footprint = distance(at, eye.xz) * 0.0008 / max(descent, 0.05) * 256.0;
    float2 s = WISP_SCALE;
    float wisps = 0.5 * (wisp(metres * s.x + fog.wisp_pan.xy, vel * s.x, log2(max(footprint * s.x, 1.0)))
        + wisp(turned(metres) * s.y + fog.wisp_pan.zw, turned(vel) * s.y, log2(max(footprint * s.y, 1.0))));
    float detail = DETAIL_STRENGTH / (1.0 + 0.4 * max(length_in - 0.5, 0.0));
    total *= lerp(1.0, smoothstep(0.1, 0.9, wisps) * 2.0, detail);

    float4 shown = map_light.SampleLevel(fog_clamp, at / SIZE_M, 0.0);
    float3 lit = shown.rgb / max(shown.a, 1.0e-3);
    float3 light = lerp(fog.light.rgb, lit, fog.shape.w * smoothstep(0.0, 0.2, shown.a));
    // Thick fog keeps some shape: brighter where it billows, never quite solid.
    light *= lerp(1.0, lerp(SHADE.x, SHADE.y, smoothstep(0.2, 0.8, wisps)), 1.0 / (1.0 + 0.1 * length_in));
    float alpha = MOST * (1.0 - exp(-total * fog.shape.x / MOST)) * fog.player.w;
    return float4(fog.color.rgb * light * alpha, alpha);
}
