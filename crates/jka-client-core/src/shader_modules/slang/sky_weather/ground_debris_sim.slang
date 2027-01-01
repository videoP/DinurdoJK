// Sand, dirt, gravel and leaves lifted off the map's own ground (r_windVisuals).
// Fixed slots: a free slot tries a ground point near the camera, and keeps it only where
// the gust there is strong enough for that material and the sky is open above it.
#include "djk_shared/ground_debris.slang"

struct GroundDebrisRoot {
    float3 position;
    uint look; // ground texture color rgb8 (sRGB), kind << 24
};

struct GroundDebrisSim {
    float4 wind;         // instantaneous X/Z, time, dt
    float4 base_wind;    // base X/Z, lift attempts per free slot and second, radius
    float4 camera;       // position
    float4 collision_uv; // weather heightfield: min X/Z, inverse extent X/Z
    uint4 counts;        // slots that may lift, ground points, heightfield width, height
    uint4 step;          // tick, slots
    float4 whirl;        // a tornado: foot X/Z, radius of its strongest wind, that wind (negative the other way about)
    float4 whirl_reach;  // x where it ends, 0 = none
};

[[vk::binding(0, 0)]] RWStructuredBuffer<GroundDebrisParticle> particles;
[[vk::binding(1, 0)]] ConstantBuffer<GroundDebrisSim> sim;
[[vk::binding(2, 0)]] Texture2D<float4> collision_height;
[[vk::binding(3, 0)]] Texture2D<float4> wind_noise;
[[vk::binding(4, 0)]] SamplerState wind_noise_sampler;
[[vk::binding(5, 0)]] StructuredBuffer<GroundDebrisRoot> roots;

static const float TAU = 6.28318530717958647692;
static const float JKA_TO_GODOT_METERS = 1.0 / 64.0;
static const float NO_SURFACE = -1.0e19;
#include "djk_shared/helpers__hash_u32_0124b01ad4ef.slang"
#include "djk_shared/weather_column.slang"

struct Motion {
    float2 lift;   // gust that starts to move it, gust that moves all of it (units/s)
    float fall;    // speed in still air
    float follow;  // how fast it takes up the air's speed, 1/s
    float hop;     // speed off the ground in a full gust
    float2 life;   // seconds
};

// 20.6 units/s are a knot. GROUND_LIFT_MIN in the host is the lowest `lift.x`.
Motion ground_motion(uint kind) {
    Motion m;
    if (kind == DEBRIS_SAND) {
        m.lift = float2(185.0, 570.0); m.fall = 95.0; m.follow = 3.2; m.hop = 105.0; m.life = float2(1.2, 2.8);
    } else if (kind == DEBRIS_DIRT) {
        m.lift = float2(225.0, 640.0); m.fall = 105.0; m.follow = 2.8; m.hop = 115.0; m.life = float2(1.2, 2.6);
    } else if (kind == DEBRIS_GRAVEL) {
        m.lift = float2(370.0, 900.0); m.fall = 260.0; m.follow = 1.4; m.hop = 95.0; m.life = float2(0.8, 1.8);
    } else {
        m.lift = float2(145.0, 480.0); m.fall = 48.0; m.follow = 2.2; m.hop = 125.0; m.life = float2(2.2, 4.0);
    }
    return m;
}

// The prevailing wind with broad, advected gusts.
float2 local_wind(float2 world_xz) {
    let instantaneous = sim.wind.xy;
    let speed = length(instantaneous);
    if (speed <= 0.001) { return float2(0.0); }
    let prevailing = instantaneous / speed;
    let advected = (world_xz - sim.base_wind.xy * sim.wind.z) * JKA_TO_GODOT_METERS;
    let turn = (wind_noise.SampleLevel(wind_noise_sampler, advected.yx * 0.005, 0.0).x * 2.0 - 1.0) * (TAU / 12.0);
    var strength = lerp(0.25, 1.0, wind_noise.SampleLevel(wind_noise_sampler, advected * 0.025, 0.0).x);
    strength *= strength;
    let s = sin(turn);
    let c = cos(turn);
    return float2(prevailing.x * c - prevailing.y * s, prevailing.x * s + prevailing.y * c)
        * (speed * lerp(0.75, 1.25, strength));
}

// A tornado's wind near the ground: around its foot, inward, and up around its core.
float3 whirl_wind(float2 world_xz) {
    let from_foot = world_xz - sim.whirl.xy;
    let r = max(length(from_foot), 1.0);
    if (r >= sim.whirl_reach.x) { return float3(0.0); }
    let core = max(sim.whirl.z, 1.0);
    let share = (r < core ? r / core : pow(core / r, 0.7)) * (1.0 - smoothstep(0.7, 1.0, r / sim.whirl_reach.x));
    let out_dir = from_foot / r;
    let along = float2(out_dir.y, -out_dir.x) * sim.whirl.w * share - out_dir * (abs(sim.whirl.w) * share * 0.35 * smoothstep(0.3, 1.2, r / core));
    return float3(along.x, abs(sim.whirl.w) * 0.45 * share * share, along.y);
}

// Highest rain cover over a point.
float cover_height(float3 position) {
    let size = sim.counts.zw;
    let uv = (position.xz - sim.collision_uv.xy) * sim.collision_uv.zw;
    if (any(uv <= float2(0.0)) || any(uv >= float2(1.0))) { return -1.0e20; }
    let p = uv * float2(size);
    let cell = min(uint2(p), size - 1u);
    return weather_column(collision_height, collision_height.Load(int3(int2(cell), 0)), p, size.x).x;
}

GroundDebrisParticle lift_off(uint seed) {
    GroundDebrisParticle p = (GroundDebrisParticle)0;
    // The nearer of two points: denser around the camera.
    let first = roots[hash_u32(seed ^ 0xb7e15162u) % sim.counts.y];
    let second = roots[hash_u32(seed ^ 0x243f6a88u) % sim.counts.y];
    var root = first;
    if (distance(second.position, sim.camera.xyz) < distance(first.position, sim.camera.xyz)) { root = second; }
    let angle = hash01(seed ^ 0x3c6ef372u) * TAU;
    let position = root.position
        + float3(cos(angle), 0.0, sin(angle)) * (12.0 * hash01(seed ^ 0xa4093822u)) + float3(0.0, 1.0, 0.0);
    let kind = root.look >> 24u;
    let motion = ground_motion(kind);
    let wind = local_wind(position.xz) + whirl_wind(position.xz).xz;
    let gust = saturate((length(wind) - motion.lift.x) / (motion.lift.y - motion.lift.x));
    if (hash01(seed ^ 0x299f31d0u) >= gust) { return p; }
    if (cover_height(position) > position.y + 24.0) { return p; }
    let hop = motion.hop * (0.4 + 0.6 * gust) * lerp(0.35, 1.0, hash01(seed ^ 0x082efa98u));
    p.position_age = float4(position, 0.0);
    p.velocity_life = float4(wind.x * 0.35, hop, wind.y * 0.35,
        lerp(motion.life.x, motion.life.y, hash01(seed ^ 0xec4e6c89u)));
    p.look = uint4(root.look, seed, 0u, 0u);
    return p;
}

[shader("compute")]
[numthreads(64, 1, 1)]
void cs_main(uint3 id : SV_DispatchThreadID) {
    let slot = id.x;
    if (slot >= sim.step.y) { return; }
    var p = particles[slot];
    let dt = sim.wind.w;
    if (p.position_age.w >= p.velocity_life.w) {
        if (slot >= sim.counts.x || sim.counts.y == 0u) { return; }
        let seed = hash_u32((slot + 1u) ^ (sim.step.x * 0x9e3779b9u));
        if (hash01(seed ^ 0x452821e6u) < 1.0 - exp(-dt * sim.base_wind.z)) { particles[slot] = lift_off(seed); }
        return;
    }

    let motion = ground_motion(p.look.x >> 24u);
    let seed = p.look.y;
    let own = hash01(seed ^ 0x38d01377u);
    let whirl = whirl_wind(p.position_age.xz);
    let wind = local_wind(p.position_age.xz) + whirl.xz;
    let speed = length(wind);
    let age = p.position_age.w + dt;
    let phase = own * TAU + age * lerp(2.0, 4.5, own);
    let flutter = float2(sin(phase), cos(phase * 0.79)) * (0.12 * speed);
    let updraft = sin(phase * 0.63 + own * 11.0) * min(speed * 0.16, motion.fall * 1.4);
    let follow = 1.0 - exp(-dt * motion.follow * lerp(0.7, 1.3, own));
    var velocity = p.velocity_life.xyz;
    let air = float3(wind.x + flutter.x, updraft + whirl.y - motion.fall, wind.y + flutter.y);
    velocity = lerp(velocity, air, float3(follow));
    var position = p.position_age.xyz + velocity * dt;

    var life = p.velocity_life.w;
    let ground = cover_height(position);
    if (ground > NO_SURFACE && position.y < ground) {
        if (position.y > ground - 40.0) {
            // Skips along the ground.
            position.y = ground + 0.5;
            let gust = saturate((speed - motion.lift.x) / (motion.lift.y - motion.lift.x));
            let hop = hash01(hash_u32(seed ^ sim.step.x));
            velocity = float3(velocity.x * 0.6, abs(velocity.y) * 0.3 + motion.hop * gust * hop * 0.7, velocity.z * 0.6);
        } else {
            life = 0.0; // blown into a wall or under a roof
        }
    }
    if (distance(position, sim.camera.xyz) > sim.base_wind.w * 1.4) { life = 0.0; }
    p.position_age = float4(position, age);
    p.velocity_life = float4(velocity, life);
    particles[slot] = p;
}
