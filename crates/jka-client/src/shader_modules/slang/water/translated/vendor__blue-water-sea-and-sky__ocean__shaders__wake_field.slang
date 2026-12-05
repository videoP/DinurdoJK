// WP04 translated source fragment: vendor/blue-water-sea-and-sky/ocean/shaders/wake_field.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.











struct Level {
    int size;
    int source_size;
    int from_state;
    int coarser_size;
    uint2 taps;
    uint2 padding;
};struct Step {
    int size;
    int top_size;
    int break_cells;
    int count;
    int2 shift;
    uint2 taps;
    float cell_size;
    float acceleration;
    float damping;
    float foam_decay;
    float foam_diffusion;
    float foam_strength;
    float foam_threshold;
    float min_radius;
    float4 segments[16];
    float4 shapes[16];
    float4 breaks[16];
    int4 disturbances;
    float4 impulse_paths[16];
    float4 impulse_shapes[16];
    float4 zone_paths[16];
    float4 zone_shapes[16];
};[[vk::binding(0, 0)]] Texture2D<float4> source : register(t0, space0);
[[vk::binding(1, 0)]] Texture2D<float4> coarser : register(t1, space0);
[[vk::binding(2, 0)]] [vk::image_format("r32f")] RWTexture2D<float> out_level : register(u2, space0);
[[vk::binding(3, 0)]] [vk::image_format("rgba32f")] RWTexture2D<float4> out_state : register(u3, space0);
[[vk::binding(4, 0)]] [vk::image_format("rgba16f")] RWTexture2D<float4> out_display : register(u4, space0);
[[vk::binding(5, 0)]] ConstantBuffer<Step> step_params : register(b5, space0);
[[vk::binding(6, 0)]] StructuredBuffer<float4> taps : register(t6, space0);
[[vk::binding(7, 0)]] ConstantBuffer<Level> level : register(b7, space0);

static const float STEP = 1.0 / 30.0;

static const float MAX_HEIGHT = 8.0;

static const float SPONGE = 0.06;
static const float SPONGE_DAMPING = 1.5;

static const float HULL_FOAM = 0.3;

static const float BREAK_RATE = 1.0;

static const float BREAK_FADE = 1.5;


float spine_distance2(float2 position, float4 path) {
    let along = path.zw - path.xy;
    let offset = position - path.xy;
    let t = clamp(dot(offset, along) / max(dot(along, along), 1e-6), 0.0, 1.0);
    let miss = offset - along * t;
    return dot(miss, miss);
}


float4 load(Texture2D<float4> tex, int2 cell, int size) {
    return wp_load(tex, clamp(cell, int2(0), int2(size - 1)), 0);
}



float upsample(Texture2D<float4> tex, int2 fine, int size) {
    let coarse = float2(fine) * 0.5 - 0.25;
    let low = int2(floor(coarse));
    let t = frac(coarse);
    let row0 = lerp(load(tex, low, size).x, load(tex, low + int2(1, 0), size).x, t.x);
    let row1 = lerp(load(tex, low + int2(0, 1), size).x, load(tex, low + int2(1, 1), size).x, t.x);
    return lerp(row0, row1, t.y);
}


float reducible(int2 cell) {
    let texel = load(source, cell, level.source_size);
    return select(level.from_state != 0, texel.x + texel.w, texel.x);
}


[shader("compute")]
[numthreads(8, 8, 1)]
void reduce_pass(uint3 id : SV_DispatchThreadID) {
    let cell = int2(id.xy);
    if (any(cell >= int2(level.size))) {
        return;
    }
    var binomial = wp_array_75f7ed482f(1.0, 3.0, 3.0, 1.0);
    let base = cell * 2 - 1;
    var sum = 0.0;
    for (var b = 0; b < 4; b++) {
        for (var a = 0; a < 4; a++) {
            sum += reducible(base + int2(a, b)) * (binomial[a] * binomial[b] / 64.0);
        }
    }
    wp_store(out_level, cell, float4(sum, 0.0, 0.0, 1.0));
}


[shader("compute")]
[numthreads(8, 8, 1)]
void collapse_pass(uint3 id : SV_DispatchThreadID) {
    let cell = int2(id.xy);
    if (any(cell >= int2(level.size))) {
        return;
    }
    var sum = 0.0;
    for (var i = level.taps.x; i < level.taps.x + level.taps.y; i++) {
        let tap = taps[i];
        sum += load(source, cell + int2(tap.xy), level.size).x * tap.z;
    }
    if (level.coarser_size > 0) {
        sum += upsample(coarser, cell, level.coarser_size);
    }
    wp_store(out_level, cell, float4(sum, 0.0, 0.0, 1.0));
}





[shader("compute")]
[numthreads(8, 8, 1)]
void step_pass(uint3 id : SV_DispatchThreadID) {
    let n = step_params.size;
    let cell = int2(id.xy);
    if (any(cell >= int2(n))) {
        return;
    }
    let source_cell = cell + step_params.shift;
    let inside = all(source_cell >= int2(0)) && all(source_cell < int2(n));
    let center = load(source, source_cell, n);
    let h = center.x;
    let previous = center.y;
    let foam = center.z;
    var vertical = 0.0;
    for (var i = step_params.taps.x; i < step_params.taps.x + step_params.taps.y; i++) {
        let tap = taps[i];
        let texel = load(source, source_cell + int2(tap.xy), n);
        vertical += (texel.x + texel.w) * tap.z;
    }
    vertical += upsample(coarser, source_cell, step_params.top_size);
    let texel = float2(cell);
    let edge = min(min(texel.x, texel.y), float(n - 1) - max(texel.x, texel.y));
    let sponge = 1.0 - smoothstep(0.0, float(n) * SPONGE, edge);
    let a = step_params.damping + sponge * sponge * (SPONGE_DAMPING * STEP / 2.0);
    let height = clamp((h * 2.0 - (1.0 - a) * previous - step_params.acceleration * vertical) / (a + 1.0), -MAX_HEIGHT, MAX_HEIGHT);
    let reach = int2(step_params.break_cells, 0);
    let up = int2(0, step_params.break_cells);
    let slope = float2(
        load(source, source_cell + reach, n).x - load(source, source_cell - reach, n).x,
        load(source, source_cell + up, n).x - load(source, source_cell - up, n).x,
    ) / (step_params.cell_size * (float(step_params.break_cells) * 2.0));
    let spread = (load(source, source_cell + int2(1, 0), n).z + load(source, source_cell + int2(-1, 0), n).z
        + load(source, source_cell + int2(0, 1), n).z + load(source, source_cell + int2(0, -1), n).z - foam * 4.0)
        * step_params.foam_diffusion;
    
    let position = (float2(cell) + (0.5 - float(n) / 2.0)) * step_params.cell_size;
    
    
    var ringed = 0.0;
    for (var i = 0; i < step_params.disturbances.y; i++) {
        let zone = step_params.zone_shapes[i];
        let d = sqrt(spine_distance2(position, step_params.zone_paths[i]));
        ringed = max(ringed, zone.z * (1.0 - smoothstep(zone.x, zone.x + zone.y, d)));
    }
    var head = 0.0;
    var wash = 0.0;
    
    var own = 0.0;
    for (var i = 0; i < step_params.count; i++) {
        let segment = step_params.segments[i];
        let shape = step_params.shapes[i];
        let along = segment.zw - segment.xy;
        let offset = position - segment.xy;
        let t = clamp(dot(offset, along) / max(dot(along, along), 1e-6), 0.0, 1.0);
        let miss = offset - along * t;
        let radius = max(shape.x, step_params.min_radius);
        let footprint = exp(dot(miss, miss) / (radius * radius) * -2.0);
        head += shape.y * footprint;
        wash = max(wash, shape.z * footprint);
        let breaks = step_params.breaks[i];
        let side = sqrt(spine_distance2(position, float4(segment.zw, breaks.xy)));
        own = max(own, 1.0 - smoothstep(breaks.z, breaks.z * BREAK_FADE + step_params.min_radius, side));
    }
    
    
    
    let breaking = max(length(slope) - step_params.foam_threshold, 0.0) / step_params.foam_threshold
        * (step_params.foam_strength * BREAK_RATE * STEP) * (1.0 - ringed) * own;
    let hull = wash * step_params.foam_strength * HULL_FOAM;
    
    var lift = 0.0;
    var press = 0.0;
    var struck = 0.0;
    for (var i = 0; i < step_params.disturbances.x; i++) {
        let shape = step_params.impulse_shapes[i];
        let radius = max(shape.x, step_params.min_radius);
        let s = spine_distance2(position, step_params.impulse_paths[i]) / (radius * radius);
        if (s < 12.0) {
            let bell = exp(-s);
            lift += shape.y * (1.0 - s) * bell;
            press += shape.z * bell;
            struck = max(struck, shape.w * bell);
        }
    }
    let laid = max(hull, struck);
    let updated = float4(
        clamp(height + lift, -MAX_HEIGHT, MAX_HEIGHT),
        clamp(h + lift, -MAX_HEIGHT, MAX_HEIGHT),
        max((foam + spread) * step_params.foam_decay + breaking, laid),
        head + press,
    );
    wp_store(out_state, cell, select(inside, updated, float4(lift, lift, laid, head + press)));
}


[shader("compute")]
[numthreads(8, 8, 1)]
void display_pass(uint3 id : SV_DispatchThreadID) {
    let n = step_params.size;
    let cell = int2(id.xy);
    if (any(cell >= int2(n))) {
        return;
    }
    let center = load(source, cell, n);
    let slope = float2(
        load(source, cell + int2(1, 0), n).x - load(source, cell + int2(-1, 0), n).x,
        load(source, cell + int2(0, 1), n).x - load(source, cell + int2(0, -1), n).x,
    ) / (step_params.cell_size * 2.0);
    wp_store(out_display, cell, float4(center.x, slope, center.z));
}

func wp_array_75f7ed482f(a0: float, a1: float, a2: float, a3: float) -> float[4] { var a: float[4] = {a0, a1, a2, a3}; return a; }
