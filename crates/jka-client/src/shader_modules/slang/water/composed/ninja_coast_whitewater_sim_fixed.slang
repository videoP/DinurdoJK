// WP04 source candidate, offline assembled before translation.
// Private provider source/precision composition
#include "../translated/wp04_compat.slang"








struct NinjaWhitewaterParticle {
    float3 position;
    float age;
    float3 velocity;
    float lifetime;
    float4 color;
    float4 initial_color;
    float2 sprite_size;
    float initial_size;
    uint unique_id;
};float ninja_ww_sphere_mask(float2 uv) {
    let normalized = length(uv - float2(0.5)) / 0.5;
    return saturate((1.0 - normalized) / (1.0 - -3.0));
}








struct NinjaWhitewaterShade {
    float3 emissive;
    float opacity;
};NinjaWhitewaterShade ninja_ww_shade(float4 color, float2 uv, float camera_distance_cm, float3 atmospheric_light, bool front) {
    let near = saturate((camera_distance_cm - 200.0) / 500.0);
    let far = 1.0 - saturate((camera_distance_cm - 3500.0) / 5000.0);
    let opacity = color.a * ninja_ww_sphere_mask(uv) * min(near, far);
    let light = clamp(atmospheric_light, float3(0.0), float3(1.0));
    let lit = select(front, color.rgb, color.rgb * 0.15);
    return NinjaWhitewaterShade(light * lit, opacity);
}















struct NinjaWhitewaterParams {
    float4 trace_pos;
    float4 trace_size;
    float4 owner;
    float4 previous;
    uint4 misc;
};[[vk::binding(0, 0)]] ConstantBuffer<NinjaWhitewaterParams> ww : register(b0, space0);
[[vk::binding(1, 0)]] StructuredBuffer<NinjaWhitewaterParticle> ww_src : register(t1, space0);
[[vk::binding(2, 0)]] RWStructuredBuffer<NinjaWhitewaterParticle> ww_dst : register(u2, space0);


[[vk::binding(3, 0)]] RWStructuredBuffer<Atomic<uint>> ww_counters : register(u3, space0);



[[vk::binding(0, 1)]] RWStructuredBuffer<uint> ww_args : register(u0, space1);
[[vk::binding(5, 0)]] Texture2D<float4> ww_vd : register(t5, space0);      
[[vk::binding(6, 0)]] Texture2D<float4> ww_pd : register(t6, space0);      
[[vk::binding(7, 0)]] Texture2D<float4> ww_paint : register(t7, space0);   
[[vk::binding(8, 0)]] Texture3D<float4> ww_curl : register(t8, space0);    
[[vk::binding(9, 0)]] SamplerState ww_clamp : register(s9, space0);
[[vk::binding(10, 0)]] SamplerState ww_wrap : register(s10, space0);
[[vk::binding(11, 0)]] Texture2D<float4> ww_bed : register(t11, space0);     


static const float WW_SPRITE_SIZE = 1.5;
static const float WW_PARTICLE_LIFETIME = 6.0;
static const float4 WW_INITIAL_COLOR = float4(1.0292, 1.1917, 1.3, 0.2);
static const float WW_HEIGHT_OFFSET = 4.0;
static const float WW_HEIGHT_UP_SCALE = 100.0;        
static const float WW_VELOCITY_DISTRIBUTION_POW = 5.0;
static const float WW_VELOCITY_LOWER_CLAMP = -10.0;
static const float WW_SCALE_INPUT_VELOCITY = 20.0;
static const float WW_DRAG = 18.0;
static const float WW_CURL_MULT = 4000.0;
static const float WW_CURL_BY_DENSITY = 0.85;
static const float WW_CURL_FREQ = 20.0;
static const float3 WW_PAN_NOISE = float3(0.5, 0.0, 1.0);
static const float WW_COLOR_DIV_POW = 8.0;
static const float2 WW_COLOR_DIV_MINMAX = float2(0.6, 1.2);
static const float WW_KILL_BELOW_VELOCITY = 60.0;

static const float WW_DRY_BED_CM = 250.0;
static const float WW_KILL_EDGE = 0.5;
static const float WW_SCALE_SIZE_BY_VELOCITY = 5.0;
static const float WW_PRESSURE_MIN = -250.0;
static const float WW_PRESSURE_MAX = 250.0;
static const float WW_PRESSURE_MULT = 10.0;
static const float WW_PRESSURE_POW = 1.0;
static const float WW_DISTANCE_HEIGHT_OFFSET = 1.0;
static const float WW_MASS = 2.0;

static const float3 WW_CURL_MIN = float3(-500.0, -500.0, 0.0);
static const float3 WW_CURL_MAX = float3(500.0, 500.0, 1000.0);

uint3 ww_pcg3(uint3 v_in) {
    var v = v_in * 1664525u + 1013904223u;
    v.x += v.y * v.z; v.y += v.z * v.x; v.z += v.x * v.y;
    v = v ^ (v >> uint3(16u));
    v.x += v.y * v.z; v.y += v.z * v.x; v.z += v.x * v.y;
    return v;
}
float ww_u01(uint x) { return float(x >> 8u) * (1.0 / 16777216.0); }

struct WwRng {
    uint3 seed;
    uint counter;
};float ww_rand(inout WwRng rng, float x) {
    (rng).counter += 1u;
    return ww_u01(ww_pcg3((rng).seed + uint3(0u, 0u, (rng).counter * 7919u)).x) * x;
}

float ww_rand_seeded(float x, uint s1, uint s2, uint s3) { return ww_u01(ww_pcg3(uint3(s1, s2, s3)).x) * x; }

struct WwSim {
    float4 vd;
    float2 pd;
    float elevation;
    float2 uv;
};WwSim ww_sample(float3 position) {
    let uv = (position.xy - ww.trace_pos.xy) / (ww.trace_size.xy * 100.0) + float2(0.5);
    let vd = wp_sample_level(ww_vd, ww_clamp, uv, 0.0);
    let pd = wp_sample_level(ww_pd, ww_clamp, uv, 0.0).rg;
    let a = wp_sample_level(ww_paint, ww_clamp, uv, 0.0).a; 
    return WwSim(vd, pd, a, uv);
}


float ww_edge_mask(float width, float power, float2 uv) {
    let inv = 1.0 / max(width, 0.001);
    let p = inv * (uv * 2.0);
    let m = saturate((inv - 0.01) - max(abs(p.x - inv), abs(p.y - inv)));
    return pow(max(0.0, m), max(power, 0.01));
}


bool ww_update(inout NinjaWhitewaterParticle p, float dt, inout WwRng rng) {
    var alive = true;
    
    let age = (p).age + dt;
    let lifetime = max((p).lifetime, 1e-5);
    alive = alive && (age < lifetime - 0.0001);
    (p).age = age;
    
    let s = ww_sample((p).position);
    let density = s.vd.b;
    
    let gain = clamp(2.0 * pow(max(0.0, density), WW_VELOCITY_DISTRIBUTION_POW), WW_VELOCITY_LOWER_CLAMP, 10.0);
    
    (p).velocity += (float3(s.vd.r, s.vd.g, 0.0) * gain + float3(0.0)) * WW_SCALE_INPUT_VELOCITY;
    
    let u = ww_rand_seeded(1.0, (p).unique_id, 434315600u, ww.misc.z);
    
    
    let r = 500.0 + 500.0 * u;
    var force = clamp(float3(r * s.vd.r, r * s.vd.g, 0.0), float3(-2000.0), float3(2000.0, 2000.0, -2000.0))
        * max(1.0, density);
    
    let drag = WW_DRAG * (0.65 + 1.85 * u);
    
    
    
    let strength = clamp(density, (1.0 - WW_CURL_BY_DENSITY) * 5.0, 5.0) * (WW_CURL_MULT * length(s.vd.rg));
    let offset = float3(0.65, 0.125, 0.37) * ww_rand_seeded(4096.0, 11u, ww.misc.z, 0u);
    let wp_point = ((offset + (p).position) * (WW_CURL_FREQ / 1000.0) - WW_PAN_NOISE * ww.trace_size.w) * 125.0;
    let curl = wp_sample_level(ww_curl, ww_wrap, (wp_point - WW_CURL_MIN) / (WW_CURL_MAX - WW_CURL_MIN), 0.0).xyz;
    force += curl * strength;
    
    
    let scale = 100.0 * clamp(pow(abs(s.pd.g), WW_COLOR_DIV_POW), WW_COLOR_DIV_MINMAX.x, WW_COLOR_DIV_MINMAX.y);
    var color = (p).initial_color * float4(scale, scale, scale, 1.0);
    
    var v = (p).velocity + force * (1.0 / max(WW_MASS, 1e-6)) * dt;
    v = v / (max(drag, 0.0) * dt + 1.0);
    (p).velocity = v;
    (p).position += v * dt;
    
    let speed2 = dot(v, v);
    let speed = select(speed2 >= 1e-10, sqrt(speed2), 1.0); 
    alive = alive && !(speed < WW_KILL_BELOW_VELOCITY);
    alive = alive && (ww_edge_mask(WW_KILL_EDGE, 1.0, s.uv) - ww_rand(rng, 0.25) > 0.0);
    
    let size_speed = select(speed2 < 1e-10, 0.0, sqrt(speed2));
    let k = clamp(clamp(size_speed, 0.0001, 1000.0) / 1000.0, 0.0, 1.0);
    (p).sprite_size = lerp(float2(1.0), float2(1.0, WW_SCALE_SIZE_BY_VELOCITY), k) * (p).initial_size;
    
    
    let to_owner = ww.owner.xyz - (p).position;
    let owner_distance = select(dot(to_owner, to_owner) >= 1e-10, length(to_owner), 1.0);
    let height = ww.trace_pos.z + s.elevation * WW_HEIGHT_UP_SCALE; 
    let lower = ww.owner.w;
    
    
    
    
    
    alive = alive && (height - lower) <= WW_DRY_BED_CM;
    let above = height > lower + 10.0;
    let floor_value = select(above, 25.0, WW_PRESSURE_MIN);
    let pressure = (-pow(max(0.0, -s.pd.r), WW_PRESSURE_POW) + pow(max(0.0, s.pd.r), WW_PRESSURE_POW)) * WW_PRESSURE_MULT;
    let lift = min(max(floor_value, pressure), WW_PRESSURE_MAX);
    (p).position.z = owner_distance * (WW_DISTANCE_HEIGHT_OFFSET * 0.01) + (WW_HEIGHT_OFFSET + height + lift);
    let brighten = clamp((height - lower) * 0.1 - 20.0, 1.0, 2.0);
    color = color * float4(brighten, brighten, brighten, 1.0);
    (p).color = color;
    return alive;
}

void ww_append(NinjaWhitewaterParticle p) {
    let i = (ww_counters[1]).add(1u);
    if (i < ww.misc.x) { ww_dst[i] = p; }
}

[shader("compute")]
[numthreads(1, 1, 1)]
void ww_begin() {
    let source = min((ww_counters[0]).load(), ww.misc.x);
    (ww_counters[1]).store(0u);
    
    let want = ww.previous.w * ww.trace_pos.w + asfloat((ww_counters[4]).load());
    let whole = floor(max(want, 0.0));
    (ww_counters[4]).store(asuint(max(want, 0.0) - whole));
    let spawn = min(uint(whole), ww.misc.x - source);
    (ww_counters[2]).store(spawn);
    ww_args[0] = (source + 63u) / 64u; ww_args[1] = 1u; ww_args[2] = 1u;
    ww_args[3] = (spawn + 63u) / 64u; ww_args[4] = 1u; ww_args[5] = 1u;
}

[shader("compute")]
[numthreads(64, 1, 1)]
void ww_update_main(uint3 id : SV_DispatchThreadID) {
    if (id.x >= min((ww_counters[0]).load(), ww.misc.x)) { return; }
    var rng = WwRng(uint3(id.x, ww.misc.y, 0x5eedu), 0u);
    var p = ww_src[id.x];
    if (ww_update(p, ww.trace_pos.w, rng)) { ww_append(p); }
}


[shader("compute")]
[numthreads(64, 1, 1)]
void ww_spawn_main(uint3 id : SV_DispatchThreadID) {
    let count = (ww_counters[2]).load();
    if (id.x >= count) { return; }
    var rng = WwRng(uint3(id.x, ww.misc.y, 0x59a7u), 0u);
    var p: NinjaWhitewaterParticle = (NinjaWhitewaterParticle)0;
    
    let box = ww.trace_size.xyz * 100.0;
    let r = float3(ww_rand(rng, 1.0), ww_rand(rng, 1.0), ww_rand(rng, 1.0));
    var position = ww.trace_pos.xyz + (r - float3(0.5)) * box;
    
    
    let s = ww_sample(position);
    
    let shore_cm = asfloat(ww.misc.w);
    if (shore_cm > 0.0) {
        let bed = wp_sample_level(ww_bed, ww_clamp, s.uv, 0.0);
        if (bed.w < 0.5 || -bed.x > shore_cm) { return; }
    }
    let height = ww.previous.z + s.elevation * WW_HEIGHT_UP_SCALE;
    position.z = WW_HEIGHT_OFFSET + height;
    
    
    
    let lifetime = WW_PARTICLE_LIFETIME * (0.5 + ww_rand(rng, 1.5));
    let color = WW_INITIAL_COLOR * (0.5 + ww_rand(rng, 1.5));
    let size = WW_SPRITE_SIZE * (3.0 + ww_rand(rng, 2.0));
    p.position = position;
    p.age = 0.0;
    p.velocity = float3(0.0);
    p.lifetime = lifetime;
    p.color = color;
    p.initial_color = color;
    p.sprite_size = float2(size);
    p.initial_size = size;
    p.unique_id = (ww_counters[3]).load() + id.x;
    let interpolation = (float(id.x) + 0.5) / float(count);
    if (ww_update(p, ww.trace_pos.w * interpolation, rng)) { ww_append(p); }
}

[shader("compute")]
[numthreads(1, 1, 1)]
void ww_end() {
    let alive = min((ww_counters[1]).load(), ww.misc.x);
    (ww_counters[0]).store(alive);
    (ww_counters[3]).store((ww_counters[3]).load() + (ww_counters[2]).load());
    ww_args[6] = 6u; ww_args[7] = alive; ww_args[8] = 0u; ww_args[9] = 0u;
}


