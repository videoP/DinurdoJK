// Camera-window block culling (not Unreal). The window grid draws as
// BLOCK x BLOCK-cell instances; a block is live when any cell within one cell
// of it holds water depth. A quad's vertices and pixels read only the cells
// within one cell of it (cell-centred bilinear zero loads), and the material
// discards every pixel whose bilinear depth is zero, so a culled block could
// not have produced a visible pixel.

struct Template {
    uint indices;
    uint first;
    uint pad0;
    uint pad1;
};

struct Settings {
    uint2 cells;
    uint2 blocks;
    Template templates[4];
};

[[vk::binding(0, 0)]] ConstantBuffer<Settings> settings : register(b0, space0);

[[vk::binding(1, 0)]] Texture2D<float4> surface : register(t1, space0);

[[vk::binding(2, 0)]] RWStructuredBuffer<uint> flags : register(u2, space0);

uint djk_length_flags() { uint n, stride; flags.GetDimensions(n,stride); return n; }

[[vk::binding(3, 0)]] RWStructuredBuffer<uint> blocks : register(u3, space0);

uint djk_length_blocks() { uint n, stride; blocks.GetDimensions(n,stride); return n; }

[[vk::binding(4, 0)]] RWStructuredBuffer<uint> args : register(u4, space0);

uint djk_length_args() { uint n, stride; args.GetDimensions(n,stride); return n; }

struct Tuning {
    float4 grid;
    float4 wave;
};

[[vk::binding(5, 0)]] ConstantBuffer<Tuning> tuning : register(b5, space0);

[[vk::binding(6, 0)]] RWStructuredBuffer<uint> template_of : register(u6, space0);

uint djk_length_template_of() { uint n, stride; template_of.GetDimensions(n,stride); return n; }

// B hysteresis: each block's held (decaying) turbulence score.
[[vk::binding(7, 0)]] RWStructuredBuffer<float> block_score : register(u7, space0);

uint djk_length_block_score() { uint n, stride; block_score.GetDimensions(n,stride); return n; }

// B: blocks [x0, y0]..[x1, y1] around the solver's wake bodies (player
// water deformation). They keep the tile resolution while a body is there.
struct Wake {
    int4 count;
    int4 rects[16];
};

[[vk::binding(8, 0)]] ConstantBuffer<Wake> wake : register(b8, space0);

struct ViewWedge {
    float4 planes[2];
};

[[vk::binding(9, 0)]] ConstantBuffer<ViewWedge> view_wedge : register(b9, space0);

// Planes bound a visible XY wedge; a zero plane accepts every block.
// This filters only render instances, never the shared wet/foam flags.
bool visible_block(uint i) {
    let lo = float2(uint2(i % settings.blocks.x, i / settings.blocks.x) * 16u);
    let hi = min(lo + float2(16.0), float2(settings.cells));
    for (var j = 0u; j < 2u; j++) {
        let p = view_wedge.planes[j];
        let support = djk_select(lo, hi, p.xy >= float2(0.0));
        if (dot(p.xy, support) + p.z < 0.0) { return false; }
    }
    return true;
}

static const int BLOCK = 16;

static const int SPAN = 18;

groupshared uint live;

// One workgroup per block.
[shader("compute")]
[numthreads(64, 1, 1)]
void mark(uint3 block : SV_GroupID, uint lane : SV_GroupIndex) {
    if (lane == 0u) { live = 0u; }
    GroupMemoryBarrierWithGroupSync();
    let first = int2(block.xy) * BLOCK - int2(1);
    let size = int2(settings.cells);
    for (var i = int(lane); i < SPAN * SPAN; i += 64) {
        let cell = first + int2(i % SPAN, i / SPAN);
        if (all(cell >= int2(0)) && all(cell < size) && textureLoad(surface, cell, 0).y > 1e-8) {
            live = 1u;
        }
    }
    GroupMemoryBarrierWithGroupSync();
    if (lane == 0u) {
        flags[block.y * settings.blocks.x + block.x] = live;
    }
}

// r_riverBlockCull 0: every block live (the full grid, for A/B).
[shader("compute")]
[numthreads(64, 1, 1)]
void mark_all(uint3 id : SV_DispatchThreadID) {
    if (id.x < settings.blocks.x * settings.blocks.y) { flags[id.x] = 1u; }
}

groupshared uint scan[256];

groupshared uint base;

// One workgroup: ordered compaction of the live blocks (row-major, as the
// static grid draws) and the DrawIndexedIndirect arguments.
[shader("compute")]
[numthreads(256, 1, 1)]
void compact(uint lane : SV_GroupIndex) {
    let count = settings.blocks.x * settings.blocks.y;
    if (lane == 0u) { base = 0u; }
    GroupMemoryBarrierWithGroupSync();
    let chunks = (count + 255u) / 256u;
    for (var chunk = 0u; chunk < chunks; chunk++) {
        let i = chunk * 256u + lane;
        var flag = 0u;
        if (i < count && visible_block(i)) { flag = flags[i]; }
        scan[lane] = flag;
        GroupMemoryBarrierWithGroupSync();
        for (var offset = 1u; offset < 256u; offset <<= 1u) {
            var add = 0u;
            if (lane >= offset) { add = scan[lane - offset]; }
            GroupMemoryBarrierWithGroupSync();
            scan[lane] += add;
            GroupMemoryBarrierWithGroupSync();
        }
        let start = base;
        if (flag != 0u) {
            blocks[start + scan[lane] - 1u] = (i % settings.blocks.x) | ((i / settings.blocks.x) << 16u);
        }
        GroupMemoryBarrierWithGroupSync();
        if (lane == 255u) { base = start + scan[255]; }
        GroupMemoryBarrierWithGroupSync();
    }
    if (lane == 0u) {
        args[0] = uint(BLOCK * BLOCK * 6);
        args[1] = base;
        args[2] = 0u;
        args[3] = 0u;
        args[4] = 0u;
    }
}

// r_riverAdaptiveMesh 1 (B, renderer only): each live block's mesh from its
// water's turbulence, with no distance term. It only removes triangles: the
// tile resolution (FULL) is the most any block gets. Templates
// (river_blocks.rs):
static const uint TEMPLATE_FULL = 0u;

static const uint TEMPLATE_STEP2 = 1u;

static const uint TEMPLATE_STEP4 = 2u;

static const uint TEMPLATE_STEP8 = 3u;

static const uint TEMPLATES = 4u;

//
// Each wet cell scores max(curvature / 0.3, waves / 0.35):
//   curvature: the solved surface height's largest second difference there,
//     in cells (cm / cell size), less fp16 rounding. A step-L interior
//     misses about curvature * L^2 / 8 of height, so each coarser template
//     needs a 4x smaller score.
//   waves: the vertex wave height's speed response, pow(response, power)
//     (river_advected_height): fast water carries bigger vertex waves.
// The block's score is its SCORE_RANK-th roughest cell (a log2 histogram),
// so a few noisy cells cannot hold a calm block at full detail. Hysteresis:
// the stored score rises at once and decays by SCORE_DECAY per update
// (solver frame), and a block coarsens only when that score is
// COARSEN_MARGIN below the coarser template's threshold. Blocks with wet
// and dry cells stay STEP4 or finer (the bank's extrapolated heights meet
// the water there). A bank whose dry cells stand more than CLIFF_CELLS cell
// widths above the block's highest water stays FULL: the solver resets
// colliders (void walls: the capture top) to their bed, and render-height
// extrapolation reaches only the smoothing radius, so a coarse vertex there
// would pull a still-wet triangle up into a spike.
static const uint SCORE_RANK = 6u;

static const float CLIFF_CELLS = 4.0;

static const float SCORE_DECAY = 0.97;

static const float COARSEN_MARGIN = 1.5;

static const float WAKE_SCORE = 4.0;

static const uint BINS = 12u;

groupshared uint lod_wet;

groupshared uint lod_dry;

// Highest wet / dry surface height in the neighbourhood, whole cm.
groupshared int lod_wet_top;

groupshared int lod_dry_top;

groupshared uint lod_histogram[12];

float height_at(int2 cell) {
    return textureLoad(surface, clamp(cell, int2(0), int2(settings.cells) - int2(1)), 0).x;
}

// Rounding step of an RGBA16Float value of magnitude |h|.
float half_ulp(float h) {
    return exp2(floor(log2(max(abs(h), 6.1e-5))) - 10.0);
}

float wave_weight(float speed) {
    let response = smoothstep(tuning.wave.y, tuning.wave.z, speed);
    let a = lerp(1.0, response, 1.0 - clamp(tuning.wave.x, 0.0, 1.0));
    return pow(max(a, 0.0), tuning.wave.w);
}

uint score_bin(float score) {
    if (!(score >= exp2(-7.0))) { return 0u; }
    return uint(clamp(floor(log2(min(score, 1.0e9))) + 8.0, 0.0, float(BINS - 1u)));
}

// FULL at score 1, then each template at a 4x smaller score.
uint level_of(float score) {
    if (score >= 1.0) { return TEMPLATE_FULL; }
    if (score >= 0.25) { return TEMPLATE_STEP2; }
    if (score >= 0.0625) { return TEMPLATE_STEP4; }
    return TEMPLATE_STEP8;
}

void classify_block(uint3 block, uint lane, bool force_all) {
    if (lane == 0u) {
        lod_wet = 0u;
        lod_dry = 0u;
        lod_wet_top = -2147483647;
        lod_dry_top = -2147483647;
    }
    if (lane < BINS) { lod_histogram[lane] = 0u; }
    GroupMemoryBarrierWithGroupSync();


    let first = int2(block.xy) * BLOCK - int2(1);
    let size = int2(settings.cells);
    let cell_cm = max(tuning.grid.x, 1e-3);
    for (var i = int(lane); i < SPAN * SPAN; i += 64) {
        let cell = first + int2(i % SPAN, i / SPAN);
        if (all(cell >= int2(0)) && all(cell < size)) {
            let s = textureLoad(surface, cell, 0);
            let top = int(clamp(ceil(s.x), -2.0e9, 2.0e9));
            if (s.y > 1e-8) {
                lod_wet = 1u;
                InterlockedMax(lod_wet_top, top);
                let dx = height_at(cell - int2(1, 0)) + height_at(cell + int2(1, 0)) - 2.0 * s.x;
                let dy = height_at(cell - int2(0, 1)) + height_at(cell + int2(0, 1)) - 2.0 * s.x;
                let curvature = max(max(abs(dx), abs(dy)) - 4.0 * half_ulp(s.x), 0.0) / cell_cm;
                let score = max(curvature / 0.3, wave_weight(length(s.zw)) / 0.35);
                InterlockedAdd(lod_histogram[score_bin(score)], 1u);
            } else {
                lod_dry = 1u;
                InterlockedMax(lod_dry_top, top);
            }
        }
    }
    GroupMemoryBarrierWithGroupSync();
    if (lane == 0u) {
        let i = block.y * settings.blocks.x + block.x;
        let wet = lod_wet != 0u;
        flags[i] = djk_select(0u, 1u, wet || force_all);

        var measured = 0.0;
        var seen = 0u;
        for (var b = int(BINS) - 1; b > 0; b--) {
            seen += lod_histogram[b];
            if (seen >= SCORE_RANK) {
                measured = exp2(float(b) - 8.0);
                break;
            }
        }
        var woken = false;
        for (var k = 0; k < min(wake.count.x, 16); k++) {
            let r = wake.rects[k];
            let at = int2(block.xy);
            if (all(at >= r.xy) && all(at <= r.zw)) { woken = true; }
        }
        var held = max(measured, block_score[i] * SCORE_DECAY);

        if (woken) { held = max(held, WAKE_SCORE / max(tuning.grid.y, 0.05)); }
        block_score[i] = held;
        let score = held * tuning.grid.y;
        var choice = TEMPLATE_STEP8;
        if (wet) {
            let previous = min(template_of[i], TEMPLATE_STEP8);
            let wanted = level_of(score);
            if (wanted < previous) {
                choice = wanted;
            } else {
                choice = max(previous, level_of(score * COARSEN_MARGIN));
            }
            if (lod_dry != 0u) {
                choice = min(choice, TEMPLATE_STEP4);
                let rise = float(lod_dry_top) - float(lod_wet_top);
                if (rise > CLIFF_CELLS * cell_cm) { choice = TEMPLATE_FULL; }
            }
            if (woken) { choice = TEMPLATE_FULL; }
        }
        template_of[i] = choice;
    }
}

// One workgroup per block (r_riverBlockCull 1).
[shader("compute")]
[numthreads(64, 1, 1)]
void mark_adaptive(uint3 block : SV_GroupID, uint lane : SV_GroupIndex) {
    classify_block(block, lane, false);
}

// r_riverBlockCull 0: every block live, still classified.
[shader("compute")]
[numthreads(64, 1, 1)]
void mark_adaptive_all(uint3 block : SV_GroupID, uint lane : SV_GroupIndex) {
    classify_block(block, lane, true);
}

// One workgroup: compact into one bucket per template, bucket t at
// [t * count, (t + 1) * count). Record t starts at template t's first
// index; first_instance stays 0 (no INDIRECT_FIRST_INSTANCE): the template's
// index values carry t to vs_block.
[shader("compute")]
[numthreads(256, 1, 1)]
void compact_adaptive(uint lane : SV_GroupIndex) {
    let count = settings.blocks.x * settings.blocks.y;
    let chunks = (count + 255u) / 256u;
    for (var t = 0u; t < TEMPLATES; t++) {
        if (lane == 0u) { base = 0u; }
        GroupMemoryBarrierWithGroupSync();
        for (var chunk = 0u; chunk < chunks; chunk++) {
            let i = chunk * 256u + lane;
            var flag = 0u;
            if (i < count && flags[i] != 0u && template_of[i] == t && visible_block(i)) { flag = 1u; }
            scan[lane] = flag;
            GroupMemoryBarrierWithGroupSync();
            for (var offset = 1u; offset < 256u; offset <<= 1u) {
                var add = 0u;
                if (lane >= offset) { add = scan[lane - offset]; }
                GroupMemoryBarrierWithGroupSync();
                scan[lane] += add;
                GroupMemoryBarrierWithGroupSync();
            }
            let start = base;
            if (flag != 0u) {
                blocks[t * count + start + scan[lane] - 1u] = (i % settings.blocks.x) | ((i / settings.blocks.x) << 16u);
            }
            GroupMemoryBarrierWithGroupSync();
            if (lane == 255u) { base = start + scan[255]; }
            GroupMemoryBarrierWithGroupSync();
        }
        if (lane == 0u) {
            args[t * 5u] = settings.templates[t].indices;
            args[t * 5u + 1u] = base;
            args[t * 5u + 2u] = settings.templates[t].first;
            args[t * 5u + 3u] = 0u;
            args[t * 5u + 4u] = 0u;
        }
        GroupMemoryBarrierWithGroupSync();
    }
}
