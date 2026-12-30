// DJK_ROW_MAJOR
// Rocks, pebbles and shell grit on the ocean's bed (renderer/world/seabed_rocks.rs). Ported from Tidewater (MIT,
// core/ocean/reef/LICENSE-Tidewater.txt): PebbleField.js, NatureMaterial.js debrisStoneSurface and the submerged
// part of TerrainShading.js terrainRockSurface.
#include "full_compat.slang"
#include "djk_shared/reef_receiver.slang"

// `Frame` of reef.rs.
struct Frame {
    float4x4 view_proj;
    float4 eye_time;
    float4 sun;
    float4 sun_color;
    float4 wind; // y: 8-bit scene target
};
[[vk::binding(0, 0)]] ConstantBuffer<Frame> frame : register(b0, space0);
// R rock, G litter, B sand grains, A noise (renderer/lighting/seabed.rs).
[[vk::binding(1, 0)]] Texture2D<float4> detail : register(t1, space0);

struct Vertex {
    [[vk::location(0)]] float3 pos : TEXCOORD0;
    [[vk::location(1)]] float3 normal : TEXCOORD1;
    [[vk::location(2)]] float ao : TEXCOORD2;
    // The ground under the stone (metres), radius.
    [[vk::location(3)]] float4 origin_radius : TEXCOORD3;
    [[vk::location(4)]] float4 q : TEXCOORD4;
    // Stretch / 2, lift of the centre over the ground in half heights.
    [[vk::location(5)]] float4 shape : TEXCOORD5;
    // Kind / 3 (0 pebble, 1 cobble, 2 shell grit, 3 rock), palette, seed, unused.
    [[vk::location(6)]] float4 info : TEXCOORD6;
    // The map's ambient light; a: strength of the shadow it casts.
    [[vk::location(7)]] float4 map_ambient : TEXCOORD7;
};

struct Out {
    float4 clip : SV_Position;
    [[vk::location(0)]] float3 world : TEXCOORD0;
    [[vk::location(1)]] float3 normal : TEXCOORD1;
    // ao, height over the ground in radii
    [[vk::location(2)]] float2 surface : TEXCOORD2;
    // kind, palette, seed, radius
    [[vk::location(3)]] nointerpolation float4 stone : TEXCOORD3;
    // reef_tw::StillLight
    [[vk::location(4)]] float4 light_at : TEXCOORD4;
    [[vk::location(5)]] float4 light_direct : TEXCOORD5;
    [[vk::location(6)]] float3 light_ambient : TEXCOORD6;
};

float3 rotate(float4 q, float3 v) { return v + cross(q.xyz, cross(q.xyz, v) + v * q.w) * 2.0; }
float hash_stone(float s, float k) { return frac(sin(s * 91.345 + k) * 47453.5453); }

// Stones shrink to nothing at the end of their range, the grit first. ROCK_RANGE_RADII and the ranges of
// seabed_rocks.rs cull past the same distances.
float shrink(float kind, float radius, float seed, float away) {
    if (kind > 2.5) { return 1.0 - smoothstep(0.75, 1.0, away / (radius * 250.0)); }
    let cobble = kind > 0.5 && kind < 1.5;
    return 1.0 - smoothstep(cobble ? 15.0 : 8.0, cobble ? 24.0 : 15.0, away + seed * 2.5);
}

float3 place(Vertex v, float size) {
    let stretch = v.shape.xyz * 2.0;
    let local = v.pos * stretch;
    return rotate(normalize(v.q), local) * size + v.origin_radius.xyz + float3(0.0, v.shape.w * stretch.y * size, 0.0);
}

[shader("vertex")]
Out vs(Vertex v) {
    Out o = (Out)0;
    let kind = round(v.info.x * 3.0);
    let radius = v.origin_radius.w;
    let size = radius * shrink(kind, radius, v.info.z, distance(v.origin_radius.xyz, frame.eye_time.xyz));
    o.world = place(v, size);
    o.clip = mul(float4(o.world * 40.0, 1.0), frame.view_proj);
    o.normal = rotate(normalize(v.q), normalize(v.normal / (v.shape.xyz * 2.0)));
    o.surface = float2(v.ao, (o.world.y - v.origin_radius.y) / radius);
    o.stone = float4(kind, v.info.y, v.info.z, radius);
    let light = reef_tw::stillLight(o.world * 40.0);
    o.light_at = light.at;
    o.light_direct = light.direct;
    o.light_ambient = light.ambient * v.map_ambient.rgb;
    return o;
}

float4 triplanar(float3 p, float3 dx, float3 dy, float3 w, float tile) {
    let s = 1.0 / tile;
    return detail.SampleGrad(reef_tw::smpAnisoRepeat, p.zy * s, dx.zy * s, dy.zy * s) * w.x
        + detail.SampleGrad(reef_tw::smpAnisoRepeat, p.xz * s + 0.37, dx.xz * s, dy.xz * s) * w.y
        + detail.SampleGrad(reef_tw::smpAnisoRepeat, p.xy * s + 0.71, dx.xy * s, dy.xy * s) * w.z;
}

// debrisStoneSurface, style 0.
float3 stone_color(float4 t, float pal, float seed) {
    var col = lerp(float3(0.019607, 0.018478, 0.017389), float3(0.132868, 0.119280, 0.100482), smoothstep(0.12, 0.42, pal));
    col = lerp(col, float3(0.538236, 0.477000, 0.354692), smoothstep(0.5, 0.72, pal));
    col = lerp(col, float3(0.263273, 0.132868, 0.063724), smoothstep(0.88, 0.97, pal));
    col *= hash_stone(seed, 1.7) * 0.3 + 0.85;
    col *= ((t.z - 0.5) * 0.5 + 1.0) * ((t.w - 0.5) * 0.6 + 1.0);
    col *= 1.0 - 0.45 * 0.6 * smoothstep(0.62, 0.85, t.z) * smoothstep(0.45, 0.8, pal);
    let vein = (1.0 - smoothstep(0.0, 0.03, abs(frac(t.w * 7.0 + seed * 3.0) - 0.5))) * step(hash_stone(seed, 5.1), 0.25)
        * (1.0 - smoothstep(0.3, 0.5, pal));
    return lerp(col, float3(0.447988, 0.420033, 0.342392), vein * 0.7);
}

// Shell and coral grit, with a little sea glass.
float3 chip_color(float4 t, float3 p, float seed) {
    let hue = frac(seed * 7.13);
    var chip = lerp(float3(0.868899, 0.827571, 0.748414), float3(0.710566, 0.507079, 0.273838), smoothstep(0.3, 0.45, hue));
    chip = lerp(chip, float3(0.787412, 0.318547, 0.273838), smoothstep(0.58, 0.66, hue));
    chip = lerp(chip, float3(0.295700, 0.132868, 0.063724), smoothstep(0.76, 0.82, hue));
    chip = lerp(chip, float3(0.106539, 0.088982, 0.132868), smoothstep(0.9, 0.95, hue));
    chip *= ((t.w - 0.5) * 0.5 + 1.0) * (sin((p.x + p.z) * 900.0) * 0.06 + 0.97);
    if (frac(seed * 3.71) >= 0.955) {
        let glass = frac(seed * 13.3);
        chip = lerp(float3(0.147319, 0.342392, 0.170645), float3(0.233022, 0.094630, 0.027212), step(0.45, glass));
        chip = lerp(chip, float3(0.603827, 0.673860, 0.638283), step(0.75, glass));
    }
    return chip;
}

[shader("fragment")]
float4 fs(Out i) : SV_Target0 {
    reefPrepare(i.world * 40.0);
    var n = normalize(i.normal);
    let dx = ddx(i.world);
    let dy = ddy(i.world);
    let kind = i.stone.x;
    let seed = i.stone.z;
    let a = abs(n);
    var w = a * a * (a * a);
    w /= w.x + w.y + w.z;
    float3 color;
    var height = 0.0;
    if (kind > 2.5) {
        // terrainRockSurface where it is submerged: blocks, chips and grain, algae film and coralline crusts.
        let mid = triplanar(i.world, dx, dy, w, 1.3);
        let fine = triplanar(i.world, dx, dy, w, 0.35);
        let tone = (0.225 + mid.x * 0.35 + fine.x * 0.2) * 0.9 + (seed - 0.5) * 0.6;
        color = lerp(float3(0.019607, 0.018478, 0.016338), float3(0.073239, 0.066030, 0.057089), smoothstep(0.1, 0.5, tone));
        color = lerp(color, float3(0.195994, 0.174728, 0.147319), smoothstep(0.5, 0.85, tone));
        color = lerp(color, float3(0.162647, 0.112805, 0.073239), smoothstep(0.62, 0.8, mid.w + seed * 0.3) * 0.18);
        color *= smoothstep(0.05, 0.25, mid.x) * 0.15 + 0.85;
        color = lerp(color, lerp(float3(0.033105, 0.059254, 0.010023), float3(0.342392, 0.162647, 0.178870),
            smoothstep(0.45, 0.7, mid.w)), 0.55);
        height = mid.x * 0.03 + fine.x * 0.012;
    } else {
        let tile = clamp(i.stone.w * 4.0, 0.03, 0.3);
        let t = triplanar(i.world, dx, dy, w, tile);
        if (kind > 1.5) {
            color = chip_color(t, i.world, seed);
        } else {
            color = stone_color(t, i.stone.y, seed);
            // Pumice: pale and porous.
            if (frac(seed * 5.17) >= 0.93) {
                color = float3(0.393123, 0.367246, 0.318547) * (1.0 - smoothstep(0.55, 0.8, t.z) * 0.45);
            }
            height = (t.x * 0.6 + t.z * 0.3) * tile * 0.06;
        }
    }
    color *= 0.55; // wet
    // terrainPerturbNormal.
    let dhdx = ddx(height);
    let dhdy = ddy(height);
    let r1 = cross(dy, n);
    let r2 = cross(n, dx);
    let det = dot(dx, r1);
    let ad = abs(det);
    let grad = (r1 * dhdx + r2 * dhdy) * sign(det);
    n = normalize(n * max(ad, 1e-20) - grad * min(1.0, ad * 1.4 / max(length(grad), 1e-20)));
    // Sand drifted against the foot, dark where the stone meets it.
    let foot = i.surface.y;
    color = lerp(color, float3(0.477000, 0.447988, 0.295700), (1.0 - smoothstep(0.0, 0.3, foot)) * smoothstep(-0.2, 0.7, n.y) * 0.6);
    let ao = i.surface.x * (1.0 - 0.5 * (1.0 - smoothstep(0.0, 0.7, foot)));
    reef_tw::StillLight light;
    light.at = i.light_at;
    light.direct = i.light_direct;
    light.ambient = i.light_ambient;
    var shade = 1.0;
    let direct = reef_tw::stillDirect(light, i.world * 40.0, kind < 2.5, shade);
    let sun = max(dot(n, frame.sun.xyz), 0.0) * frame.sun.w * direct * frame.sun_color.rgb;
    var lit = color * (ao * light.ambient * shade + sun * (0.5 + 0.5 * ao) + reef_tw::lamp(i.world * 40.0, n));
    if (frame.wind.y > 0.5) { lit = reef_tw::twHighlightRolloff(lit); }
    return float4(max(lit, float3(0.0)), 1.0);
}

// The coral shadow map (reef_generated.slang vs_shadow): eye_time = window centre (x, z), its height, 1 / width in
// metres; sun = slope (x, z), the water plane in metres.
struct ShadowVary {
    float4 clip : SV_Position;
    [[vk::location(0)]] nointerpolation float strength : TEXCOORD0;
    [[vk::location(1)]] float2 heights : TEXCOORD1;
};

[shader("vertex")]
ShadowVary vs_shadow(Vertex v) {
    let world = place(v, v.origin_radius.w);
    let rise = world.y - frame.sun.z - frame.eye_time.z;
    let at = (world.xz - frame.sun.xy * rise - frame.eye_time.xy) * frame.eye_time.w;
    ShadowVary o = (ShadowVary)0;
    o.clip = float4(at.x * 2.0, at.y * -2.0, 0.5, 1.0);
    o.strength = v.map_ambient.a;
    o.heights = clamp(float2(rise, v.origin_radius.y - frame.sun.z - frame.eye_time.z) + 16.0, float2(0.0), float2(64.0)); // TW_CORAL_SHADOW_BASE
    return o;
}

[shader("fragment")]
float4 fs_shadow(ShadowVary i) : SV_Target0 { return float4(1.0, i.heights, 0.0) * i.strength; }
