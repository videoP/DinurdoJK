// DinurdoJK r_rivers 1: a map river as Source water that runs the way its shader was painted to (LAKE_RIVER of
// lake.slang). Nothing is simulated. The map loader (scene/river_promotion/flow.rs) gives every vertex its stream
// coordinates: metres along and across the painted flow, which bend with the river. Ripples, waves and foam live in
// them and move by sliding along the first. ocean/source_river.rs draws it.

struct RiverVertexIn {
    [[vk::location(0)]] float3 position : TEXCOORD0;
    [[vk::location(1)]] float4 stream : TEXCOORD1; // along, across (metres), flow heading xz
    [[vk::location(2)]] float4 bank : TEXCOORD2;   // metres to the bank, rapids 0..1, tilt of the sheet (-dh/dx, -dh/dz)
    [[vk::location(3)]] float foam : TEXCOORD3;    // share of the foam, 0 at the river's two ends
};

static const float RIVER_TILE_M = 11.0;
static const float RIVER_NOISE_M = 20.0;
// Three trains of waves: radians per metre (3.3, 5.6 and 9.4 m long), how far their crests lie off square to the
// flow, and their share of the height.
static const float3 RIVER_WAVE = float3(1.90400, 1.12200, 0.66842); // source_river.rs WAVES
static const float3 RIVER_SLANT = float3(0.35, -0.25, 0.08);
static const float3 RIVER_SHARE = float3(0.28, 0.40, 0.32);
static const float RIVER_BEND = 1.4; // radians the noise shifts the crests
static const float RIVER_FOAM_TILE_M = 5.0; // the sea's foam pattern; its own tile is 11.1 m
static const float RIVER_FOAM_BROAD_M = 53.0; // the noise that gathers the foam and leaves water bare
static const float RIVER_FOAM_SHIFT_M = 33.0; // the noise that picks which part of the pattern lies where

// A vector in stream coordinates, in the world's xz.
float2 river_turn(float2 v, float2 heading) {
    let d = heading / max(length(heading), 1e-4);
    return float2(v.x * d.x - v.y * d.y, v.x * d.y + v.y * d.x);
}

// A part of the foam pattern for each step of the shift noise.
float2 river_foam_part(float step) { return sin(step * float2(3.0, 7.0) + float2(1.3, 4.1)) * 0.5 + 0.5; }

// Height in metres and its slope along and across the stream. Still at the banks, so the sheet keeps its edge.
float3 river_waves(float2 stream, float bank, float footprint) {
    let height = lake.river.x * smoothstep(0.0, 0.75, bank);
    if (height <= 0.0) { return float3(0.0); }
    let noise = textureSampleLevel(jka_lake_noise, jka_lake_repeat,
        (stream - float2(lake.river.w * 0.8, 0.0)) / RIVER_NOISE_M, 0.0).rgb;
    let bend = noise.yz * (32.0 / RIVER_NOISE_M * RIVER_BEND);
    let phase = RIVER_WAVE * (stream.x + RIVER_SLANT * stream.y) - lake.river_phase.xyz + RIVER_BEND * noise.x;
    let share = RIVER_SHARE * (1.0 - smoothstep(float3(1.0), float3(2.5), footprint * RIVER_WAVE));
    let turn = share * cos(phase);
    let all = turn.x + turn.y + turn.z;
    return float3(dot(share, sin(phase)),
        dot(turn, RIVER_WAVE) + all * bend.x,
        dot(turn, RIVER_WAVE * RIVER_SLANT) + all * bend.y) * (height * (0.65 + 0.35 * noise.x));
}

[shader("vertex")]
VertexOut river_vertex(RiverVertexIn input) {
    var world = input.position;
    world.y += river_waves(input.stream.xy, input.bank.x, 0.0).x;
    VertexOut output = (VertexOut)0;
    output.clip = jka_lake_project(world);
    output.world = world;
    output.depth = float2(-(mul(float4(world, 1.0), camera.view)).z, input.foam);
    output.stream = input.stream;
    output.bank = input.bank;
    return output;
}

// The waves' lean in xz, as the ripple normals give theirs (towards the falling side).
float2 river_relief(VertexOut input) {
    let footprint = max(length(ddx(input.stream.xy)), length(ddy(input.stream.xy)));
    return -river_turn(river_waves(input.stream.xy, input.bank.x, footprint).yz, input.stream.zw);
}

// HL2's three normal layers, all carried downstream, each a little faster or slower than the water.
float3 river_normal(VertexOut input, float2 relief) {
    let at = input.stream.xy / RIVER_TILE_M;
    let gx = ddx(at);
    let gy = ddy(at);
    let run = lake.river.w / RIVER_TILE_M;
    let loaded = textureDimensions(source_water_frames).x > 1u;
    let p0 = at - float2(run, 0.0);
    let p1 = at - float2(run * 1.12, 0.0);
    let p2 = at - float2(run * 0.86, 0.0);
    let n0 = source_water_coast_sample(p0, gx, gy, loaded);
    let n1 = source_water_coast_sample(float2(p1.x + p1.y, p1.y - p1.x) * 0.23,
        float2(gx.x + gx.y, gx.y - gx.x) * 0.23, float2(gy.x + gy.y, gy.y - gy.x) * 0.23, loaded);
    let n2 = source_water_coast_sample(p2.yx * 0.45, gx.yx * 0.45, gy.yx * 0.45, loaded);
    let n = 0.33 * (n0 + n1 + n2) * 2.0 - 1.0;
    return float3(river_turn(n.xy * lake.river.z, input.stream.zw) + relief, n.z);
}

// The sea's persistent foam (WaterMaterial__depthFull: a bubbly mat that tears into lace as there is less of it), carried
// along by the water: loose patches everywhere, more down rapids, at the edge of the sheet and wherever the ground or a
// rock comes up to the surface. None at the river's two ends. `depth`: metres of water straight down behind this pixel.
// source_river.rs puts the sea's foam pattern where a lake has its wind foam.
float river_foam(VertexOut input, float depth) {
    let amount = lake.river.y * input.depth.y;
    if (amount <= 0.0) { return 0.0; }
    let stream = input.stream.xy;
    let dx = ddx(stream);
    let dy = ddy(stream);
    let drift = float2(lake.river.w, 0.0);
    let p = stream - drift;
    let patches = textureSampleLevel(jka_lake_noise, jka_lake_repeat, p / RIVER_NOISE_M, 0.0).x;
    let broad = textureSampleLevel(jka_lake_noise, jka_lake_repeat,
        float2(p.x * 0.8 + p.y * 0.6, p.y * 0.8 - p.x * 0.6) / RIVER_FOAM_BROAD_M, 0.0).x;
    let edge = max(exp(-max(input.bank.x, 0.0) / 0.8), exp(-max(depth, 0.0) / 0.25));
    let coverage = saturate(amount * (0.24 + 0.1 * patches + 0.16 * broad + 0.25 * edge + 0.3 * saturate(input.bank.y)));
    if (coverage < 0.05) { return 0.0; }

    // Far off the pattern averages out: what it covers there on average, without reading it.
    let footprint = max(length(dx), length(dy)) * (11.1 / RIVER_FOAM_TILE_M);
    let average = 0.82 * smoothstep(0.1, 0.8, coverage);
    if (footprint >= 1.2) { return average; }

    // The finer layer runs a little slower, so the lace keeps breaking up and closing.
    // The coarse one would show its tile as rows of equal patches, so slow noise moves from one part of it to another.
    let shift = (textureSampleLevel(jka_lake_noise, jka_lake_repeat,
        float2(p.x * 0.6 - p.y * 0.8, p.x * 0.8 + p.y * 0.6) / RIVER_FOAM_SHIFT_M + float2(0.37, 0.11), 0.0).x * 0.5 + 0.5) * 7.0;
    let part = floor(shift);
    let tile = p / RIVER_FOAM_TILE_M;
    let tx = dx / RIVER_FOAM_TILE_M;
    let ty = dy / RIVER_FOAM_TILE_M;
    // Two parts blend only around the middle of a step; elsewhere one read is the whole answer.
    let blend = smoothstep(0.3, 0.7, shift - part);
    float2 p1 = float2(0.0);
    if (blend < 1.0) { p1 = twWindFoamMap.SampleGrad(smpAnisoRepeat, tile + river_foam_part(part), tx, ty).xy; }
    if (blend > 0.0) {
        let next = twWindFoamMap.SampleGrad(smpAnisoRepeat, tile + river_foam_part(part + 1.0), tx, ty).xy;
        p1 = blend < 1.0 ? lerp(p1, next, blend) : next;
    }
    let threshold = 1.05 - coverage * 1.1;
    let soft = 0.06 + footprint * 0.1;
    // The finer layer only counts where it could still lift the pattern to the threshold.
    float detail = 0.0;
    if (p1.x * 0.62 + 0.38 > threshold - soft) {
        let fine = 2.37 / RIVER_FOAM_TILE_M;
        let at = (stream - drift * 0.94) * fine;
        let gx = dx * fine;
        let gy = dy * fine;
        let p2 = twWindFoamMap.SampleGrad(smpAnisoRepeat, float2(at.x * 0.8 - at.y * 0.6, at.x * 0.6 + at.y * 0.8) + float2(0.31, 0.77),
            float2(gx.x * 0.8 - gx.y * 0.6, gx.x * 0.6 + gx.y * 0.8), float2(gy.x * 0.8 - gy.y * 0.6, gy.x * 0.6 + gy.y * 0.8)).x;
        let pattern = p1.x * 0.62 + p2 * 0.38;
        detail = smoothstep(threshold - soft, threshold + soft, pattern) * (p1.y * 0.25 + 0.8);
    }
    return lerp(detail, average, smoothstep(0.15, 1.2, footprint));
}
