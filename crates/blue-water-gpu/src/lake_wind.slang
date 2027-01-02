// DinurdoJK: wind over lakes. r_lakeWindFoam: the sea's foam lines (tw_wind_foam.slang). r_lakeSpray: drops the
// wind tears off the water, drawn as the sea's (tw_spray_drop.slang). All on the GPU with nothing kept: a burst's
// whole flight follows from its cell of the water and the clock. lakes.rs LAKE_WIND_HOST is what both need.

float jka_lake_wind_foam(float2 xz, float admission) {
    seaDetailParams.foamAlong = lake.gale.xy;
    seaDetailParams.foamDrift = lake.gale_foam.yz;
    seaDetailParams.foamCover = lake.gale_foam.x * admission;
    return windFoamLines(xz, ddx(xz), ddy(xz), 0.0);
}

static const int JKA_SPRAY_SIDE = 32;        // lakes.rs SPRAY_BURSTS
static const float JKA_SPRAY_CELL = 2.0;     // m: 64 m square about the camera, lakes.rs SPRAY_REACH_M
static const float JKA_SPRAY_THROWS = 0.5;   // seconds a burst throws its drops
static const float JKA_SPRAY_LIFE = 1.3;     // the longest a drop flies
static const float JKA_SPRAY_PERIOD = 2.1;   // a cell's turns
static const float JKA_SPRAY_CHANCE = 0.35;  // of a turn throwing, at spray amount 1

float3 jka_spray_hash(uint3 v) {
    v = v * 1664525u + 1013904223u;
    v.x += v.y * v.z; v.y += v.z * v.x; v.z += v.x * v.y;
    v ^= v >> 16u;
    v.x += v.y * v.z; v.y += v.z * v.x; v.z += v.x * v.y;
    return float3(v >> 8u) * (1.0 / 16777216.0);
}

void jka_lake_drop_frame() {
    frame.view = camera.view;
    frame.proj = camera.projection;
    frame.resolution = camera.viewport.xy;
    frame.time = camera.time;
    frame.sunDir = lake.light_direction_intensity.xyz;
}

[shader("vertex")]
DropOut jka_lake_spray_vertex(uint vertex : SV_VulkanVertexID, uint instance : SV_VulkanInstanceID) {
    DropOut o = {};
    o.pos = float4(0.0, 0.0, 2.0, 1.0);
    let cell = int2(floor(camera.position.xz / JKA_SPRAY_CELL)) - JKA_SPRAY_SIDE / 2
        + int2(int(instance) % JKA_SPRAY_SIDE, int(instance) / JKA_SPRAY_SIDE);
    let clock = camera.time / JKA_SPRAY_PERIOD + jka_spray_hash(uint3(asuint(cell.x), asuint(cell.y), 0u)).x;
    let turn = uint(max(clock, 0.0));
    let roll = jka_spray_hash(uint3(asuint(cell.x), asuint(cell.y), turn * 64u + 1u));
    if (roll.z >= JKA_SPRAY_CHANCE * lake.gale.w) { return o; }
    let at = (float2(cell) + roll.xy) * JKA_SPRAY_CELL;
    let admission = jka_water_sky_admission(at);
    if (admission <= 0.0 || !jka_water_contains(at)) { return o; }

    let drop = vertex / 6u;
    let shred = jka_spray_hash(uint3(asuint(cell.x), asuint(cell.y), turn * 64u + 2u + drop % 7u));
    let own = jka_spray_hash(uint3(asuint(cell.y) + drop * 7919u, asuint(cell.x), turn));
    let more = jka_spray_hash(uint3(drop, turn, asuint(cell.x) ^ (asuint(cell.y) * 31u)));
    // Bigger waves, and so a higher throw: 1 at the default wave height.
    let lift = clamp(sqrt(lake.deformation.x / 0.17), 0.5, 1.6);
    let delay = JKA_SPRAY_THROWS * (0.55 * shred.y + 0.45 * own.x);
    let t = frac(clock) * JKA_SPRAY_PERIOD - delay;
    let life = JKA_SPRAY_LIFE * lerp(0.4, 1.0, more.y);
    if (t <= 0.0 || t >= life) { return o; }

    let wind = float3(lake.gale.x, 0.0, lake.gale.y);
    let across = float3(-wind.z, 0.0, wind.x);
    let speed = lake.gale.z;
    let size = own.y * own.y * own.y;
    let radius = lerp(0.004, 0.012, size);
    // Thrown up off the water, then slowed to the wind and its own fall (WindSpray__Draw).
    let drag = lerp(3.6, 1.1, sqrt(size));
    let thrown = float3(0.0, lerp(0.6, 2.6, shred.z) * (0.55 + 0.6 * own.z) * lift, 0.0)
        + wind * (speed * lerp(0.3, 0.6, more.x)) + across * (1.2 * (more.z - 0.5));
    let settled = wind * (speed * lerp(0.75, 0.95, more.x)) - float3(0.0, 9.81 / drag, 0.0);
    let slowed = exp(-drag * t);
    let from = float3(at.x, 0.4 * lake.deformation.x, at.y) + across * ((shred.x - 0.5) * 1.4 + (more.x - 0.5) * 0.3)
        + wind * (min(speed, 14.0) * 0.4 * delay + (more.z - 0.5) * 0.4);
    let world = from + settled * t + (thrown - settled) * ((1.0 - slowed) / drag);
    let velocity = settled + (thrown - settled) * slowed;
    let alpha = smoothstep(0.0, 0.04, t) * (1.0 - smoothstep(0.6, 1.0, t / life))
        * (1.0 - smoothstep(0.75, 1.0, length(at - camera.position.xz) / (0.5 * float(JKA_SPRAY_SIDE) * JKA_SPRAY_CELL)));
    jka_lake_drop_frame();
    if (dropQuad(o, world, velocity, radius, alpha, more.y, vertex % 6u)) { o.sun = jka_lake_sun() * jka_water_sun_admission(float3(at.x, jka_boundary.sky_plane.x / jka_boundary.scale.x, at.y), admission); }
    return o;
}

[shader("fragment")]
float4 jka_lake_spray_fragment(DropOut i) : SV_Target0 {
    jka_lake_drop_frame();
    let sky = env_irradiance(sky_atlas, sky_sampler, sky_env, float3(0.0, 1.0, 0.0)) / PI;
    return dropColor(i, sky);
}
