// SW_River_Secondary_Emitter ParticleSpawnUpdate stage, one thread per
// particle: the cached HLSL's module order with the saved asset's values
// (secondary.rs). Copyright Epic Games, Inc. All Rights Reserved.
// Positions are river centimetres, Z up (Unreal's world axes and units).

struct RiverSprayView {
    float3 position;
    float3 right;
    float3 up;
    float3 forward;
    float m00;
    float m11;
    float aspect;
};

RiverSprayView djk_make_RiverSprayView(float3 v_position, float3 v_right, float3 v_up, float3 v_forward, float v_m00, float v_m11, float v_aspect) { RiverSprayView r = (RiverSprayView)0; r.position = v_position; r.right = v_right; r.up = v_up; r.forward = v_forward; r.m00 = v_m00; r.m11 = v_m11; r.aspect = v_aspect; return r; }

struct RiverSprayControls {
    float4 grid;
    float4 sim;
    float4 water;
    float4 frame;
    uint4 counters;
    float4 view[4];
    float4 previous[4];
};

[[vk::binding(0, 0)]] ConstantBuffer<RiverSprayControls> spray : register(b0, space0);

[[vk::binding(1, 0)]] Texture2DArray<float4> water : register(t1, space0);

[[vk::binding(2, 0)]] Texture2D<float4> normal_grid : register(t2, space0);

[[vk::binding(3, 0)]] SamplerState grid_sampler : register(s3, space0);

[[vk::binding(4, 0)]] RWStructuredBuffer<RiverSprayParticle> particles : register(u4, space0);

uint djk_length_particles() { uint n, stride; particles.GetDimensions(n,stride); return n; }

[[vk::binding(5, 0)]] RWStructuredBuffer<float4> probe_slots : register(u5, space0);

uint djk_length_probe_slots() { uint n, stride; probe_slots.GetDimensions(n,stride); return n; }

static int river_spray_thread = (int)0;

static int river_spray_det = (int)0;

static int river_spray_nondet = (int)0;

// rand(x, Seed1, Seed2, Seed3): RandomCounterDeterministic increments per call.
float river_spray_rand_det(float x, int s1, int s2, int s3) {
    river_spray_det += 1;
    return river_spray_rand3(s1, s2, s3, river_spray_det).x * x;
}

float2 river_spray_rand_det2(float2 x, int s1, int s2, int s3) {
    river_spray_det += 1;
    return river_spray_rand3(s1, s2, s3, river_spray_det).xy * x;
}

// GPU rand(x): rand4(GLinearThreadId, EmitterTickCounter, GLinearThreadId, counter).
float river_spray_rand(float x) {
    river_spray_nondet -= 1;
    let tick = asint(spray.counters.x);
    return river_spray_rand4(river_spray_thread, tick, river_spray_thread, river_spray_nondet).x * x;
}

float river_spray_modulo(float x, float y) {
    return x - y * trunc(x / y);
}

RiverSprayView river_spray_view(float4 v[4]) {
    return djk_make_RiverSprayView(v[0].xyz, v[1].xyz, v[2].xyz, v[3].xyz, v[1].w, v[2].w, v[3].w);
}

// TranslatedWorldToClip of a camera-relative point (reversed-Z infinite
// perspective: x*M00, y*M11, near, view depth). Only x, y and w are read.
float4 river_spray_clip(RiverSprayView view, float3 p) {
    return float4(dot(view.right, p) * view.m00, dot(view.up, p) * view.m11, 0.0, dot(view.forward, p));
}

float3 river_spray_to_view(RiverSprayView view, float3 p) {
    return float3(dot(view.right, p), dot(view.up, p), dot(view.forward, p));
}

float3 river_spray_from_view(RiverSprayView view, float3 p) {
    return view.right * p.x + view.up * p.y + view.forward * p.z;
}

// Grid2D_SW_EmissionCriteria; a zero-width range takes D3D's saturate(NaN)=0
// / saturate(+inf)=1 result explicitly (foam_field::criterion).
float river_spray_criterion(float value, float2 range, float multiplier) {
    if (range.y == range.x) {
        return djk_select(0.0, 1.0, value - range.x > 0.0) * multiplier;
    }
    return smoothstep(range.x, range.y, value) * multiplier;
}

struct RiverSpraySample {
    float curl;
    float curvature;
    float2 velocity;
    float depth_difference;
    float water_depth;
    float water_height;
    float height_difference;
    float3 normal;
};

RiverSpraySample djk_make_RiverSpraySample(float v_curl, float v_curvature, float2 v_velocity, float v_depth_difference, float v_water_depth, float v_water_height, float v_height_difference, float3 v_normal) { RiverSpraySample r = (RiverSpraySample)0; r.curl = v_curl; r.curvature = v_curvature; r.velocity = v_velocity; r.depth_difference = v_depth_difference; r.water_depth = v_water_depth; r.water_height = v_water_height; r.height_difference = v_height_difference; r.normal = v_normal; return r; }

float2 river_spray_velocity(float2 unit) {
    return float2(textureSampleLevel(water, grid_sampler, unit, 2, 0.0).x, textureSampleLevel(water, grid_sampler, unit, 3, 0.0).x);
}

// Sample_Water: WorldToUnit, Grid2D_SW_SampleSecondaryEmission (SampleFromGrid,
// the native X-only ValidRange), then WaterHeight + LocalToWorldTranslation.z.
RiverSpraySample river_spray_sample(float3 position, float dt) {
    var djk_out = djk_make_RiverSpraySample(0.0, 0.0, float2(0.0), 0.0, 0.0, 0.0, 0.0, float3(0.0));
    let unit = (position.xy - spray.grid.xy) * spray.grid.zw + 0.5;
    let udx = float2(1.0 / spray.sim.x, 1.0 / spray.sim.y);
    let valid = 2.0 * udx.x;
    if (river_spray_finite3(position) && unit.x > valid && unit.x < 1.0 - valid && unit.y > valid && unit.y < 1.0 - valid) {
        djk_out.water_depth = textureSampleLevel(water, grid_sampler, unit, 1, 0.0).x;
        djk_out.water_height = textureSampleLevel(water, grid_sampler, unit, 0, 0.0).x;
        if (djk_out.water_depth > 1e-5) {
            let vx_1 = river_spray_velocity(unit + float2(0.0, 1.0) * udx).x;
            let vx_m1 = river_spray_velocity(unit + float2(0.0, -1.0) * udx).x;
            let vy_1 = river_spray_velocity(unit + float2(1.0, 0.0) * udx).y;
            let vy_m1 = river_spray_velocity(unit + float2(-1.0, 0.0) * udx).y;
            djk_out.curl = abs(((vx_1 - vx_m1) - (vy_1 - vy_m1)) / (2.0 * spray.sim.z));
            djk_out.velocity = float2(0.5 * (vx_1 + vx_m1), 0.5 * (vy_1 + vy_m1));
            let n = textureSampleLevel(normal_grid, grid_sampler, unit, 0.0).xyz;
            let n_right = textureSampleLevel(normal_grid, grid_sampler, unit + float2(1.0, 0.0) * udx, 0.0).xyz;
            let n_up = textureSampleLevel(normal_grid, grid_sampler, unit + float2(0.0, 1.0) * udx, 0.0).xyz;
            djk_out.normal = n;
            djk_out.curvature = abs(((1.0 - dot(n, n_right)) + (1.0 - dot(n, n_up))) * 0.5);
            let next = unit + djk_out.velocity * dt * udx / spray.sim.z;
            djk_out.depth_difference = textureSampleLevel(water, grid_sampler, next, 1, 0.0).x - djk_out.water_depth;
            djk_out.height_difference = textureSampleLevel(water, grid_sampler, next, 0, 0.0).x - djk_out.water_height;
        }
    }
    djk_out.water_height += spray.water.x;
    return djk_out;
}

// Emission_Criterias' EmitAmount (sink-box culling not ported).
float river_spray_emit_amount(RiverSpraySample s) {
    let speed = length(s.velocity);
    let c = RIVER_SPRAY_CRITERIA;
    let strongest = max(max(max(river_spray_criterion(s.curl, c[0].xy, c[0].z), river_spray_criterion(speed, c[1].xy, c[1].z)),
    river_spray_criterion(s.curvature, c[2].xy, c[2].z)), river_spray_criterion(s.depth_difference, c[3].xy, c[3].z));
    let amount = RIVER_SPRAY_EMISSION.x * strongest * river_spray_criterion(s.water_depth, spray.water.yz, 1.0)
    * river_spray_criterion(speed, RIVER_SPRAY_SPEED_GATE, 1.0);
    return clamp(amount, 0.0, RIVER_SPRAY_EMISSION.y);
}

// Host addition (secondary.rs ledge_keep): chance that an admitted spawn
// stays. Banks, walls and dry rock do not count as a ledge.
float river_spray_ledge_keep(float3 position, float amount) {
    uint width; uint height; uint layers;
    water.GetDimensions(width, height, layers);
    let size = int2(int(width), int(height));
    let unit = (position.xy - spray.grid.xy) * spray.grid.zw + 0.5;
    let cell = int2(floor(unit * float2(size)));
    var highest = -1e9;
    var lowest = 1e9;
    float2 around[18] = {};
    for (var i = 0; i < 18; i++) {
        let at = cell + int2(i % 3 - 1, (i / 3) % 3 - 1) * djk_select(4, 2, i < 9);
        if (any(at < int2(0)) || any(at >= size)) { continue; }
        let depth = water.Load(int4(at, 1, 0)).x;
        if (!(depth > 1e-5)) { continue; }
        let bed = water.Load(int4(at, 0, 0)).x - depth;
        highest = max(highest, bed);
        lowest = min(lowest, bed);
        around[i] = float2(bed, depth);
    }
    if (highest < lowest) { return 1.0; }
    // Water over the upper half of the step; the mean follows a ledge that slopes.
    var over = float2(0.0);
    for (var i = 0; i < 18; i++) {
        if (around[i].y > 0.0 && around[i].x >= 0.5 * (highest + lowest)) { over += float2(around[i].y, 1.0); }
    }
    let ledge = river_spray_criterion(highest - lowest, RIVER_SPRAY_LEDGE_STEP, 1.0)
    * river_spray_criterion(over.x / over.y, RIVER_SPRAY_LEDGE_DEPTH, 1.0);
    return lerp(1.0, RIVER_SPRAY_LEDGE_KEEP * amount, ledge);
}

// Emission_Criterias' custom HLSL (RandomVelocityMagnitude 0).
float3 river_spray_spawn_velocity(RiverSpraySample s) {
    var v = float3(s.velocity, 0.0);
    v = v - dot(v, s.normal) * s.normal;
    v *= RIVER_SPRAY_SPAWN_VELOCITY.y;
    v += RIVER_SPRAY_SPAWN_VELOCITY.x * s.normal;
    return v * RIVER_SPRAY_SPAWN_VELOCITY.z;
}

// SimulateMapSpawn: InitializeParticle (Lifetime 0.5, Random Uniform sprite
// size, Random rotation, owner position) and SetVariables MaterialRandom.
RiverSprayParticle river_spray_spawn(uint index) {
    let initialize_random = river_spray_rand(1.0);
    let size = RIVER_SPRAY_SIZE_RANGE.x + river_spray_rand(RIVER_SPRAY_SIZE_RANGE.y - RIVER_SPRAY_SIZE_RANGE.x);
    let rotation = RIVER_SPRAY_ROTATION_RANGE.x + river_spray_rand(RIVER_SPRAY_ROTATION_RANGE.y - RIVER_SPRAY_ROTATION_RANGE.x);
    let material_random = river_spray_rand(1.0);
    let owner = float3(spray.grid.xy, spray.water.x);
    return djk_make_RiverSprayParticle(
    float4(owner, 0.0),
    float4(0.0, 0.0, 0.0, RIVER_SPRAY_LIFETIME),
    float4(size, size, size, size),
    float4(rotation, 0.0, material_random, 0.0),
    int4(0, 0, 0, int(index))
    );
}

[shader("compute")]
[numthreads(64, 1, 1)]
void update(uint3 id : SV_DispatchThreadID) {
    let index = id.x;
    if (index >= spray.counters.w) {
        return;
    }
    river_spray_thread = int(index);
    river_spray_det = 0;
    river_spray_nondet = -1;
    let dt = spray.frame.x;
    RiverSprayParticle p = (RiverSprayParticle)0;
    if (spray.counters.z != 0u) {
        p = river_spray_spawn(index);
    } else {
        p = particles[index];
    }
    let unique = p.state.w;
    let seed = asint(spray.counters.y);
    let tick = asint(spray.counters.x);
    let previous_age = p.position_age.w;


    var age = p.position_age.w;
    var lifetime = p.velocity_lifetime.w;
    let first_frame = age <= dt;
    let lifetime_safe = max(lifetime, 1e-5);
    age = river_spray_modulo(age + dt, lifetime_safe);
    var normalized_age = age / lifetime_safe;


    let start = river_spray_rand_det(1.0, unique, RIVER_SPRAY_SEED_FLOAT, seed);
    if (first_frame) {
        let a = river_spray_modulo(age + lifetime * start, lifetime);
        age = a;
        normalized_age = a / lifetime;
    }


    let near_far = river_spray_rand_det2(RIVER_SPRAY_NEAR_FAR, unique, RIVER_SPRAY_SEED_VECTOR2, seed);


    var position = p.position_age.xyz;
    var velocity = p.velocity_lifetime.xyz;
    var sprite_size = p.size.xy;
    let initial_size = p.size.zw;
    var flags = p.state.z;
    var tag = p.state.x;
    var tag_cache = p.state.y;
    let backward = -velocity;
    let backward_squared = dot(backward, backward);
    let below_threshold = backward_squared < 1e-5 * 1e-5;
    var trace_direction = float3(0.0, 0.0, 1.0);
    if (!below_threshold) {
        trace_direction = backward * rsqrt(backward_squared);
    }
    let do_trace = !below_threshold;
    let emitter_first_frame = spray.frame.y - dt <= dt;
    let stored_do_recycle = (flags & RIVER_SPRAY_DO_RECYCLE) != 0;
    flags = flags & ~RIVER_SPRAY_DO_RECYCLE;
    let recycle_from_previous = stored_do_recycle || previous_age == 0.0 || previous_age > age;

    let view = river_spray_view(spray.view);


    var previous = river_spray_view(spray.previous);
    if (first_frame) {
        previous = view;
    }
    let travel_camera_forward = dot(view.position - previous.position, view.forward);
    let radius = max(abs(sprite_size.x), abs(sprite_size.y)) * 0.5;
    let near = max(near_far.x, 0.0);
    let far = near_far.y;
    let reference = RIVER_SPRAY_REFERENCE_FOV;
    let width_coverage = view.m00 * reference;
    let height_coverage = view.m00 * reference;
    let width_coverage_previous = previous.m00 * reference;
    let height_coverage_previous = previous.m00 * reference;

    let current_clip = river_spray_clip(view, position - view.position);
    let pad = radius * reference * 2.0;
    let outside_current = abs(current_clip.x) > (current_clip.w + pad) * width_coverage
    || abs(current_clip.y) > (current_clip.w + pad * view.aspect) * height_coverage
    || current_clip.w > far + 2.0 * radius
    || current_clip.w < near - 2.0 * radius;
    let previous_clip = river_spray_clip(previous, position - previous.position);
    let outside_previous = abs(previous_clip.x) > (previous_clip.w + pad) * width_coverage_previous
    || abs(previous_clip.y) > (previous_clip.w + pad * view.aspect) * height_coverage_previous
    || previous_clip.w > far + 2.0 * radius
    || previous_clip.w < near - 2.0 * radius;

    let travel_step = (abs(travel_camera_forward) - near) / (far - near);
    var travel = frac(p.misc.w + sign(travel_camera_forward) * travel_step * river_spray_rand(3234.0));
    if (!(abs(travel) <= 1.0)) {
        travel = 0.0;
    }



    let offset = view.position - previous.position;
    let width = 2.0 * (far / view.m00) * width_coverage;
    let height = 2.0 * (far / view.m11) * height_coverage;
    let comp_x = radius * reference;
    let comp_y = comp_x * view.aspect;
    let base = width * height;
    let volume = base * far * (1.0 / 3.0);
    let small_volume = (near * near * near * base) / (3.0 * far * far);
    let cube_root_three = 1.44224957031;
    let far_two_thirds = pow(far, 2.0 / 3.0);
    let inv_base_cube_root = 1.0 / pow(base, 1.0 / 3.0);
    var relative = float3(0.0);
    var random_outside_previous = false;
    for (var i = 0; i < RIVER_SPRAY_REJECTION_SAMPLES; i++) {
        let random2 = river_spray_rand_det(1.0, unique, RIVER_SPRAY_SEED_RECYCLER, 11000 + i);
        let random = frac(random2 - travel);
        let z = pow((volume - small_volume) * random + small_volume, 1.0 / 3.0);
        let spawn_depth = cube_root_three * far_two_thirds * z * inv_base_cube_root;
        var rand_x = river_spray_rand_det(2.0, unique, tick, 0 + i) - 1.0;
        var rand_y = river_spray_rand_det(2.0, unique, tick, 1 + i) - 1.0;
        rand_x *= width_coverage;
        rand_y *= height_coverage;
        rand_x *= comp_x + spawn_depth;
        rand_y *= comp_y + spawn_depth;

        relative = river_spray_from_view(view, float3(rand_x / view.m00, rand_y / view.m11, spawn_depth));
        let projected = river_spray_clip(previous, relative + offset);
        if (abs(projected.x / (projected.w + comp_x)) > width_coverage_previous
        || abs(projected.y / (projected.w + comp_y)) > height_coverage_previous
        || projected.w < near || projected.w > far) {
            random_outside_previous = true;
            break;
        }
    }
    let corner_near = float3(near * width_coverage / view.m00, -near * height_coverage / view.m11, near);
    let corner_far = float3(far * width_coverage / view.m00, far * height_coverage / view.m11, far);
    var view_position = river_spray_to_view(view, relative);
    let trace = river_spray_to_view(view, trace_direction);
    let near_to_far = normalize(corner_far - corner_near);
    let left_down = float3(-corner_near.x, -corner_near.y, corner_near.z);
    float3 plane_normal[5] = {};
    float3 plane_position[5] = {};
    if (trace.z < 0.0) {
        plane_normal[0] = float3(0.0, 0.0, -1.0);
        plane_position[0] = corner_near;
    } else {
        plane_normal[0] = float3(0.0, 0.0, 1.0);
        plane_position[0] = corner_far;
    }
    plane_normal[1] = cross(float3(0.0, 1.0, 0.0), near_to_far);
    plane_position[1] = corner_far;
    plane_normal[2] = plane_normal[1] * float3(-1.0, 1.0, 1.0);
    plane_position[2] = left_down;
    plane_normal[3] = -cross(float3(1.0, 0.0, 0.0), near_to_far);
    plane_position[3] = corner_far;
    plane_normal[4] = plane_normal[3] * float3(1.0, -1.0, 1.0);
    plane_position[4] = left_down;
    var t = 99999999.0;
    var border_normal = float3(0.0, 0.0, 1.0);
    for (var i = 0; i < 5; i++) {
        let n_dot_dp = dot(plane_normal[i], plane_position[i] - view_position);
        if (n_dot_dp <= 0.0) {
            t = 0.0;
        } else {
            let t_current = n_dot_dp / dot(plane_normal[i], trace);
            if (t_current < t && t_current >= 0.000001) {
                t = t_current;
                border_normal = plane_normal[i];
            }
        }
    }
    view_position += trace * t;
    view_position += border_normal * radius;
    let border = river_spray_from_view(view, view_position);

    var do_rejection = false;
    var hide = false;
    var do_recycle = false;
    var border_spawn = false;
    var rejection_valid = false;
    if (outside_current || (flags & RIVER_SPRAY_DO_REJECTION) != 0 || recycle_from_previous) {
        hide = true;
        if (recycle_from_previous) {
            do_recycle = true;
            hide = false;
            border_spawn = true;
        }
        if (random_outside_previous) {
            do_recycle = true;
            hide = false;
            rejection_valid = true;
        }
        if (outside_current && outside_previous) {
            do_recycle = true;
            hide = false;
            border_spawn = true;
        }
        if (!do_recycle) {
            do_rejection = true;
            hide = true;
        }
    }
    if (border_spawn && !rejection_valid && do_trace && !emitter_first_frame) {
        relative = border;
    }
    let spawn_position = view.position + relative;
    flags = (flags & ~RIVER_SPRAY_DO_REJECTION) | djk_select(0, RIVER_SPRAY_DO_REJECTION, do_rejection);


    if (tag == RIVER_SPRAY_HIDDEN) {
        tag = tag_cache;
    }
    var visible = true;
    hide = visible && hide;
    if (hide) {
        visible = false;
        tag_cache = tag;
        tag = RIVER_SPRAY_HIDDEN;
    }
    if (do_recycle) {
        velocity = float3(0.0);
    }
    if (do_recycle || hide) {
        position = spawn_position;
    }
    if (do_recycle && !first_frame) {
        lifetime = RIVER_SPRAY_LIFETIME;
        age = dt * 3.0;
        normalized_age = 0.0;
    }
    if (do_recycle) {
        sprite_size = initial_size;
    }
    let recycle_valid = do_recycle || first_frame;


    var force = RIVER_SPRAY_GRAVITY;

    let rotation_rate = RIVER_SPRAY_ROTATION_RATE.x
    + river_spray_rand_det(RIVER_SPRAY_ROTATION_RATE.y - RIVER_SPRAY_ROTATION_RATE.x, unique, RIVER_SPRAY_SEED_FLOAT, seed);
    let rotation = p.misc.x + dt * rotation_rate;


    let s = river_spray_sample(position, dt);
    let amount = river_spray_emit_amount(s);
    let respawned = recycle_valid || first_frame;
    var recycle = s.water_depth < RIVER_SPRAY_EMISSION.w || (respawned && amount < RIVER_SPRAY_EMISSION.z);
    if (respawned && !recycle) {
        recycle = river_spray_rand(1.0) >= river_spray_ledge_keep(position, amount);
    }
    if (respawned) {
        position = float3(position.xy, s.water_height);
        velocity = river_spray_spawn_velocity(s);
    }
    if (visible && recycle) {
        tag_cache = tag;
        tag = RIVER_SPRAY_HIDDEN;
    }
    flags = (flags & ~RIVER_SPRAY_DO_RECYCLE) | djk_select(0, RIVER_SPRAY_DO_RECYCLE, recycle);



    if (position.z < s.water_height) {
        let surface = float3(s.velocity, 0.0);
        velocity = surface - dot(surface, s.normal) * s.normal;
        force = RIVER_SPRAY_BUOYANCY;
    }

    velocity += force * dt;
    position += velocity * dt;

    sprite_size = initial_size * river_spray_size_scale(normalized_age);

    if (!river_spray_finite3(position) || !river_spray_finite3(velocity)) {


        position = view.position;
        velocity = float3(0.0);
        flags = flags | RIVER_SPRAY_DO_RECYCLE;
        if (tag != RIVER_SPRAY_HIDDEN) {
            tag_cache = tag;
            tag = RIVER_SPRAY_HIDDEN;
        }
    }
    particles[index] = djk_make_RiverSprayParticle(
    float4(position, age),
    float4(velocity, lifetime),
    float4(sprite_size, initial_size),
    float4(rotation, normalized_age, p.misc.z, travel),
    int4(tag, tag_cache, flags, unique)
    );
}

// Diagnostic probe for parity tests: slot 3i holds (world xyz, dt) and
// receives (depth, height, curvature, EmitAmount); 3i+1 (spawn velocity,
// curl); 3i+2 (velocity xy, depth difference, recycle-on-spawn).
[shader("compute")]
[numthreads(64, 1, 1)]
void probe(uint3 id : SV_DispatchThreadID) {
    let count = djk_length_probe_slots() / 3u;
    if (id.x >= count) {
        return;
    }
    let input = probe_slots[id.x * 3u];
    let s = river_spray_sample(input.xyz, input.w);
    let amount = river_spray_emit_amount(s);
    let recycle = s.water_depth < RIVER_SPRAY_EMISSION.w || amount < RIVER_SPRAY_EMISSION.z;
    probe_slots[id.x * 3u] = float4(s.water_depth, s.water_height, s.curvature, amount);
    probe_slots[id.x * 3u + 1u] = float4(river_spray_spawn_velocity(s), s.curl);
    probe_slots[id.x * 3u + 2u] = float4(s.velocity, s.depth_difference, djk_select(0.0, 1.0, recycle));
}
