// WP05 source port; offline compiler/reflection and runtime parity pending.
// Reference: crates/jka-client/src/snow_sim.wgsl
struct SnowParticle {
    float4 position_state; // xyz world position, w: 0 uninitialized / 1 falling
    float4 velocity_seed;  // xyz velocity, w stable seed
    float4 misc;           // generation, size seed, brightness seed, phase

};

struct SnowSimUniform {

    // xyz is a persistent world-space anchor; w is dt.
    float4 camera_dt;
    float4 spawn;
    float4 wind_time;
    // xy is base weather wind X/Z; z is live camera Y for roof tests.
    float4 weather;
    float4 collision_uv;
    uint4 counts;

};

[[vk::binding(0, 0)]] RWStructuredBuffer<SnowParticle> particles;
[[vk::binding(1, 0)]] ConstantBuffer<SnowSimUniform> sim;
[[vk::binding(2, 0)]] Texture2D<float4> collision_height;
[[vk::binding(3, 0)]] Texture2D<float4> wind_noise;
[[vk::binding(4, 0)]] SamplerState wind_noise_sampler;

groupshared float2 shared_wind_velocity;

static const float TAU = 6.28318530717958647692;
static const float GOLDEN_ANGLE = 2.39996322972865332;
static const float JKA_TO_GODOT_METERS = 1.0 / 64.0;
static const uint SNOW_GROUP_SIZE = 128u;
static const float SNOW_WEATHER_WIND_INHERITANCE = 0.72;
static const float SNOW_RADIAL_BIAS = 1.16;

uint hash_u32(uint x0) {
    var x = x0;
    x = x ^ (x >> 16u);
    x = x * 0x7feb352du;
    x = x ^ (x >> 15u);
    x = x * 0x846ca68bu;
    x = x ^ (x >> 16u);
    return x;
}

float hash01(uint seed) {
    return float(hash_u32(seed) & 0x00ffffffu) / 16777215.0;
}


uint snow_group_count() {
    return max((sim.counts.x + SNOW_GROUP_SIZE - 1u) / SNOW_GROUP_SIZE, 1u);
}

struct SnowCell {
    float2 area;
    float2 angle;

};

uint snow_ring_count(uint groups) {
    return max(uint(sqrt(float(groups) / 3.14159265)), 1u);
}

uint snow_ring_first_cell(uint ring, uint groups, uint rings) {
    return (2u * groups * ring * ring + rings * rings) / (2u * rings * rings);
}

SnowCell snow_cell(uint group_index) {
    let groups = snow_group_count();
    let rings = snow_ring_count(groups);
    let cell_index = min(group_index, groups - 1u);
    var ring = 0u;
    var first = 0u;
    var next = snow_ring_first_cell(1u, groups, rings);
    for (var i = 1u; i < rings; i = i + 1u) {
        if (cell_index < next) { break; }
        ring = i;
        first = next;
        next = snow_ring_first_cell(i + 1u, groups, rings);
    }
    let ring_cells = float(max(next - first, 1u));
    let sector = float(cell_index - first);
    let ring_offset = float(ring) * GOLDEN_ANGLE;
    SnowCell cell;
    cell.area = float2(float(first), float(next)) / float(groups);
    cell.angle = ring_offset + TAU * float2(sector, sector + 1.0) / ring_cells;
    return cell;
}

float2 snow_cell_point(SnowCell cell, float2 u) {
    let angle = lerp(cell.angle.x, cell.angle.y, u.y);
    let radius = pow(sqrt(lerp(cell.area.x, cell.area.y, u.x)), SNOW_RADIAL_BIAS) * sim.spawn.x;
    return sim.camera_dt.xz + float2(cos(angle), sin(angle)) * radius;
}

float2 snow_group_center(uint group_index) {
    return snow_cell_point(snow_cell(group_index), float2(0.5));
}

float2 weather_wind_offset_jka(float time) {
    return sim.weather.xy * time;
}


float2 snow_airflow(float2 world_xz) {
    // Two noise reads per 128 flakes. Broad eddies are coherent in space and
    // slowly evolve even with zero authored wind, while Weather wind remains the
    // dominant transport when a map/server provides it.
    let root_m = world_xz * JKA_TO_GODOT_METERS;
    let time_drift = float2(sim.wind_time.z * 0.0035, -sim.wind_time.z * 0.0027);
    let advected_root = root_m
        - weather_wind_offset_jka(sim.wind_time.z) * JKA_TO_GODOT_METERS
        + time_drift;
    let direction_noise = wind_noise.SampleLevel(wind_noise_sampler, advected_root.yx * 0.006, 0.0).x;
    let strength_noise = wind_noise.SampleLevel(wind_noise_sampler, advected_root * 0.021, 0.0).x;

    let weather = sim.wind_time.xy;
    let weather_speed = length(weather);
    let prevailing = weather / max(weather_speed, 0.0001);
    let direction_offset = (direction_noise * 2.0 - 1.0) * (TAU / 9.0);
    let s = sin(direction_offset);
    let c = cos(direction_offset);
    let local_prevailing = float2(
        prevailing.x * c - prevailing.y * s,
        prevailing.x * s + prevailing.y * c
    );
    let authored = local_prevailing * weather_speed * SNOW_WEATHER_WIND_INHERITANCE;

    let eddy_angle = direction_noise * TAU + sim.wind_time.z * 0.055;
    let eddy_direction = float2(cos(eddy_angle), sin(eddy_angle));
    let eddy_speed = lerp(8.0, sim.wind_time.w, strength_noise * strength_noise);
    return authored + eddy_direction * eddy_speed;
}

SnowParticle respawn(uint index, float generation, float2 wind_velocity) {
    let initial_spawn = generation < 0.5;
    let gen = uint(max(generation, 0.0)) + 1u;
    let seed_u = hash_u32((index + 1u) ^ (gen * 0x9e3779b9u));
    let seed = hash01(seed_u ^ 0xa511e9b3u);
    let size_seed = hash01(seed_u ^ 0x63d83595u);
    let brightness_seed = hash01(seed_u ^ 0x1b873593u);
    let phase = hash01(seed_u ^ 0x85ebca6bu) * TAU;
    let spawn_xz = snow_cell_point(
        snow_cell(index / SNOW_GROUP_SIZE),
        float2(hash01(seed_u ^ 0xb7e15162u), hash01(seed_u ^ 0x243f6a88u))
    );
    let height_jitter = hash01(seed_u ^ 0x3c6ef372u);
    let fall_jitter = lerp(0.72, 1.28, hash01(seed_u ^ 0xa4093822u));
    let spawn_y = select(initial_spawn, sim.camera_dt.y + lerp(-sim.spawn.y, sim.spawn.z, height_jitter), sim.camera_dt.y + sim.spawn.z * lerp(0.68, 1.0, height_jitter));

    SnowParticle particle;
    particle.position_state = float4(spawn_xz.x, spawn_y, spawn_xz.y, 1.0);
    particle.velocity_seed = float4(
        wind_velocity.x,
        -sim.spawn.w * fall_jitter,
        wind_velocity.y,
        seed
    );
    particle.misc = float4(float(gen), size_seed, brightness_seed, phase);
    return particle;
}

float collision_surface(float3 position) {
    let width = sim.counts.y;
    let height = sim.counts.z;
    if (width == 0u || height == 0u) { return -1.0e20; }
    let uv = (position.xz - sim.collision_uv.xy) * sim.collision_uv.zw;
    if (any(uv <= float2(0.0)) || any(uv >= float2(1.0))) { return -1.0e20; }
    let pixel_u = min(
        uint2(uv * float2(float(width), float(height))),
        uint2(width - 1u, height - 1u)
    );
    return collision_height.Load(int3(int2(int(pixel_u.x), int(pixel_u.y)), 0)).x;
}

[shader("compute")]
[numthreads(128, 1, 1)]
void cs_main(uint3 global_id : SV_DispatchThreadID, uint local_index : SV_GroupIndex, uint3 workgroup_id : SV_GroupID) {
    if (local_index == 0u) {
        // Sample airflow at a living flake so it stays tied to world space as the anchor advances.
        let representative_index = min(workgroup_id.x * SNOW_GROUP_SIZE, sim.counts.x - 1u);
        let representative = particles[representative_index];
        let wind_sample_xz = select(bool2(representative.position_state.w >= 0.5), representative.position_state.xz, snow_group_center(workgroup_id.x));
        shared_wind_velocity = snow_airflow(wind_sample_xz);
    }
    GroupMemoryBarrierWithGroupSync();

    let index = global_id.x;
    if (index >= sim.counts.x) { return; }

    var particle = particles[index];
    if (particle.position_state.w < 0.5) {
        particle = respawn(index, particle.misc.x, shared_wind_velocity);
    }

    let dt = clamp(sim.camera_dt.w, 0.0, 0.05);
    let seed = particle.velocity_seed.w;
    let phase = particle.misc.w;
    particle.misc.w = phase + dt * lerp(0.85, 1.75, seed);
    // Cheap individual flutter: no particle-local texture sample. This rides on
    // the broad two-sample/workgroup eddy so neighbouring flakes move together
    // without looking mechanically identical.
    let flutter = float2(
        sin(phase + particle.position_state.y * 0.011),
        cos(phase * 0.79 + particle.position_state.x * 0.006)
    ) * lerp(7.0, 24.0, particle.misc.y);
    let lateral_target = shared_wind_velocity + flutter;
    let follow = 1.0 - exp(-dt * lerp(1.2, 2.7, seed));
    particle.velocity_seed.x = lerp(particle.velocity_seed.x, lateral_target.x, follow);
    particle.velocity_seed.z = lerp(particle.velocity_seed.z, lateral_target.y, follow);

    let fall_target = -sim.spawn.w * lerp(0.72, 1.28, particle.misc.z)
        + sin(phase * 0.53) * 9.0;
    particle.velocity_seed.y = lerp(particle.velocity_seed.y, fall_target, 1.0 - exp(-dt * 1.35));

    let old_y = particle.position_state.y;
    let delta = particle.velocity_seed.xyz * dt;
    particle.position_state.x += delta.x;
    particle.position_state.y += delta.y;
    particle.position_state.z += delta.z;

    let relative = particle.position_state.xyz - sim.camera_dt.xyz;
    let outside = length(relative.xz) > sim.spawn.x
        || relative.y < -sim.spawn.y
        || relative.y > sim.spawn.z * 1.30;
    if (outside) {
        particles[index] = respawn(index, particle.misc.x, shared_wind_velocity);
        return;
    }

    let surface_y = collision_surface(particle.position_state.xyz);
    if (surface_y > -1.0e19) {
        // If the camera is below top-down cover, keep flakes above that cover so
        // ordinary scene depth hides them. Merely respawning would occasionally
        // put a new flake below the same roof for one visible indoor frame.
        if (surface_y > sim.weather.z + 12.0) {
            let parked = surface_y + max(sim.spawn.z * 0.12, 24.0);
            if (parked - sim.camera_dt.y <= sim.spawn.z) {
                particle.position_state.y = parked;
            } else {
                particle.position_state.w = 0.0;
            }
        } else if (old_y < surface_y - 2.0 || particle.position_state.y <= surface_y + 1.5) {
            // Outdoor flakes die at terrain contact. The first-frame volume fill
            // may seed below nearby ground; that path immediately becomes a top
            // respawn because its generation has already advanced. Persistent
            // accumulation belongs to the separate snow-deformation/footprint path.
            particle = respawn(index, particle.misc.x, shared_wind_velocity);
        }
    }

    particles[index] = particle;
}
