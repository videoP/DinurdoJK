// DJK_ROW_MAJOR
// Deep snow tracks: wobble-fx's snow (https://github.com/dxu/wobble-fx, MIT, (c) 2026 dxu; renderer/deep_snow/
// LICENSE-wobble-fx.txt), snow/docs/snow/{tracks,field,light,crystals}.mjs and noise.mjs. Metres, as there; x and z of
// render space are its x and z.
// Ours: both maps, the sharp one and the wide one, wrap around a window that follows the player, their snow comes from
// the raised world mesh instead of drifts, spots without snow take no part, and nothing is pressed below the ground.
// Light is worked out on the snow's height over its ground: what the ground shades is in the map's own light already.
// Left out: its layer switches, tree shade, and the second blur of the glow (narrower than one of our light cells).

struct Params {
    float4 window; // first cell x, z; cells across; metres per cell
    float4 sun;    // toward the sun; w: how soft its shadows get with distance
    float4 misc;   // bury amount, shapes, wind x, z
    float4 raster; // highest snow taken into the map (metres), how strong the drifts are, 1 / metres across the wide map, cells of the map per light cell
    // Each shape's way from start to end, with its radius. A boot has radius -1 for the right foot and -2 for
    // the left, and which way it points at the end. A body that lies from start to end has there how far it moved.
    // A lit blade has minus the seconds it has been there.
    float4 starts[24];
    float4 ends[24];
};
[[vk::binding(0, 0)]] ConstantBuffer<Params> params : register(b0, space0);
[[vk::binding(1, 0)]] SamplerState wrapping : register(s1, space0);
// r: height change in metres, g: packed, b: loose, a: how far a blade has melted the ground under it (weather/melt.rs).
[[vk::binding(2, 0)]] Texture2D<float4> tracks : register(t2, space0);
// r: height of the untouched snow, g: how high it stands over the ground and its small drifts (`thick`, `relief`).
// Below NO_SNOW: none here.
[[vk::binding(3, 0)]] Texture2D<float4> untouched : register(t3, space0);
[[vk::binding(4, 0)]] Texture2D<float4> clods : register(t4, space0);
// r: height with the tracks, g: without, and its last bit says whether there is one (not on smaller copies).
[[vk::binding(5, 0)]] Texture2D<float4> heights : register(t5, space0);
// Slope of what the tracks added, melted, loose. On the wide map: slope of the snow over its ground, slope of the ground.
[[vk::binding(6, 0)]] Texture2D<float4> detail : register(t6, space0);
// Height of the snow over its ground with everything on it, 0 where there is none.
[[vk::binding(7, 0)]] Texture2D<float4> thickness : register(t7, space0);
// The wide map's `detail`. While that one is made: the same slopes as the mesh has them.
[[vk::binding(8, 0)]] Texture2D<float4> lie : register(t8, space0);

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

// Where the untrodden snow may end or drop (deep_snow.slang): lowest and highest spot of each block of EDGE_BLOCK cells...
static const int EDGE_BLOCK = 16;
[shader("fragment")]
float4 fs_block_heights(Full input) : SV_Target0 {
    float2 range = float2(1e9, -1e9);
    for (int y = 0; y < EDGE_BLOCK; y++) { for (int x = 0; x < EDGE_BLOCK; x++) {
        let h = untouched.Load(int3(int2(input.position.xy) * EDGE_BLOCK + int2(x, y), 0)).r;
        if (h >= NO_SNOW) { range = float2(min(range.x, h), max(range.y, h)); }
    } }
    return float4(range, 0.0, 1.0);
}
// ...and how many cells around a spot in the block surely hold no step that high, or -1.
[shader("fragment")]
float4 fs_edge_free(Full input) : SV_Target0 {
    let n = window_cells() / EDGE_BLOCK;
    float2 range = float2(1e9, -1e9);
    float free = -1.0;
    for (int ring = 0; ring <= 8; ring++) {
        for (int y = -ring; y <= ring; y++) { for (int x = -ring; x <= ring; x += abs(y) == ring ? 1 : max(2 * ring, 1)) {
            let h = tracks.Load(int3(wrap_cell(int2(input.position.xy) + int2(x, y), n), 0)).rg;
            range = float2(min(range.x, h.x), max(range.y, h.y));
        } }
        if (range.y - range.x > 0.5) { break; }
        free = float(ring * EDGE_BLOCK);
    }
    return float4(free, 0.0, 0.0, 1.0);
}

// Two halves in one number. Without thickness there is no relief either.
float with_relief(float thickness, float height) { return asfloat((f32tof16(max(thickness, 0.0)) << 16u) | (f32tof16(height) & 0xffffu)); }
float thick(float packed) { return f16tof32(asuint(packed) >> 16u); }
float relief(float packed) { return f16tof32(asuint(packed) & 0xffffu); }

// ---- drifts.mjs: the smaller shapes of `driftHeight`, on the two larger ones of scene/deep_snow.rs.
static const float2 WIND = float2(0.93, 0.37);
float2 windward(float2 p) { return float2(dot(p, WIND), dot(p, float2(-WIND.y, WIND.x))); }
float leaning(float2 p, float size, float lean, float seed) {
    let q = windward(p) / size * float2(0.72, 1.0) + seed;
    return layered(q - float2(lean * layered(q, 2), 0.0), 2);
}
// Wind wears hard snow down in sheets. Each sheet is a long shallow scoop that ends in a rounded step, and curves around
// the high spots. Only some places are worn this way.
float ledges(float2 p, float height) {
    let q = windward(p);
    let bend = float2(layered(q * 0.6 + 9.0, 2), layered(q * 0.6 + 31.0, 2));
    let level = height * 5.0 + 2.0 * layered(q * float2(0.26, 0.95) + 0.9 * bend, 2) + 0.30 * wave(q * float2(0.9, 2.6) + 5.0);
    let f = frac(level);
    let here = smoothstep(-0.1, 0.5, wave(q * float2(0.4, 0.7) + floor(level) * 3.3));
    return (smoothstep(0.62, 1.0, f) - smoothstep(0.0, 0.68, f)) * here;
}
// `fine`: 0 on the wide map, whose cells are too wide for the smallest.
float small_drifts(float2 p, float fine) {
    let carved = smoothstep(0.0, 0.6, layered(p * 0.19 + 40.0, 2) + 0.6);
    let height = 0.62 * leaning(p, 6.4, 0.55, 0.0) + 0.17 * leaning(p, 2.3, 0.6, 20.0) * (0.4 + 0.6 * carved);
    return 0.060 * ledges(p, height) * smoothstep(0.20, 0.85, carved)
        + (0.0020 * layered(p * 13.0, 3) + 0.010 * leaning(p, 0.75, 0.5, 60.0) + 0.010 * layered(p * 1.3 + 7.0, 2)) * fine;
}

// ---- The untouched snow: the raised triangles seen from above.
struct Ground { float4 position : SV_Position; [[vk::location(0)]] float2 value : TEXCOORD0; [[vk::location(1)]] nointerpolation uint triangle : TEXCOORD1; [[vk::location(2)]] float2 place : TEXCOORD2; [[vk::location(3)]] float4 slopes : TEXCOORD3; };
struct Spot { float4 value : SV_Target0; uint triangle : SV_Target1; };
[shader("vertex")]
Ground vs_ground([[vk::location(0)]] float4 corner : POSITION, [[vk::location(1)]] float4 slopes : TEXCOORD0, uint copy : SV_VulkanInstanceID, uint id : SV_VulkanVertexID) {
    // The window straddles up to four tiles of the wrapped map: one copy for each.
    let n = params.window.z;
    let tile = floor(params.window.xy / n) + float2(float(copy & 1u), float(copy >> 1u));
    let at = corner.xz / (params.window.w * n) - tile;
    Ground o;
    // Highest on top, whatever order the triangles come in.
    o.position = float4(at.x * 2.0 - 1.0, 1.0 - at.y * 2.0, saturate(0.5 + corner.y / 8000.0), 1.0);
    o.value = corner.yw;
    o.place = corner.xz;
    o.slopes = slopes;
    // Its place in the list the world shaders read, from 1.
    o.triangle = id / 3u + 1u;
    return o;
}
[shader("fragment")]
Spot fs_ground(Ground input) {
    // Snow just past one edge of the window shares its texels with the other edge.
    if (input.value.x > params.raster.x || outside_window(input.place)) { discard; }
    Spot o;
    let small = params.raster.y > 0.0 ? small_drifts(input.place, 1.0) * params.raster.y * min(input.value.y, 1.0) : 0.0;
    o.value = float4(input.value.x, with_relief(input.value.y, small), 0.0, 0.0);
    // Snow this thin is about to end (DEEP_SNOW_RIM in the world shaders).
    o.triangle = input.triangle | (input.value.y < 0.1 ? 0x80000000u : 0u);
    return o;
}

// The wide map: also how the snow lies on its ground, and how the ground lies.
struct Wide { float4 value : SV_Target0; float4 slopes : SV_Target1; };
[shader("fragment")]
Wide fs_ground_wide(Ground input) {
    if (input.value.x > params.raster.x || outside_window(input.place)) { discard; }
    Wide o;
    let small = params.raster.y > 0.0 ? small_drifts(input.place, 0.0) * params.raster.y * min(input.value.y, 1.0) : 0.0;
    o.value = float4(input.value.x, with_relief(input.value.y, small), 0.0, 0.0);
    o.slopes = input.slopes;
    return o;
}
[shader("fragment")]
Wide fs_none_wide(Full input) {
    Wide o;
    o.value = float4(-10000.0, 0.0, 0.0, 0.0);
    o.slopes = float4(0.0);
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
    var ground = untouched.Load(int3(pixel, 0)).rg;
    if (ground.x < NO_SNOW) { return float4(0.0); }
    ground.y = thick(ground.y);
    let base = ground.x;
    float height = base + track.r;
    let rough = 0.30 + 1.15 * smoothstep(-0.5, 0.6, layered(p * 3.6, 3)) + 0.30 * layered(p * 11.0, 3);
    let count = int(params.misc.y);
    for (int i = 0; i < count; i++) {
        let a = params.starts[i].xyz;
        let b = params.ends[i].xyz;
        let radius = params.starts[i].w;
        // Snow up on a roof is out of reach of who passes below.
        if (base - ground.y > max(a.y, b.y) + 0.5) { continue; }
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
        if (params.ends[i].w < 0.0) {
            // weather/melt.rs: 2 s to the ground under the middle of a blade, slower towards the edge, and less far
            // the higher it is.
            let along = b.xz - a.xz;
            let middle = lerp(a, b, clamp(dot(p - a.xz, along) / max(dot(along, along), 1e-9), 0.0, 1.0));
            let reach = radius * (1.0 - max(0.0, middle.y - height) / 1.2192) + 0.05 * layered(p * 3.1, 3);
            let inside = 1.0 - distance(p, middle.xz) / max(reach, 1e-3);
            if (reach > 0.0 && inside > 0.0) {
                height -= ground.y * 0.5 * -params.ends[i].w * lerp(0.35, 1.0, smoothstep(0.0, 0.6, inside));
                track.g = min(1.0, track.g - params.ends[i].w * 0.5);
                track.b *= 0.9;
                // Down at the ground it goes on as on flat snow (weather/melt.rs): 2 s to open water, then that dries
                // from the middle. 91: its outline's units in a metre.
                let goal = saturate(inside * reach * 91.0 / (7.0 + 5.0 * wave(p * 1.0 + 5.0)));
                if (height - (base - ground.y) < 0.04 && track.a < goal) {
                    let speed = track.a < 0.6 ? 0.3 * lerp(0.35, 1.0, smoothstep(0.0, 0.6, inside)) : 0.08;
                    track.a = min(goal, track.a - params.ends[i].w * speed);
                }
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
        // What lies there from start to end brings its own way.
        let lying = params.ends[i].w > 0.0;
        let moved = lying ? params.ends[i].w : length(way);
        let dropped = lying ? 0.0 : max(0.0, a.y - b.y);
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
// w: the untouched snow.
float4 look(int2 c, out bool snow) {
    let n = window_cells();
    let first = window_first();
    let texel = wrap_cell(clamp(c, first, first + n - 1), n);
    let ground = untouched.Load(int3(texel, 0)).r;
    let track = tracks.Load(int3(texel, 0));
    snow = ground > NO_SNOW;
    return float4(ground + track.r, track.g, track.b, ground);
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
        // A wall stands between the snow on a roof and that on the ground.
        if (!snow_there || abs(there.w - here.w) > 0.1) { continue; }
        let gap = size * length(float2(step));
        let drop = there.x - here.x;
        // What a boot has packed stands almost upright. Loose snow slides like sand.
        let firm = max(here.y, there.y);
        let loose = smoothstep(0.15, 0.7, max(here.z, there.z)) * (1.0 - firm);
        let limit = lerp(holds(p + float2(step) * size * 0.5) + 2.2 * firm * firm, 0.72, loose) * gap;
        // Half the lab's 0.12 over twice its time (SLUMP_TIME): the same shape, reached half as fast.
        let slides = max(0.0, abs(drop) - limit) * 0.06;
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
    // On what a blade laid bare it melts as it falls, for three minutes of snowfall (weather/melt.rs).
    let stays = 1.0 - smoothstep(0.0, 0.3, track.a);
    track.r = lerp(track.r, around.r, min(0.6, amount * 2.4) * stays);
    track.r += track.r < 0.0 ? min(-track.r, fill * 0.085 * stays) : -min(track.r, amount * track.r * 0.55);
    track.g = max(0.0, track.g - amount * 1.4);
    track.b = max(0.0, track.b - amount * 1.5);
    track.a = max(0.0, track.a - amount);
    return track;
}

// ---- field.mjs: compose. The untouched snow plus whatever has pressed into it.
float clod(float2 p, float tile) {
    return clods.SampleLevel(wrapping, p / tile, max(0.0, log2(params.window.w / tile * 1024.0))).r - 0.14;
}
// How much of the wind's small shapes stays: none beside a wall or a drop. There the map's own mesh shows the snow, which
// has none, and the grid would stand out of it in scraps.
float windswept(int2 c, float base) {
    let n = window_cells();
    let first = window_first();
    float near = 0.0;
    for (int i = 0; i < 12; i++) {
        let angle = float(i) * 0.5235988;
        for (int ring = 1; ring <= 4; ring++) {
            let far = float(ring) * 0.25;
            let at = c + int2(round(float2(cos(angle), sin(angle)) * (far / params.window.w)));
            if (any(at < first) || any(at >= first + n)) { continue; }
            let there = untouched.Load(int3(wrap_cell(at, n), 0)).r;
            if (there < NO_SNOW || abs(there - base) > 0.5 + 0.6 * far) { near += 1.0 / 48.0; }
        }
    }
    return 1.0 - smoothstep(0.0, 0.25, near);
}
float added(int2 c, float2 p, float rough, float own, float windy) {
    let n = window_cells();
    let first = window_first();
    let texel = int3(wrap_cell(clamp(c, first, first + n - 1), n), 0);
    let track = tracks.Load(texel);
    let snow = untouched.Load(texel).rg;
    return track.r + (snow.x < NO_SNOW ? own : relief(snow.y)) * windy * (1.0 - track.g) + max(track.b, rough * (1.0 - track.g)) * (clod(p, 1.1) * 0.032 + clod(p + 0.3 * 0.43, 0.43) * 0.013);
}

struct Shape { float4 detail : SV_Target0; float4 height : SV_Target1; float4 thickness : SV_Target2; };
[shader("fragment")]
Shape fs_compose(Full input) {
    let size = params.window.w;
    let c = world_cell(input.position.xy, window_first(), window_cells());
    let p = cell_middle(c, size);
    let untrodden = untouched.Load(int3(int2(input.position.xy), 0)).rg;
    let base = untrodden.x;
    let own = relief(untrodden.y);
    let windy = own != 0.0 ? windswept(c, base) : 1.0;
    Shape o;
    // Here and there the crust is rough all by itself.
    let rough = 0.30 * smoothstep(0.12, 0.55, layered(p * 0.75 + 5.0, 2));
    let l = added(c - int2(1, 0), p - float2(size, 0.0), rough, own, windy);
    let r = added(c + int2(1, 0), p + float2(size, 0.0), rough, own, windy);
    let d = added(c - int2(0, 1), p - float2(0.0, size), rough, own, windy);
    let u = added(c + int2(0, 1), p + float2(0.0, size), rough, own, windy);
    let track = tracks.Load(int3(int2(input.position.xy), 0));
    // Snow that slid back over bare ground hides it.
    let melted = track.a * (1.0 - smoothstep(0.015, 0.05, thick(untrodden.y) + track.r));
    o.detail = float4(float2(r - l, u - d) / (2.0 * size), melted, track.b);
    // Its last bit tells the world shaders of a track: the wind's hollows may be as deep.
    o.height = float4(base + added(c, p, rough, own, windy), asfloat((asuint(base) & ~1u) | (track.r < -0.06 ? 1u : 0u)), 0.0, 0.0);
    // Where it thins out to nothing it ends on the ground, or one could look in under it. Against a wall it may pile up.
    let depth = thick(untrodden.y);
    bool ends = false;
    float rises = 0.0;
    for (int i = 0; i < 8; i++) {
        let next = c + AROUND[i];
        if (any(next < window_first()) || any(next >= window_first() + window_cells())) { continue; }
        let there = untouched.Load(int3(wrap_cell(next, window_cells()), 0)).rg;
        if (there.x < NO_SNOW) { ends = true; } else { rises = max(rises, thick(there.y) - depth); }
    }
    if (ends && rises > 0.4 * size) { o.height.x = clamp(o.height.x, base - depth, base); }
    o.thickness = float4(max(0.0, depth + o.height.x - base));
    if (base < NO_SNOW) { o.detail = float4(0.0); o.height = float4(base, base, 0.0, 0.0); o.thickness = float4(0.0); }
    return o;
}

struct WideShape { float4 detail : SV_Target0; float4 thickness : SV_Target1; };
[shader("fragment")]
WideShape fs_compose_wide(Full input) {
    let size = params.window.w;
    let c = world_cell(input.position.xy, window_first(), window_cells());
    let here = untouched.Load(int3(int2(input.position.xy), 0)).rg;
    WideShape o;
    o.detail = float4(0.0);
    o.thickness = float4(0.0);
    if (here.x < NO_SNOW) { return o; }
    float beside[4];
    let first = window_first();
    for (int i = 0; i < 4; i++) {
        let next = clamp(c + AROUND[i], first, first + window_cells() - 1);
        let there = untouched.Load(int3(wrap_cell(next, window_cells()), 0)).rg;
        beside[i] = there.x < NO_SNOW ? relief(here.y) : relief(there.y);
    }
    let slopes = lie.Load(int3(int2(input.position.xy), 0));
    o.detail = float4(slopes.xy + float2(beside[0] - beside[1], beside[2] - beside[3]) / (2.0 * size), slopes.zw);
    o.thickness = float4(max(0.0, thick(here.y) + relief(here.y)));
    return o;
}
[shader("fragment")]
WideShape fs_smaller_wide(Full input) {
    let at = int2(input.position.xy) * 2;
    WideShape o;
    o.detail = float4(0.0);
    o.thickness = float4(0.0);
    for (int i = 0; i < 4; i++) {
        let texel = int3(at + int2(i & 1, i >> 1), 0);
        o.detail += detail.Load(texel) * 0.25;
        o.thickness += thickness.Load(texel) * 0.25;
    }
    return o;
}

// The next smaller copy. Spots without snow do not pull their neighbours down.
[shader("fragment")]
Shape fs_smaller(Full input) {
    let at = int2(input.position.xy) * 2;
    Shape o;
    o.detail = float4(0.0);
    o.thickness = float4(0.0);
    float2 height = float2(0.0);
    float share = 0.0;
    uint wide, high;
    heights.GetDimensions(wide, high);
    let level = firstbithigh(uint(window_cells()) / max(wide, 1u));
    for (int i = 0; i < 4; i++) {
        let texel = int3(at + int2(i & 1, i >> 1), 0);
        o.detail += detail.Load(texel) * 0.25;
        o.thickness += thickness.Load(texel) * 0.25;
        let h = heights.Load(texel).rg;
        // One floor each: the average of a roof and the ground below is neither.
        if (h.x > NO_SNOW && (share == 0.0 || abs(h.y - height.y / share) < (level == 5u ? 1.0 : 0.5))) { height += h; share += 1.0; }
    }
    o.height = share > 0.0 ? float4(height / share, 0.0, 0.0) : float4(-10000.0, -10000.0, 0.0, 0.0);
    return o;
}

// ---- light.mjs. Walk from each spot toward the sun and see what is in the way.
float height_at(float2 p, float reach) {
    return thickness.SampleLevel(wrapping, p / (params.window.z * params.window.w), max(0.0, log2(reach / params.window.w))).r;
}

struct Light { float4 light : SV_Target0; float4 glow : SV_Target1; };
[shader("fragment")]
Light fs_light(Full input) { return light_at(input); }
// The wide map keeps both in one: open, lands, 0, sky.
[shader("fragment")]
float4 fs_light_wide(Full input) : SV_Target0 {
    let o = light_at(input);
    return float4(o.light.r, o.glow.g, 0.0, o.light.a);
}
Light light_at(Full input) {
    let size = params.window.w;
    let ratio = params.raster.w;
    let at = cell_middle(world_cell(input.position.xy, int2(params.window.xy / ratio), int(params.window.z / ratio)), size * ratio);
    let here = height_at(at, 0.0);
    Light o;
    o.light = float4(1.0, 0.0, 0.0, 1.0);
    o.glow = float4(params.sun.yyy, 1.0);
    let sun = params.sun.xyz;
    // How the mesh lies here: the snow on its ground, and the ground.
    let mesh = lie.SampleLevel(wrapping, at * params.raster.z, 0.0);
    float open = 1.0;
    float snow = 0.0;
    float reaches = -1.0;
    if (sun.y > 0.0 && dot(sun.xz, sun.xz) > 1e-6) {
        let toward = normalize(sun.xz);
        // Seen from the ground's own slope.
        let climb = max(sun.y / length(sun.xz) - dot(mesh.zw, toward), 0.03);
        // How much sun gets past the snow ahead, how much snow the light would have to cross to get here, and how
        // high the shadow reaches above this spot.
        float last = 0.0;
        float last_at = 0.0;
        float squarely = 1.0;
        bool outside = false;
        // A shadow's edge is known no finer than one of these cells. Sharper, it shows them as teeth.
        let edge = ratio > 1.0 ? 0.4 * climb * size * ratio : 0.0;
        float t = size * 1.2;
        for (int i = 0; i < 44; i++) {
            let stride = max(size * 0.8, t * 0.115);
            let place = at + toward * t;
            if (outside_window(place)) { break; }
            let over = height_at(place, t * 0.05) - (here + t * climb);
            open = min(open, 1.0 - smoothstep(-t * params.sun.w - 0.001 - edge, t * params.sun.w + 0.002 + edge, over));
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
            let place = at + way * far;
            // Past the window lies its other side.
            if (outside_window(place)) { break; }
            let rise = height_at(place, far * 0.3) - here;
            horizon = max(horizon, rise / sqrt(rise * rise + far * far));
            far *= 2.15;
        }
        sky += 1.0 - horizon;
    }
    o.light = float4(open, min(snow, 100.0), max(0.0, reaches), sky / 8.0);
    // Sunlight that lands on each spot, plus what gets through thin snow from behind.
    let slope = mesh.xy + mesh.zw + (ratio > 1.0 ? detail.SampleLevel(wrapping, at / (params.window.z * size), 1.0).xy : float2(0.0));
    let up = normalize(float3(-slope.x, 1.0, -slope.y));
    let lands = max(0.0, dot(up, sun)) * open;
    // Snow scatters light so well that twice the snow passes about half of it. Ice takes a little red out.
    let through = 0.0056 / (o.light.g + SOAK) * exp(-o.light.g * float3(9.0, 4.0, 0.0)) * smoothstep(0.0, 0.010, o.light.g);
    o.glow = float4(float3(lands) + through, o.light.a);
    return o;
}

// The light worked out above, smooth between its cells: a cubic B-spline in four reads. `tracks` is the light here, `lie`
// the glow, and `detail` the wide map's light: what lies further off shades the snow here too.
float4 smoothly(Texture2D<float4> map, float2 pixel) {
    let n = params.window.z / params.raster.w;
    let p = pixel / params.raster.w - 0.5;
    let c = floor(p);
    let f = p - c;
    let e = 1.0 - f;
    let w0 = e * e * e / 6.0;
    let w1 = (4.0 - 6.0 * f * f + 3.0 * f * f * f) / 6.0;
    let w3 = f * f * f / 6.0;
    let low = w0 + w1;
    let a = (c - 0.5 + w1 / low) / n;
    let b = (c + 1.5 + w3 / (1.0 - low)) / n;
    return lerp(lerp(map.SampleLevel(wrapping, b, 0.0), map.SampleLevel(wrapping, float2(a.x, b.y), 0.0), low.x),
        lerp(map.SampleLevel(wrapping, float2(b.x, a.y), 0.0), map.SampleLevel(wrapping, a, 0.0), low.x), low.y);
}
[shader("fragment")]
Light fs_light_smooth(Full input) {
    Light o;
    o.light = smoothly(tracks, input.position.xy);
    o.glow = smoothly(lie, input.position.xy);
    let at = cell_middle(world_cell(input.position.xy, window_first(), window_cells()), params.window.w);
    let wide = detail.SampleLevel(wrapping, at * params.raster.z, 0.0);
    o.light.r = min(o.light.r, wide.r);
    o.light.a = min(o.light.a, wide.a);
    o.glow.rgb *= wide.r;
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
float heap(float2 p) { return 0.62 * pile(p, 22, 0) + 0.34 * pile(p + 0.37, 47, 91) + 0.19 * pile(p + 0.11, 103, 517) + 0.10 * pile(p, 219, 41); }
[shader("fragment")]
float4 fs_clods(Full input) : SV_Target0 { return float4(heap(input.position.xy / 1024.0)); }
// How they tip the surface.
[shader("fragment")]
float4 fs_clod_slopes(Full input) : SV_Target0 {
    let p = input.position.xy / 1024.0;
    let gap = 1.0 / 1024.0;
    return float4((float2(heap(p + float2(gap, 0.0)), heap(p + float2(0.0, gap))) - heap(p)) * (1024.0 / 1.1 * 0.03), 0.0, 0.0);
}
// ground.mjs `crust`, clumps and crystals, as one tile of 1.2 m (bsp/djk_shared/deep_snow.slang): at sizes that divide it, and
// turned by a quarter where upstream turns them by less. `tracks` is the crystals here, `clods` the clumps' slopes.
[shader("fragment")]
float4 fs_grain(Full input) : SV_Target0 {
    let p = input.position.xy / 2048.0;
    let q = float2(-p.y, p.x) + 0.37;
    let lumps = clods.SampleLevel(wrapping, p, 0.0).xy * 0.085 + clods.SampleLevel(wrapping, q * 3.0, 0.6).xy * 0.05;
    let ice = tracks.SampleLevel(wrapping, p * 4.0, 1.0);
    let more = tracks.SampleLevel(wrapping, q * 2.0, 0.0);
    return float4(saturate((lumps - ice.xy * 0.46 - more.xy * 0.10) / 1.5 * 0.5 + 0.5), saturate(lerp(ice.z, more.z, 0.15)), 1.0);
}
// Fluid Ninja's drifts for the world shaders (r_deepSnowMaterial 1), so that a pixel reads once what it would work out from
// many reads. `tracks` is the fluid, its density in a.
[shader("fragment")]
float4 fs_drifts(Full input) : SV_Target0 {
    const float gap = 0.0006;
    let p = input.position.xy / 1024.0;
    let end = 1.0 - 0.5 / 2048.0;
    let here = tracks.SampleLevel(wrapping, p, 0.0).a;
    let change = float2(tracks.SampleLevel(wrapping, float2(min(p.x + gap, end), p.y), 0.0).a, tracks.SampleLevel(wrapping, float2(p.x, min(p.y + gap, end)), 0.0).a) - here;
    return float4(saturate(change * 0.5 + 0.5), saturate(here), 1.0);
}
// Its large tile in `tracks`. Of the small one in `clods` only the average.
[shader("fragment")]
float4 fs_drift_tile(Full input) : SV_Target0 {
    const float gap = 0.02;
    let p = input.position.xy / 256.0;
    let here = tracks.SampleLevel(wrapping, p, 0.0).r;
    let change = float2(tracks.SampleLevel(wrapping, p + float2(gap, 0.0), 0.0).r, tracks.SampleLevel(wrapping, p + float2(0.0, gap), 0.0).r) - here;
    return float4(saturate(change * 0.5 + 0.5), saturate((here + 0.3 * clods.SampleLevel(wrapping, p, 16.0).r) * 0.5), 1.0);
}
[shader("fragment")]
float4 fs_clods_smaller(Full input) : SV_Target0 {
    let at = int2(input.position.xy) * 2;
    return (clods.Load(int3(at, 0)) + clods.Load(int3(at + int2(1, 0), 0)) + clods.Load(int3(at + int2(0, 1), 0))
        + clods.Load(int3(at + int2(1, 1), 0))) * 0.25;
}
