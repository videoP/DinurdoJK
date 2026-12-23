// Cheap ground fog (r_snowSwirls 2 / r_sandSwirls 2): port of AtSaturn's CC0 Godot
// "ground fog", fog/ground_fog.gdshader. A grid mesh follows the ground around the
// player; the fluid state of ground_fog_sim.slang and scrolling noise shape its top,
// and the opacity follows from how far the view ray runs under it. No ray marching.
//
// Host changes: colours and light come from the snow weather; the wind carries every
// noise layer; two turned wisp layers instead of one that repeats every 1.25 m; the fog
// sinks under a low camera; ground under a roof has no fog; drawn over the finished
// scene, so the scene depth hides it. Lengths are metres unless named otherwise.

struct CloudView {
    column_major float4x4 view_proj;
    column_major float4x4 inv_view_proj;
    float4 camera; // xyz render position
};

struct FogDraw {
    float4 window;   // xy render-space x/z corner, z side (map units), w base height
    float4 player;   // xyz render position, w presence
    float4 hill_pan; // noise offsets of the two hill layers
    float4 cover_pan;// xy coverage offset, z detail clock (s)
    float4 wisp_pan; // offsets of the two wisp layers
    float4 to_sun;   // xyz
    float4 sun;      // rgb
    float4 ambient;  // rgb
    float4 color;    // rgb
};

[[vk::binding(0, 0)]] ConstantBuffer<CloudView> view;
#ifdef DJK_MSAA
[[vk::binding(1, 0)]] Texture2DMS<float> scene_depth;
#else
[[vk::binding(1, 0)]] Texture2D<float> scene_depth;
#endif
[[vk::binding(2, 0)]] ConstantBuffer<FogDraw> fog;
[[vk::binding(3, 0)]] Texture2D<float4> disturbance; // R carved, GB velocity (uv/s)
[[vk::binding(4, 0)]] Texture2D<float4> ground;      // r height over the base (map units), g open to the sky
[[vk::binding(5, 0)]] Texture2D<float4> noise_texture; // r hills, g wisps
[[vk::binding(6, 0)]] SamplerState fog_clamp;
[[vk::binding(7, 0)]] SamplerState fog_repeat;

static const float M = 0.0254; // metres per map unit
static const uint GRID = 256u;
// ground_fog.gd exports; ground softness and coverage are ground_fog.gdshader's own
// defaults, because the script's (1, 0, 1) leave a haze of 10% that snow swallows.
static const float SIZE_M = 48.0;
static const float RADIUS = 24.0;
static const float EDGE_SOFTNESS = 16.0;
static const float FOG_HEIGHT = 0.46;
static const float DENSITY = 7.6;
static const float LIGHTING = 0.8;
static const float GROUND_SOFTNESS = 0.3;
static const float HILL_SCALE = 0.03;
static const float COVERAGE_SCALE = 0.015;
static const float COVERAGE_CUTOFF = 0.35;
static const float COVERAGE_SOFTNESS = 0.3;
static const float WAKE_LIFT = 0.4;
static const float STREAK = 0.6;
static const float LEDGE_DRAPE = 0.8;
static const float CAMERA_FADE = 1.5;
static const float DETAIL_STRENGTH = 0.8; // .5 with the finer, harder authored noise
// The script leaves this at 0, which divides by zero; the shader's own default.
static const float DETAIL_CYCLE = 1.2;
// Wisp layers (1/m), the second one turned by the 3-4-5 angle: as `ground_fog.rs`.
static const float2 WISP_SCALE = float2(0.2, 0.13);
// Eye height over the ground at which the fog stands at its full height.
static const float FULL_HEIGHT_EYE = 3.0;

struct FogOut {
    float4 position : SV_Position;
    [[vk::location(0)]] float3 world : TEXCOORD0;
    [[vk::location(1)]] float ground : TEXCOORD1; // of the mesh, m over the base
};

float2 sim_uv(float2 xz) { return (xz - fog.window.xy) / fog.window.z; }
// Height (m over the base) and openness of the ground. Texels more than a step above
// the lowest one are a wall or prop: blending them in would pull the fog up its side.
static const float STEP_M = 1.0;
static const float NO_GROUND = -1999.0;
float2 ground_at(float2 xz) {
    float2 texel = xz / fog.window.z * float(GRID) - 0.5;
    float2 f = frac(texel);
    int2 at = int2(floor(texel));
    float4 weight = float4((1.0 - f.x) * (1.0 - f.y), f.x * (1.0 - f.y), (1.0 - f.x) * f.y, f.x * f.y) + 1.0e-4;
    float4 height, open;
    for (int i = 0; i < 4; i++) {
        float2 g = ground.Load(int3((at + int2(i & 1, i >> 1)) & int(GRID - 1u), 0)).rg;
        height[i] = g.x;
        open[i] = g.y;
    }
    float4 there = step(float4(NO_GROUND), height);
    float4 known = lerp(float4(1.0e6), height, there);
    float lowest = min(min(known.x, known.y), min(known.z, known.w));
    weight *= there * step(height, float4(lowest + STEP_M / M));
    float total = dot(weight, float4(1.0));
    if (total <= 0.0) { return float2(NO_GROUND * M, 0.0); }
    return float2(dot(weight, height) * M, dot(weight, open)) / total;
}

// How thick the fog is above the ground: noise hills, fluid state (carved or piled up,
// plus the raised rim), coverage and the edge of the sphere around the player.
float fog_depth(float2 xz, float2 floor_open) {
    float2 uv = sim_uv(xz);
    float3 sim = disturbance.SampleLevel(fog_clamp, uv, 0.0).rgb;
    float2 flow = -sim.gb * SIZE_M * STREAK;
    float texel = 2.0 / float(GRID);
    float grad = abs(disturbance.SampleLevel(fog_clamp, uv + float2(texel, 0.0), 0.0).r - disturbance.SampleLevel(fog_clamp, uv - float2(texel, 0.0), 0.0).r)
        + abs(disturbance.SampleLevel(fog_clamp, uv + float2(0.0, texel), 0.0).r - disturbance.SampleLevel(fog_clamp, uv - float2(0.0, texel), 0.0).r);

    float2 metres = xz * M;
    float2 p = (metres + flow) * HILL_SCALE;
    float n = noise_texture.SampleLevel(fog_repeat, p + fog.hill_pan.xy, 0.0).r * 0.6
        + noise_texture.SampleLevel(fog_repeat, p * 1.7 + fog.hill_pan.zw, 0.0).r * 0.4;
    float hills = smoothstep(0.2, 0.8, n);
    float coverage = noise_texture.SampleLevel(fog_repeat, metres * COVERAGE_SCALE + fog.cover_pan.xy, 0.0).r;
    coverage = smoothstep(COVERAGE_CUTOFF, COVERAGE_CUTOFF + COVERAGE_SOFTNESS, coverage);

    float dist = distance(float3(xz.x, fog.window.w, xz.y) * M + float3(0.0, floor_open.x, 0.0), fog.player.xyz * M);
    float edge = 1.0 - smoothstep(RADIUS - EDGE_SOFTNESS, RADIUS, dist);
    float amount = clamp(1.0 - sim.r, 0.0, 2.0) * edge * coverage * floor_open.y;
    // Rim lift only where fog is left, or the gradient would fill the hole back in.
    return FOG_HEIGHT * amount * (lerp(0.4, 1.2, hills) + grad * WAKE_LIFT);
}

// Share of its height the fog keeps over ground at `ground_y`. Seen from below its top
// the hills would stand up like a rim, so the top stays under the eye.
float flatten(float ground_y, float depth) {
    float eye = (view.camera.y - fog.window.w) * M - ground_y;
    float share = smoothstep(0.0, FULL_HEIGHT_EYE, eye);
    return clamp(min(share, 0.7 * eye / max(depth, 0.001)), 0.03, 1.0);
}

[shader("vertex")]
FogOut fog_vs(uint vertex_index : SV_VulkanVertexID) {
    float2 cell = float2(float(vertex_index % (GRID + 1u)), float(vertex_index / (GRID + 1u)));
    float2 xz = fog.window.xy + cell * (fog.window.z / float(GRID));
    float2 here = ground_at(xz);
    // Spreads past ledges and slopes down them instead of making a step.
    static const float2 DIRS[8] = {float2(1.0, 0.0), float2(-1.0, 0.0), float2(0.0, 1.0), float2(0.0, -1.0),
        float2(0.707, 0.707), float2(-0.707, 0.707), float2(0.707, -0.707), float2(-0.707, -0.707)};
    float blur = 0.0;
    for (int i = 0; i < 8; i++) {
        float beside = ground_at(xz + DIRS[i] * (LEDGE_DRAPE / M)).x;
        blur += beside > here.x + STEP_M ? here.x : beside;
    }
    here.x = max(here.x, blur * 0.125);
    FogOut o;
    float depth = fog_depth(xz, here);
    // Ridges stand up to 7 cm over a mesh this coarse: flat fog has to clear them.
    float clear = 0.02 + 0.07 * smoothstep(0.0, 0.1, depth);
    o.world = float3(xz.x, fog.window.w + (here.x + clear + depth * flatten(here.x, depth)) / M, xz.y);
    o.ground = here.x;
    o.position = mul(view.view_proj, float4(o.world, 1.0));
    return o;
}

// Nearest of the samples (reversed depth).
float device_depth(int2 pixel) {
#ifdef DJK_MSAA
    uint width, height, samples;
    scene_depth.GetDimensions(width, height, samples);
    float nearest = 0.0;
    for (uint i = 0u; i < samples; i++) { nearest = max(nearest, scene_depth.Load(pixel, int(i))); }
    return nearest;
#else
    return scene_depth.Load(int3(pixel, 0));
#endif
}

uint2 depth_size() {
    uint width, height;
#ifdef DJK_MSAA
    uint samples;
    scene_depth.GetDimensions(width, height, samples);
#else
    scene_depth.GetDimensions(width, height);
#endif
    return uint2(width, height);
}

// Distance from the eye to the scene behind a point, map units.
float scene_distance(float3 world) {
    float4 clip = mul(view.view_proj, float4(world, 1.0));
    float2 ndc = clip.xy / clip.w;
    int2 size = int2(depth_size());
    int2 pixel = clamp(int2(float2(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5) * float2(size)), int2(0, 0), size - 1);
    float depth = device_depth(pixel);
    if (depth <= 0.0) { return 1.0e7; }
    float4 hit = mul(view.inv_view_proj, float4(ndc, depth, 1.0));
    return hit.w > 0.0 ? distance(hit.xyz / hit.w, view.camera.xyz) : 1.0e7;
}

// One wisp layer dragged along the fluid's velocity (m/s). Two phases of the flow map:
// each starts over while the other is fully shown.
float wisp(float2 at, float2 velocity, float2 dx, float2 dy) {
    float p0 = frac(fog.cover_pan.z / DETAIL_CYCLE);
    float p1 = frac(p0 + 0.5);
    return lerp(noise_texture.SampleGrad(fog_repeat, at - velocity * p0 * DETAIL_CYCLE, dx, dy).g,
        noise_texture.SampleGrad(fog_repeat, at - velocity * p1 * DETAIL_CYCLE, dx, dy).g, abs(1.0 - 2.0 * p0));
}
float2 turned(float2 v) { return float2(0.8 * v.x - 0.6 * v.y, 0.6 * v.x + 0.8 * v.y); }

// Fog top at a point; y = layer thickness there.
float2 top_at(float2 xz) {
    float2 here = ground_at(xz);
    float depth = fog_depth(xz, here);
    return float2(here.x + depth, depth);
}

[shader("fragment")]
float4 fog_fs(FogOut input) : SV_Target0 {
    float2 xz = input.world.xz;
    float3 to_point = input.world - view.camera.xyz;
    float eye = length(to_point);
    float ray_len = (scene_distance(input.world) - eye) * M;
    float2 metres = xz * M;
    float2 vel = disturbance.SampleLevel(fog_clamp, sim_uv(xz), 0.0).gb * SIZE_M;
    float2 dx = ddx(metres);
    float2 dy = ddy(metres);
    float3 on_ground = float3(metres.x, input.ground, metres.y);
    float3 face = cross(ddx(on_ground), ddy(on_ground));
    if (ray_len <= 0.0) { discard; }
    // Between the ground and the top of a wall or crate (more than STEP_M in one cell) the
    // mesh stands upright, partly outside the solid: that is no fog.
    if (abs(face.y) < 0.3 * length(face)) { discard; }

    // The mesh is only as fine as the simulation, so the shape is redone per pixel:
    // four taps give a smooth normal and a smooth layer depth.
    float e = SIZE_M / float(GRID);
    float2 t0 = top_at(xz + float2(e / M, 0.0));
    float2 t1 = top_at(xz - float2(e / M, 0.0));
    float2 t2 = top_at(xz + float2(0.0, e / M));
    float2 t3 = top_at(xz - float2(0.0, e / M));
    float layer = (t0.y + t1.y + t2.y + t3.y) * 0.25;
    if (layer <= 0.0) { discard; }
    float hx = clamp(t0.x - t1.x, -4.0 * e, 4.0 * e);
    float hz = clamp(t2.x - t3.x, -4.0 * e, 4.0 * e);
    float3 normal = normalize(float3(-hx, 2.0 * e, -hz));

    // Density goes from 0 at the fog top to full at the base, so crests seen from the
    // side fade out softly. Straight down it adds up to a uniform slab.
    float descent = max(-to_point.y / eye, 0.02);
    float slab = max(layer, 0.001);
    // A flattened layer is as dense in total.
    float flat = flatten(input.ground, layer);
    ray_len /= flat;
    float t_base = slab / descent;
    float thickness = ray_len <= t_base ? ray_len * ray_len * descent / slab : ray_len;

    float2 s = WISP_SCALE;
    float wisps = 0.5 * (wisp(metres * s.x + fog.wisp_pan.xy, vel * s.x, dx * s.x, dy * s.x)
        + wisp(turned(metres) * s.y + fog.wisp_pan.zw, turned(vel) * s.y, turned(dx) * s.y, turned(dy) * s.y));
    thickness *= lerp(1.0, smoothstep(0.1, 0.9, wisps) * 2.0, DETAIL_STRENGTH);

    // Crests seen edge-on, of the fog or of the ground under it, fade out instead of
    // ending in a line. Level fog has 1 here at any distance.
    float3 surface = normalize(float3(-hx * flat, 2.0 * e, -hz * flat));
    float crest = smoothstep(0.0, 0.7, -dot(surface, to_point) / (eye * descent));

    // diffuse_lambert_wrap at roughness 1, scaled so that a surface facing the sun
    // gets all of it, plus the share that glows by itself.
    float wrap = 0.5 * dot(normal, fog.to_sun.xyz) + 0.5;
    float3 light = fog.ambient.rgb + fog.sun.rgb * lerp(1.0, wrap, LIGHTING);
    float alpha = (1.0 - exp(-thickness * DENSITY)) * smoothstep(0.0, GROUND_SOFTNESS, layer) * crest
        * fog.player.w * smoothstep(0.0, CAMERA_FADE, eye * M);
    return float4(fog.color.rgb * light * alpha, alpha);
}
