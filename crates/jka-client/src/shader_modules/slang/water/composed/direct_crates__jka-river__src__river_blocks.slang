// WP04 source candidate, offline assembled before translation.
// Direct declaration candidate; host composition must be matched
#include "../translated/wp04_compat.slang"







struct Template {
    uint indices;
    uint first;
    uint pad0;
    uint pad1;
};struct Settings {
    uint2 cells;
    uint2 blocks;
    Template templates[4];
};[[vk::binding(0, 0)]] ConstantBuffer<Settings> settings : register(b0, space0);
[[vk::binding(1, 0)]] Texture2D<float4> surface : register(t1, space0);
[[vk::binding(2, 0)]] RWStructuredBuffer<uint> flags : register(u2, space0);
[[vk::binding(3, 0)]] RWStructuredBuffer<uint> blocks : register(u3, space0);
[[vk::binding(4, 0)]] RWStructuredBuffer<uint> args : register(u4, space0);
struct Tuning {
    float4 grid;
    float4 wave;
};[[vk::binding(5, 0)]] ConstantBuffer<Tuning> tuning : register(b5, space0);
[[vk::binding(6, 0)]] RWStructuredBuffer<uint> template_of : register(u6, space0);

[[vk::binding(7, 0)]] RWStructuredBuffer<float> block_score : register(u7, space0);


struct Wake {
    int4 count;
    int4 rects[16];
};[[vk::binding(8, 0)]] ConstantBuffer<Wake> wake : register(b8, space0);
struct ViewWedge {
    float4 planes[2];
};[[vk::binding(9, 0)]] ConstantBuffer<ViewWedge> view_wedge : register(b9, space0);



bool visible_block(uint i) {
    let lo = float2(uint2(i % settings.blocks.x, i / settings.blocks.x) * 16u);
    let hi = min(lo + float2(16.0), float2(settings.cells));
    for (var j = 0u; j < 2u; j++) {
        let p = view_wedge.planes[j];
        let support = select(p.xy >= float2(0.0), hi, lo);
        if (dot(p.xy, support) + p.z < 0.0) { return false; }
    }
    return true;
}

static const int BLOCK = 16;
static const int SPAN = 18; 

groupshared Atomic<uint> live;


[shader("compute")]
[numthreads(64, 1, 1)]
void mark(uint3 block : SV_GroupID, uint lane : SV_GroupIndex) {
    if (lane == 0u) { (live).store(0u); }
    GroupMemoryBarrierWithGroupSync();
    let first = int2(block.xy) * BLOCK - int2(1);
    let size = int2(settings.cells);
    for (var i = int(lane); i < SPAN * SPAN; i += 64) {
        let cell = first + int2(i % SPAN, i / SPAN);
        if (all(cell >= int2(0)) && all(cell < size) && wp_load(surface, cell, 0).y > 1e-8) {
            (live).store(1u);
        }
    }
    GroupMemoryBarrierWithGroupSync();
    if (lane == 0u) {
        flags[block.y * settings.blocks.x + block.x] = (live).load();
    }
}


[shader("compute")]
[numthreads(64, 1, 1)]
void mark_all(uint3 id : SV_DispatchThreadID) {
    if (id.x < settings.blocks.x * settings.blocks.y) { flags[id.x] = 1u; }
}

groupshared uint scan[256];
groupshared uint base;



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





static const uint TEMPLATE_FULL = 0u;  
static const uint TEMPLATE_STEP2 = 1u; 
static const uint TEMPLATE_STEP4 = 2u;
static const uint TEMPLATE_STEP8 = 3u;
static const uint TEMPLATES = 4u;



















static const uint SCORE_RANK = 6u;
static const float CLIFF_CELLS = 4.0;
static const float SCORE_DECAY = 0.97;
static const float COARSEN_MARGIN = 1.5;
static const float WAKE_SCORE = 4.0;
static const uint BINS = 12u; 
groupshared Atomic<uint> lod_wet;
groupshared Atomic<uint> lod_dry;

groupshared Atomic<int> lod_wet_top;
groupshared Atomic<int> lod_dry_top;
groupshared Atomic<uint> lod_histogram[12];

float height_at(int2 cell) {
    return wp_load(surface, clamp(cell, int2(0), int2(settings.cells) - int2(1)), 0).x;
}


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


uint level_of(float score) {
    if (score >= 1.0) { return TEMPLATE_FULL; }
    if (score >= 0.25) { return TEMPLATE_STEP2; }
    if (score >= 0.0625) { return TEMPLATE_STEP4; }
    return TEMPLATE_STEP8;
}

void classify_block(uint3 block, uint lane, bool force_all) {
    if (lane == 0u) {
        (lod_wet).store(0u);
        (lod_dry).store(0u);
        (lod_wet_top).store(-2147483647);
        (lod_dry_top).store(-2147483647);
    }
    if (lane < BINS) { (lod_histogram[lane]).store(0u); }
    GroupMemoryBarrierWithGroupSync();
    
    
    let first = int2(block.xy) * BLOCK - int2(1);
    let size = int2(settings.cells);
    let cell_cm = max(tuning.grid.x, 1e-3);
    for (var i = int(lane); i < SPAN * SPAN; i += 64) {
        let cell = first + int2(i % SPAN, i / SPAN);
        if (all(cell >= int2(0)) && all(cell < size)) {
            let s = wp_load(surface, cell, 0);
            let top = int(clamp(ceil(s.x), -2.0e9, 2.0e9));
            if (s.y > 1e-8) {
                (lod_wet).store(1u);
                (lod_wet_top).max(top);
                let dx = height_at(cell - int2(1, 0)) + height_at(cell + int2(1, 0)) - 2.0 * s.x;
                let dy = height_at(cell - int2(0, 1)) + height_at(cell + int2(0, 1)) - 2.0 * s.x;
                let curvature = max(max(abs(dx), abs(dy)) - 4.0 * half_ulp(s.x), 0.0) / cell_cm;
                let score = max(curvature / 0.3, wave_weight(length(s.zw)) / 0.35);
                (lod_histogram[score_bin(score)]).add(1u);
            } else {
                (lod_dry).store(1u);
                (lod_dry_top).max(top);
            }
        }
    }
    GroupMemoryBarrierWithGroupSync();
    if (lane == 0u) {
        let i = block.y * settings.blocks.x + block.x;
        let wet = (lod_wet).load() != 0u;
        flags[i] = select(wet || force_all, 1u, 0u);
        
        var measured = 0.0;
        var seen = 0u;
        for (var b = int(BINS) - 1; b > 0; b--) {
            seen += (lod_histogram[b]).load();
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
            if ((lod_dry).load() != 0u) {
                choice = min(choice, TEMPLATE_STEP4);
                let rise = float((lod_dry_top).load()) - float((lod_wet_top).load());
                if (rise > CLIFF_CELLS * cell_cm) { choice = TEMPLATE_FULL; }
            }
            if (woken) { choice = TEMPLATE_FULL; }
        }
        template_of[i] = choice;
    }
}


[shader("compute")]
[numthreads(64, 1, 1)]
void mark_adaptive(uint3 block : SV_GroupID, uint lane : SV_GroupIndex) {
    classify_block(block, lane, false);
}


[shader("compute")]
[numthreads(64, 1, 1)]
void mark_adaptive_all(uint3 block : SV_GroupID, uint lane : SV_GroupIndex) {
    classify_block(block, lane, true);
}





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


