// Aurora layer (renderer/aurora.rs).
//
// Every style is a function of view direction and time, drawn a few rows per
// frame into a sky texture and added over whichever sky is active.
//   aurora_curtains  field-line curtains over a 2D footprint map. The method
//                    (footprint extruded up the field lines, height-dependent
//                    emission) follows Lawlor and Genetti, "Interactive Volume
//                    Rendering Aurora on the GPU", WSCG 2011; code is our own.
//   aurora_nimitz    port of "Auroras" by nimitz, see its notice below.
//   aurora_arc       port of a ray-marched northern lights Shadertoy, see below.

static const float PI = 3.14159265;
/// Texels per side of the sky texture (hemispherical octahedral map).
static const float DOME_SIZE = 1024.0;
/// Texels per side of the footprint map.
static const float FOOTPRINT_SIZE = 1024.0;

struct AuroraBake {
    /// Seconds, activity 0..1, height (1 as authored), amount 0..1.
    float4 time_activity;
    /// Linear colour at the lower edge, then 1 to use it and `high` for the style's own colours.
    float4 low;
    /// Linear colour at the top, then ray sharpness 0..1.
    float4 high;
};
[[vk::binding(0,0)]] ConstantBuffer<AuroraBake> bake;
[[vk::binding(1,0)]] Texture2D<float4> footprint;
[[vk::binding(2,0)]] SamplerState footprint_sampler;
[[vk::binding(3,0)]] Texture2D<float4> value_noise;
[[vk::binding(4,0)]] SamplerState value_noise_sampler;

[shader("vertex")]
float4 aurora_bake_vertex(uint index : SV_VulkanVertexID) : SV_Position {
    return float4(index == 1 ? 3.0 : -1.0, index == 2 ? 3.0 : -1.0, 0.0, 1.0);
}

float3 dome_direction(float2 pixel) {
    float2 e = pixel / DOME_SIZE * 2.0 - 1.0;
    float2 h = float2(e.x + e.y, e.x - e.y) * 0.5;
    return normalize(float3(h.x, 1.0 - abs(h.x) - abs(h.y), h.y));
}
float2 dome_uv(float3 d) {
    float2 h = d.xz / (abs(d.x) + abs(d.y) + abs(d.z));
    float2 uv = float2(h.x + h.y, h.x - h.y) * 0.5 + 0.5;
    return clamp(uv, 0.5 / DOME_SIZE, 1.0 - 0.5 / DOME_SIZE);
}

bool recolored() { return bake.low.w > 0.5; }
/// Halves for every step softer than the authored 0.5, doubles for sharper.
float sharpness_scale() { return exp2((bake.high.w - 0.5) * 2.4); }

uint mix_bits(uint3 v) {
    uint h = v.x * 1597334677u ^ v.y * 3812015801u ^ v.z * 2798796415u;
    h = (h ^ (h >> 16)) * 2246822519u;
    h = (h ^ (h >> 13)) * 3266489917u;
    return h ^ (h >> 16);
}
float lattice(int3 cell) { return float(mix_bits(uint3(cell)) >> 8) * (1.0 / 16777216.0); }
float pixel_noise(float2 pixel) {
    return frac(52.9829189 * frac(dot(floor(pixel), float2(0.06711056, 0.00583715))));
}

// ---------------------------------------------------------------- curtains
// Units: 100 km. The lower border of the curtains is at height 1.

/// Value noise in -1..1 with its derivatives in x and y.
float3 noise_xy(float3 p) {
    float3 cell = floor(p), f = p - cell;
    int3 i = int3(cell);
    float3 u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    float2 du = 30.0 * f.xy * f.xy * (f.xy * (f.xy - 2.0) + 1.0);
    float a = lerp(lattice(i), lattice(i + int3(0,0,1)), u.z);
    float b = lerp(lattice(i + int3(1,0,0)), lattice(i + int3(1,0,1)), u.z);
    float c = lerp(lattice(i + int3(0,1,0)), lattice(i + int3(0,1,1)), u.z);
    float d = lerp(lattice(i + int3(1,1,0)), lattice(i + int3(1,1,1)), u.z);
    float k = a - b - c + d;
    float value = a + (b - a) * u.x + (c - a) * u.y + k * u.x * u.y;
    return float3(value * 2.0 - 1.0, 2.0 * du * float2(b - a + k * u.y, c - a + k * u.x));
}
float noise01(float2 p) {
    float2 cell = floor(p), f = p - cell;
    int2 i = int2(cell);
    f = f * f * (3.0 - 2.0 * f);
    return lerp(lerp(lattice(int3(i, 7)), lattice(int3(i + int2(1,0), 7)), f.x),
                lerp(lattice(int3(i + int2(0,1), 7)), lattice(int3(i + int2(1,1), 7)), f.x), f.y);
}
float2 swirl(float2 p, float t) {
    float3 n = noise_xy(float3(p, t));
    return float2(n.z, -n.y);
}

/// The ground plane folded by divergence-free flow: x runs along the curtains,
/// y counts them.
float2 folded(float2 p) {
    float t = bake.time_activity.x, activity = bake.time_activity.y;
    float2 q = p;
    q += swirl(p * 0.33 + 11.3, t * 0.013) * 0.55;
    q += swirl(q * 0.95 + 4.7, t * lerp(0.02, 0.06, activity)) * lerp(0.09, 0.24, activity);
    q += swirl(q * 3.1 - 8.1, t * lerp(0.05, 0.22, activity)) * lerp(0.012, 0.042, activity);
    return float2(q.x, q.y * 0.85 + 0.28 * sin(q.y * 1.15 + 1.3) + 0.12 * sin(q.x * 0.5 + t * 0.02));
}

float2 footprint_uv(float2 p) { return p / (1.0 + length(p)) * 0.5 + 0.5; }

/// Rayed emission, smooth emission, ray height, signed distance to the curtain.
[shader("fragment")]
float4 aurora_footprint(float4 pixel : SV_Position) : SV_Target0 {
    float t = bake.time_activity.x, activity = bake.time_activity.y;
    float2 e = pixel.xy / FOOTPRINT_SIZE * 2.0 - 1.0;
    float r = min(length(e), 0.97);
    float2 p = e / max(length(e), 1e-5) * (r / (1.0 - r));

    const float eps = 0.012;
    float2 q = folded(p);
    float2 gradient = float2(folded(p + float2(eps, 0)).y - q.y, folded(p + float2(0, eps)).y - q.y) / eps;
    float arc = round(q.y);
    float offset = q.y - arc;
    float distance = offset / max(length(gradient), 0.25);

    // Curtains brighten and fade one by one; the distance flips halfway between two, where both are dark.
    float strength = smoothstep(0.22, 0.75, noise01(float2(arc * 5.37 + 0.5, t * lerp(0.012, 0.05, activity) + arc)) + 0.22 * activity + (bake.time_activity.w - 0.5) * 0.9);
    strength *= smoothstep(0.5, 0.34, abs(offset));
    strength *= exp(-pow((p.y - 0.5) / 5.0, 2.0));
    float along = q.x + arc * 17.0;
    float patches = noise01(float2(along * 0.55 - t * 0.02, t * 0.035));
    float surge = noise01(float2(along * 1.4 - t * lerp(0.05, 0.6, activity), t * 0.11 + 3.0));
    float smooth_part = strength * (0.10 + 1.25 * patches * patches) * lerp(1.0, 0.35 + 1.5 * surge, 0.3 + 0.7 * activity);

    float drift = t * lerp(0.05, 0.5, activity);
    float rays = 0.5 * noise01(float2(along * 7.0 + drift, t * 0.35))
        + 0.32 * noise01(float2(along * 19.0 - drift * 1.7, t * 0.6 + 9.0))
        + 0.18 * noise01(float2(along * 47.0 + drift * 2.3, t * 0.9 + 21.0));
    float half_edge = 0.315 / sharpness_scale();
    rays = smoothstep(0.535 - half_edge, 0.535 + half_edge, rays);
    float height = noise01(float2(along * 4.3 - drift * 0.6, t * 0.2 + 33.0));
    return float4(smooth_part * (0.22 + 1.9 * rays * rays), smooth_part, 0.25 * height + 0.75 * rays, distance);
}

[shader("fragment")]
float4 aurora_curtains(float4 pixel : SV_Position) : SV_Target0 {
    const float PLANET = 63.7, FIRST = 0.93, SHEET = 0.022;
    // Heights above the lower border are divided by the ray height; softer rays get a thicker sheet.
    float tall = bake.time_activity.z, LAST = 1.0 + 2.6 * tall;
    float WIDTH = SHEET * max(1.0, 1.0 / sharpness_scale());
    const int STEPS = 76;
    // The magnetic field leans: rays converge beside the zenith, not on it.
    const float2 LEAN = float2(0.07, -0.2);
    float3 d = dome_direction(pixel.xy);
    float3 light = 0.0;
    float h = FIRST;
    float jitter = pixel_noise(pixel.xy);
    for (int i = 0; i < STEPS && h < LAST; i++) {
        float root = sqrt(d.y * d.y + 2.0 * h / PLANET);
        float x = h - 1.0;
        float2 p = PLANET * (root - d.y) * d.xz - LEAN * x;
        float4 f = footprint.SampleLevel(footprint_sampler, footprint_uv(p), 0.0);
        float apart = abs(f.a);
        // Ground distance covered per unit of height.
        float slide = length(d.xz / root - LEAN) + 0.02;
        float step = (max(apart - 2.5 * WIDTH, 0.0) * 0.5 + 0.6 * WIDTH) / slide;
        step = clamp(step, (LAST - h) / float(STEPS - i) * 0.4, 0.035 + 0.13 * max(x, 0.0));
        if (i == 0) step *= 0.25 + 0.75 * jitter;
        // Average the sheet over the step, so a step wider than the sheet does not band.
        float wide = sqrt(WIDTH * WIDTH + 0.5 * step * step * slide * slide);
        float sheet = exp(-(apart * apart) / (wide * wide)) * (SHEET / wide);
        float veil = 0.022 * exp(-apart * 11.0);

        x = x > 0.0 ? x / tall : x;
        float rise = smoothstep(-0.05, 0.05, x), up = max(x, 0.0);
        float green = rise * exp(-up / (0.10 + 0.42 * f.b));
        float red = smoothstep(0.15, 1.1, x) * exp(-pow((x - 1.15) / 0.85, 2.0));
        float violet = smoothstep(0.1, 0.5, x) * exp(-pow((x - 0.55) / 0.5, 2.0));
        float fringe = exp(-pow((x + 0.03) / 0.035, 2.0));
        float3 rayed = float3(0.13, 1.0, 0.30) * green
            + float3(0.30, 0.10, 0.85) * (0.10 * violet)
            + float3(0.95, 0.10, 0.22) * (0.05 * red)
            + float3(0.50, 0.12, 0.48) * (fringe * min(f.r, 1.5));
        float3 spread = float3(0.08, 1.0, 0.45) * green + float3(0.9, 0.08, 0.16) * (0.09 * red);
        if (recolored()) {
            float3 body = lerp(bake.low.rgb, bake.high.rgb, smoothstep(0.05, 0.60, up)) * green;
            rayed = body + bake.high.rgb * (0.12 * violet + 0.06 * red)
                + (bake.low.rgb + bake.high.rgb) * (0.3 * fringe * min(f.r, 1.5));
            spread = body;
        }
        light += (rayed * (f.r * sheet) + spread * (f.g * veil)) * (step / root);
        h += step;
    }
    // Longer air paths near the horizon.
    light *= exp(-0.10 / (d.y + 0.06));
    return float4(light * 11.0, 1.0);
}

// ---------------------------------------------------------------- nimitz
// "Auroras" by nimitz, 2017 (twitter: @stormoid)
// Creative Commons Attribution-NonCommercial-ShareAlike 3.0 Unported
// https://creativecommons.org/licenses/by-nc-sa/3.0/
// Contact the author for other licensing options. This adaptation retains
// those terms. Changes: Slang syntax, sky-texture pixels, additive output.

float2 turn(float2 p, float a) { float c = cos(a), s = sin(a); return float2(c * p.x + s * p.y, c * p.y - s * p.x); }
float tri(float x) { return clamp(abs(frac(x) - 0.5), 0.01, 0.49); }
float2 tri2(float2 p) { return float2(tri(p.x) + tri(p.y), tri(p.y + tri(p.x))); }
float triNoise2d(float2 p, float2 spin) {
    float z = 1.8, z2 = 2.5, rz = 0.0;
    p = turn(p, p.x * 0.06);
    float2 bp = p;
    for (int i = 0; i < 5; i++) {
        float2 dg = tri2(bp * 1.85) * 0.75;
        dg = float2(spin.x * dg.x + spin.y * dg.y, spin.x * dg.y - spin.y * dg.x);
        p -= dg / z2;
        bp *= 1.3;
        z2 *= 0.45;
        z *= 0.42;
        p *= 1.21 + (rz - 1.0) * 0.02;
        rz += tri(p.x + tri(p.y)) * z;
        p = -float2(0.95534 * p.x + 0.29552 * p.y, 0.95534 * p.y - 0.29552 * p.x);
    }
    return clamp(1.0 / pow(rz * 29.0, 1.3), 0.0, 0.55);
}
[shader("fragment")]
float4 aurora_nimitz(float4 pixel : SV_Position) : SV_Target0 {
    float3 rd = dome_direction(pixel.xy);
    float3 ro = float3(0.0, 0.0, -6.7);
    float angle = fmod(bake.time_activity.x * 0.06, 2.0 * PI);
    float2 spin = float2(cos(angle), sin(angle));
    float grain = pixel_noise(pixel.xy);
    float4 col = 0.0, average = 0.0;
    for (float i = 0.0; i < 50.0; i++) {
        float of = 0.006 * grain * smoothstep(0.0, 15.0, i);
        float pt = (0.8 + pow(i, 1.4) * 0.002 * bake.time_activity.z - ro.y) / (rd.y * 2.0 + 0.4) - of;
        float3 bpos = ro + pt * rd;
        float rzt = triNoise2d(bpos.zx, spin);
        float3 tint = sin(1.0 - float3(2.15, -0.5, 1.2) + i * 0.043) * 0.5 + 0.5;
        // The sum is display-encoded, so the palette is too.
        if (recolored()) tint = pow(lerp(bake.low.rgb, bake.high.rgb, smoothstep(4.0, 32.0, i)), 1.0 / 2.2);
        float4 col2 = float4(tint * rzt, rzt);
        average = lerp(average, col2, 0.5);
        col += average * exp2(-i * 0.065 - 2.5) * smoothstep(0.0, 5.0, i);
    }
    col *= clamp(rd.y * 15.0 + 0.4, 0.0, 1.0) * 1.8;
    // The original writes display values; the layer is linear light.
    return float4(pow(smoothstep(0.0, 1.5, col.rgb), 2.2), 1.0);
}

// ---------------------------------------------------------------- arc
// "Ray marched northern lights over a field of snow before dawn" (Shadertoy),
// published without its own licence, so Shadertoy's default applies:
// Creative Commons Attribution-NonCommercial-ShareAlike 3.0 Unported
// https://creativecommons.org/licenses/by-nc-sa/3.0/
// 3D noise: https://www.shadertoy.com/view/4sfGzS
// 1D noise: https://www.shadertoy.com/view/lt3BWM
// This adaptation retains those terms. Changes: Slang syntax, the aurora only,
// twice the steps with fixed instead of per-frame dithering.

static const float ARC_STEPS = 64.0;
static const float ARC_START = 50.0;
static const float ARC_HEIGHT = 75.0;

float getGlow(float dist, float radius, float intensity) { return pow(radius / max(dist, 1e-7), intensity); }
float arc_noise(float3 x) {
    float3 i = floor(x), f = x - i;
    f = f * f * (3.0 - 2.0 * f);
    float2 uv = i.xy + float2(37.0, 17.0) * i.z + f.xy;
    float2 rg = value_noise.SampleLevel(value_noise_sampler, (uv + 0.5) / 256.0, 0.0).yx;
    return lerp(rg.x, rg.y, f.z);
}
float arc_fbm(float3 pos) {
    float sum = 0.0, weights = 0.0, weight = 1.0, frequency = 1.0;
    for (int octave = 0; octave < 3; octave++) {
        // The original applies the frequency twice.
        sum += (1.0 - abs(arc_noise(pos * frequency * frequency))) * weight;
        weights += weight;
        weight *= 0.5;
        frequency *= 2.0;
    }
    return clamp(sum / weights, 0.0, 1.0);
}
float arc_hash(float p) {
    float3 p3 = frac(float3(p, p, p) * 0.1031);
    p3 += dot(p3, p3.yzx + 19.19);
    return frac((p3.x + p3.y) * p3.z);
}
float arc_grad(float hash, float p) { return (int(1e4 * hash) & 1) == 0 ? p : -p; }
float perlinNoise1D(float p) {
    float i = floor(p), f = p - i, w = f * f * f * (f * (6.0 * f - 15.0) + 10.0);
    return lerp(arc_grad(arc_hash(i), f), arc_grad(arc_hash(i + 1.0), f - 1.0), w) * 2.0;
}
float getAuroraDensity(float3 position) {
    float speed = bake.time_activity.x * 0.5;
    float above = (position.y - ARC_START) / bake.time_activity.z;
    float h = above / ARC_HEIGHT;
    float3 pos = 0.042 * float3(position.x, 2.0 * speed, 0.225 * position.z + speed * 0.5);
    pos.x += 0.3 * h + 5.5 * cos(0.005 * position.z);
    pos.x += 0.02 * perlinNoise1D(0.1 * position.z + speed * 2.0);
    float noise = arc_fbm(pos);
    float3 a = float3(noise, above * 0.006 + 0.48, noise);
    a.y += 0.015 * perlinNoise1D(speed + pos.z);
    a.y += 0.015 * perlinNoise1D(-2.0 * speed + pos.z);
    return max(0.0, getGlow(length(a), 0.7, 10.0) * cos(0.13 * pos.x));
}
[shader("fragment")]
float4 aurora_arc(float4 pixel : SV_Position) : SV_Target0 {
    float3 dir = dome_direction(pixel.xy);
    float thickness = ARC_HEIGHT * bake.time_activity.z;
    float3 bottom = recolored() ? bake.low.rgb : float3(0.35, 1.0, 0.01), top = recolored() ? bake.high.rgb : float3(0.5, 0.0, 0.2);
    float3 org = float3(0.0, 10.0, 0.0) + dir * 10.0;
    float3 low = (float3(-250.0, ARC_START, -500.0) - org) / dir;
    float3 high = (float3(250.0, ARC_START + thickness, 500.0) - org) / dir;
    float3 t1 = min(low, high), t2 = max(low, high);
    float near = max(max(t1.x, t1.y), t1.z), far = min(min(t2.x, t2.y), t2.z);
    if (near <= 0.0 || near >= far) return float4(0.0, 0.0, 0.0, 1.0);
    float stride = (far - near) / ARC_STEPS;
    float dist = near + stride * pixel_noise(pixel.xy);
    float3 col = 0.0;
    for (float i = 0.0; i < ARC_STEPS; i++) {
        float3 p = org + dir * dist;
        col += getAuroraDensity(p) * lerp(bottom, top, (p.y - ARC_START) / thickness);
        dist += stride;
    }
    col *= 0.015 * stride;
    // ACESFilm, as the original.
    return float4(clamp((col * (2.51 * col + 0.03)) / (col * (2.43 * col + 0.59) + 0.14), 0.0, 1.0), 1.0);
}
