// WP06: port of renderer source listed in port.json, including referenced named WGSL sections.
// Candidate only; consult port.json for ABI and compiler status.
struct EmberParticle {
    float4 position_age;
    float4 velocity_lifetime;
    float4 color;
    float4 size_mass_drag_kind;
    float4 anchor;
};

struct EmberRecipe {
    float2 lifetime;
    float2 size;
    float4 color_low;
    float4 color_high;
    float separate_alpha;
    float2 launch_speed;
    float gravity;
    float2 drag;
    float curl_strength;
    float aligned;
    float stretch_max;
    float speed_color;
    float inv_hardness;
    float back_face;
};

EmberRecipe ember_recipe(uint kind) {
    if (kind == 0u) {

        EmberRecipe result;
    result.lifetime = float2(1.4, 2.0);
    result.size = float2(2.0, 8.0);
    result.color_low = float4(10.0, 0.0, 0.0, 0.0);
    result.color_high = float4(80.0, 0.3, 0.0, 1.0);
    result.separate_alpha = 1.0;
    result.launch_speed = float2(550.0, 850.0);
    result.gravity = 400.0;
    result.drag = float2(0.4, 0.6);
    result.curl_strength = 800.0;
    result.aligned = 1.0;
    result.stretch_max = 2.0;
    result.speed_color = 1.0;
    result.inv_hardness = 2.0;
    result.back_face = 0.15;
    return result;
    }
    if (kind == 1u) {

        EmberRecipe result;
    result.lifetime = float2(2.0, 3.0);
    result.size = float2(8.0, 16.0);
    result.color_low = float4(2.0, 0.05, 0.0, 0.0);
    result.color_high = float4(8.0, 0.2, 0.0, 0.5);
    result.separate_alpha = 0.0;
    result.launch_speed = float2(320.0, 650.0);
    result.gravity = 900.0;
    result.drag = float2(0.4, 0.6);
    result.curl_strength = 1600.0;
    result.aligned = 0.0;
    result.stretch_max = 1.0;
    result.speed_color = 0.0;
    result.inv_hardness = 0.2;
    result.back_face = 1.0;
    return result;
    }

    EmberRecipe result;
    result.lifetime = float2(0.5, 1.5);
    result.size = float2(0.5, 2.0);
    result.color_low = float4(10.0, 0.5, 0.0, 1.0);
    result.color_high = float4(10.0, 0.5, 0.0, 1.0);
    result.separate_alpha = 0.0;
    result.launch_speed = float2(0.0);
    result.gravity = 0.0;
    result.drag = float2(20.0, 60.0);
    result.curl_strength = 1200.0;
    result.aligned = 1.0;
    result.stretch_max = 4.0;
    result.speed_color = 0.0;
    result.inv_hardness = 2.0;
    result.back_face = 0.15;
    return result;
}

float ember_stretch(float speed, EmberRecipe recipe) {
    return 1.0 + (recipe.stretch_max - 1.0) * clamp(speed, 0.0001, 1000.0) / 1000.0;
}

float ember_age_alpha(float t) {
    if (t <= -0.003715) { return 1.413183; }
    if (t <= 0.266473) { return lerp(1.413183, 1.004167, (t + 0.003715) / (0.266473 + 0.003715)); }
    return lerp(1.004167, 0.0, clamp((t - 0.266473) / (1.0 - 0.266473), 0.0, 1.0));
}

float4 ember_color(EmberParticle particle, EmberRecipe recipe, uint kind) {
    let color = particle.color;
    if (recipe.speed_color > 0.5) {
        let speed = length(particle.velocity_lifetime.xyz);
        return color * clamp(max(speed - 100.0, 0.0001) / 1400.0, 0.0, 1.0);
    }
    if (kind == 1u) {
        let age = particle.position_age.w / max(particle.velocity_lifetime.w, 1e-4);
        return float4(color.rgb, color.a * ember_age_alpha(age));
    }
    return color;
}

struct EmberParams {
    float4 previous;
    float4 anchor;
    float4 air;
    float4 curl_offset;
    float4 curl_pan;
    float4 rates;
    uint4 misc;
};[[vk::binding(0, 0)]] ConstantBuffer<EmberParams> em : register(b0, space0);
[[vk::binding(1, 0)]] StructuredBuffer<EmberParticle> em_src : register(t1, space0);
[[vk::binding(2, 0)]] RWStructuredBuffer<EmberParticle> em_dst : register(u2, space0);

[[vk::binding(3, 0)]] RWStructuredBuffer<uint> em_counters : register(u3, space0);

[[vk::binding(4, 0)]] StructuredBuffer<float4> em_brushes : register(t4, space0);

[[vk::binding(5, 0)]] Texture3D<float4> em_curl : register(t5, space0);
[[vk::binding(6, 0)]] SamplerState em_wrap : register(s6, space0);

[[vk::binding(0, 1)]] RWStructuredBuffer<uint> em_args : register(u0, space1);

uint counter_load(uint index) { uint prior; InterlockedOr(em_counters[index], 0u, prior); return prior; }
void counter_store(uint index, uint value) { uint prior; InterlockedExchange(em_counters[index], value, prior); }
uint counter_add(uint index, uint value) { uint prior; InterlockedAdd(em_counters[index], value, prior); return prior; }

static const float EM_SPHERE_RADIUS = 25.0;
static const float EM_RESTITUTION = 0.2;

static const float EM_REST_ALIGNMENT = 0.5;

static const float EM_REST_SPEED = 100.0;

float em_random(uint a, uint b, uint c, uint counter) {
    var x = a * 1664525u + 1013904223u;
    var y = b * 1664525u + 1013904223u;
    var z = (counter | (c << 16u)) * 1664525u + 1013904223u;
    for (var i = 0; i < 2; i++) {
        x = x + y * z;
        y = y + z * x;
        z = z + x * y;
    }
    return float(x >> 8u) / 16777216.0;
}

float3 em_curl_force(float3 sample_position, float time, float strength) {
    let lookup = ((em.curl_offset.xyz + sample_position) * (em.curl_offset.w / 1000.0)
        - em.curl_pan.xyz * time) * 125.0;
    let uvw = (lookup + float3(500.0, 500.0, 0.0)) / 1000.0;
    return em_curl.SampleLevel(em_wrap, uvw, 0.0).xyz * strength;
}

float4 em_collide(float3 position, float radius) {
    var best = float4(0.0, 0.0, 1.0, 0.0);
    for (var b = 0u; b < em.misc.z; b++) {
        let low = em_brushes[2u * b];
        let high = em_brushes[2u * b + 1u];
        if (any(position + radius < low.xyz) || any(position - radius > high.xyz)) { continue; }
        let first = asuint(low.w);
        let count = asuint(high.w);
        var nearest = -1e30;
        var normal = float3(0.0, 0.0, 1.0);
        for (var i = 0u; i < count; i++) {
            let plane = em_brushes[first + i];
            let along = dot(plane.xyz, position) - plane.w;
            if (along > nearest) { nearest = along; normal = plane.xyz; }
        }
        let depth = radius - nearest;
        if (depth > best.w) { best = float4(normal, depth); }
    }
    return best;
}

void em_advance_ember(inout EmberParticle particle, EmberRecipe recipe, float dt, float time) {
    let size = particle.size_mass_drag_kind.x;
    let mass = max(particle.size_mass_drag_kind.y, 1e-6);
    var position = particle.position_age.xyz;
    var velocity = particle.velocity_lifetime.xyz;
    var force = float3(0.0, 0.0, -recipe.gravity * mass);

    let stretch = ((recipe.aligned > 0.5) ? (ember_stretch(length(velocity), recipe)) : (1.0));
    let radius = 0.5 * size * sqrt(1.0 + stretch * stretch);

    let contact = em_collide(position + velocity * dt, radius);
    if (contact.w > 0.0) {

        position = position + contact.xyz * contact.w;
        let normal_speed = dot(velocity, contact.xyz);
        if (normal_speed < 0.0) { velocity -= contact.xyz * (normal_speed * (1.0 + EM_RESTITUTION)); }
        if (contact.z > EM_REST_ALIGNMENT && -normal_speed < EM_REST_SPEED) { velocity = float3(0.0); }

        force = float3(0.0);
    }
    force += em_curl_force(position, time, recipe.curl_strength);
    let solved = velocity + force * (dt / mass);
    velocity = em.air.xyz + (solved - em.air.xyz) / (1.0 + particle.size_mass_drag_kind.z * dt);
    particle.position_age = float4(position + velocity * dt, particle.position_age.w);
    particle.velocity_lifetime = float4(velocity, particle.velocity_lifetime.w);
}

void em_advance_spark(inout EmberParticle particle, EmberRecipe recipe, float dt, float time) {
    let local = particle.position_age.xyz;
    let velocity = particle.velocity_lifetime.xyz;
    var force = float3(0.0, 0.0, 1000.0) + em_curl_force(local, time, recipe.curl_strength);
    let to_point = float3(0.0, 0.0, 250.0) - local - (force * dt + velocity) * dt;
    let reach = length(to_point);
    if (reach <= 500.0) {
        let direction = ((reach > 0.00001) ? (to_point / reach) : (float3(0.0, 0.0, 1.0)));
        force += direction * (50.0 * sqrt(reach));
    }
    let solved = velocity + force * (dt / max(particle.size_mass_drag_kind.y, 1e-6));
    let drag = particle.size_mass_drag_kind.z;
    let next = em.air.xyz + (solved - em.air.xyz) / (1.0 + drag * dt);
    particle.position_age = float4(local + next * dt, particle.position_age.w);
    particle.velocity_lifetime = float4(next, particle.velocity_lifetime.w);
}

bool em_advance(inout EmberParticle p, float dt, float time) {
    var particle = p;
    let age = particle.position_age.w + dt;
    particle.position_age.w = age;
    if (age >= particle.velocity_lifetime.w) { return false; }
    if (dt > 0.0) {
        let kind = uint(particle.size_mass_drag_kind.w);
        let recipe = ember_recipe(kind);
        if (kind == 2u) {
            em_advance_spark(particle, recipe, dt, time);
        } else {
            em_advance_ember(particle, recipe, dt, time);
        }
    }
    p = particle;
    return true;
}

void em_append(EmberParticle particle) {
    let i = counter_add(1, 1u);
    if (i < em.misc.x) { em_dst[i] = particle; }
}

[shader("compute")]
[numthreads(1,1,1)]
void em_begin() {
    let capacity = em.misc.x;
    let source = min(counter_load(0), capacity);
    counter_store(1, 0u);

    let dt = em.previous.w;
    let want0 = max(em.rates.x * dt + asfloat(counter_load(4)), 0.0);
    let want1 = max(em.rates.y * dt + asfloat(counter_load(5)), 0.0);
    let whole0 = floor(want0);
    let whole1 = floor(want1);
    counter_store(4, asuint(((em.rates.x > 0.0) ? (want0 - whole0) : (0.0))));
    counter_store(5, asuint(((em.rates.y > 0.0) ? (want1 - whole1) : (0.0))));
    let room = capacity - source;
    let spawn0 = min(uint(whole0), room);
    let spawn1 = min(uint(whole1), room - spawn0);
    counter_store(6, spawn0);
    counter_store(2, spawn0 + spawn1);
    // Two dispatch commands at byte offsets 0 and 12.
    em_args[0] = (source + 63u) / 64u; em_args[1] = 1u; em_args[2] = 1u;
    em_args[3] = (spawn0 + spawn1 + 63u) / 64u; em_args[4] = 1u; em_args[5] = 1u;
}

[shader("compute")]
[numthreads(64,1,1)]
void em_update_main(uint3 id : SV_DispatchThreadID) {
    if (id.x >= min(counter_load(0), em.misc.x)) { return; }
    var particle = em_src[id.x];
    if (em_advance(particle, em.previous.w, em.anchor.w)) { em_append(particle); }
}

EmberParticle em_spawn_ember(uint kind, uint uid, float3 origin) {
    let recipe = ember_recipe(kind);
    let seed = em.misc.y;
    let sizes = recipe.size;
    let size = lerp(sizes.x, sizes.y, em_random(uid, seed, kind + 1u, 1u));

    let rgb = em_random(uid, seed, kind + 1u, 2u);
    let alpha = ((recipe.separate_alpha > 0.5) ? (em_random(uid, seed, kind + 1u, 3u)) : (rgb));
    let color = float4(lerp(recipe.color_low.rgb, recipe.color_high.rgb, rgb),
        lerp(recipe.color_low.a, recipe.color_high.a, alpha));

    let around = 6.2831853 * em_random(uid, seed, kind + 1u, 4u);
    let cos_theta = 2.0 * em_random(uid, seed, kind + 1u, 5u) - 1.0;
    let radius = EM_SPHERE_RADIUS * pow(em_random(uid, seed, kind + 1u, 6u), 1.0 / 3.0)
        * sqrt(1.0 - cos_theta * cos_theta);

    let spin = 6.2831853 * em_random(uid, seed, kind + 1u, 7u);
    let vertical = lerp(-0.35, 0.95, em_random(uid, seed, kind + 1u, 11u));
    let horizontal = sqrt(1.0 - vertical * vertical);
    let direction = float3(horizontal * cos(spin), horizontal * sin(spin), vertical);
    let speed = lerp(recipe.launch_speed.x, recipe.launch_speed.y, em_random(uid, seed, kind + 1u, 8u));
    EmberParticle particle;
    particle.position_age = float4(origin + float3(cos(around) * radius, sin(around) * radius, 0.0), 0.0);
    particle.velocity_lifetime = float4(direction * speed,
        lerp(recipe.lifetime.x, recipe.lifetime.y, em_random(uid, seed, kind + 1u, 9u)));
    particle.color = color;

    particle.size_mass_drag_kind = float4(size, size / 10.0,
        lerp(recipe.drag.x, recipe.drag.y, em_random(uid, seed, kind + 1u, 10u)), float(kind));
    particle.anchor = float4(0.0);
    return particle;
}

EmberParticle em_spawn_spark(uint uid, float3 origin) {
    let recipe = ember_recipe(2u);
    let seed = em.misc.y;
    let size = lerp(recipe.size.x, recipe.size.y, em_random(uid, seed, 3u, 2u));
    let around = 6.2831853 * em_random(uid, seed, 3u, 3u);
    let cos_theta = 2.0 * em_random(uid, seed, 3u, 4u) - 1.0;
    let radius = 50.0 * pow(em_random(uid, seed, 3u, 5u), 1.0 / 3.0) * sqrt(1.0 - cos_theta * cos_theta);
    EmberParticle particle;
    particle.position_age = float4(cos(around) * radius, sin(around) * radius, -160.0, 0.0);
    particle.velocity_lifetime = float4(0.0, 0.0, 0.0,
        lerp(recipe.lifetime.x, recipe.lifetime.y, em_random(uid, seed, 3u, 1u)));
    particle.color = recipe.color_low;
    particle.size_mass_drag_kind = float4(size, size / 10.0,
        lerp(recipe.drag.x, recipe.drag.y, em_random(uid, seed, 3u, 6u)), 2.0);
    particle.anchor = float4(origin, 0.0);
    return particle;
}

[shader("compute")]
[numthreads(64,1,1)]
void em_spawn_main(uint3 id : SV_DispatchThreadID) {
    let total = counter_load(2);
    if (id.x >= total) { return; }
    let first_slot = counter_load(6);
    let slot0 = id.x < first_slot;
    let kind = uint(((slot0) ? (em.rates.z) : (em.rates.w)));
    let index = ((slot0) ? (id.x) : (id.x - first_slot));
    let count = ((slot0) ? (first_slot) : (total - first_slot));
    let uid = counter_load(3) + id.x;

    let birth = (float(index) + 0.5) / float(max(count, 1u));
    let origin = lerp(em.previous.xyz, em.anchor.xyz, birth);
    EmberParticle particle;
    if (kind == 2u) {
        particle = em_spawn_spark(uid, origin);
    } else {
        particle = em_spawn_ember(kind, uid, origin);
    }
    if (em_advance(particle, em.previous.w * (1.0 - birth), em.anchor.w)) { em_append(particle); }
}

[shader("compute")]
[numthreads(1,1,1)]
void em_end() {
    let alive = min(counter_load(1), em.misc.x);
    counter_store(0, alive);
    counter_store(3, counter_load(3) + counter_load(2));
    // Non-indexed draw command at byte offset 24 (6, alive, 0, 0).
    em_args[6] = 6u; em_args[7] = alive; em_args[8] = 0u; em_args[9] = 0u;
}
