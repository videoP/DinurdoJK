#ifndef DJK_WATER_GLOW
#define DJK_WATER_GLOW
// r_waterGlow: glowing plankton where the water moves at night. Shared by the Tidewater ocean (TW_GLOW) and the
// lakes (LAKE_GLOW). Needs nothing from its host.
//
// The sparks, the patchy waterline and the lines rolling in from deep water come from the Bioluminescent look of
// wobble-fx/stylized-water (docs/pond.mjs, surface.mjs, looks.mjs), MIT License, Copyright (c) 2026 dxu
// https://github.com/dxu/wobble-fx - see release-licenses/wobble-fx-MIT.txt
// Its pond is a few units wide: one of them is WATER_GLOW_UNIT metres here.
static const float WATER_GLOW_UNIT = 8.0;
// Water depth (m) that the glowing waterline reaches out to.
static const float WATER_GLOW_EDGE = 0.3;
// The look's foam tint #2f9bff and ripple tint #1fa2ff, as linear light.
static const float3 WATER_GLOW_FOAM = float3(0.028, 0.328, 1.0);
static const float3 WATER_GLOW_RIPPLE = float3(0.014, 0.361, 1.0);
// The demo adds display values; this is the share that suits adding light.
static const float WATER_GLOW_GAIN = 0.6;

float2 waterGlowHash(float2 p) {
    float3 q = frac(float3(p.xyx) * float3(0.1031, 0.1030, 0.0973));
    q += dot(q, q.yzx + 33.33);
    return frac((q.xx + q.yz) * q.zy);
}
float waterGlowNoise(float2 p) {
    float2 i = floor(p), f = p - i;
    f = f * f * (3.0 - 2.0 * f);
    return lerp(lerp(waterGlowHash(i).x, waterGlowHash(i + float2(1.0, 0.0)).x, f.x),
        lerp(waterGlowHash(i + float2(0.0, 1.0)).x, waterGlowHash(i + float2(1.0, 1.0)).x, f.x), f.y);
}
// Points that blink on their own. `footprint`: a pixel's size in x. Too small to see, they become their average.
float waterGlowSparks(float2 x, float footprint, float time) {
    static const float SCALES[3] = { 21.0, 43.0, 88.0 };
    static const float AVERAGE = 0.137;
    float sum = 0.0;
    [ForceUnroll]
    for (int i = 0; i < 3; i++) {
        float size = max(0.16, 1.7 * footprint * SCALES[i]);
        float blurred = smoothstep(0.5, 1.4, size);
        if (blurred >= 1.0) { sum += AVERAGE; continue; }
        float2 p = x * SCALES[i] + float(i) * 7.0, cell = floor(p), pick = waterGlowHash(cell);
        float2 d = p - cell - 0.5 - 0.64 * (pick - 0.5);
        float wave = 0.5 + 0.5 * sin(time * (1.5 + 3.0 * pick.x) + 40.0 * pick.y);
        float blink = (0.35 + 0.65 * wave * wave) * step(0.45, pick.y);
        sum += lerp(blink * 3.4 * exp(-dot(d, d) / (size * size * 0.4)), AVERAGE, blurred);
    }
    return sum;
}

// Light the water gives off at `at` (m). `footprint`: a pixel's size there (m). `depth`: water over the bed (m).
// `foam`: 0..1, whatever froths. `slope`: of the waves a mover has made.
float3 waterGlow(float2 at, float footprint, float depth, float foam, float slope, float time) {
    float2 x = at / WATER_GLOW_UNIT;
    float deep = depth / WATER_GLOW_UNIT;
    float soft = min(fwidth(deep / 0.15), 1.0) + 0.01;
    float lit = saturate(foam);
    float near = 1.0 - smoothstep(0.16, 0.42, deep);
    if (near > 0.0) {
        // The waterline, in patches.
        float patchy = smoothstep(0.40, 0.74, waterGlowNoise(x * 1.3 + 3.0) + 0.3 * (waterGlowNoise(x * 5.0 + 0.12 * time) - 0.5));
        float wobble = 0.35 * (waterGlowNoise(x * 5.0 + 0.5 * time + 11.0) - 0.5);
        float edge = patchy * (1.0 - smoothstep(0.1, 1.0, depth / (WATER_GLOW_EDGE * (0.35 + 0.65 * patchy)) + wobble));
        // Lines that roll in from deep water and thin out near land.
        float bed = deep + 0.05 * (waterGlowNoise(x * 2.3 + 0.1 * time) - 0.5);
        float lap = frac(bed / 0.15 + 0.11 * time);
        float width = 0.17 * near * near * smoothstep(0.22, 0.5, waterGlowNoise(x * 3.1 - 0.07 * time) + 0.3 * near);
        float rolling = (1.0 - smoothstep(width - soft, width + soft, abs(lap - 0.5))) * step(0.004, width);
        lit = max(lit, max(edge, 0.35 * rolling * (1.0 - smoothstep(0.2, 0.5, soft))));
    }
    float moved = smoothstep(0.04, 0.30, slope);
    if (max(lit, moved) < 0.004) { return float3(0.0, 0.0, 0.0); }
    float sparks = waterGlowSparks(x * 1.3 + 5.0, 1.3 * footprint / WATER_GLOW_UNIT, time);
    float foam_grain = lerp(1.0, min(1.2, 0.1 + 0.9 * sparks), 0.72);
    float ripple_grain = lerp(1.0, 0.2 + sparks, 0.85);
    return WATER_GLOW_GAIN * (WATER_GLOW_FOAM * (1.6 * lit * foam_grain) + WATER_GLOW_RIPPLE * (1.7 * moved * ripple_grain));
}
#endif
