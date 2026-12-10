// WP05 source port; offline compiler/reflection and runtime parity pending.
// Reference: crates/jka-client/src/wind_visuals.wgsl
struct CameraUniform {
    column_major float4x4 view_proj;
    float4 camera_pos_time;
    float4 clip_plane;
    uint4 render_flags;
    float4 camera_forward;

};

struct WindVisualUniform {

    // Instantaneous atmospheric wind X/Z (JKA units/s), absolute time, user strength.
    float4 wind_time;
    // Stable base wind X/Z (JKA units/s), accumulated X/Z advection is separate.
    float4 base_wind;
    // Integrated instantaneous atmospheric transport in X/Z.
    float4 advection;
    // Weather-heightfield min X/Z and reciprocal X/Z extents.
    float4 collision_uv;
    // Heightfield width/height/active, then camera-underwater flag.
    uint4 collision_size;
    // Camera-centred volume radius, half-height, mote size scale, wisp width scale.
    float4 volume;

};

[[vk::binding(0, 0)]] ConstantBuffer<CameraUniform> camera;
[[vk::binding(0, 1)]] ConstantBuffer<WindVisualUniform> wind_visuals;
[[vk::binding(1, 1)]] Texture2D<float4> collision_height;
[[vk::binding(2, 1)]] Texture2D<float4> wind_noise;
[[vk::binding(3, 1)]] SamplerState wind_noise_sampler;

static const float TAU = 6.28318530717958647692;
static const float JKA_TO_GODOT_METERS = 1.0 / 64.0;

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


float3 positive_mod(float3 v, float3 span) {
    return v - floor(v / span) * span;
}

// A deterministic world-space torus around the camera. The camera can move freely
// without dragging the particles with it; only particles that cross a volume edge
// wrap to the opposite side.
float3 wrapped_particle_position(uint index, uint salt, float y_bias) {
    let radius = wind_visuals.volume.x;
    let half_height = wind_visuals.volume.y;
    let span = float3(radius * 2.0, half_height * 2.0, radius * 2.0);
    let seed = hash_u32((index + 1u) ^ salt);
    let base = float3(
        hash01(seed ^ 0xa341316cu) * span.x,
        hash01(seed ^ 0xc8013ea4u) * span.y,
        hash01(seed ^ 0xad90777du) * span.z
    );
    let transported = base + float3(wind_visuals.advection.x, 0.0, wind_visuals.advection.y);
    let camera_relative = positive_mod(transported - camera.camera_pos_time.xyz + span * 0.5, span) - span * 0.5;
    var world = camera.camera_pos_time.xyz + camera_relative;
    world.y += y_bias;
    return world;
}

float2 local_atmospheric_wind(float2 world_xz) {
    // This deliberately matches the rain/grass field: current gust/veer defines
    // the prevailing vector while the canonical GodotGrass texture provides broad
    // spatial direction and strength variation advected by the stable base wind.
    let instantaneous = wind_visuals.wind_time.xy;
    let speed = length(instantaneous);
    if (speed <= 0.001) {
        return float2(0.0);
    }
    let prevailing = instantaneous / speed;
    let root_m = world_xz * JKA_TO_GODOT_METERS;
    let advected_root = root_m
        - wind_visuals.base_wind.xy * wind_visuals.wind_time.z * JKA_TO_GODOT_METERS;
    let direction_noise = wind_noise.SampleLevel(wind_noise_sampler, advected_root.yx * 0.005, 0.0).x;
    let strength_noise = wind_noise.SampleLevel(wind_noise_sampler, advected_root * 0.025, 0.0).x;
    let direction_offset = (direction_noise * 2.0 - 1.0) * (TAU / 12.0);
    let s = sin(direction_offset);
    let c = cos(direction_offset);
    let local_dir = float2(
        prevailing.x * c - prevailing.y * s,
        prevailing.x * s + prevailing.y * c
    );
    var local_strength = lerp(0.25, 1.0, strength_noise);
    local_strength *= local_strength;
    return local_dir * speed * lerp(0.75, 1.25, local_strength);
}

float outside_exposure(float3 position) {
    if (wind_visuals.collision_size.w != 0u) {
        return 0.0;
    }
    let width = wind_visuals.collision_size.x;
    let height = wind_visuals.collision_size.y;
    if (wind_visuals.collision_size.z == 0u || width == 0u || height == 0u) {
        return 1.0;
    }
    let uv = (position.xz - wind_visuals.collision_uv.xy) * wind_visuals.collision_uv.zw;
    if (any(uv <= float2(0.0)) || any(uv >= float2(1.0))) {
        return 1.0;
    }
    let pixel = min(
        uint2(uv * float2(float(width), float(height))),
        uint2(width - 1u, height - 1u)
    );
    let field = collision_height.Load(int3(int2(int(pixel.x), int(pixel.y)), 0));
    // x is the rain-blocking roof/cover height, -1e20 when unmapped. A soft
    // vertical band prevents a hard pop right at eaves and roof edges.
    if (field.x < -1.0e19) {
        return 1.0;
    }
    return smoothstep(-18.0, 54.0, position.y - field.x);
}

float3 camera_side(float3 direction, float3 position) {
    let to_camera_raw = camera.camera_pos_time.xyz - position;
    var to_camera = camera.camera_forward.xyz;
    if (dot(to_camera_raw, to_camera_raw) > 1e-6) {
        to_camera = normalize(to_camera_raw);
    }
    var side = cross(direction, to_camera);
    if (dot(side, side) < 1e-6) {
        side = cross(direction, float3(0.0, 1.0, 0.0));
    }
    if (dot(side, side) < 1e-6) {
        side = float3(1.0, 0.0, 0.0);
    }
    return normalize(side);
}

struct MoteOut {
    float4 position : SV_Position;
    [[vk::location(0)]] float2 local : TEXCOORD0;
    [[vk::location(1)]] float opacity : TEXCOORD1;
    [[vk::location(2)]] float seed : TEXCOORD2;

};

[shader("vertex")]
MoteOut vs_mote(uint vertex_index : SV_VulkanVertexID, uint instance_index : SV_VulkanInstanceID) {
    MoteOut result_out;
    let seed = hash_u32((instance_index + 1u) ^ 0x9e3779b9u);
    let bob_phase = hash01(seed ^ 0x7f4a7c15u) * TAU;
    let bob = sin(wind_visuals.wind_time.z * lerp(0.35, 0.75, hash01(seed ^ 0x94d049bbu)) + bob_phase)
        * lerp(5.0, 22.0, hash01(seed ^ 0x5bd1e995u));
    let world = wrapped_particle_position(instance_index, 0x68bc21ebu, bob);
    let local_wind_xz = local_atmospheric_wind(world.xz);
    let speed = length(local_wind_xz);
    let dir_xz = select(bool2(speed > 0.001), local_wind_xz / max(speed, 0.001), float2(1.0, 0.0));
    let direction = normalize(float3(dir_xz.x, lerp(0.02, 0.12, hash01(seed ^ 0x27d4eb2du)), dir_xz.y));
    let distance = length(camera.camera_pos_time.xyz - world);
    let size = lerp(1.2, 3.2, hash01(seed ^ 0x165667b1u)) * wind_visuals.volume.z;
    let streak = size * lerp(1.0, 4.0, smoothstep(180.0, 1000.0, speed));
    let side_world = camera_side(direction, world);

    float2 corners[4] = {
        float2(-1.0, -1.0),
        float2(-1.0,  1.0),
        float2( 1.0, -1.0),
        float2( 1.0,  1.0)};
    let corner = corners[vertex_index];
    let world_vertex = world + direction * (corner.y * streak * 0.5) + side_world * (corner.x * size * 0.5);
    let clip = mul(camera.view_proj, float4(world_vertex, 1.0));
    let exposure = outside_exposure(world);
    let near_fade = smoothstep(56.0, 110.0, distance);
    let far_fade = 1.0 - smoothstep(wind_visuals.volume.x * 0.70, wind_visuals.volume.x, distance);
    let speed_gain = lerp(0.22, 1.0, smoothstep(80.0, 650.0, speed));
    result_out.position = clip;
    result_out.local = corner;
    result_out.opacity = wind_visuals.wind_time.w * exposure * near_fade * far_fade * speed_gain
        * lerp(0.12, 0.32, hash01(seed ^ 0xd3a2646cu));
    result_out.seed = hash01(seed ^ 0xfd7046c5u);
    return result_out;
}

[shader("fragment")]
float4 fs_mote(MoteOut input) : SV_Target0 {
    let radial = length(float2(input.local.x, input.local.y * 0.45));
    let profile = 1.0 - smoothstep(0.28, 1.0, radial);
    let alpha = input.opacity * profile;
    if (alpha < 0.004) {
        discard;
    }
    let warm = lerp(float3(0.72, 0.70, 0.65), float3(0.88, 0.90, 0.91), input.seed);
    return float4(warm, alpha);
}

struct WispOut {
    float4 position : SV_Position;
    [[vk::location(0)]] float2 local : TEXCOORD0;
    [[vk::location(1)]] float opacity : TEXCOORD1;
    [[vk::location(2)]] float2 world_xz : TEXCOORD2;
    [[vk::location(3)]] float seed : TEXCOORD3;

};

[shader("vertex")]
WispOut vs_wisp(uint vertex_index : SV_VulkanVertexID, uint instance_index : SV_VulkanInstanceID) {
    WispOut result_out;
    let seed = hash_u32((instance_index + 1u) ^ 0x243f6a88u);
    let centre = wrapped_particle_position(instance_index, 0xb7e15162u, lerp(-80.0, 180.0, hash01(seed ^ 0x13198a2eu)));
    let local_wind_xz = local_atmospheric_wind(centre.xz);
    let speed = length(local_wind_xz);
    let dir_xz = select(bool2(speed > 0.001), local_wind_xz / max(speed, 0.001), float2(1.0, 0.0));
    let direction = normalize(float3(dir_xz.x, lerp(-0.025, 0.05, hash01(seed ^ 0x03707344u)), dir_xz.y));
    let perpendicular = normalize(float3(-dir_xz.y, 0.0, dir_xz.x));

    let segment = vertex_index / 2u;
    let side_sign = select((vertex_index & 1u) != 0u, 1.0, -1.0);
    let along = float(segment) / 3.0;
    let centered = along - 0.5;
    let length_world = lerp(260.0, 760.0, hash01(seed ^ 0xa4093822u))
        * lerp(0.72, 1.20, smoothstep(250.0, 1400.0, speed));
    let width_world = lerp(12.0, 34.0, hash01(seed ^ 0x299f31d0u)) * wind_visuals.volume.w;
    let phase = wind_visuals.wind_time.z * lerp(0.65, 1.15, hash01(seed ^ 0x082efa98u))
        + hash01(seed ^ 0xec4e6c89u) * TAU;
    let bend = sin(along * TAU + phase) * lerp(8.0, 34.0, hash01(seed ^ 0x452821e6u));
    let lift = sin(along * 3.14159265 + phase * 0.47) * lerp(3.0, 18.0, hash01(seed ^ 0x38d01377u));
    let centerline = centre + direction * (centered * length_world) + perpendicular * bend + float3(0.0, lift, 0.0);
    let side_world = camera_side(direction, centerline);
    let world_vertex = centerline + side_world * (side_sign * width_world * 0.5);
    let distance = length(camera.camera_pos_time.xyz - centerline);

    result_out.position = mul(camera.view_proj, float4(world_vertex, 1.0));
    result_out.local = float2(side_sign, along);
    result_out.opacity = wind_visuals.wind_time.w
        * outside_exposure(centerline)
        * smoothstep(230.0, 720.0, speed)
        * smoothstep(90.0, 180.0, distance)
        * (1.0 - smoothstep(wind_visuals.volume.x * 0.68, wind_visuals.volume.x, distance))
        * lerp(0.10, 0.24, hash01(seed ^ 0xbe5466cfu));
    result_out.world_xz = centerline.xz;
    result_out.seed = hash01(seed ^ 0xc0ac29b7u);
    return result_out;
}

[shader("fragment")]
float4 fs_wisp(WispOut input) : SV_Target0 {
    let across = abs(input.local.x);
    let edge = 1.0 - smoothstep(0.20, 1.0, across);
    let ends = smoothstep(0.0, 0.14, input.local.y) * (1.0 - smoothstep(0.74, 1.0, input.local.y));
    let noise_uv = input.world_xz * JKA_TO_GODOT_METERS * 0.018
        + float2(input.local.y * 1.7, input.seed * 7.0);
    let n0 = wind_noise.Sample(wind_noise_sampler, noise_uv).x;
    let n1 = wind_noise.Sample(wind_noise_sampler, noise_uv * 2.31 + float2(3.1, 1.7)).x;
    let broken = smoothstep(0.28, 0.72, n0 * 0.68 + n1 * 0.32);
    let alpha = input.opacity * edge * ends * lerp(0.18, 1.0, broken);
    if (alpha < 0.003) {
        discard;
    }
    let tint = lerp(float3(0.68, 0.67, 0.63), float3(0.82, 0.84, 0.84), input.seed);
    return float4(tint, alpha);
}
