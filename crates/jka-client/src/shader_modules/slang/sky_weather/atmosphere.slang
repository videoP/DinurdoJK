// WP05 source port; offline compiler/reflection and runtime parity pending.
// Reference: crates/jka-client/src/atmosphere.wgsl
struct CameraUniform {
    column_major float4x4 view_proj;
    float4 camera_pos_time;
    float4 clip_plane;
    uint4 render_flags;
    float4 camera_forward;

};

struct AtmosphereUniform {
    uint4 counts;       // sand count, spacedust count
    float4 wind_time;    // wind X/Z, effect-local time, absolute time
    float4 strength;     // sand strength, spacedust strength

};

[[vk::binding(0, 0)]] ConstantBuffer<CameraUniform> camera;
[[vk::binding(0, 1)]] ConstantBuffer<AtmosphereUniform> atmosphere;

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


float3 nearest_periodic(float3 base, float3 period) {
    let cell = floor((camera.camera_pos_time.xyz - base) / period + float3(0.5));
    return base + cell * period;
}

float triangle_wave(float cycles) {
    // Cheap periodic -1..1 motion for thousands of particles. The visual job is
    // irregular drift, not a physically meaningful sine, so avoid transcendental
    // work in a vertex shader that executes four times per particle.
    return 1.0 - 4.0 * abs(frac(cycles) - 0.5);
}

float3 safe_right() {
    var right = cross(camera.camera_forward.xyz, float3(0.0, 1.0, 0.0));
    if (dot(right, right) < 1e-5) {
        right = float3(1.0, 0.0, 0.0);
    }
    return normalize(right);
}

struct VertexOut {
    float4 position : SV_Position;
    [[vk::location(0)]] float2 local : TEXCOORD0;
    [[vk::location(1)]] float4 data : TEXCOORD1; // kind, opacity, grain seed, distance
    [[vk::location(2)]] float3 color : TEXCOORD2;

};

[shader("vertex")]
VertexOut vs_main(uint vertex_index : SV_VulkanVertexID, uint instance_index : SV_VulkanInstanceID) {
    VertexOut result_out;
    let sand = instance_index < atmosphere.counts.x;
    let local_index = instance_index - select(sand, 0u, atmosphere.counts.x);
    let seed = hash_u32(local_index * 747796405u + select(sand, 1181783497u, 2891336453u));
    let r0 = hash01(seed ^ 0x68bc21ebu);
    let r1 = hash01(seed ^ 0x02e5be93u);
    let r2 = hash01(seed ^ 0x967a889bu);
    let r3 = hash01(seed ^ 0x368cc8b7u);
    let time = atmosphere.wind_time.z;
    let wind = atmosphere.wind_time.xy;
    let wind_speed = length(wind);

    var world = float3(0.0);
    var axis_x = float3(1.0, 0.0, 0.0);
    var axis_y = float3(0.0, 1.0, 0.0);
    var half_size = float2(1.0);
    var opacity = 0.1;
    var color = float3(1.0);
    var kind = 0.0;

    if (sand) {
        kind = 1.0;
        // Sand is an atmospheric stream, so even a map with no explicit legacy
        // wind gets a restrained default drift rather than a frozen smoke wall.
        var flow = wind;
        if (wind_speed < 18.0) {
            flow = float2(155.0, 42.0);
        }
        let speed = max(length(flow), 1.0);
        let flow_dir = flow / speed;
        let cross_dir = float2(-flow_dir.y, flow_dir.x);
        let period = float3(2300.0, 820.0, 2300.0);
        let phase = float3(r0 * period.x, r1 * period.y, r2 * period.z);
        let stream = flow * (0.58 + r3 * 0.54) * time;
        let broad = triangle_wave(time * (0.10 + r2 * 0.11) + r0) * (28.0 + 46.0 * r1);
        let lift = triangle_wave(time * (0.067 + r3 * 0.080) + r1) * (12.0 + 22.0 * r2);
        let base = phase + float3(stream.x + cross_dir.x * broad, lift, stream.y + cross_dir.y * broad);
        world = nearest_periodic(base, period);

        let motion = normalize(float3(flow_dir.x, 0.035 + 0.08 * (r2 - 0.5), flow_dir.y));
        let to_camera = normalize(camera.camera_pos_time.xyz - world);
        var side = cross(motion, to_camera);
        if (dot(side, side) < 1e-5) {
            side = safe_right();
        } else {
            side = normalize(side);
        }
        axis_x = motion;
        axis_y = side;
        let wisp = r3 > 0.72;
        half_size = select(bool2(wisp), float2(85.0 + 130.0 * r0, 10.0 + 22.0 * r1), float2(34.0 + 78.0 * r0, 2.2 + 5.2 * r1));
        opacity = select(wisp, 0.026 + 0.038 * r2, 0.075 + 0.075 * r2)
            * clamp(atmosphere.strength.x, 0.0, 1.35);
        color = lerp(float3(0.64, 0.48, 0.28), float3(0.88, 0.72, 0.46), r1);
    } else {
        kind = 2.0;
        let period = float3(2500.0, 1450.0, 2500.0);
        let phase = float3(r0 * period.x, r1 * period.y, r2 * period.z);
        // Stock spacedust is stationary until wind is supplied. Keep that identity,
        // but add a tiny non-translating float so modern motes do not look pasted on.
        let drift = wind * 0.22 * time;
        let flutter = float3(
            triangle_wave(time * (0.027 + r1 * 0.030) + r2),
            triangle_wave(time * (0.021 + r2 * 0.027) + r3),
            triangle_wave(time * (0.024 + r0 * 0.033) + r1 + 0.25)
        ) * (2.0 + 5.0 * r3);
        let base = phase + float3(drift.x, 0.0, drift.y) + flutter;
        world = nearest_periodic(base, period);
        axis_x = safe_right();
        axis_y = normalize(cross(axis_x, camera.camera_forward.xyz));
        let puff = r3 > 0.86;
        let size = select(puff, 14.0 + 28.0 * r0, 2.8 + 8.0 * r0);
        half_size = float2(size);
        opacity = select(puff, 0.028 + 0.045 * r1, 0.16 + 0.20 * r1)
            * clamp(atmosphere.strength.y, 0.0, 1.25);
        color = lerp(float3(0.66, 0.74, 0.84), float3(0.92, 0.95, 1.0), r2);
    }

    float2 corners[4] = {
        float2(-1.0, -1.0),
        float2( 1.0, -1.0),
        float2(-1.0,  1.0),
        float2( 1.0,  1.0)};
    let local = corners[vertex_index];
    let world_vertex = world + axis_x * local.x * half_size.x + axis_y * local.y * half_size.y;
    let clip = mul(camera.view_proj, float4(world_vertex, 1.0));
    let distance = length(world - camera.camera_pos_time.xyz);
    let near_fade = smoothstep(select(sand, 46.0, 18.0), select(sand, 110.0, 70.0), distance);
    let far_fade = 1.0 - smoothstep(select(sand, 1350.0, 1500.0), select(sand, 2050.0, 2200.0), distance);

    result_out.position = clip;
    result_out.local = local;
    result_out.data = float4(kind, opacity * near_fade * far_fade, r3, distance);
    result_out.color = color;
    return result_out;
}

[shader("fragment")]
float4 fs_main(VertexOut input) : SV_Target0 {
    var alpha = input.data.y;
    if (input.data.x < 1.5) {
        // Long sand filaments: rounded ends with a noisy, dusty core.  The noise
        // is analytic and tiny compared with a texture fetch per particle.
        let longitudinal = 1.0 - smoothstep(0.64, 1.0, abs(input.local.x));
        let transverse = 1.0 - smoothstep(0.20, 1.0, abs(input.local.y));
        let grain = 0.76 + 0.24 * triangle_wave(input.local.x * 3.66 + input.local.y * 2.71 + input.data.z * 3.02);
        alpha *= longitudinal * transverse * grain;
    } else {
        let radius = length(input.local);
        let core = 1.0 - smoothstep(0.16, 0.92, radius);
        let halo = (1.0 - smoothstep(0.55, 1.0, radius)) * 0.34;
        alpha *= max(core, halo);
    }
    if (alpha < 0.0025) {
        discard;
    }
    return float4(input.color, alpha);
}
