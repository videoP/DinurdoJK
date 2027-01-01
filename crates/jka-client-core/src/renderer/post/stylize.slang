// Drawn looks over the finished scene, before the HUD (r_stylize).
// DJK_PIXELATED or DJK_UKIYOE picks the look, so neither pays for the other.
//
// The outline, palette search, dither, 32-color palette and paper come from
// wobble-fx/stylized-water (docs/finish.mjs), MIT License, Copyright (c) 2026 dxu
// https://github.com/dxu/wobble-fx - see release-licenses/wobble-fx-MIT.txt
// The demo draws flat materials. Here the materials keep their textures, so the
// woodblock look first flattens them with a Kuwahara filter.

struct Params {
    float4 output; // xy size in pixels, zw 1 / size
    float4 depth;  // xy size in pixels, z near plane, w line reach in output pixels
    float4 ink;    // x palette, y dither, z outline, w 1 = the scene texture reads as linear light
    float4 look;   // x pixel cell or brush spacing in output pixels, y paper, zw 1 / size of the squares texture
};

[[vk::binding(0, 0)]] ConstantBuffer<Params> params;
[[vk::binding(1, 0)]] Texture2D<float4> scene; // in fs_main: what fs_squares wrote
[[vk::binding(2, 0)]] SamplerState scene_sampler;
#ifdef DJK_MSAA_DEPTH
[[vk::binding(3, 0)]] DepthTexture2DMS scene_depth;
#else
[[vk::binding(3, 0)]] DepthTexture2D scene_depth;
#endif

[shader("vertex")]
float4 vs_main(uint index : SV_VertexID) : SV_Position {
    float2 uv = float2(float((index << 1) & 2), float(index & 2));
    return float4(uv * float2(2.0, -2.0) + float2(-1.0, 1.0), 0.0, 1.0);
}

float3 to_linear(float3 c) {
    return lerp(c / 12.92, pow((c + 0.055) / 1.055, float3(2.4)), step(float3(0.04045), c));
}
float3 to_display(float3 c) {
    return lerp(c * 12.92, 1.055 * pow(c, float3(1.0 / 2.4)) - 0.055, step(float3(0.0031308), c));
}
// The looks work on display values, as the palettes are written.
float3 picture(float2 uv) {
    float3 color = saturate(scene.SampleLevel(scene_sampler, uv, 0.0).rgb);
    return params.ink.w > 0.5 ? to_display(color) : color;
}
float4 finish(float3 color) {
    color = saturate(color);
    return float4(params.ink.w > 0.5 ? to_linear(color) : color, 1.0);
}

// Reverse Z: near / distance, 0 on the sky.
float depth_at(float2 uv) {
    int2 size = int2(params.depth.xy);
    int2 pixel = clamp(int2(floor(uv * params.depth.xy)), int2(0, 0), size - int2(1, 1));
#ifdef DJK_MSAA_DEPTH
    return scene_depth.Load(pixel, 0);
#else
    return scene_depth.Load(int3(pixel, 0));
#endif
}

// Depth in the buffer is straight across any flat surface, however steep. It
// bends only at a fold or a silhouette, which is where a line belongs. The sky
// has no depth, so the line around something in front of it lies on the sky side.
float outline_at(float2 uv) {
    float2 reach = params.depth.w * params.output.zw;
    float c = depth_at(uv);
    float l = depth_at(uv - float2(reach.x, 0.0)), r = depth_at(uv + float2(reach.x, 0.0));
    float u = depth_at(uv - float2(0.0, reach.y)), d = depth_at(uv + float2(0.0, reach.y));
    float bend = max(0.0, l + r - 2.0 * c) + max(0.0, u + d - 2.0 * c);
    // Far geometry would fill with ink: its folds are closer together than a line is wide.
    float distance = params.depth.z / max(max(c, max(max(l, r), max(u, d))), 1e-7);
    return smoothstep(0.05, 0.14, bend / max(c, 1e-7)) * (1.0 - smoothstep(4000.0, 12000.0, distance));
}

float ink_distance(float3 color, float3 ink) {
    float3 d = color - ink;
    return dot(d * d, float3(2.0, 4.0, 3.0));
}

#ifdef DJK_PIXELATED
static const uint INK_COUNT = 32;
static const uint INKS[32] = {
    0x0f1230, 0x1b2350, 0x23396f, 0x275ca8, 0x2f86d6, 0x56b4f0, 0x9adcf8, 0xdff6ff,
    0x0b4f66, 0x0f7f8c, 0x18b0a6, 0x4fd8bd, 0xa8f0d0, 0x1d4a34, 0x2f7a3f, 0x62a83f, 0xb0d45a,
    0x6b4a35, 0xa3744a, 0xd3a463, 0xf0cf8a, 0xfbeebc, 0x3a3f55, 0x5d6680, 0x8d99ac, 0xc2ccd4, 0xffffff,
    0x5a1420, 0xa3261f, 0xe2461b, 0xff8b3d, 0xfff1d0,
};
static const float CHECKER[16] = {
    0.0, 8.0, 2.0, 10.0, 12.0, 4.0, 14.0, 6.0, 3.0, 11.0, 1.0, 9.0, 15.0, 7.0, 13.0, 5.0,
};
#else
static const uint INK_COUNT = 20;
// The demo's woodblock colors, then browns, a green and a dark red for what its pond lacks.
static const uint INKS[20] = {
    0x14233f, 0x12386e, 0x2d5f8c, 0x4a6d8c, 0x4d86a8, 0x6f9fc0, 0xa9c3b6, 0x8e9a8c,
    0x8a9c63, 0xe3c48a, 0xf0dfb4, 0xf6e3bb, 0xf7edd3, 0xdc4a30, 0xe2694a,
    0x46563a, 0x4a3328, 0x8a5a3c, 0xb98a5a, 0x7a2a22,
};
#endif
float3 ink(uint index) {
    uint hex = INKS[index];
    return float3(float((hex >> 16) & 255u), float((hex >> 8) & 255u), float(hex & 255u)) / 255.0;
}

#ifdef DJK_PIXELATED
// One texel per square: every pixel in a square has the same color, so it is
// worked out once. fs_main then only enlarges.
[shader("fragment")]
float4 fs_squares(float4 clip : SV_Position) : SV_Target0 {
    float cell = params.look.x;
    float2 square = floor(clip.xy);
    float2 center = (square + 0.5) * cell;
    float2 uv = center * params.output.zw;
    // Four filtered taps cover the square, so small details crawl less as the camera moves.
    float2 quarter = 0.25 * cell * params.output.zw;
    float3 color = 0.25 * (picture(uv + quarter) + picture(uv - quarter)
        + picture(uv + quarter * float2(1.0, -1.0)) + picture(uv + quarter * float2(-1.0, 1.0)));
    color = lerp(color, ink(0), params.ink.z * outline_at(uv));
    uint2 at = uint2(square) & 3u;
    float3 spread = color + (CHECKER[at.x + 4u * at.y] / 15.0 - 0.5) * 0.2 * params.ink.y;
    float3 best = color;
    float least = 1e9;
    // Unrolled, the colors are constants instead of a table read per step.
    [ForceUnroll]
    for (uint i = 0u; i < INK_COUNT; i++) {
        float far = ink_distance(spread, ink(i));
        if (far < least) { least = far; best = ink(i); }
    }
    return finish(lerp(color, best, params.ink.x));
}

[shader("fragment")]
float4 fs_main(float4 clip : SV_Position) : SV_Target0 {
    return scene.Load(int3(int2(clip.xy / params.look.x), 0));
}
#else
float grain(float2 p) {
    float2 i = floor(p), s = smoothstep(0.0, 1.0, frac(p));
    float4 n = frac(sin(float4(0.0, 1.0, 57.0, 58.0) + dot(i, float2(1.0, 57.0))) * 43758.5453);
    return lerp(lerp(n.x, n.y, s.x), lerp(n.z, n.w, s.x), s.y);
}

// Kuwahara: the calmest of the four 3x3 corners around a pixel wins. It removes
// texture detail and keeps edges. Weighting instead of picking avoids flicker.
// The corners are the same square in four places, so fs_squares works each one
// out once (rgb mean, a variance) and the look reads four of them: 9 picture
// samples per brush texel and 4 reads per pixel, where one pass took 25.
[shader("fragment")]
float4 fs_squares(float4 clip : SV_Position) : SV_Target0 {
    float2 uv = clip.xy * params.look.zw;
    float2 spacing = params.look.x * params.output.zw;
    float3 sum = float3(0.0);
    float square = 0.0;
    [ForceUnroll]
    for (int i = 0; i < 9; i++) {
        float3 c = picture(uv + float2(float(i % 3 - 1), float(i / 3 - 1)) * spacing);
        sum += c;
        square += dot(c, c);
    }
    float3 mean = sum / 9.0;
    return float4(mean, max(0.0, square / 9.0 - dot(mean, mean)));
}
float3 brush(float2 uv) {
    float2 spacing = params.look.x * params.output.zw;
    float3 color = float3(0.0);
    float weights = 0.0;
    [ForceUnroll]
    for (int k = 0; k < 4; k++) {
        float4 corner = scene.SampleLevel(scene_sampler, uv + float2(float(k & 1) * 2.0 - 1.0, float(k >> 1) * 2.0 - 1.0) * spacing, 0.0);
        float weight = 1.0 / ((corner.a + 0.0004) * (corner.a + 0.0004));
        color += corner.rgb * weight;
        weights += weight;
    }
    return color / weights;
}

[shader("fragment")]
float4 fs_main(float4 clip : SV_Position) : SV_Target0 {
    float2 uv = clip.xy * params.output.zw;
    float3 color = brush(uv);
    float3 best = color, second = color;
    float least = 1e9, next = 1e9;
    // Unrolled, the colors are constants instead of a table read per step.
    [ForceUnroll]
    for (uint i = 0u; i < INK_COUNT; i++) {
        float3 candidate = ink(i);
        float far = ink_distance(color, candidate);
        if (far < least) { next = least; second = best; least = far; best = candidate; }
        else if (far < next) { next = far; second = candidate; }
    }
    // Two inks meet halfway on their border, which smooths the edge between them.
    float settled = saturate((next - least) / max(0.12 * (next + least), 1e-6));
    color = lerp(color, lerp(0.5 * (best + second), best, settled), params.ink.x);
    color = lerp(color, ink(0), params.ink.z * outline_at(uv));
    float paper = params.look.y;
    if (paper <= 0.0) { return finish(color); }
    float2 sheet = uv * float2(params.output.x * params.output.w, 1.0);
    float wood = 0.6 * grain(sheet * float2(3.0, 150.0) + 2.0 * grain(sheet * float2(2.0, 9.0)))
        + 0.4 * grain(sheet * float2(7.0, 420.0));
    float fiber = grain(sheet * 430.0);
    color = lerp(color, float3(0.96, 0.90, 0.77), paper * (0.05 + 0.11 * smoothstep(0.52, 0.95, wood)
        + 0.13 * smoothstep(0.62, 1.0, fiber)));
    color *= 1.0 - paper * 0.05 * grain(sheet * 260.0);
    return finish(color);
}
#endif
