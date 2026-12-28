// Low steam over promoted lava (r_lavaSteam 4), in the manner of ground_fog.slang: the
// same noise shapes banks, hills and wisps, and the wind carries them. The lava sheet is
// flat and its open parts are known, so there is no ground to follow, no fluid step and
// no baked layer: the ray is cut to the thin slab over each lava body and the density is
// added up there. Wisps also climb, as nothing else stirs them. The melt lights the fog
// from below: lava_glow_fs shrinks the lava's own live tile map to a small blurred map of
// where it glows, and each step reads that.
// Lengths are metres unless named otherwise.

struct CloudView {
    column_major float4x4 view_proj;
    column_major float4x4 inv_view_proj;
    float4 camera; // xyz render position
};

struct Body {
    float4 lo;    // xyz render-space box, map units
    float4 hi;
    float4 grid;  // exposure grid: x/z corner, cell size, lava plane (map units)
    uint4 dims;   // cells x/z, first cell
    float4 color; // rgb linear, lit
};

struct LavaFog {
    float4 hill_pan;  // zw noise offset of the hills
    float4 cover_pan; // xy coverage offset, zw climb offset
    float4 wisp_pan;  // xy offset of the flat wisp layer
    float4 shape;     // x density (1/m), y coverage 0..1, z height (m), w range (map units)
    float4 glow;      // xy offset of the lava tile, z repeats per map unit
    Body bodies[16];
};

[[vk::binding(0, 0)]] ConstantBuffer<CloudView> view;
#ifdef DJK_MSAA
[[vk::binding(1, 0)]] Texture2DMS<float> scene_depth;
#else
[[vk::binding(1, 0)]] Texture2D<float> scene_depth;
#endif
[[vk::binding(2, 0)]] ConstantBuffer<LavaFog> fog;
[[vk::binding(3, 0)]] StructuredBuffer<float> shore; // 0 at the shore to 1 away from it, see lava_fog.rs
[[vk::binding(4, 0)]] Texture2D<float4> noise_texture;  // r hills, g wisps
[[vk::binding(5, 0)]] SamplerState fog_repeat;
[[vk::binding(6, 0)]] Texture2D<float4> glow_map;       // r share of melt, 0..1
[[vk::binding(7, 0)]] Texture2D<float4> lava_tile;      // b as the lava material reads it

static const float M = 0.0254; // metres per map unit
static const float NOISE_TEXELS = 256.0;
// Noise layers (1/m): as LAYERS in ground_fog.rs.
static const float HILL_SCALE = 0.051;
static const float COVERAGE_SCALE = 0.03;
static const float WISP_SCALE = 0.2;
// The climbing wisps: as CLIMB_SCALE in lava_fog.rs, and the 3-4-5 way they lean.
static const float CLIMB_SCALE = 0.35;
static const float2 CLIMB_LEAN = float2(0.6, 0.8);
// How much the two wisp layers cut into the fog.
static const float WISP_STRENGTH = 0.8;
// Finer strands than this are blurred away (m).
static const float SOFTEST = 0.12;
// The fog floats: it builds up over this height above the plane. Dense at the plane, it
// would show the edge of the lava mesh, which does not lie exactly there.
static const float BASE = 0.35;
// It thins out this far in front of anything solid.
static const float CONTACT = 0.6;
static const float CAMERA_FADE = 1.5;
static const float2 SHADE = float2(0.8, 1.1);
// Light of open melt on the steam right over it (linear), and how fast it falls off (1/m).
static const float3 GLOW = float3(1.5, 0.46, 0.08);
static const float GLOW_FALLOFF = 1.5;
// The melt's usual share, where a step is too wide for its shapes.
static const float GLOW_MEAN = 0.3;
static const float GLOW_SIDE = 64.0; // texels of the glow map: as in lava_fog.rs
static const float MOST = 0.5; // the lava always shows through
static const int STEPS = 8;
// Steps grow with the distance from the eye plus this (map units).
static const float STEP_BIAS = 64.0;
static const float RANGE_FADE = 1536.0; // map units

struct FogOut {
    float4 position : SV_Position;
    [[vk::location(0)]] float3 world : TEXCOORD0;
    [[vk::location(1)]] nointerpolation uint body : TEXCOORD1;
};

struct GlowOut { float4 position : SV_Position; };

[shader("vertex")]
GlowOut lava_glow_vs(uint vertex_index : SV_VulkanVertexID) {
    GlowOut o;
    o.position = float4(float((vertex_index << 1u) & 2u) * 2.0 - 1.0, 1.0 - float(vertex_index & 2u) * 2.0, 0.0, 1.0);
    return o;
}

// The melt around each texel, blurred over three of them (about 1.2 m).
[shader("fragment")]
float4 lava_glow_fs(GlowOut input) : SV_Target0 {
    float melt = 0.0;
    float weights = 0.0;
    for (int i = 0; i < 64; i++) {
        float2 at = (float2(float(i % 8), float(i / 8)) + 0.5) / 8.0 * 2.0 - 1.0;
        float weight = (1.0 - at.x * at.x) * (1.0 - at.y * at.y);
        float b = saturate(lava_tile.SampleLevel(fog_repeat, (input.position.xy + 1.5 * at) / GLOW_SIDE, 0.0).b);
        // `molten` in ninja_lava/lights.rs, over its brightest.
        melt += saturate((1.0 - 1.04 * pow(1.0 - 0.5 * b * b, 1.75)) / 0.69) * weight;
        weights += weight;
    }
    return float4(melt / weights, 0.0, 0.0, 1.0);
}

// The box faces turned away from the eye: each ray through the box meets exactly one,
// also from inside it.
[shader("vertex")]
FogOut lava_fog_vs(uint vertex_index : SV_VulkanVertexID, uint instance_index : SV_VulkanInstanceID) {
    const float2 corners[6] = { float2(0.0, 0.0), float2(1.0, 0.0), float2(0.0, 1.0),
                                float2(0.0, 1.0), float2(1.0, 0.0), float2(1.0, 1.0) };
    Body b = fog.bodies[instance_index];
    float2 c = corners[vertex_index % 6u];
    uint face = vertex_index / 6u;
    uint axis = face >> 1u;
    float side = float(face & 1u);
    float3 at = axis == 0u ? float3(side, c.x, c.y) : axis == 1u ? float3(c.y, side, c.x) : float3(c.x, c.y, side);
    float3 past_lo = view.camera.xyz - b.lo.xyz;
    float3 past_hi = view.camera.xyz - b.hi.xyz;
    float lo = axis == 0u ? past_lo.x : axis == 1u ? past_lo.y : past_lo.z;
    float hi = axis == 0u ? past_hi.x : axis == 1u ? past_hi.y : past_hi.z;
    bool away = side > 0.5 ? hi < 0.0 : lo > 0.0;
    FogOut o;
    o.world = lerp(b.lo.xyz, b.hi.xyz, at);
    o.position = mul(view.view_proj, float4(o.world, 1.0));
    // No depth test here: keep the far plane from cutting the box.
    o.position.z = 0.5 * o.position.w;
    if (!away) { o.position = float4(0.0, 0.0, 0.0, 0.0); }
    o.body = instance_index;
    return o;
}

// Nearest of the samples (reversed depth).
float device_depth(int2 pixel, out float2 size) {
    uint width, height;
#ifdef DJK_MSAA
    uint samples;
    scene_depth.GetDimensions(width, height, samples);
    size = float2(float(width), float(height));
    float nearest = 0.0;
    for (uint i = 0u; i < samples; i++) { nearest = max(nearest, scene_depth.Load(pixel, int(i))); }
    return nearest;
#else
    scene_depth.GetDimensions(width, height);
    size = float2(float(width), float(height));
    return scene_depth.Load(int3(pixel, 0));
#endif
}

float shore_cell(Body b, int2 c) {
    int2 dims = int2(b.dims.xy);
    if (any(c < int2(0)) || any(c >= dims)) { return 0.0; }
    return shore[b.dims.z + uint(c.y * dims.x + c.x)];
}

// 0 at the shore, a cap or a pillar, 1 well away from them.
float openness(Body b, float2 xz) {
    float2 g = (xz - b.grid.xy) / b.grid.z - 0.5;
    int2 c = int2(floor(g));
    float2 f = g - floor(g);
    float a = lerp(shore_cell(b, c), shore_cell(b, c + int2(1, 0)), f.x);
    float z = lerp(shore_cell(b, c + int2(0, 1)), shore_cell(b, c + int2(1, 1)), f.x);
    return smoothstep(0.0, 1.0, lerp(a, z, f.y));
}

// Mip of a layer whose detail below `width` (m) cannot be shown.
float lod_of(float width, float scale) { return log2(max(width * scale * NOISE_TEXELS, 1.0)); }

// Density at a render position, the wisps there (0..1) and the light from the melt. `width` is what one step or
// pixel covers (m). The cheapest reasons for there being no fog come first.
float3 fog_at(Body b, float3 p, float width) {
    float open = openness(b, p.xz);
    if (open < 0.01) { return float3(0.0); }
    float2 at = p.xz * M;
    float h = (p.y - b.grid.w) * M;
    float cover = noise_texture.SampleLevel(fog_repeat, at * COVERAGE_SCALE + fog.cover_pan.xy, lod_of(width, COVERAGE_SCALE)).r;
    float cutoff = lerp(0.95, 0.05, fog.shape.y);
    float bank = smoothstep(cutoff - 0.35, cutoff + 0.35, cover);
    if (bank < 0.01) { return float3(0.0); }

    float hills = noise_texture.SampleLevel(fog_repeat, at * HILL_SCALE + fog.hill_pan.zw, lod_of(width, HILL_SCALE)).r;
    float thick = fog.shape.z * lerp(0.5, 1.0, open) * lerp(0.6, 1.2, smoothstep(0.2, 0.8, hills));
    float k = saturate(1.0 - h / thick);
    if (k <= 0.0) { return float3(0.0); }
    // The noise is read along a slope that slides down, so its strands climb.
    float2 climb = (at + CLIMB_LEAN * h) * CLIMB_SCALE - fog.cover_pan.zw;
    float wisps = 0.5 * (noise_texture.SampleLevel(fog_repeat, climb, lod_of(width, CLIMB_SCALE)).g
        + noise_texture.SampleLevel(fog_repeat, at * WISP_SCALE + fog.wisp_pan.xy, lod_of(width, WISP_SCALE)).g);
    float density = open * bank * k * k * (3.0 - 2.0 * k) * smoothstep(0.0, BASE, h)
        * lerp(1.0, 2.0 * smoothstep(0.2, 0.8, wisps), WISP_STRENGTH);
    float2 tile = float2(p.x, -p.z) * fog.glow.z + fog.glow.xy;
    float melt = lerp(glow_map.SampleLevel(fog_repeat, tile, 0.0).r, GLOW_MEAN, saturate((width - 0.5) * 0.5));
    return float3(density, wisps, melt * exp(-GLOW_FALLOFF * h));
}

[shader("fragment")]
float4 lava_fog_fs(FogOut input) : SV_Target0 {
    Body b = fog.bodies[input.body];
    float3 eye = view.camera.xyz;
    float3 ray = normalize(input.world - eye);

    float2 size;
    float depth = device_depth(int2(input.position.xy), size);
    float reach = 1.0e6;
    if (depth > 0.0) {
        float2 uv = input.position.xy / size;
        float4 hit = mul(view.inv_view_proj, float4(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, max(depth, 1.0e-5), 1.0));
        reach = distance(hit.xyz / hit.w, eye);
    }
    float3 safe_ray = select(abs(ray) < float3(1.0e-6), float3(1.0e-6), ray);
    float3 to_lo = (b.lo.xyz - eye) / safe_ray;
    float3 to_hi = (b.hi.xyz - eye) / safe_ray;
    float3 enter = min(to_lo, to_hi);
    float3 leave = max(to_lo, to_hi);
    float start = max(max(enter.x, max(enter.y, enter.z)), 0.0);
    float end = min(min(leave.x, min(leave.y, leave.z)), reach);
    if (end <= start + 0.01) { discard; }

    // Where a step lands only depends on the ray: no noise, and the mips hide the steps.
    float level = length(ray.xz);
    float descent = max(abs(ray.y), 0.05);
    float grow = pow((end + STEP_BIAS) / (start + STEP_BIAS), 1.0 / float(STEPS));
    float edge = start + STEP_BIAS;
    float total = 0.0;
    float length_in = 0.0;
    float3 centre = float3(0.0);
    float wisps = 0.0;
    float glow = 0.0;
    for (int i = 0; i < STEPS; i++) {
        float stride = edge * (grow - 1.0);
        float t = edge - STEP_BIAS + 0.5 * stride;
        edge *= grow;
        float3 p = eye + ray * t;
        float width = max(max(0.5 * stride * level, t * 0.0008 / descent) * M, SOFTEST);
        float3 here = fog_at(b, p, width);
        float amount = here.x * smoothstep(0.0, CAMERA_FADE, t * M)
            * smoothstep(0.0, CONTACT, (reach - t) * M) * stride * M;
        total += amount;
        centre += p * amount;
        wisps += here.y * amount;
        glow += here.z * amount;
        if (amount > 0.0) { length_in += stride * M; }
    }
    if (total <= 1.0e-4) { discard; }
    centre /= total;
    wisps /= total;
    glow /= total;

    float away = distance(centre, eye);
    float light = lerp(1.0, lerp(SHADE.x, SHADE.y, smoothstep(0.2, 0.8, wisps)), 1.0 / (1.0 + 0.1 * length_in));
    float alpha = MOST * (1.0 - exp(-total * fog.shape.x / MOST))
        * (1.0 - smoothstep(fog.shape.w - RANGE_FADE, fog.shape.w, away));
    return float4((b.color.rgb + GLOW * glow) * light * alpha, alpha);
}
