// DJK_ROW_MAJOR
// Deep snow tracks: wobble-fx's snow (https://github.com/dxu/wobble-fx, MIT, (c) 2026 dxu; renderer/deep_snow/
// LICENSE-wobble-fx.txt), snow/docs/snow/{tracks,field,light,crystals}.mjs and noise.mjs. Metres, as there; x and z of
// render space are its x and z.
// Ours: the map wraps around a window that follows the player, its snow comes from the raised world mesh instead of
// drifts, spots without snow take no part, and nothing is pressed below the ground. Left out: its layer
// switches, tree shade, and the second blur of the glow (narrower than one of our light cells).

struct Params {
    float4 window; // first cell x, z; cells across; metres per cell
    float4 sun;    // toward the sun; w: how soft its shadows get with distance
    float4 misc;   // bury amount, shapes, wind x, z
    float4 raster; // highest snow taken into the map (metres), 0, 0, 0
    // Each shape's way from start to end, with its radius. A boot has radius -1 for the right foot and -2 for
    // the left, and which way it points at the end.
    float4 starts[24];
    float4 ends[24];
};
[[vk::binding(0, 0)]] ConstantBuffer<Params> params : register(b0, space0);
[[vk::binding(1, 0)]] SamplerState wrapping : register(s1, space0);
// r: height change in metres, g: packed, b: loose.
[[vk::binding(2, 0)]] Texture2D<float4> tracks : register(t2, space0);
// r: height of the untouched snow, g: how high it stands over the ground. Below NO_SNOW: none here.
[[vk::binding(3, 0)]] Texture2D<float4> untouched : register(t3, space0);
[[vk::binding(4, 0)]] Texture2D<float4> clods : register(t4, space0);
// r: height with the tracks, g: without.
[[vk::binding(5, 0)]] Texture2D<float4> heights : register(t5, space0);
// Slope of what the tracks added, packed, loose.
[[vk::binding(6, 0)]] Texture2D<float4> detail : register(t6, space0);

static const float NO_SNOW = -5000.0;
static const float SOAK = 0.0028;

struct Full { float4 position : SV_Position; };
[shader("vertex")]
Full vs_full(uint id : SV_VulkanVertexID) {
    Full o;
    o.position = float4(float2(float((id << 1u) & 2u), float(id & 2u)) * 2.0 - 1.0, 0.0, 1.0);
    return o;
}

// ---- The window. Cell c of the world is texel c mod N.
int2 wrap_cell(int2 c, int n) { return ((c % n) + n) % n; }
int2 window_first() { return int2(params.window.xy); }
int window_cells() { return int(params.window.z); }
int2 world_cell(float2 pixel, int2 first, int n) { return first + wrap_cell(int2(pixel) - first, n); }
float2 cell_middle(int2 c, float size) { return (float2(c) + 0.5) * size; }
bool outside_window(float2 p) {
    let low = params.window.xy * params.window.w;
    let high = low + params.window.z * params.window.w;
    return any(p < low) || any(p > high);
}

// ---- noise.mjs. `scramble` is lowbias32 by Chris Wellons (public domain).
uint scramble(uint x) { x ^= x >> 16u; x *= 0x7feb352du; x ^= x >> 15u; x *= 0x846ca68bu; return x ^ (x >> 16u); }
uint cell_seed(int2 c) { return scramble(uint(c.x) + scramble(uint(c.y) + 0x9e3779b9u)); }
float random(inout uint seed) { seed = scramble(seed + 0x9e3779b9u); return float(seed >> 8u) / 16777216.0; }
// Ken Perlin's gradient noise with the smoother blend he gave it in 2002.
float wave(float2 p) {
    let c = int2(floor(p));
    let f = frac(p);
    let blend = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    float corner[4];
    for (int i = 0; i < 4; i++) {
        let step = int2(i & 1, i >> 1);
        uint seed = cell_seed(c + step);
        let angle = 6.2831853 * random(seed);
        corner[i] = dot(float2(cos(angle), sin(angle)), f - float2(step));
    }
    return 1.5 * lerp(lerp(corner[0], corner[1], blend.x), lerp(corner[2], corner[3], blend.x), blend.y);
}
float layered(float2 p, int count) {
    float sum = 0.0;
    float share = 0.5;
    for (int i = 0; i < count; i++) {
        sum += share * wave(p);
        p = float2(1.62 * p.x - 1.18 * p.y, 1.18 * p.x + 1.62 * p.y) + 17.3;
        share *= 0.5;
    }
    return sum;
}
float dither(float2 pixel) { return frac(52.9829189 * frac(dot(pixel, float2(0.06711056, 0.00583715)))); }

// ---- The untouched snow: the raised triangles seen from above.
struct Ground { float4 position : SV_Position; [[vk::location(0)]] float2 value : TEXCOORD0; [[vk::location(1)]] nointerpolation uint triangle : TEXCOORD1; };
struct Spot { float4 value : SV_Target0; uint triangle : SV_Target1; };
[shader("vertex")]
Ground vs_ground([[vk::location(0)]] float4 corner : POSITION, uint copy : SV_VulkanInstanceID, uint id : SV_VulkanVertexID) {
    // The window straddles up to four tiles of the wrapped map: one copy for each.
    let n = params.window.z;
    let tile = floor(params.window.xy / n) + float2(float(copy & 1u), float(copy >> 1u));
    let at = corner.xz / (params.window.w * n) - tile;
    Ground o;
    // Highest on top, whatever order the triangles come in.
    o.position = float4(at.x * 2.0 - 1.0, 1.0 - at.y * 2.0, saturate(0.5 + corner.y / 8000.0), 1.0);
    o.value = corner.yw;
    // Its place in the list the world shaders read, from 1.
    o.triangle = id / 3u + 1u;
    return o;
}
[shader("fragment")]
Spot fs_ground(Ground input) {
    if (input.value.x > params.raster.x) { discard; }
    Spot o;
    o.value = float4(input.value, 0.0, 0.0);
    o.triangle = input.triangle;
    return o;
}

[shader("fragment")]
Spot fs_none(Full input) {
    Spot o;
    o.value = float4(-10000.0, 0.0, 0.0, 0.0);
    o.triangle = 0u;
    return o;
}
[shader("fragment")]
float4 fs_zero(Full input) : SV_Target0 { return float4(0.0); }

// ---- tracks.mjs: pressing.
// How far a boot sole reaches at a spot: below zero is inside it.
float sole(float2 q) {
    let toe = length(float2(q.x - 0.006 * (1.0 - q.y * 6.0), max(0.0, abs(q.y - 0.062) - 0.045))) - 0.048;
    let heel = length(float2(q.x, max(0.0, abs(q.y + 0.098) - 0.018))) - 0.036;
    let arch = max(abs(q.x) - 0.027, abs(q.y + 0.03) - 0.06);
    return min(min(toe, heel), arch);
}

[shader("fragment")]
float4 fs_press(Full input) : SV_Target0 {
    let pixel = int2(input.position.xy);
    let p = cell_middle(world_cell(input.position.xy, window_first(), window_cells()), params.window.w);
    float4 track = tracks.Load(int3(pixel, 0));
    let ground = untouched.Load(int3(pixel, 0)).rg;
    if (ground.x < NO_SNOW) { return float4(0.0); }
    let base = ground.x;
    float height = base + track.r;
    let rough = 0.30 + 1.15 * smoothstep(-0.5, 0.6, layered(p * 3.6, 3)) + 0.30 * layered(p * 11.0, 3);
    let count = int(params.misc.y);
    for (int i = 0; i < count; i++) {
        let a = params.starts[i].xyz;
        let b = params.ends[i].xyz;
        let radius = params.starts[i].w;
        if (radius < 0.0) {
            // A boot: flat, with a tread, pressed straight down.
            let c = cos(params.ends[i].w);
            let s = sin(params.ends[i].w);
            let d = p - a.xz;
            float2 q = float2(c * d.x - s * d.y, s * d.x + c * d.y);
            if (radius < -1.5) { q.x = -q.x; }
            // Powder never breaks along a clean line. The toe drags some out in front as it leaves.
            let edge = sole(q) + 0.006 * wave(p * 13.0) + 0.0012 * wave(p * 41.0);
            let ahead = smoothstep(0.0, 0.16, q.y);
            let tread = 0.006 * smoothstep(0.0, 0.5, sin(q.y * 260.0 + 2.2 * abs(q.x) * 60.0)) * (1.0 - smoothstep(-0.010, 0.0, edge));
            let floor1 = a.y + tread + 0.05 * q.y;
            if (edge < 0.0 && height > floor1) {
                track.g = max(track.g, smoothstep(0.0, 0.05, height - floor1));
                height = lerp(height, floor1, 1.0 - smoothstep(-0.016, 0.0, edge));
            } else if (edge < 0.13 && edge > 0.0) {
                let outward = edge / (0.026 + 0.022 * ahead);
                float ragged = 0.25 + 0.55 * min(1.7, rough * rough) + 0.7 * max(0.0, layered(p * 34.0, 2));
                // The pushed-up snow thins out, more in some places than in others.
                ragged *= 1.0 - smoothstep(0.035, 0.13, edge + 0.03 * layered(p * 9.0, 2));
                height += (0.007 + 0.009 * ahead) * outward * exp(1.0 - outward) * ragged;
                track.b = min(1.0, track.b + 0.60 * exp(-outward * 0.7) * ragged);
            }
            continue;
        }
        // The nearest point on the way from start to end, and the ball's underside there.
        let way = b.xz - a.xz;
        let along = clamp(dot(p - a.xz, way) / max(dot(way, way), 1e-9), 0.0, 1.0);
        let middle = lerp(a, b, along);
        // The edge of the trench wanders a little, however straight the ball rolls.
        float d = distance(p, middle.xz);
        d += 0.06 * layered(p * 3.1, 3) * smoothstep(0.45, 0.95, d / radius);
        let moved = length(way);
        let dropped = max(0.0, a.y - b.y);
        let deep = max(0.0, base - (b.y - radius));
        let lip = max(0.0, radius - deep);
        let mouth = sqrt(max(1e-6, radius * radius - lip * lip));
        if (d < radius) {
            let under = middle.y - sqrt(max(0.0, radius * radius - d * d));
            if (height > under) {
                track.g = max(track.g, 0.35 * smoothstep(0.0, 0.06, height - under));
                track.b *= 0.82;
                height = under;
            }
        }
        // Part of what it pushes away gets squeezed smaller. The rest piles up beside it.
        let outward = (d - mouth * 0.96) / (0.012 + mouth * 0.54);
        if (outward > 0.0 && outward < 6.0 && deep > 0.002) {
            let pile = outward * exp(1.0 - outward) * max(0.0, rough);
            let share = deep * moved / (2.0 * mouth) * 0.17 + dropped * 0.26;
            height += pile * share;
            track.b = min(1.0, track.b + pile * share * 40.0);
        }
    }
    track.r = max(height - base, -ground.y);
    return track;
}

// ---- tracks.mjs: slumping. Where snow is too steep to stand, some slides to the next spot.
float3 look(int2 c, out bool snow) {
    let n = window_cells();
    let first = window_first();
    let texel = wrap_cell(clamp(c, first, first + n - 1), n);
    let ground = untouched.Load(int3(texel, 0)).r;
    let track = tracks.Load(int3(texel, 0));
    snow = ground > NO_SNOW;
    return float3(ground + track.r, track.g, track.b);
}
// Large patches hold or fail together, so a wall breaks up instead of hanging in folds.
float holds(float2 p) { return lerp(0.8, 1.35, smoothstep(-0.4, 0.4, layered(p * 3.5 + 9.0, 4))); }

static const int2 AROUND[8] = { int2(1, 0), int2(-1, 0), int2(0, 1), int2(0, -1), int2(1, 1), int2(-1, -1), int2(1, -1), int2(-1, 1) };

[shader("fragment")]
float4 fs_slump(Full input) : SV_Target0 {
    let c = world_cell(input.position.xy, window_first(), window_cells());
    let size = params.window.w;
    let p = cell_middle(c, size);
    bool snow;
    let here = look(c, snow);
    float4 track = tracks.Load(int3(int2(input.position.xy), 0));
    if (!snow) { return float4(0.0); }
    float gained = 0.0;
    for (int i = 0; i < 8; i++) {
        let step = AROUND[i];
        bool snow_there;
        let there = look(c + step, snow_there);
        if (!snow_there) { continue; }
        let gap = size * length(float2(step));
        let drop = there.x - here.x;
        // What a boot has packed stands almost upright. Loose snow slides like sand.
        let firm = max(here.y, there.y);
        let loose = smoothstep(0.15, 0.7, max(here.z, there.z)) * (1.0 - firm);
        let limit = lerp(holds(p + float2(step) * size * 0.5) + 2.2 * firm * firm, 0.72, loose) * gap;
        let slides = max(0.0, abs(drop) - limit) * 0.12;
        gained += sign(drop) * slides;
    }
    track.r += gained;
    track.b = min(1.0, track.b + abs(gained) * 90.0);
    return track;
}

// ---- tracks.mjs: burying. Fresh snow and wind-blown snow settle in the hollows and wear down the rims.
float4 tracks_at(float2 p) { return tracks.SampleLevel(wrapping, p / (params.window.z * params.window.w), 0.0); }

[shader("fragment")]
float4 fs_bury(Full input) : SV_Target0 {
    let size = params.window.w;
    let p = cell_middle(world_cell(input.position.xy, window_first(), window_cells()), size);
    let amount = params.misc.x;
    let wind = params.misc.zw;
    float4 track = tracks.Load(int3(int2(input.position.xy), 0));
    float4 around = float4(0.0);
    for (int i = 0; i < 8; i++) {
        let a = float(i) * 0.7854;
        around += tracks_at(p + float2(cos(a), sin(a)) * size * 3.0) / 8.0;
    }
    // Snow drops out of the wind right behind anything that blocks it.
    float shelter = 0.0;
    for (int i = 1; i <= 5; i++) { shelter = max(shelter, tracks_at(p - wind * float(i) * 0.035).r - track.r); }
    let fill = amount * (0.35 + 5.0 * smoothstep(0.0, 0.09, shelter)) * (1.0 + 0.6 * wave(p * 5.0));
    track.r = lerp(track.r, around.r, min(0.6, amount * 2.4));
    track.r += track.r < 0.0 ? min(-track.r, fill * 0.085) : -min(track.r, amount * track.r * 0.55);
    track.g = max(0.0, track.g - amount * 1.4);
    track.b = max(0.0, track.b - amount * 1.5);
    return track;
}

// ---- field.mjs: compose. The untouched snow plus whatever has pressed into it.
float clod(float2 p, float tile) {
    return clods.SampleLevel(wrapping, p / tile, max(0.0, log2(params.window.w / tile * 1024.0))).r - 0.14;
}
float added(int2 c, float2 p, float rough) {
    let n = window_cells();
    let first = window_first();
    let track = tracks.Load(int3(wrap_cell(clamp(c, first, first + n - 1), n), 0));
    return track.r + max(track.b, rough * (1.0 - track.g)) * (clod(p, 1.1) * 0.032 + clod(p + 0.3 * 0.43, 0.43) * 0.013);
}

struct Shape { float4 detail : SV_Target0; float4 height : SV_Target1; };
[shader("fragment")]
Shape fs_compose(Full input) {
    let size = params.window.w;
    let c = world_cell(input.position.xy, window_first(), window_cells());
    let p = cell_middle(c, size);
    let base = untouched.Load(int3(int2(input.position.xy), 0)).r;
    Shape o;
    // Here and there the crust is rough all by itself.
    let rough = 0.30 * smoothstep(0.12, 0.55, layered(p * 0.75 + 5.0, 2));
    let l = added(c - int2(1, 0), p - float2(size, 0.0), rough);
    let r = added(c + int2(1, 0), p + float2(size, 0.0), rough);
    let d = added(c - int2(0, 1), p - float2(0.0, size), rough);
    let u = added(c + int2(0, 1), p + float2(0.0, size), rough);
    let track = tracks.Load(int3(int2(input.position.xy), 0));
    o.detail = float4(float2(r - l, u - d) / (2.0 * size), track.g, track.b);
    o.height = float4(base + added(c, p, rough), base, 0.0, 0.0);
    if (base < NO_SNOW) { o.detail = float4(0.0); o.height = float4(base, base, 0.0, 0.0); }
    return o;
}

// The next smaller copy. Spots without snow do not pull their neighbours down.
[shader("fragment")]
Shape fs_smaller(Full input) {
    let at = int2(input.position.xy) * 2;
    Shape o;
    o.detail = float4(0.0);
    float2 height = float2(0.0);
    float share = 0.0;
    for (int i = 0; i < 4; i++) {
        let texel = int3(at + int2(i & 1, i >> 1), 0);
        o.detail += detail.Load(texel) * 0.25;
        let h = heights.Load(texel).rg;
        if (h.x > NO_SNOW) { height += h; share += 1.0; }
    }
    o.height = share > 0.0 ? float4(height / share, 0.0, 0.0) : float4(-10000.0, -10000.0, 0.0, 0.0);
    return o;
}

// ---- light.mjs. Walk from each spot toward the sun and see what is in the way.
float height_at(float2 p, float reach) {
    return heights.SampleLevel(wrapping, p / (params.window.z * params.window.w), max(0.0, log2(reach / params.window.w))).r;
}

struct Light { float4 light : SV_Target0; float4 glow : SV_Target1; };
[shader("fragment")]
Light fs_light(Full input) {
    let size = params.window.w;
    // One light cell covers two of the map's.
    let at = cell_middle(world_cell(input.position.xy, window_first() / 2, window_cells() / 2), size * 2.0);
    let here = height_at(at, 0.0);
    Light o;
    o.light = float4(1.0, 0.0, 0.0, 1.0);
    o.glow = float4(params.sun.yyy, 1.0);
    if (here < NO_SNOW) { return o; }
    let sun = params.sun.xyz;
    float open = 1.0;
    float snow = 0.0;
    float reaches = -1.0;
    if (sun.y > 0.0 && dot(sun.xz, sun.xz) > 1e-6) {
        let toward = normalize(sun.xz);
        let climb = sun.y / length(sun.xz);
        // How much sun gets past the snow ahead, how much snow the light would have to cross to get here, and how
        // high the shadow reaches above this spot.
        float last = 0.0;
        float last_at = 0.0;
        float squarely = 1.0;
        bool outside = false;
        float t = size * 1.2;
        for (int i = 0; i < 44; i++) {
            let stride = max(size * 0.8, t * 0.115);
            let place = at + toward * t;
            if (outside_window(place)) { break; }
            let over = height_at(place, t * 0.05) - (here + t * climb);
            open = min(open, 1.0 - smoothstep(-t * params.sun.w - 0.001, t * params.sun.w + 0.002, over));
            reaches = max(reaches, over);
            // Light glows through the snow right here. Once it has crossed open air, more snow just blocks it. How
            // squarely the sun meets the far side decides how much gets in.
            if (over < -0.001 && !outside) {
                let falls = (last - over) / (t - last_at);
                squarely = falls / sqrt(1.0 + falls * falls);
                outside = true;
            }
            last = over;
            last_at = t;
            snow += stride * smoothstep(0.0, 0.006, over) * (outside ? 40.0 : 1.0);
            if (i == 0 && outside) { snow = 0.0; }
            t += stride;
        }
        snow = (snow + SOAK) / clamp(squarely, 0.004, 1.0) - SOAK;
    }
    // How much sky this spot can see. Look in eight directions for the horizon.
    float sky = 0.0;
    for (int i = 0; i < 8; i++) {
        let angle = (float(i) + 0.5 * dither(input.position.xy)) * 0.785398;
        let way = float2(cos(angle), sin(angle));
        float horizon = 0.0;
        float far = size * 1.6;
        for (int j = 0; j < 6; j++) {
            let rise = height_at(at + way * far, far * 0.3) - here;
            horizon = max(horizon, rise / sqrt(rise * rise + far * far));
            far *= 2.15;
        }
        sky += 1.0 - horizon;
    }
    o.light = float4(open, min(snow, 100.0), max(0.0, reaches), sky / 8.0);
    // Sunlight that lands on each spot, plus what gets through thin snow from behind.
    let slope = detail.SampleLevel(wrapping, at / (params.window.z * size), 1.0).xy;
    let up = normalize(float3(-slope.x, 1.0, -slope.y));
    let lands = max(0.0, dot(up, sun)) * open;
    // Snow scatters light so well that twice the snow passes about half of it. Ice takes a little red out.
    let through = 0.0056 / (o.light.g + SOAK) * exp(-o.light.g * float3(9.0, 4.0, 0.0)) * smoothstep(0.0, 0.010, o.light.g);
    o.glow = float4(float3(lands) + through, o.light.a);
    return o;
}

// ---- crystals.mjs: genClods. Clumps of a few millimetres to a few centimetres, piled on each other.
float pile(float2 q, int across, int salt) {
    let p = q * float(across);
    let c = int2(floor(p));
    float top = 0.0;
    for (int y = -1; y <= 1; y++) {
        for (int x = -1; x <= 1; x++) {
            let n = c + int2(x, y);
            uint seed = cell_seed(wrap_cell(n, across) + salt);
            let mx = random(seed);
            let middle = float2(n) + 0.1 + 0.8 * float2(mx, random(seed));
            let wide = random(seed);
            let radius = 0.24 + 0.62 * wide * wide;
            let stretch = 0.7 + 0.6 * random(seed);
            let angle = 6.283 * random(seed);
            let d = p - middle;
            float2 away = float2(cos(angle) * d.x + sin(angle) * d.y, -sin(angle) * d.x + cos(angle) * d.y);
            away.x *= stretch;
            // Most are broken blocks with corners and a slanted top. A few are round.
            let tall = 0.35 + 0.65 * random(seed);
            let slant = 0.5 * (random(seed) - 0.5);
            let corner = 1.0 - max(abs(away.x), abs(away.y)) / (radius * 0.86);
            let block = smoothstep(0.0, 0.16, corner) * (0.82 + slant * away.x / radius + slant * away.y / radius);
            let ball = pow(max(0.0, 1.0 - dot(away, away) / (radius * radius)), 0.42);
            top = max(top, tall * radius * (random(seed) < 0.7 ? block : ball));
        }
    }
    return top;
}
[shader("fragment")]
float4 fs_clods(Full input) : SV_Target0 {
    let p = input.position.xy / 1024.0;
    return float4(0.62 * pile(p, 22, 0) + 0.34 * pile(p + 0.37, 47, 91) + 0.19 * pile(p + 0.11, 103, 517) + 0.10 * pile(p, 219, 41));
}
[shader("fragment")]
float4 fs_clods_smaller(Full input) : SV_Target0 {
    let at = int2(input.position.xy) * 2;
    return (clods.Load(int3(at, 0)) + clods.Load(int3(at + int2(1, 0), 0)) + clods.Load(int3(at + int2(0, 1), 0))
        + clods.Load(int3(at + int2(1, 1), 0))) * 0.25;
}
