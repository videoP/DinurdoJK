// Ninja lava patch: added to ninja_lava_surface.slang by the renderer.
float2 unpack2x16snorm(uint v) { return unpackSnorm2x16ToFloat(v); }
struct FluidBody {
    float4 origin;
    float4 grid;
};
struct FluidFar {
    float4 origin;
    int4 lattice;
    float4 lod;
    float4 window;
    uint4 format;
};
struct FluidFarInstance {
    float4 translation;
    uint4 packed;
    float4 scale;
    float4 ambient;
    float4 directed;
};
struct FluidPatchParams {
    float4 activity;
};
struct FluidPatchOut {
    float4 clip : SV_Position;
    [[vk::location(0)]] float3 world_cm : TEXCOORD0;
    [[vk::location(1)]] float3 ambient : TEXCOORD1;
    [[vk::location(2)]] float3 directed : TEXCOORD2;
    [[vk::location(3)]] float3 light_dir : TEXCOORD3;
    [[vk::location(4)]] float3 normal : TEXCOORD4;
    [[vk::location(5)]] float2 lookup : TEXCOORD5;
    [[vk::location(6)]] float base_z : TEXCOORD6;
    [[vk::location(7)]] float2 flow_shift : TEXCOORD7;
};
struct FluidEvent {
    float2 centre;
    float radius;
    float phase;
    float size;
    float strength;
    bool upwell;
};
[[vk::binding(0, 2)]] ConstantBuffer<FluidBody> fluid_body : register(b0, space2);
[[vk::binding(1, 2)]] Texture2D<float4> fluid_grid : register(t1, space2);
[[vk::binding(2, 2)]] Texture2D<float4> fluid_normals : register(t2, space2);
[[vk::binding(3, 2)]] SamplerState fluid_normal_sampler : register(s3, space2);
[[vk::binding(4, 2)]] Texture2D<float4> fluid_ambient : register(t4, space2);
[[vk::binding(5, 2)]] Texture2D<float4> fluid_directed : register(t5, space2);
[[vk::binding(6, 2)]] SamplerState fluid_ambient_sampler : register(s6, space2);
[[vk::binding(15, 2)]] StructuredBuffer<uint> fluid_blocks : register(t15, space2);
uint djk_length_fluid_blocks() { uint n, stride; fluid_blocks.GetDimensions(n,stride); return n; }
[[vk::binding(10, 2)]] ConstantBuffer<FluidFar> fluid_far : register(b10, space2);
[[vk::binding(11, 2)]] StructuredBuffer<int> fluid_far_slots : register(t11, space2);
uint djk_length_fluid_far_slots() { uint n, stride; fluid_far_slots.GetDimensions(n,stride); return n; }
[[vk::binding(12, 2)]] StructuredBuffer<float4> fluid_far_surface : register(t12, space2);
uint djk_length_fluid_far_surface() { uint n, stride; fluid_far_surface.GetDimensions(n,stride); return n; }
[[vk::binding(13, 2)]] StructuredBuffer<uint> fluid_far_normals : register(t13, space2);
uint djk_length_fluid_far_normals() { uint n, stride; fluid_far_normals.GetDimensions(n,stride); return n; }
[[vk::binding(14, 2)]] StructuredBuffer<FluidFarInstance> fluid_far_instances : register(t14, space2);
uint djk_length_fluid_far_instances() { uint n, stride; fluid_far_instances.GetDimensions(n,stride); return n; }
[[vk::binding(0, 3)]] ConstantBuffer<FluidPatchParams> fluid_params : register(b0, space3);
static const float FLUID_WET = 1e-8;
static const float FLUID_LAVA_PER_RIVER = LAVA_CM_PER_UNIT / FLUID_RIVER_CM;
static const uint FLUID_BLOCK_VERTICES = (FLUID_BLOCK + 1u) * (FLUID_BLOCK + 1u);
static const float FLUID_PI = 3.14159265;
static const float4 FLUID_IDLE_SIM = float4(0.0, 0.0, 1.0, 0.01);
static const float3 FLUID_IDLE_SIM_NORMAL = float3(0.0, 0.0, 1.0);
static const float FLUID_EVENT_DEPTH_CM = 60.0;
static const float FLUID_RELIEF_DEPTH_CM = 100.0;
float3 river_unpack_normal(uint packed);
float4 river_edge_bspline(float t);
float river_edge_wet(float4 s);
float river_edge_blend(float2 f, float4 r0, float4 r1, float4 r2, float4 r3);
float river_edge_load(Texture2D<float4> grid, int2 cell);
float4 river_edge_row(Texture2D<float4> grid, int2 cell);
float river_edge_coverage(Texture2D<float4> grid, float2 uv);
float3 fluid_up_normal(float3 n);
float3 fluid_octahedral_decode(float2 e);
float fluid_lip_lift(float4 a, float4 b, float4 c, float4 d, float bilinear_height, float dx);
float fluid_event_hash(int2 cell, int slot, int salt);
FluidEvent fluid_event(float2 xy, float cell_cm, float period_min, float period_extra, bool upwell, float strength, int salt);
float3 fluid_event_shape(FluidEvent e, float2 xy);
float2 fluid_event_heat(FluidEvent e, float2 xy, float crust);
FluidEvent fluid_bubble_event(float2 xy, float depth_cm);
FluidEvent fluid_upwell_event(float2 xy, float depth_cm);
float3 fluid_events_shape(float2 xy, float depth_cm);
float2 fluid_events_heat(float2 xy, float depth_cm, float crust);
FluidPatchOut fluid_patch_out(float3 river, float3 normal, float depth, float4 ambient, float4 directed, float2 lookup);
float4 fluid_zero_load(int2 cell);
float4 fluid_window_field(float2 uv);
int fluid_far_index(int2 cell);
float4 fluid_far_load(int2 cell);
float3 fluid_far_normal_load(int2 cell);
float4 fluid_far_field(float2 world_xy);
float3 fluid_far_base_normal(float2 world_xy);
float fluid_far_dry_vertex_height(float2 world_xy, float2 quad_size, float own);
float4 fluid_far_morph(float3 original, float2 eye_xy, float2 morph_origin, float lod_level, float lod_scale, float2 quad_size, float height_lod_factor);
float fluid_velocity_unit(NinjaRiverFlowParams p);
NinjaLavaSurface fluid_patch_surface(FluidPatchOut in, float4 field, bool front);
float4 fluid_lit(FluidPatchOut in, NinjaLavaSurface s);
float4 fluid_far_edge_row(int2 cell);
float fluid_far_coverage(float2 world_xy);
bool fluid_window_wet(float2 uv);
bool fluid_far_wet(float2 world_xy);
float3 river_unpack_normal(uint packed) {
if (packed == 0u) { return float3(0.0, 0.0, 1.0); }
    let e = unpack2x16snorm(packed);
    var n = float3(e, 1.0 - abs(e.x) - abs(e.y));
    let t = max(-n.z, 0.0);
    n.x += djk_select(t, -t, n.x >= 0.0);
    n.y += djk_select(t, -t, n.y >= 0.0);
    return normalize(n);
}
float4 river_edge_bspline(float t) {
let s = 1.0 - t;
    let t2 = t * t;
    let t3 = t2 * t;
    return float4(s * s * s, 3.0 * t3 - 6.0 * t2 + 4.0, -3.0 * t3 + 3.0 * t2 + 3.0 * t + 1.0, t3) / 6.0;
}
float river_edge_wet(float4 s) {
return djk_select(0.0, 1.0, s.y > 1e-8);
}
float river_edge_blend(float2 f, float4 r0, float4 r1, float4 r2, float4 r3) {
let wx = river_edge_bspline(f.x);
    return dot(river_edge_bspline(f.y), float4(dot(wx, r0), dot(wx, r1), dot(wx, r2), dot(wx, r3)));
}
float river_edge_load(Texture2D<float4> grid, int2 cell) {
if (any(cell < int2(0)) || any(cell >= int2(textureDimensions(grid, 0)))) { return 0.0; }
    return river_edge_wet(textureLoad(grid, cell, 0));
}
float4 river_edge_row(Texture2D<float4> grid, int2 cell) {
return float4(river_edge_load(grid, cell + int2(-1, 0)), river_edge_load(grid, cell),
        river_edge_load(grid, cell + int2(1, 0)), river_edge_load(grid, cell + int2(2, 0)));
}
float river_edge_coverage(Texture2D<float4> grid, float2 uv) {
let position = uv * float2(textureDimensions(grid, 0)) - float2(0.5);
    let cell = int2(floor(position));
    let inner = river_edge_load(grid, cell) + river_edge_load(grid, cell + int2(1, 0))
        + river_edge_load(grid, cell + int2(0, 1)) + river_edge_load(grid, cell + int2(1, 1));
    if (inner > 3.5) { return 1.0; }
    if (inner < 0.5) { return 0.0; }
    return river_edge_blend(position - float2(cell), river_edge_row(grid, cell + int2(0, -1)),
        river_edge_row(grid, cell), river_edge_row(grid, cell + int2(0, 1)), river_edge_row(grid, cell + int2(0, 2)));
}
float3 fluid_up_normal(float3 n) {
if (dot(n, n) < 1e-8) { return float3(0.0, 0.0, 1.0); }
    return normalize(n);
}
float3 fluid_octahedral_decode(float2 e) {
var n = float3(e, 1.0 - abs(e.x) - abs(e.y));
    let t = max(-n.z, 0.0);
    n.x += djk_select(t, -t, n.x >= 0.0);
    n.y += djk_select(t, -t, n.y >= 0.0);
    return fluid_up_normal(n);
}
float fluid_lip_lift(float4 a, float4 b, float4 c, float4 d, float bilinear_height, float dx) {
var high = -3.0e38;
    var low = 3.0e38;
    for (var i = 0; i < 4; i++) {
        var s = a;
        if (i == 1) { s = b; } else if (i == 2) { s = c; } else if (i == 3) { s = d; }
        if (s.y > FLUID_WET) {
            high = max(high, s.x);
            low = min(low, s.x);
        }
    }
    if (high > low + dx) { return max(high - bilinear_height, 0.0); }
    return 0.0;
}
float fluid_event_hash(int2 cell, int slot, int salt) {
return lava_hash(cell + int2(slot * 7919 + salt * 104729, slot * 613 - salt * 3571));
}
FluidEvent fluid_event(float2 xy, float cell_cm, float period_min, float period_extra, bool upwell, float strength, int salt) {
FluidEvent e = (FluidEvent)0;
    e.upwell = upwell;
    e.strength = strength;
    e.phase = -1.0;
    if (strength <= 0.0) { return e; }
    let cell = int2(floor(xy / cell_cm));
    let period = period_min + period_extra * fluid_event_hash(cell, 0, salt);
    let clock = lava.time_origin.x + fluid_event_hash(cell, 1, salt) * period;
    let cycle = int(floor(clock / period));
    let local = clock - float(cycle) * period;
    let h = cycle * 8;
    let r = fluid_event_hash(cell, h + 2, salt);
    var duration = 0.0;
    if (upwell) {
        e.size = 1.0;
        if (FLUID_ACID) { duration = 2.4; e.radius = 180.0 + 90.0 * r; }
        else { duration = 5.0; e.radius = 240.0 + 120.0 * r; }
    } else {
        
        e.size = 0.45 + 1.1 * r * r;
        if (FLUID_ACID) { duration = 0.85 * (0.7 + 0.45 * e.size); e.radius = 90.0 * e.size; }
        else { duration = 2.0 * (0.7 + 0.45 * e.size); e.radius = 130.0 * e.size; }
    }
    let start = fluid_event_hash(cell, h + 3, salt) * max(period - duration, 0.0);
    e.phase = (local - start) / duration;
    let span = max(cell_cm - 2.0 * e.radius, 0.0);
    let jitter = float2(fluid_event_hash(cell, h + 4, salt), fluid_event_hash(cell, h + 5, salt)) - float2(0.5);
    e.centre = (float2(cell) + float2(0.5)) * cell_cm + jitter * span;
    return e;
}
float3 fluid_event_shape(FluidEvent e, float2 xy) {
if (e.strength <= 0.0 || e.phase < 0.0 || e.phase >= 1.0) { return float3(0.0); }
    let d = xy - e.centre;
    let radius = max(e.radius, 1.0);
    let q = dot(d, d) / (radius * radius);
    if (q >= 1.0) { return float3(0.0); }
    let t = e.phase;
    var amplitude = 0.0;
    if (e.upwell) {
        amplitude = 42.0 * sin(FLUID_PI * clamp(t, 0.0, 1.0));
    } else {
        let grow = smoothstep(0.0, 0.55, t);
        let collapse = 1.0 - smoothstep(0.55, 0.68, t);
        let settling = smoothstep(0.55, 0.68, t) * (1.0 - smoothstep(0.68, 1.0, t));
        amplitude = (55.0 * grow * collapse - 12.0 * settling) * e.size;
    }
    let falloff = 1.0 - q;
    if (FLUID_ACID) { amplitude *= djk_select(0.56, 0.32, e.upwell); }
    let gradient = -4.0 * amplitude * falloff * d / (radius * radius);
    var result = e.strength * float3(amplitude * falloff * falloff, gradient);
    if (FLUID_ACID && !e.upwell && t > 0.55) {
        let age = clamp((t - 0.55) / 0.45, 0.0, 1.0);
        let rr = sqrt(q);
        let u = (rr - lerp(0.23, 0.84, age)) / 0.16;
        let rim = max(1.0 - u * u, 0.0);
        let a = 8.0 * sin(FLUID_PI * age) * e.size * falloff;
        let dhdr = -4.0 * a * rim * u / 0.16 - 2.0 * rr * 8.0 * sin(FLUID_PI * age) * e.size * rim * rim;
        let grad = dhdr * d / max(rr * radius * radius, 1e-4);
        result += e.strength * float3(a * rim * rim, grad);
    }
    return result;
}
float2 fluid_event_heat(FluidEvent e, float2 xy, float crust) {
if (e.strength <= 0.0 || e.phase < 0.0 || e.phase >= 1.0) { return float2(0.0); }
    let d = xy - e.centre;
    let radius = max(e.radius, 1.0);
    let q = dot(d, d) / (radius * radius);
    if (q >= 1.0) { return float2(0.0); }
    let t = e.phase;
    var open = 0.0;
    var close = 0.0;
    var peak = 0.0;
    if (e.upwell) {
        open = smoothstep(0.0, 0.4, t);
        close = smoothstep(0.45, 1.0, t);
        peak = 0.65;
    } else {
        open = smoothstep(0.3, 0.58, t);
        close = smoothstep(0.62, 1.0, t);
        peak = 0.9;
    }
    let seed = frac(e.centre * 0.0137) * 97.0;
    let noise = 0.62 * lava_value_noise(d / 38.0 + seed) + 0.38 * lava_value_noise(d / 13.0 + seed.yx * 1.7);
    let hot = (1.0 - sqrt(q)) * 0.75 + noise * 0.45 - crust * 0.35;
    let threshold = lerp(lerp(1.3, 0.05, open), 1.3, close);
    let cover = smoothstep(threshold, threshold + 0.12, hot);
    return float2(saturate(e.strength * peak * cover * (1.0 - 0.35 * close)),
        smoothstep(threshold, threshold + 0.45, hot));
}
FluidEvent fluid_bubble_event(float2 xy, float depth_cm) {
let gate = smoothstep(0.0, FLUID_EVENT_DEPTH_CM, depth_cm);
    if (FLUID_ACID) { return fluid_event(xy, 400.0, 2.0, 4.0, false, fluid_params.activity.x * gate, 1); }
    return fluid_event(xy, 900.0, 6.0, 10.0, false, fluid_params.activity.x * gate, 1);
}
FluidEvent fluid_upwell_event(float2 xy, float depth_cm) {
let gate = smoothstep(0.0, FLUID_EVENT_DEPTH_CM, depth_cm);
    if (FLUID_ACID) { return fluid_event(xy, 1000.0, 4.0, 6.0, true, fluid_params.activity.y * gate, 2); }
    return fluid_event(xy, 1500.0, 8.0, 12.0, true, fluid_params.activity.y * gate, 2);
}
float3 fluid_events_shape(float2 xy, float depth_cm) {
var result = fluid_event_shape(fluid_bubble_event(xy, depth_cm), xy)
        + fluid_event_shape(fluid_upwell_event(xy, depth_cm), xy);
    
    if (abs(result.x) > 100.0) { result = float3(clamp(result.x, -100.0, 100.0), 0.0, 0.0); }
    return result;
}
float2 fluid_events_heat(float2 xy, float depth_cm, float crust) {
let a = fluid_event_heat(fluid_bubble_event(xy, depth_cm), xy, crust);
    let b = fluid_event_heat(fluid_upwell_event(xy, depth_cm), xy, crust);
    return djk_select(a, b, b.x > a.x);
}
FluidPatchOut fluid_patch_out(float3 river, float3 normal, float depth, float4 ambient, float4 directed, float2 lookup) {
let n = fluid_up_normal(normal);
    let base_cm = river * FLUID_LAVA_PER_RIVER;
    let depth_cm = max(depth, 0.0) * FLUID_LAVA_PER_RIVER;
    let time = lava.time_origin.x;
    let event = fluid_events_shape(base_cm.xy, depth_cm);
    let flow_shift = event.yz * djk_select(40.0, 12.0, FLUID_ACID);
    let tile_density = textureSampleLevel(lava_tile, lava_tile_sampler,
        ninja_lava_tile1_uv(base_cm.xy + flow_shift, time), 0.0).b;
    var wpo = float3(0.0);
    if (FLUID_ACID) {
        
        wpo = n * (clamp(tile_density, 0.0, 1.0) - 0.5) * 24.0;
    } else {
        // The deeper relief only where the lava is deep enough for its troughs.
        wpo = lava_relief_cm(lava_pool_material(), FLUID_IDLE_SIM.b, tile_density, n,
            smoothstep(FLUID_RELIEF_DEPTH_CM, 2.0 * FLUID_RELIEF_DEPTH_CM, depth_cm));
    }
    let world_cm = base_cm + wpo * smoothstep(0.0, FLUID_RELIEF_DEPTH_CM, depth_cm) + float3(0.0, 0.0, event.x);
    let render = float3(world_cm.x, world_cm.z, -world_cm.y) / LAVA_CM_PER_UNIT;
    FluidPatchOut djk_out = (FluidPatchOut)0;
    djk_out.clip = mul(float4(render, 1.0), camera.view_proj);
    djk_out.world_cm = world_cm;
    djk_out.ambient = ambient.rgb;
    djk_out.directed = directed.rgb;
    djk_out.light_dir = fluid_octahedral_decode(float2(ambient.w, directed.w));
    lava_relight(render, djk_out.ambient, djk_out.directed, djk_out.light_dir);
    djk_out.ambient += lava_melt_light(base_cm.xy);
    djk_out.normal = n;
    djk_out.lookup = lookup;
    djk_out.base_z = base_cm.z;
    djk_out.flow_shift = flow_shift;
    return djk_out;
}
float4 fluid_zero_load(int2 cell) {
if (any(cell < int2(0)) || any(cell >= int2(textureDimensions(fluid_grid, 0)))) { return float4(0.0); }
    return textureLoad(fluid_grid, cell, 0);
}
float4 fluid_window_field(float2 uv) {
let position = uv * float2(textureDimensions(fluid_grid, 0)) - float2(0.5);
    let cell = int2(floor(position));
    let f = position - float2(cell);
    let a = fluid_zero_load(cell);
    let b = fluid_zero_load(cell + int2(1, 0));
    let c = fluid_zero_load(cell + int2(0, 1));
    let d = fluid_zero_load(cell + int2(1, 1));
    return lerp(lerp(a, b, f.x), lerp(c, d, f.x), f.y);
}
[shader("vertex")]
FluidPatchOut fluid_patch_vertex(uint vertex_id : SV_VulkanVertexID, uint instance : SV_VulkanInstanceID) {
let cells = uint2(fluid_body.grid.zw + float2(0.5));
    let blocks = (cells + uint2(FLUID_BLOCK - 1u)) / FLUID_BLOCK;
    let bucket = vertex_id / FLUID_BLOCK_VERTICES;
    let vertex = vertex_id % FLUID_BLOCK_VERTICES;
    let packed = fluid_blocks[bucket * blocks.x * blocks.y + instance];
    let block = uint2(packed & 0xFFFFu, packed >> 16u);
    let local = uint2(vertex % (FLUID_BLOCK + 1u), vertex / (FLUID_BLOCK + 1u));
    let corner = min(block * FLUID_BLOCK + local, cells);
    let uv = float2(corner) / float2(cells);

    let position = uv * float2(textureDimensions(fluid_grid, 0)) - float2(0.5);
    let cell = int2(floor(position));
    let f = position - float2(cell);
    let a = fluid_zero_load(cell);
    let b = fluid_zero_load(cell + int2(1, 0));
    let c = fluid_zero_load(cell + int2(0, 1));
    let d = fluid_zero_load(cell + int2(1, 1));
    let field = lerp(lerp(a, b, f.x), lerp(c, d, f.x), f.y);
    let height = field.x + fluid_lip_lift(a, b, c, d, field.x, fluid_body.grid.x / max(fluid_body.grid.z, 1.0));
    let river = fluid_body.origin.xyz + float3((uv - float2(0.5)) * fluid_body.grid.xy, height);
    let normal = textureSampleLevel(fluid_normals, fluid_normal_sampler, uv, 0.0).xyz;
    let ambient = textureSampleLevel(fluid_ambient, fluid_ambient_sampler, uv, 0.0);
    let directed = textureSampleLevel(fluid_directed, fluid_ambient_sampler, uv, 0.0);
    return fluid_patch_out(river, normal, field.y, ambient, directed, uv);
}
int fluid_far_index(int2 cell) {
if (any(cell < int2(0)) || any(cell >= fluid_far.lattice.xy)) { return -1; }
    let tile = uint2(cell) >> uint2(uint(fluid_far.lattice.w));
    let slot = fluid_far_slots[tile.y * uint(fluid_far.lattice.z) + tile.x];
    if (slot < 0) { return -1; }
    let size = uint(fluid_far.lod.w);
    let lane = uint2(cell) & uint2(size - 1u);
    return slot * int(size * size) + int(lane.y * size + lane.x);
}
float4 fluid_far_load(int2 cell) {
let i = fluid_far_index(cell);
    if (i < 0) { return float4(0.0); }
    return fluid_far_surface[uint(i)];
}
float3 fluid_far_normal_load(int2 cell) {
let i = fluid_far_index(cell);
    if (i < 0) { return float3(0.0, 0.0, 1.0); }
    if (fluid_far.format.x != 0u) { return river_unpack_normal(fluid_far_normals[uint(i)]); }
    let w = uint(i) * 4u;
    return asfloat(uint3(fluid_far_normals[w], fluid_far_normals[w + 1u], fluid_far_normals[w + 2u]));
}
float4 fluid_far_field(float2 world_xy) {
let position = (world_xy - fluid_far.origin.xy) / fluid_far.origin.w - float2(0.5);
    let cell = int2(floor(position));
    let f = position - float2(cell);
    let a = fluid_far_load(cell);
    let b = fluid_far_load(cell + int2(1, 0));
    let c = fluid_far_load(cell + int2(0, 1));
    let d = fluid_far_load(cell + int2(1, 1));
    return lerp(lerp(a, b, f.x), lerp(c, d, f.x), f.y);
}
float3 fluid_far_base_normal(float2 world_xy) {
let position = (world_xy - fluid_far.origin.xy) / fluid_far.origin.w - float2(0.5);
    let cell = int2(floor(position));
    let f = position - float2(cell);
    let a = fluid_far_normal_load(cell);
    let b = fluid_far_normal_load(cell + int2(1, 0));
    let c = fluid_far_normal_load(cell + int2(0, 1));
    let d = fluid_far_normal_load(cell + int2(1, 1));
    return lerp(lerp(a, b, f.x), lerp(c, d, f.x), f.y);
}
float fluid_far_dry_vertex_height(float2 world_xy, float2 quad_size, float own) {
for (var ring = 0; ring < 3; ring++) {
        let step = quad_size * float(1 << uint(ring));
        var sum = 0.0;
        var count = 0.0;
        for (var y = -1; y <= 1; y++) { for (var x = -1; x <= 1; x++) {
            if (x == 0 && y == 0) { continue; }
            let at = world_xy + float2(float(x), float(y)) * step;
            let s = fluid_far_load(int2(floor((at - fluid_far.origin.xy) / fluid_far.origin.w)));
            if (s.y > FLUID_WET) {
                sum += s.x;
                count += 1.0;
            }
        }}
        if (count > 0.0) { return sum / count; }
    }
    return own;
}
float4 fluid_far_morph(float3 original, float2 eye_xy, float2 morph_origin, float lod_level, float lod_scale, float2 quad_size, float height_lod_factor) {
var position = original;
    var lod_factor = saturate(distance(position.xy, eye_xy) / (lod_scale * pow(2.0, lod_level)) - 1.0);
    lod_factor = saturate(height_lod_factor + lod_factor);
    let grid4 = 4.0 * quad_size;
    let offset = frac((position.xy - morph_origin) / grid4) - float2(0.5);
    let min_radius = 0.26;
    if (abs(offset.x) < min_radius) { position.x += offset.x * lod_factor * grid4.x; }
    if (abs(offset.y) < min_radius) { position.y += offset.y * lod_factor * grid4.y; }
    return float4(position, lod_factor);
}
[shader("vertex")]
FluidPatchOut fluid_patch_far_vertex([[vk::location(0)]] float2 position : TEXCOORD0, uint instance_index : SV_VulkanInstanceID) {
let instance = fluid_far_instances[instance_index];
    let packed = instance.packed.x;
    let lod_level = float(packed & 0xFFu);
    let should_morph = ((packed >> 8u) & 1u) != 0u && fluid_far.lod.y > 0.5;
    let can_morph_twice = ((packed >> 9u) & 1u) != 0u;
    let density = (packed >> 10u) & 0x1Fu;
    let quads = max(1u, uint(fluid_far.lod.z) >> density);
    let scale = instance.scale.xy;
    let quad_size = scale / float(quads);
    var p = float3(position * scale, 0.0) + instance.translation.xyz;
    if (should_morph) {
        let eye = camera.camera_pos_time.xyz;
        let eye_xy = float2(eye.x, -eye.z) * FLUID_RIVER_CM;
        let corner = instance.translation.xy - scale * 0.5;
        var m = fluid_far_morph(p, eye_xy, corner, lod_level, fluid_far.lod.x, quad_size, instance.scale.z);
        if (m.w >= 1.0 && can_morph_twice) {
            m = fluid_far_morph(m.xyz, eye_xy, corner, lod_level + 1.0, fluid_far.lod.x, quad_size * 2.0, 0.0);
        }
        p = m.xyz;
    }
    let world_xy = p.xy;
    var field = fluid_far_field(world_xy);
    if (field.y <= FLUID_WET) {
        field.x = fluid_far_dry_vertex_height(world_xy, quad_size, field.x);
    }
    let position_cell = (world_xy - fluid_far.origin.xy) / fluid_far.origin.w - float2(0.5);
    let cell = int2(floor(position_cell));
    let lift = fluid_lip_lift(fluid_far_load(cell), fluid_far_load(cell + int2(1, 0)),
        fluid_far_load(cell + int2(0, 1)), fluid_far_load(cell + int2(1, 1)), field.x, fluid_far.origin.w);
    let river = float3(world_xy, fluid_far.origin.z + field.x + lift);
    return fluid_patch_out(river, fluid_far_base_normal(world_xy), field.y, instance.ambient, instance.directed, world_xy);
}
float fluid_velocity_unit(NinjaRiverFlowParams p) {
return p.strength * p.speed / (0.0001 * p.uv_tile);
}
NinjaLavaSurface fluid_patch_surface(FluidPatchOut in, float4 field, bool front) {
let velocity_cm_s = field.zw * FLUID_LAVA_PER_RIVER;
    let depth_cm = max(field.y, 0.0) * FLUID_LAVA_PER_RIVER;
    let event = fluid_events_shape(in.world_cm.xy, depth_cm);
    let sign = djk_select(-1.0, 1.0, front);
    NinjaLavaSurface s = (NinjaLavaSurface)0;
    if (FLUID_ACID) {
        
        var p = ninja_lava_flow_params();
        p.strength = 0.15;
        p.speed = 0.65;
        p.uv_tile = 28.0;
        s = acid_shade_with_sim(in.world_cm.xy + in.flow_shift, FLUID_IDLE_SIM, FLUID_IDLE_SIM_NORMAL,
            event.yz, float3(0.0), velocity_cm_s / fluid_velocity_unit(p), front);
    } else {
        
        var sim = FLUID_IDLE_SIM;
        sim = float4(velocity_cm_s / fluid_velocity_unit(ninja_lava_flow_params()), sim.b, sim.a);
        s = lava_material(sim, FLUID_IDLE_SIM_NORMAL,
            djk_make_NinjaLavaInputs(in.world_cm.xy + in.flow_shift, lava.time_origin.x, float2(0.0), sign, lava.window.y));
        let crust = 1.0 - saturate(s.base_color.r / NINJA_LAVA_COLOR2.r);
        let activity = fluid_events_heat(in.world_cm.xy, depth_cm, crust);
        let molten = NINJA_LAVA_COLOR2 * lerp(0.2, 0.65, activity.y) * activity.x;
        s.base_color = max(s.base_color, molten);
        s.emissive = max(s.emissive, molten * lava_emissive_mult());
        s.normal_ts -= float3(event.yz, 0.0) * sign;
    }
    
    
    let n = fluid_up_normal(in.normal);
    let tangent = normalize(float3(1.0, 0.0, 0.0) - n * n.x);
    let bitangent = cross(n, tangent);
    s.normal_ts = s.normal_ts.x * tangent + s.normal_ts.y * bitangent + s.normal_ts.z * n;
    return s;
}
float4 fluid_lit(FluidPatchOut in, NinjaLavaSurface s) {
LavaVertexOut lv = (LavaVertexOut)0;
    lv.clip = in.clip;
    lv.world_cm = in.world_cm;
    lv.ambient = in.ambient;
    lv.directed = in.directed;
    lv.light_dir = in.light_dir;
    lv.slope = float2(0.0);
    lv.flow_shift = in.flow_shift;
    lv.base_z = in.base_z;
    lv.tint = float3(0.0);
    return float4(lava_lit(lv, s) + s.emissive, 1.0);
}
float4 fluid_far_edge_row(int2 cell) {
return float4(river_edge_wet(fluid_far_load(cell + int2(-1, 0))), river_edge_wet(fluid_far_load(cell)),
        river_edge_wet(fluid_far_load(cell + int2(1, 0))), river_edge_wet(fluid_far_load(cell + int2(2, 0))));
}
float fluid_far_coverage(float2 world_xy) {
let position = (world_xy - fluid_far.origin.xy) / fluid_far.origin.w - float2(0.5);
    let cell = int2(floor(position));
    let inner = river_edge_wet(fluid_far_load(cell)) + river_edge_wet(fluid_far_load(cell + int2(1, 0)))
        + river_edge_wet(fluid_far_load(cell + int2(0, 1))) + river_edge_wet(fluid_far_load(cell + int2(1, 1)));
    if (inner > 3.5) { return 1.0; }
    if (inner < 0.5) { return 0.0; }
    return river_edge_blend(position - float2(cell), fluid_far_edge_row(cell + int2(0, -1)),
        fluid_far_edge_row(cell), fluid_far_edge_row(cell + int2(0, 1)), fluid_far_edge_row(cell + int2(0, 2)));
}
bool fluid_window_wet(float2 uv) {
let dx = 1.0 / float2(textureDimensions(fluid_grid, 0));
    let inside = all(uv >= dx) && all(uv <= float2(1.0) - dx);
    return inside && river_edge_coverage(fluid_grid, uv) >= 0.5;
}
bool fluid_far_wet(float2 world_xy) {
let inside = all(world_xy > fluid_far.window.xy) && all(world_xy < fluid_far.window.zw);
    return !inside && fluid_far_coverage(world_xy) >= 0.5;
}
[shader("fragment")]
float4 fluid_patch_fragment(FluidPatchOut in, bool front : SV_IsFrontFace) : SV_Target0 {
let color = fluid_lit(in, fluid_patch_surface(in, fluid_window_field(in.lookup), front));
    if (!fluid_window_wet(in.lookup)) { discard; }
    return color;
}
[shader("fragment")]
float4 fluid_patch_glow_fragment(FluidPatchOut in, bool front : SV_IsFrontFace) : SV_Target0 {
let color = float4(fluid_patch_surface(in, fluid_window_field(in.lookup), front).emissive, 1.0);
    if (!fluid_window_wet(in.lookup)) { discard; }
    return color;
}
[shader("fragment")]
float4 fluid_patch_far_fragment(FluidPatchOut in, bool front : SV_IsFrontFace) : SV_Target0 {
let color = fluid_lit(in, fluid_patch_surface(in, fluid_far_field(in.lookup), front));
    if (!fluid_far_wet(in.lookup)) { discard; }
    return color;
}
[shader("fragment")]
float4 fluid_patch_far_glow_fragment(FluidPatchOut in, bool front : SV_IsFrontFace) : SV_Target0 {
let color = float4(fluid_patch_surface(in, fluid_far_field(in.lookup), front).emissive, 1.0);
    if (!fluid_far_wet(in.lookup)) { discard; }
    return color;
}
