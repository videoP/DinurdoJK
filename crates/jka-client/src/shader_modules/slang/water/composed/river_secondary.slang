// WP04 source candidate, offline assembled before translation.
// 
#include "../translated/wp04_compat.slang"
static const float RIVER_SPRAY_ALPHA_LUT[108] = {0.0,0.024570561945438385,0.09175187349319458,0.19174835085868835,0.3147644102573395,0.4510045349597931,0.59067302942276,0.7239746451377869,0.8411132097244263,0.9322937726974487,0.9877204298973083,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,0.994965136051178,0.9750226140022278,0.9454430937767029,0.9073152542114258,0.8617271780967712,0.8097676634788513,0.7525249719619751,0.691087007522583,0.6265429258346558,0.5599803924560547,0.4924885630607605,0.4251554608345032,0.35906916856765747,0.2953186631202698,0.23499184846878052,0.1791776418685913,0.12896400690078735,0.08543926477432251,0.04969233274459839,0.02281099557876587,0.005884230136871338,5.960464477539063e-08};
static const uint RIVER_SPRAY_ALPHA_COUNT = 108u;
static const float RIVER_SPRAY_SIZE_LUT[98] = {0.0,0.04432586953043938,0.09070748835802078,0.13848356902599335,0.18699286878108978,0.23557406663894653,0.2835659086704254,0.33030709624290466,0.3751363754272461,0.4173924922943115,0.4564140737056732,0.4916512370109558,0.5247067809104919,0.5563344359397888,0.5865646600723267,0.6154276728630066,0.6429539918899536,0.6691738367080688,0.6941177248954773,0.7178159356117249,0.740298867225647,0.7615969181060791,0.7817404866218567,0.8007599115371704,0.8186854124069214,0.8355475664138794,0.8513767719268799,0.8662033081054688,0.8800574541091919,0.8929696679115295,0.9049705266952515,0.9160900115966797,0.9263587594032288,0.9358070492744446,0.9444653391838074,0.9523639678955078,0.9595332145690918,0.9660035371780396,0.9718053340911865,0.9769689440727234,0.9815247058868408,0.9855029582977295,0.9889342784881592,0.9918488264083862,0.9942770004272461,0.9962493181228638,0.9977959394454956,0.9989473819732666,0.9997339248657227,1.0001236200332642,0.9997587203979492,0.9985748529434204,0.996568500995636,0.9937363862991333,0.9900749921798706,0.9855810403823853,0.9802510738372803,0.9740816950798035,0.9670695066452026,0.9592111110687256,0.9505031108856201,0.9409421682357788,0.9305248260498047,0.9192476868629456,0.9071073532104492,0.8941004276275635,0.8802235722541809,0.8654733300209045,0.849846363067627,0.8333390951156616,0.8159483671188354,0.7976707220077515,0.7785026431083679,0.7584407925605774,0.7374818921089172,0.7156223654747009,0.6928589344024658,0.6691881418228149,0.6446065902709961,0.6191109418869019,0.5926977396011353,0.5653636455535889,0.5371052026748657,0.5079190731048584,0.47780174016952515,0.4467499256134033,0.4147602319717407,0.3818292021751404,0.34795355796813965,0.3131297826766968,0.27735447883605957,0.2406243085861206,0.20293575525283813,0.1642855405807495,0.12467032670974731,0.08408653736114502,0.04253119230270386,3.5762786865234375e-07};
static const uint RIVER_SPRAY_SIZE_COUNT = 98u;
static const float RIVER_SPRAY_LIFETIME = 0.5;
static const float RIVER_SPRAY_REFERENCE_FOV = 1.4281480067421144;
static const float2 RIVER_SPRAY_SIZE_RANGE = float2(30.0,75.0);
static const float2 RIVER_SPRAY_ROTATION_RANGE = float2(0.0,360.0);
static const float2 RIVER_SPRAY_ROTATION_RATE = float2(-180.0,180.0);
static const float2 RIVER_SPRAY_NEAR_FAR = float2(500.0,10000.0);
static const float3 RIVER_SPRAY_GRAVITY = float3(0.0,0.0,-980.0);
static const float3 RIVER_SPRAY_BUOYANCY = float3(0.0,0.0,100.0);
static const float2 RIVER_SPRAY_SPEED_GATE = float2(50.0,200.0);
static const float3 RIVER_SPRAY_BASE_COLOR = float3(0.608430027961731,0.6782609820365906,0.6444460153579712);
static const int RIVER_SPRAY_HIDDEN = -999;
static const int RIVER_SPRAY_REJECTION_SAMPLES = 1;
static const int RIVER_SPRAY_SEED_FLOAT = 83030449;
static const int RIVER_SPRAY_SEED_VECTOR2 = 83030450;
static const int RIVER_SPRAY_SEED_RECYCLER = 83030451;
static const float4 RIVER_SPRAY_CRITERIA[4] = {float4(1.0,3.0,0.0,0.0),float4(0.0,0.0,0.0,0.0),float4(0.001,0.05,5.0,0.0),float4(0.0,0.0,0.0,0.0)};
static const float4 RIVER_SPRAY_EMISSION = float4(1.0,1.0,0.1,0.0);
static const float3 RIVER_SPRAY_SPAWN_VELOCITY = float3(100.0,1.0,1.0);
static const float4 RIVER_SPRAY_MATERIAL = float4(0.25,0.5,1.0,0.7);
static const float4 RIVER_SPRAY_MASK = float4(0.3,0.5,1.25,-5.0);




struct RiverSprayParticle {
    float4 position_age;
    float4 velocity_lifetime;
    float4 size;
    float4 misc;
    int4 state;
};
static const int RIVER_SPRAY_DO_RECYCLE = 1;
static const int RIVER_SPRAY_DO_REJECTION = 2;



float3 river_spray_rand3(int s1, int s2, int s3, int s4) {
    let packed = s4 | asint(asuint(s3) << 16u);
    var v = asuint(int3(s1, s2, packed)) * 1664525u + 1013904223u;
    v.x += v.y * v.z; v.y += v.z * v.x; v.z += v.x * v.y;
    v.x += v.y * v.z; v.y += v.z * v.x; v.z += v.x * v.y;
    return float3((v >> uint3(8u)) & uint3(0x00ffffffu)) / 16777216.0;
}
float4 river_spray_rand4(int s1, int s2, int s3, int s4) {
    var v = asuint(int4(s4, s1, s2, s3)) * 1664525u + 1013904223u;
    v.x += v.y * v.w; v.y += v.z * v.x; v.z += v.x * v.y; v.w += v.y * v.z;
    v.x += v.y * v.w; v.y += v.z * v.x; v.z += v.x * v.y; v.w += v.y * v.z;
    return float4((v >> uint4(8u)) & uint4(0x00ffffffu)) / 16777216.0;
}



float river_spray_alpha(float normalized_age) {
    var lut = RIVER_SPRAY_ALPHA_LUT;
    let last = RIVER_SPRAY_ALPHA_COUNT - 1u;
    let t = saturate(normalized_age) * float(last);
    let a = min(uint(floor(t)), last);
    let b = min(a + 1u, last);
    return lerp(lut[a], lut[b], frac(t));
}
float river_spray_size_scale(float normalized_age) {
    var lut = RIVER_SPRAY_SIZE_LUT;
    let last = RIVER_SPRAY_SIZE_COUNT - 1u;
    let t = saturate(normalized_age) * float(last);
    let a = min(uint(floor(t)), last);
    let b = min(a + 1u, last);
    return lerp(lut[a], lut[b], frac(t));
}


bool river_spray_finite3(float3 v) {
    return all((asuint(v) & uint3(0x7f800000u)) != uint3(0x7f800000u));
}





struct RiverSprayView {
    float3 position;
    float3 right;
    float3 up;
    float3 forward;
    float m00;
    float m11;
    float aspect;
};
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
[[vk::binding(5, 0)]] RWStructuredBuffer<float4> probe_slots : register(u5, space0);

static int river_spray_thread = (int)0;
static int river_spray_det = (int)0;
static int river_spray_nondet = (int)0;


float river_spray_rand_det(float x, int s1, int s2, int s3) {
    river_spray_det += 1;
    return river_spray_rand3(s1, s2, s3, river_spray_det).x * x;
}
float2 river_spray_rand_det2(float2 x, int s1, int s2, int s3) {
    river_spray_det += 1;
    return river_spray_rand3(s1, s2, s3, river_spray_det).xy * x;
}

float river_spray_rand(float x) {
    river_spray_nondet -= 1;
    let tick = asint(spray.counters.x);
    return river_spray_rand4(river_spray_thread, tick, river_spray_thread, river_spray_nondet).x * x;
}

float river_spray_modulo(float x, float y) {
    return x - y * trunc(x / y); 
}

RiverSprayView river_spray_view(float4 v[4]) {
    return RiverSprayView(v[0].xyz, v[1].xyz, v[2].xyz, v[3].xyz, v[1].w, v[2].w, v[3].w);
}


float4 river_spray_clip(RiverSprayView view, float3 p) {
    return float4(dot(view.right, p) * view.m00, dot(view.up, p) * view.m11, 0.0, dot(view.forward, p));
}
float3 river_spray_to_view(RiverSprayView view, float3 p) {
    return float3(dot(view.right, p), dot(view.up, p), dot(view.forward, p));
}
float3 river_spray_from_view(RiverSprayView view, float3 p) {
    return view.right * p.x + view.up * p.y + view.forward * p.z;
}



float river_spray_criterion(float value, float2 range, float multiplier) {
    if (range.y == range.x) {
        return select(value - range.x > 0.0, 1.0, 0.0) * multiplier;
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

float2 river_spray_velocity(float2 unit) {
    return float2(wp_sample_level(water, grid_sampler, unit, 2, 0.0).x, wp_sample_level(water, grid_sampler, unit, 3, 0.0).x);
}



RiverSpraySample river_spray_sample(float3 position, float dt) {
    var wp_out = RiverSpraySample(0.0, 0.0, float2(0.0), 0.0, 0.0, 0.0, 0.0, float3(0.0));
    let unit = (position.xy - spray.grid.xy) * spray.grid.zw + 0.5;
    let udx = float2(1.0 / spray.sim.x, 1.0 / spray.sim.y);
    let valid = 2.0 * udx.x;
    if (river_spray_finite3(position) && unit.x > valid && unit.x < 1.0 - valid && unit.y > valid && unit.y < 1.0 - valid) {
        wp_out.water_depth = wp_sample_level(water, grid_sampler, unit, 1, 0.0).x;
        wp_out.water_height = wp_sample_level(water, grid_sampler, unit, 0, 0.0).x;
        if (wp_out.water_depth > 1e-5) {
            let vx_1 = river_spray_velocity(unit + float2(0.0, 1.0) * udx).x;
            let vx_m1 = river_spray_velocity(unit + float2(0.0, -1.0) * udx).x;
            let vy_1 = river_spray_velocity(unit + float2(1.0, 0.0) * udx).y;
            let vy_m1 = river_spray_velocity(unit + float2(-1.0, 0.0) * udx).y;
            wp_out.curl = abs(((vx_1 - vx_m1) - (vy_1 - vy_m1)) / (2.0 * spray.sim.z));
            wp_out.velocity = float2(0.5 * (vx_1 + vx_m1), 0.5 * (vy_1 + vy_m1));
            let n = wp_sample_level(normal_grid, grid_sampler, unit, 0.0).xyz;
            let n_right = wp_sample_level(normal_grid, grid_sampler, unit + float2(1.0, 0.0) * udx, 0.0).xyz;
            let n_up = wp_sample_level(normal_grid, grid_sampler, unit + float2(0.0, 1.0) * udx, 0.0).xyz;
            wp_out.normal = n;
            wp_out.curvature = abs(((1.0 - dot(n, n_right)) + (1.0 - dot(n, n_up))) * 0.5);
            let next = unit + wp_out.velocity * dt * udx / spray.sim.z;
            wp_out.depth_difference = wp_sample_level(water, grid_sampler, next, 1, 0.0).x - wp_out.water_depth;
            wp_out.height_difference = wp_sample_level(water, grid_sampler, next, 0, 0.0).x - wp_out.water_height;
        }
    }
    wp_out.water_height += spray.water.x;
    return wp_out;
}


float river_spray_emit_amount(RiverSpraySample s) {
    let speed = length(s.velocity);
    let c = RIVER_SPRAY_CRITERIA;
    let strongest = max(max(max(river_spray_criterion(s.curl, c[0].xy, c[0].z), river_spray_criterion(speed, c[1].xy, c[1].z)),
        river_spray_criterion(s.curvature, c[2].xy, c[2].z)), river_spray_criterion(s.depth_difference, c[3].xy, c[3].z));
    let amount = RIVER_SPRAY_EMISSION.x * strongest * river_spray_criterion(s.water_depth, spray.water.yz, 1.0)
        * river_spray_criterion(speed, RIVER_SPRAY_SPEED_GATE, 1.0);
    return clamp(amount, 0.0, RIVER_SPRAY_EMISSION.y);
}


float3 river_spray_spawn_velocity(RiverSpraySample s) {
    var v = float3(s.velocity, 0.0);
    v = v - dot(v, s.normal) * s.normal;
    v *= RIVER_SPRAY_SPAWN_VELOCITY.y;
    v += RIVER_SPRAY_SPAWN_VELOCITY.x * s.normal;
    return v * RIVER_SPRAY_SPAWN_VELOCITY.z;
}



RiverSprayParticle river_spray_spawn(uint index) {
    let initialize_random = river_spray_rand(1.0);
    let size = RIVER_SPRAY_SIZE_RANGE.x + river_spray_rand(RIVER_SPRAY_SIZE_RANGE.y - RIVER_SPRAY_SIZE_RANGE.x);
    let rotation = RIVER_SPRAY_ROTATION_RANGE.x + river_spray_rand(RIVER_SPRAY_ROTATION_RANGE.y - RIVER_SPRAY_ROTATION_RANGE.x);
    let material_random = river_spray_rand(1.0);
    _ = initialize_random;
    let owner = float3(spray.grid.xy, spray.water.x);
    return RiverSprayParticle(
        float4(owner, 0.0),
        float4(0.0, 0.0, 0.0, RIVER_SPRAY_LIFETIME),
        float4(size, size, size, size),
        float4(rotation, 0.0, material_random, 0.0),
        int4(0, 0, 0, int(index)),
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
    var p: RiverSprayParticle = (RiverSprayParticle)0;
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
    var plane_normal: float3[5] = (float3[5])0;
    var plane_position: float3[5] = (float3[5])0;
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
    flags = (flags & ~RIVER_SPRAY_DO_REJECTION) | select(do_rejection, RIVER_SPRAY_DO_REJECTION, 0);

    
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
    let recycle = s.water_depth < RIVER_SPRAY_EMISSION.w || (respawned && amount < RIVER_SPRAY_EMISSION.z);
    if (respawned) {
        position = float3(position.xy, s.water_height);
        velocity = river_spray_spawn_velocity(s);
    }
    if (visible && recycle) {
        tag_cache = tag;
        tag = RIVER_SPRAY_HIDDEN;
    }
    flags = (flags & ~RIVER_SPRAY_DO_RECYCLE) | select(recycle, RIVER_SPRAY_DO_RECYCLE, 0);

    
    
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
    particles[index] = RiverSprayParticle(
        float4(position, age),
        float4(velocity, lifetime),
        float4(sprite_size, initial_size),
        float4(rotation, normalized_age, p.misc.z, travel),
        int4(tag, tag_cache, flags, unique),
    );
}




[shader("compute")]
[numthreads(64, 1, 1)]
void probe(uint3 id : SV_DispatchThreadID) {
    let count = wp_length(probe_slots) / 3u;
    if (id.x >= count) {
        return;
    }
    let wp_input = probe_slots[id.x * 3u];
    let s = river_spray_sample(wp_input.xyz, wp_input.w);
    let amount = river_spray_emit_amount(s);
    let recycle = s.water_depth < RIVER_SPRAY_EMISSION.w || amount < RIVER_SPRAY_EMISSION.z;
    probe_slots[id.x * 3u] = float4(s.water_depth, s.water_height, s.curvature, amount);
    probe_slots[id.x * 3u + 1u] = float4(river_spray_spawn_velocity(s), s.curl);
    probe_slots[id.x * 3u + 2u] = float4(s.velocity, s.depth_difference, select(recycle, 1.0, 0.0));
}

func wp_array_50997ab861(a0: float, a1: float, a2: float, a3: float, a4: float, a5: float, a6: float, a7: float, a8: float, a9: float, a10: float, a11: float, a12: float, a13: float, a14: float, a15: float, a16: float, a17: float, a18: float, a19: float, a20: float, a21: float, a22: float, a23: float, a24: float, a25: float, a26: float, a27: float, a28: float, a29: float, a30: float, a31: float, a32: float, a33: float, a34: float, a35: float, a36: float, a37: float, a38: float, a39: float, a40: float, a41: float, a42: float, a43: float, a44: float, a45: float, a46: float, a47: float, a48: float, a49: float, a50: float, a51: float, a52: float, a53: float, a54: float, a55: float, a56: float, a57: float, a58: float, a59: float, a60: float, a61: float, a62: float, a63: float, a64: float, a65: float, a66: float, a67: float, a68: float, a69: float, a70: float, a71: float, a72: float, a73: float, a74: float, a75: float, a76: float, a77: float, a78: float, a79: float, a80: float, a81: float, a82: float, a83: float, a84: float, a85: float, a86: float, a87: float, a88: float, a89: float, a90: float, a91: float, a92: float, a93: float, a94: float, a95: float, a96: float, a97: float, a98: float, a99: float, a100: float, a101: float, a102: float, a103: float, a104: float, a105: float, a106: float, a107: float) -> float[108] { var a: float[108] = {a0, a1, a2, a3, a4, a5, a6, a7, a8, a9, a10, a11, a12, a13, a14, a15, a16, a17, a18, a19, a20, a21, a22, a23, a24, a25, a26, a27, a28, a29, a30, a31, a32, a33, a34, a35, a36, a37, a38, a39, a40, a41, a42, a43, a44, a45, a46, a47, a48, a49, a50, a51, a52, a53, a54, a55, a56, a57, a58, a59, a60, a61, a62, a63, a64, a65, a66, a67, a68, a69, a70, a71, a72, a73, a74, a75, a76, a77, a78, a79, a80, a81, a82, a83, a84, a85, a86, a87, a88, a89, a90, a91, a92, a93, a94, a95, a96, a97, a98, a99, a100, a101, a102, a103, a104, a105, a106, a107}; return a; }
func wp_array_d7e4a0e0cc(a0: float, a1: float, a2: float, a3: float, a4: float, a5: float, a6: float, a7: float, a8: float, a9: float, a10: float, a11: float, a12: float, a13: float, a14: float, a15: float, a16: float, a17: float, a18: float, a19: float, a20: float, a21: float, a22: float, a23: float, a24: float, a25: float, a26: float, a27: float, a28: float, a29: float, a30: float, a31: float, a32: float, a33: float, a34: float, a35: float, a36: float, a37: float, a38: float, a39: float, a40: float, a41: float, a42: float, a43: float, a44: float, a45: float, a46: float, a47: float, a48: float, a49: float, a50: float, a51: float, a52: float, a53: float, a54: float, a55: float, a56: float, a57: float, a58: float, a59: float, a60: float, a61: float, a62: float, a63: float, a64: float, a65: float, a66: float, a67: float, a68: float, a69: float, a70: float, a71: float, a72: float, a73: float, a74: float, a75: float, a76: float, a77: float, a78: float, a79: float, a80: float, a81: float, a82: float, a83: float, a84: float, a85: float, a86: float, a87: float, a88: float, a89: float, a90: float, a91: float, a92: float, a93: float, a94: float, a95: float, a96: float, a97: float) -> float[98] { var a: float[98] = {a0, a1, a2, a3, a4, a5, a6, a7, a8, a9, a10, a11, a12, a13, a14, a15, a16, a17, a18, a19, a20, a21, a22, a23, a24, a25, a26, a27, a28, a29, a30, a31, a32, a33, a34, a35, a36, a37, a38, a39, a40, a41, a42, a43, a44, a45, a46, a47, a48, a49, a50, a51, a52, a53, a54, a55, a56, a57, a58, a59, a60, a61, a62, a63, a64, a65, a66, a67, a68, a69, a70, a71, a72, a73, a74, a75, a76, a77, a78, a79, a80, a81, a82, a83, a84, a85, a86, a87, a88, a89, a90, a91, a92, a93, a94, a95, a96, a97}; return a; }
func wp_array_d3c7648f2f(a0: float4, a1: float4, a2: float4, a3: float4) -> float4[4] { var a: float4[4] = {a0, a1, a2, a3}; return a; }
