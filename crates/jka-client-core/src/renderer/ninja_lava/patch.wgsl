// Developer lava/slime patches (spawnlava / spawnslime): the shared hydraulic solver's
// surface shaded with the authored material. Composed after the private material,
// ninja_lava.wgsl, ninja_slime.wgsl (same FLUID_ACID specialization) and the river normal
// codec. Geometry follows the water paths without their water material:
// river_surface.wgsl vs_block (camera window blocks) and river_far.wgsl vs_far (sparse pool
// quadtree tiles).
//
// Material: exactly the authored sheet's (lava_vertex + lava_shade_at; acid_shade), with
// the pawn-trail VelocityDensityBuffer at its idle texel (jka_ninja::LAVA_PAWN_TRAIL_IDLE)
// except for its velocity: the solved velocity is the SURFACE graph's SimVelocity, which
// upstream adds to TileMap1Velocity as the flow-map velocity (clamped to
// ClampFlowVelocityRange). That is the material's own motion input; nothing else changes.
// Adapter (DinurdoJK): SimVelocity is scaled so the flow texture moves at the solved speed
// (flow UV per second = FlowStregth * FlowSpeed * velocity; mask term ~1 ignored), and the
// authored WPO relief fades in with solved depth so thin flow stays on the bed.
// Bubbles / upwelling: the authored event profiles (lava_activity, lava_activity_heat,
// mirrored per event below) placed procedurally per world cell on the GPU, gated by depth.
// Placement is DinurdoJK's (authored events use CPU vents on the sheet).
// Wet edge: the water's smooth contour (jka_water::river::EDGE).
//
// Spaces: river cm (FLUID_RIVER_CM per map unit, JKA Z-up), material cm
// (LAVA_CM_PER_UNIT, JKA Z-up) and renderer map units (Y-up).

// Group 2, camera window: LiveRiver::body_group (river_surface.rs body_layout).
struct FluidBody {
    origin: vec4<f32>, // window origin (XY centre, minimum Z), river cm
    grid: vec4<f32>,   // world extent XY in river cm, mesh cell count XY
}
@group(2) @binding(0) var<uniform> fluid_body: FluidBody;
@group(2) @binding(1) var fluid_grid: texture_2d<f32>;
@group(2) @binding(2) var fluid_normals: texture_2d<f32>;
@group(2) @binding(3) var fluid_normal_sampler: sampler;
@group(2) @binding(4) var fluid_ambient: texture_2d<f32>;
@group(2) @binding(5) var fluid_directed: texture_2d<f32>;
@group(2) @binding(6) var fluid_ambient_sampler: sampler;
@group(2) @binding(15) var<storage, read> fluid_blocks: array<u32>;

// Group 2, far tiles: FarMesh::group (river_surface.rs far_layout).
struct FluidFar {
    origin: vec4<f32>,
    lattice: vec4<i32>,
    lod: vec4<f32>,
    window: vec4<f32>,
    format: vec4<u32>,
}
struct FluidFarInstance {
    translation: vec4<f32>,
    packed: vec4<u32>,
    scale: vec4<f32>,
    ambient: vec4<f32>,
    directed: vec4<f32>,
}
@group(2) @binding(10) var<uniform> fluid_far: FluidFar;
@group(2) @binding(11) var<storage, read> fluid_far_slots: array<i32>;
@group(2) @binding(12) var<storage, read> fluid_far_surface: array<vec4<f32>>;
@group(2) @binding(13) var<storage, read> fluid_far_normals: array<u32>;
@group(2) @binding(14) var<storage, read> fluid_far_instances: array<FluidFarInstance>;

// Group 3: patch-only inputs (patch.rs PatchResources).
struct FluidPatchParams {
    // x bubble strength (r_lavaBubbles / r_slimeBubbles), y upwelling strength.
    activity: vec4<f32>,
}
@group(3) @binding(0) var<uniform> fluid_params: FluidPatchParams;

// river_surface_masks: any solved depth is wet.
const FLUID_WET: f32 = 1e-8;
const FLUID_LAVA_PER_RIVER: f32 = LAVA_CM_PER_UNIT / FLUID_RIVER_CM;
const FLUID_BLOCK_VERTICES: u32 = (FLUID_BLOCK + 1u) * (FLUID_BLOCK + 1u);
const FLUID_PI: f32 = 3.14159265;
// jka_ninja::LAVA_PAWN_TRAIL_IDLE: zero velocity, density 1, alpha .01.
const FLUID_IDLE_SIM: vec4<f32> = vec4<f32>(0.0, 0.0, 1.0, 0.01);
// Height normal of a uniform field (ninja_river_height_normal_samples(c, c, c, k)).
const FLUID_IDLE_SIM_NORMAL: vec3<f32> = vec3<f32>(0.0, 0.0, 1.0);
// Bubble/upwelling geometry fades in over this solved depth (material cm).
const FLUID_EVENT_DEPTH_CM: f32 = 60.0;
// Authored WPO relief fades in over this solved depth (material cm).
const FLUID_RELIEF_DEPTH_CM: f32 = 100.0;

struct FluidPatchOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) world_cm: vec3<f32>, // displaced, material cm
    @location(1) ambient: vec3<f32>,
    @location(2) directed: vec3<f32>,
    @location(3) light_dir: vec3<f32>,
    @location(4) normal: vec3<f32>,   // solved surface normal, JKA axes
    @location(5) lookup: vec2<f32>,   // window grid UV, or far river cm XY
    @location(6) base_z: f32,         // undisplaced material cm Z
    @location(7) flow_shift: vec2<f32>, // lava_vertex's event sampling shift
}

fn fluid_up_normal(n: vec3<f32>) -> vec3<f32> {
    if dot(n, n) < 1e-8 { return vec3<f32>(0.0, 0.0, 1.0); }
    return normalize(n);
}

fn fluid_octahedral_decode(e: vec2<f32>) -> vec3<f32> {
    var n = vec3<f32>(e, 1.0 - abs(e.x) - abs(e.y));
    let t = max(-n.z, 0.0);
    n.x += select(t, -t, n.x >= 0.0);
    n.y += select(t, -t, n.y >= 0.0);
    return fluid_up_normal(n);
}

// river_lip_lift without the river view flag (bed clamp on, its default).
fn fluid_lip_lift(a: vec4<f32>, b: vec4<f32>, c: vec4<f32>, d: vec4<f32>, bilinear_height: f32, dx: f32) -> f32 {
    var high = -3.0e38;
    var low = 3.0e38;
    for (var i = 0; i < 4; i++) {
        var s = a;
        if i == 1 { s = b; } else if i == 2 { s = c; } else if i == 3 { s = d; }
        if s.y > FLUID_WET {
            high = max(high, s.x);
            low = min(low, s.x);
        }
    }
    if high > low + dx { return max(high - bilinear_height, 0.0); }
    return 0.0;
}

// ---- Procedural bubble / upwelling events --------------------------------------------
struct FluidEvent {
    centre: vec2<f32>,
    radius: f32,
    phase: f32,     // normalized age; outside [0, 1) = idle
    size: f32,      // bubble size (authored ActivityEvent::scale); 1 for upwelling
    strength: f32,
    upwell: bool,
}

fn fluid_event_hash(cell: vec2<i32>, slot: i32, salt: i32) -> f32 {
    return lava_hash(cell + vec2<i32>(slot * 7919 + salt * 104729, slot * 613 - salt * 3571));
}

// One event per world cell and cycle: centre inside the cell with a radius margin, so a
// point only ever needs its own cell. Durations, radii and sizes follow the authored
// ActivityEvent rules in ninja_lava.rs update_activity; cell sizes and periods are ours.
fn fluid_event(xy: vec2<f32>, cell_cm: f32, period_min: f32, period_extra: f32,
    upwell: bool, strength: f32, salt: i32) -> FluidEvent {
    var e: FluidEvent;
    e.upwell = upwell;
    e.strength = strength;
    e.phase = -1.0;
    if strength <= 0.0 { return e; }
    let cell = vec2<i32>(floor(xy / cell_cm));
    let period = period_min + period_extra * fluid_event_hash(cell, 0, salt);
    let clock = lava.time_origin.x + fluid_event_hash(cell, 1, salt) * period;
    let cycle = i32(floor(clock / period));
    let local = clock - f32(cycle) * period;
    let h = cycle * 8;
    let r = fluid_event_hash(cell, h + 2, salt);
    var duration = 0.0;
    if upwell {
        e.size = 1.0;
        if FLUID_ACID { duration = 2.4; e.radius = 180.0 + 90.0 * r; }
        else { duration = 5.0; e.radius = 240.0 + 120.0 * r; }
    } else {
        // Mostly small bubbles with an occasional large one (0.45..1.55).
        e.size = 0.45 + 1.1 * r * r;
        if FLUID_ACID { duration = 0.85 * (0.7 + 0.45 * e.size); e.radius = 90.0 * e.size; }
        else { duration = 2.0 * (0.7 + 0.45 * e.size); e.radius = 130.0 * e.size; }
    }
    let start = fluid_event_hash(cell, h + 3, salt) * max(period - duration, 0.0);
    e.phase = (local - start) / duration;
    let span = max(cell_cm - 2.0 * e.radius, 0.0);
    let jitter = vec2<f32>(fluid_event_hash(cell, h + 4, salt), fluid_event_hash(cell, h + 5, salt)) - vec2<f32>(0.5);
    e.centre = (vec2<f32>(cell) + vec2<f32>(0.5)) * cell_cm + jitter * span;
    return e;
}

// lava_activity's per-event body: x height (cm), yz analytic gradient.
fn fluid_event_shape(e: FluidEvent, xy: vec2<f32>) -> vec3<f32> {
    if e.strength <= 0.0 || e.phase < 0.0 || e.phase >= 1.0 { return vec3<f32>(0.0); }
    let d = xy - e.centre;
    let radius = max(e.radius, 1.0);
    let q = dot(d, d) / (radius * radius);
    if q >= 1.0 { return vec3<f32>(0.0); }
    let t = e.phase;
    var amplitude = 0.0;
    if e.upwell {
        amplitude = 42.0 * sin(FLUID_PI * clamp(t, 0.0, 1.0));
    } else {
        let grow = smoothstep(0.0, 0.55, t);
        let collapse = 1.0 - smoothstep(0.55, 0.68, t);
        let settling = smoothstep(0.55, 0.68, t) * (1.0 - smoothstep(0.68, 1.0, t));
        amplitude = (55.0 * grow * collapse - 12.0 * settling) * e.size;
    }
    let falloff = 1.0 - q;
    if FLUID_ACID { amplitude *= select(0.56, 0.32, e.upwell); }
    let gradient = -4.0 * amplitude * falloff * d / (radius * radius);
    var result = e.strength * vec3<f32>(amplitude * falloff * falloff, gradient);
    if FLUID_ACID && !e.upwell && t > 0.55 {
        let age = clamp((t - 0.55) / 0.45, 0.0, 1.0);
        let rr = sqrt(q);
        let u = (rr - mix(0.23, 0.84, age)) / 0.16;
        let rim = max(1.0 - u * u, 0.0);
        let a = 8.0 * sin(FLUID_PI * age) * e.size * falloff;
        let dhdr = -4.0 * a * rim * u / 0.16 - 2.0 * rr * 8.0 * sin(FLUID_PI * age) * e.size * rim * rim;
        let grad = dhdr * d / max(rr * radius * radius, 1e-4);
        result += e.strength * vec3<f32>(a * rim * rim, grad);
    }
    return result;
}

// lava_activity_heat's per-event body: x heat 0..1, y temperature 0..1.
fn fluid_event_heat(e: FluidEvent, xy: vec2<f32>, crust: f32) -> vec2<f32> {
    if e.strength <= 0.0 || e.phase < 0.0 || e.phase >= 1.0 { return vec2<f32>(0.0); }
    let d = xy - e.centre;
    let radius = max(e.radius, 1.0);
    let q = dot(d, d) / (radius * radius);
    if q >= 1.0 { return vec2<f32>(0.0); }
    let t = e.phase;
    var open = 0.0;
    var close = 0.0;
    var peak = 0.0;
    if e.upwell {
        open = smoothstep(0.0, 0.4, t);
        close = smoothstep(0.45, 1.0, t);
        peak = 0.65;
    } else {
        open = smoothstep(0.3, 0.58, t);
        close = smoothstep(0.62, 1.0, t);
        peak = 0.9;
    }
    let seed = fract(e.centre * 0.0137) * 97.0;
    let noise = 0.62 * lava_value_noise(d / 38.0 + seed) + 0.38 * lava_value_noise(d / 13.0 + seed.yx * 1.7);
    let hot = (1.0 - sqrt(q)) * 0.75 + noise * 0.45 - crust * 0.35;
    let threshold = mix(mix(1.3, 0.05, open), 1.3, close);
    let cover = smoothstep(threshold, threshold + 0.12, hot);
    return vec2<f32>(saturate(e.strength * peak * cover * (1.0 - 0.35 * close)),
        smoothstep(threshold, threshold + 0.45, hot));
}

// The two event layers at a point: bubbles and upwelling, strength faded by depth.
fn fluid_bubble_event(xy: vec2<f32>, depth_cm: f32) -> FluidEvent {
    let gate = smoothstep(0.0, FLUID_EVENT_DEPTH_CM, depth_cm);
    if FLUID_ACID { return fluid_event(xy, 400.0, 2.0, 4.0, false, fluid_params.activity.x * gate, 1); }
    return fluid_event(xy, 900.0, 6.0, 10.0, false, fluid_params.activity.x * gate, 1);
}
fn fluid_upwell_event(xy: vec2<f32>, depth_cm: f32) -> FluidEvent {
    let gate = smoothstep(0.0, FLUID_EVENT_DEPTH_CM, depth_cm);
    if FLUID_ACID { return fluid_event(xy, 1000.0, 4.0, 6.0, true, fluid_params.activity.y * gate, 2); }
    return fluid_event(xy, 1500.0, 8.0, 12.0, true, fluid_params.activity.y * gate, 2);
}
fn fluid_events_shape(xy: vec2<f32>, depth_cm: f32) -> vec3<f32> {
    var result = fluid_event_shape(fluid_bubble_event(xy, depth_cm), xy)
        + fluid_event_shape(fluid_upwell_event(xy, depth_cm), xy);
    // Keep overlapping events within +-100 cm, as lava_activity does.
    if abs(result.x) > 100.0 { result = vec3<f32>(clamp(result.x, -100.0, 100.0), 0.0, 0.0); }
    return result;
}
fn fluid_events_heat(xy: vec2<f32>, depth_cm: f32, crust: f32) -> vec2<f32> {
    let a = fluid_event_heat(fluid_bubble_event(xy, depth_cm), xy, crust);
    let b = fluid_event_heat(fluid_upwell_event(xy, depth_cm), xy, crust);
    return select(a, b, b.x > a.x);
}

// ---- Vertex --------------------------------------------------------------------------
// lava_vertex on the solved surface: events, the inward event sampling shift, and the
// authored WPO with the idle trail density (faded in with depth).
fn fluid_patch_out(river: vec3<f32>, normal: vec3<f32>, depth: f32, ambient: vec4<f32>, directed: vec4<f32>, lookup: vec2<f32>) -> FluidPatchOut {
    let n = fluid_up_normal(normal);
    let base_cm = river * FLUID_LAVA_PER_RIVER;
    let depth_cm = max(depth, 0.0) * FLUID_LAVA_PER_RIVER;
    let time = lava.time_origin.x;
    let event = fluid_events_shape(base_cm.xy, depth_cm);
    let flow_shift = event.yz * select(40.0, 12.0, FLUID_ACID);
    let tile_density = textureSampleLevel(lava_tile, lava_tile_sampler,
        ninja_lava_tile1_uv(base_cm.xy + flow_shift, time), 0.0).b;
    var wpo = vec3<f32>(0.0);
    if FLUID_ACID {
        // The idle trail term (B - 1) * 28 is zero.
        wpo = n * (clamp(tile_density, 0.0, 1.0) - 0.5) * 24.0;
    } else {
        wpo = ninja_lava_wpo_cm(FLUID_IDLE_SIM.b, tile_density, n);
    }
    let world_cm = base_cm + wpo * smoothstep(0.0, FLUID_RELIEF_DEPTH_CM, depth_cm) + vec3<f32>(0.0, 0.0, event.x);
    let render = vec3<f32>(world_cm.x, world_cm.z, -world_cm.y) / LAVA_CM_PER_UNIT;
    var out: FluidPatchOut;
    out.clip = camera.view_proj * vec4<f32>(render, 1.0);
    out.world_cm = world_cm;
    out.ambient = ambient.rgb;
    out.directed = directed.rgb;
    out.light_dir = fluid_octahedral_decode(vec2<f32>(ambient.w, directed.w));
    out.normal = n;
    out.lookup = lookup;
    out.base_z = base_cm.z;
    out.flow_shift = flow_shift;
    return out;
}

fn fluid_zero_load(cell: vec2<i32>) -> vec4<f32> {
    if any(cell < vec2<i32>(0)) || any(cell >= vec2<i32>(textureDimensions(fluid_grid, 0))) { return vec4<f32>(0.0); }
    return textureLoad(fluid_grid, cell, 0);
}

// river_live_field: x surface height above the origin (river cm), y depth, zw velocity (cm/s).
fn fluid_window_field(uv: vec2<f32>) -> vec4<f32> {
    let position = uv * vec2<f32>(textureDimensions(fluid_grid, 0)) - vec2<f32>(0.5);
    let cell = vec2<i32>(floor(position));
    let f = position - vec2<f32>(cell);
    let a = fluid_zero_load(cell);
    let b = fluid_zero_load(cell + vec2<i32>(1, 0));
    let c = fluid_zero_load(cell + vec2<i32>(0, 1));
    let d = fluid_zero_load(cell + vec2<i32>(1, 1));
    return mix(mix(a, b, f.x), mix(c, d, f.x), f.y);
}

// The camera window as river_blocks instances (vs_block's addressing).
@vertex fn fluid_patch_vertex(@builtin(vertex_index) vertex_id: u32, @builtin(instance_index) instance: u32) -> FluidPatchOut {
    let cells = vec2<u32>(fluid_body.grid.zw + vec2<f32>(0.5));
    let blocks = (cells + vec2<u32>(FLUID_BLOCK - 1u)) / FLUID_BLOCK;
    let bucket = vertex_id / FLUID_BLOCK_VERTICES;
    let vertex = vertex_id % FLUID_BLOCK_VERTICES;
    let packed = fluid_blocks[bucket * blocks.x * blocks.y + instance];
    let block = vec2<u32>(packed & 0xFFFFu, packed >> 16u);
    let local = vec2<u32>(vertex % (FLUID_BLOCK + 1u), vertex / (FLUID_BLOCK + 1u));
    let corner = min(block * FLUID_BLOCK + local, cells);
    let uv = vec2<f32>(corner) / vec2<f32>(cells);

    let position = uv * vec2<f32>(textureDimensions(fluid_grid, 0)) - vec2<f32>(0.5);
    let cell = vec2<i32>(floor(position));
    let f = position - vec2<f32>(cell);
    let a = fluid_zero_load(cell);
    let b = fluid_zero_load(cell + vec2<i32>(1, 0));
    let c = fluid_zero_load(cell + vec2<i32>(0, 1));
    let d = fluid_zero_load(cell + vec2<i32>(1, 1));
    let field = mix(mix(a, b, f.x), mix(c, d, f.x), f.y);
    let height = field.x + fluid_lip_lift(a, b, c, d, field.x, fluid_body.grid.x / max(fluid_body.grid.z, 1.0));
    let river = fluid_body.origin.xyz + vec3<f32>((uv - vec2<f32>(0.5)) * fluid_body.grid.xy, height);
    let normal = textureSampleLevel(fluid_normals, fluid_normal_sampler, uv, 0.0).xyz;
    let ambient = textureSampleLevel(fluid_ambient, fluid_ambient_sampler, uv, 0.0);
    let directed = textureSampleLevel(fluid_directed, fluid_ambient_sampler, uv, 0.0);
    return fluid_patch_out(river, normal, field.y, ambient, directed, uv);
}

fn fluid_far_index(cell: vec2<i32>) -> i32 {
    if any(cell < vec2<i32>(0)) || any(cell >= fluid_far.lattice.xy) { return -1; }
    let tile = vec2<u32>(cell) >> vec2<u32>(u32(fluid_far.lattice.w));
    let slot = fluid_far_slots[tile.y * u32(fluid_far.lattice.z) + tile.x];
    if slot < 0 { return -1; }
    let size = u32(fluid_far.lod.w);
    let lane = vec2<u32>(cell) & vec2<u32>(size - 1u);
    return slot * i32(size * size) + i32(lane.y * size + lane.x);
}
fn fluid_far_load(cell: vec2<i32>) -> vec4<f32> {
    let i = fluid_far_index(cell);
    if i < 0 { return vec4<f32>(0.0); }
    return fluid_far_surface[u32(i)];
}
fn fluid_far_normal_load(cell: vec2<i32>) -> vec3<f32> {
    let i = fluid_far_index(cell);
    if i < 0 { return vec3<f32>(0.0, 0.0, 1.0); }
    if fluid_far.format.x != 0u { return river_unpack_normal(fluid_far_normals[u32(i)]); }
    let w = u32(i) * 4u;
    return bitcast<vec3<f32>>(vec3<u32>(fluid_far_normals[w], fluid_far_normals[w + 1u], fluid_far_normals[w + 2u]));
}
fn fluid_far_field(world_xy: vec2<f32>) -> vec4<f32> {
    let position = (world_xy - fluid_far.origin.xy) / fluid_far.origin.w - vec2<f32>(0.5);
    let cell = vec2<i32>(floor(position));
    let f = position - vec2<f32>(cell);
    let a = fluid_far_load(cell);
    let b = fluid_far_load(cell + vec2<i32>(1, 0));
    let c = fluid_far_load(cell + vec2<i32>(0, 1));
    let d = fluid_far_load(cell + vec2<i32>(1, 1));
    return mix(mix(a, b, f.x), mix(c, d, f.x), f.y);
}
fn fluid_far_base_normal(world_xy: vec2<f32>) -> vec3<f32> {
    let position = (world_xy - fluid_far.origin.xy) / fluid_far.origin.w - vec2<f32>(0.5);
    let cell = vec2<i32>(floor(position));
    let f = position - vec2<f32>(cell);
    let a = fluid_far_normal_load(cell);
    let b = fluid_far_normal_load(cell + vec2<i32>(1, 0));
    let c = fluid_far_normal_load(cell + vec2<i32>(0, 1));
    let d = fluid_far_normal_load(cell + vec2<i32>(1, 1));
    return mix(mix(a, b, f.x), mix(c, d, f.x), f.y);
}
// river_far_dry_vertex_height.
fn fluid_far_dry_vertex_height(world_xy: vec2<f32>, quad_size: vec2<f32>, own: f32) -> f32 {
    for (var ring = 0; ring < 3; ring++) {
        let step = quad_size * f32(1 << u32(ring));
        var sum = 0.0;
        var count = 0.0;
        for (var y = -1; y <= 1; y++) { for (var x = -1; x <= 1; x++) {
            if x == 0 && y == 0 { continue; }
            let at = world_xy + vec2<f32>(f32(x), f32(y)) * step;
            let s = fluid_far_load(vec2<i32>(floor((at - fluid_far.origin.xy) / fluid_far.origin.w)));
            if s.y > FLUID_WET {
                sum += s.x;
                count += 1.0;
            }
        }}
        if count > 0.0 { return sum / count; }
    }
    return own;
}
// river_far_morph, eye from the camera uniform.
fn fluid_far_morph(original: vec3<f32>, eye_xy: vec2<f32>, morph_origin: vec2<f32>, lod_level: f32, lod_scale: f32, quad_size: vec2<f32>, height_lod_factor: f32) -> vec4<f32> {
    var position = original;
    var lod_factor = saturate(distance(position.xy, eye_xy) / (lod_scale * pow(2.0, lod_level)) - 1.0);
    lod_factor = saturate(height_lod_factor + lod_factor);
    let grid4 = 4.0 * quad_size;
    let offset = fract((position.xy - morph_origin) / grid4) - vec2<f32>(0.5);
    let min_radius = 0.26;
    if abs(offset.x) < min_radius { position.x += offset.x * lod_factor * grid4.x; }
    if abs(offset.y) < min_radius { position.y += offset.y * lod_factor * grid4.y; }
    return vec4<f32>(position, lod_factor);
}

// The sparse pool's water-mesh tiles beyond the camera window (vs_far's placement).
@vertex fn fluid_patch_far_vertex(@location(0) position: vec2<f32>, @builtin(instance_index) instance_index: u32) -> FluidPatchOut {
    let instance = fluid_far_instances[instance_index];
    let packed = instance.packed.x;
    let lod_level = f32(packed & 0xFFu);
    let should_morph = ((packed >> 8u) & 1u) != 0u && fluid_far.lod.y > 0.5;
    let can_morph_twice = ((packed >> 9u) & 1u) != 0u;
    let density = (packed >> 10u) & 0x1Fu;
    let quads = max(1u, u32(fluid_far.lod.z) >> density);
    let scale = instance.scale.xy;
    let quad_size = scale / f32(quads);
    var p = vec3<f32>(position * scale, 0.0) + instance.translation.xyz;
    if should_morph {
        let eye = camera.camera_pos_time.xyz;
        let eye_xy = vec2<f32>(eye.x, -eye.z) * FLUID_RIVER_CM;
        let corner = instance.translation.xy - scale * 0.5;
        var m = fluid_far_morph(p, eye_xy, corner, lod_level, fluid_far.lod.x, quad_size, instance.scale.z);
        if m.w >= 1.0 && can_morph_twice {
            m = fluid_far_morph(m.xyz, eye_xy, corner, lod_level + 1.0, fluid_far.lod.x, quad_size * 2.0, 0.0);
        }
        p = m.xyz;
    }
    let world_xy = p.xy;
    var field = fluid_far_field(world_xy);
    if field.y <= FLUID_WET {
        field.x = fluid_far_dry_vertex_height(world_xy, quad_size, field.x);
    }
    let position_cell = (world_xy - fluid_far.origin.xy) / fluid_far.origin.w - vec2<f32>(0.5);
    let cell = vec2<i32>(floor(position_cell));
    let lift = fluid_lip_lift(fluid_far_load(cell), fluid_far_load(cell + vec2<i32>(1, 0)),
        fluid_far_load(cell + vec2<i32>(0, 1)), fluid_far_load(cell + vec2<i32>(1, 1)), field.x, fluid_far.origin.w);
    let river = vec3<f32>(world_xy, fluid_far.origin.z + field.x + lift);
    return fluid_patch_out(river, fluid_far_base_normal(world_xy), field.y, instance.ambient, instance.directed, world_xy);
}

// ---- Fragment ------------------------------------------------------------------------
// Flow-texture speed (material cm/s) per unit of SimVelocity: displacement per phase is
// FlowStregth * velocity flow UV over 1 / FlowSpeed s, one flow UV is 1 / (1e-4 * FlowMapUVTile) cm.
fn fluid_velocity_unit(p: NinjaRiverFlowParams) -> f32 {
    return p.strength * p.speed / (0.0001 * p.uv_tile);
}

// The authored material at a fragment; `field` is the solved field there (river units).
fn fluid_patch_surface(in: FluidPatchOut, field: vec4<f32>, front: bool) -> NinjaLavaSurface {
    let velocity_cm_s = field.zw * FLUID_LAVA_PER_RIVER;
    let depth_cm = max(field.y, 0.0) * FLUID_LAVA_PER_RIVER;
    let event = fluid_events_shape(in.world_cm.xy, depth_cm);
    let sign = select(-1.0, 1.0, front);
    var s: NinjaLavaSurface;
    if FLUID_ACID {
        // acid_shade's flow parameters (strength .15, speed .65, uv tile 28).
        var p = ninja_lava_flow_params();
        p.strength = 0.15;
        p.speed = 0.65;
        p.uv_tile = 28.0;
        s = acid_shade_with_sim(in.world_cm.xy + in.flow_shift, FLUID_IDLE_SIM, FLUID_IDLE_SIM_NORMAL,
            event.yz, vec3<f32>(0.0), velocity_cm_s / fluid_velocity_unit(p), front);
    } else {
        // lava_shade_at with the solved velocity as SimVelocity and procedural events.
        var sim = FLUID_IDLE_SIM;
        sim = vec4<f32>(velocity_cm_s / fluid_velocity_unit(ninja_lava_flow_params()), sim.b, sim.a);
        s = ninja_lava_surface_with_sim(lava_flow, lava_flow_sampler, lava_tile, lava_tile_sampler,
            sim, FLUID_IDLE_SIM_NORMAL,
            NinjaLavaInputs(in.world_cm.xy + in.flow_shift, lava.time_origin.x, vec2<f32>(0.0), sign, lava.window.y));
        let crust = 1.0 - saturate(s.base_color.r / NINJA_LAVA_COLOR2.r);
        let activity = fluid_events_heat(in.world_cm.xy, depth_cm, crust);
        let molten = NINJA_LAVA_COLOR2 * mix(0.2, 0.65, activity.y) * activity.x;
        s.base_color = max(s.base_color, molten);
        s.emissive = max(s.emissive, molten * NINJA_LAVA_EMISSIVE_MULT);
        s.normal_ts -= vec3<f32>(event.yz, 0.0) * sign;
    }
    // The graph normal is tangent space of an upward sheet (world X/Y); reorient it onto
    // the solved surface normal.
    let n = fluid_up_normal(in.normal);
    let tangent = normalize(vec3<f32>(1.0, 0.0, 0.0) - n * n.x);
    let bitangent = cross(n, tangent);
    s.normal_ts = s.normal_ts.x * tangent + s.normal_ts.y * bitangent + s.normal_ts.z * n;
    return s;
}

fn fluid_lit(in: FluidPatchOut, s: NinjaLavaSurface) -> vec4<f32> {
    var lv: LavaVertexOut;
    lv.clip = in.clip;
    lv.world_cm = in.world_cm;
    lv.ambient = in.ambient;
    lv.directed = in.directed;
    lv.light_dir = in.light_dir;
    lv.slope = vec2<f32>(0.0);
    lv.flow_shift = in.flow_shift;
    lv.base_z = in.base_z;
    lv.tint = vec3<f32>(0.0);
    return vec4<f32>(lava_lit(lv, s) + s.emissive, 1.0);
}

// ---- Wet edge ------------------------------------------------------------------------
// The shared smooth contour (jka_water::river::EDGE), as the water draws it.
fn fluid_far_edge_row(cell: vec2<i32>) -> vec4<f32> {
    return vec4<f32>(river_edge_wet(fluid_far_load(cell + vec2<i32>(-1, 0))), river_edge_wet(fluid_far_load(cell)),
        river_edge_wet(fluid_far_load(cell + vec2<i32>(1, 0))), river_edge_wet(fluid_far_load(cell + vec2<i32>(2, 0))));
}
fn fluid_far_coverage(world_xy: vec2<f32>) -> f32 {
    let position = (world_xy - fluid_far.origin.xy) / fluid_far.origin.w - vec2<f32>(0.5);
    let cell = vec2<i32>(floor(position));
    let inner = river_edge_wet(fluid_far_load(cell)) + river_edge_wet(fluid_far_load(cell + vec2<i32>(1, 0)))
        + river_edge_wet(fluid_far_load(cell + vec2<i32>(0, 1))) + river_edge_wet(fluid_far_load(cell + vec2<i32>(1, 1)));
    if inner > 3.5 { return 1.0; }
    if inner < 0.5 { return 0.0; }
    return river_edge_blend(position - vec2<f32>(cell), fluid_far_edge_row(cell + vec2<i32>(0, -1)),
        fluid_far_edge_row(cell), fluid_far_edge_row(cell + vec2<i32>(0, 1)), fluid_far_edge_row(cell + vec2<i32>(0, 2)));
}

// The window's outermost cell is clipped as the water's masks do.
// Shading first: the material takes implicit derivatives.
fn fluid_window_wet(uv: vec2<f32>) -> bool {
    let dx = 1.0 / vec2<f32>(textureDimensions(fluid_grid, 0));
    let inside = all(uv >= dx) && all(uv <= vec2<f32>(1.0) - dx);
    return inside && river_edge_coverage(fluid_grid, uv) >= 0.5;
}
// The camera window draws its interior; far tiles draw only outside it.
fn fluid_far_wet(world_xy: vec2<f32>) -> bool {
    let inside = all(world_xy > fluid_far.window.xy) && all(world_xy < fluid_far.window.zw);
    return !inside && fluid_far_coverage(world_xy) >= 0.5;
}

@fragment fn fluid_patch_fragment(in: FluidPatchOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let color = fluid_lit(in, fluid_patch_surface(in, fluid_window_field(in.lookup), front));
    if !fluid_window_wet(in.lookup) { discard; }
    return color;
}
@fragment fn fluid_patch_glow_fragment(in: FluidPatchOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let color = vec4<f32>(fluid_patch_surface(in, fluid_window_field(in.lookup), front).emissive, 1.0);
    if !fluid_window_wet(in.lookup) { discard; }
    return color;
}
@fragment fn fluid_patch_far_fragment(in: FluidPatchOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let color = fluid_lit(in, fluid_patch_surface(in, fluid_far_field(in.lookup), front));
    if !fluid_far_wet(in.lookup) { discard; }
    return color;
}
@fragment fn fluid_patch_far_glow_fragment(in: FluidPatchOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let color = vec4<f32>(fluid_patch_surface(in, fluid_far_field(in.lookup), front).emissive, 1.0);
    if !fluid_far_wet(in.lookup) { discard; }
    return color;
}
