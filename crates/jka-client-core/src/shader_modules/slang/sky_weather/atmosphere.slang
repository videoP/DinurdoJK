// WP05 source port; offline compiler/reflection and runtime parity pending.
// Reference: crates/jka-client-core/src/atmosphere.wgsl
struct CameraUniform {
    column_major float4x4 view_proj;
    float4 camera_pos_time;
    float4 clip_plane;
    uint4 render_flags;
    float4 camera_forward;

};

struct AtmosphereUniform {
    float4 wind_time;    // wind X/Z, effect-local time, absolute time
    float4 strength;     // spacedust strength

};

[[vk::binding(0, 0)]] ConstantBuffer<CameraUniform> camera;
[[vk::binding(0, 1)]] ConstantBuffer<AtmosphereUniform> atmosphere;
#include "djk_shared/helpers__hash_u32_0124b01ad4ef.slang"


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
    [[vk::location(1)]] float opacity : TEXCOORD1;
    [[vk::location(2)]] float3 color : TEXCOORD2;

};

[shader("vertex")]
VertexOut vs_main(uint vertex_index : SV_VulkanVertexID, uint instance_index : SV_VulkanInstanceID) {
    VertexOut result_out;
    let seed = hash_u32(instance_index * 747796405u + 2891336453u);
    let r0 = hash01(seed ^ 0x68bc21ebu);
    let r1 = hash01(seed ^ 0x02e5be93u);
    let r2 = hash01(seed ^ 0x967a889bu);
    let r3 = hash01(seed ^ 0x368cc8b7u);
    let time = atmosphere.wind_time.z;
    let wind = atmosphere.wind_time.xy;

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
    let world = nearest_periodic(base, period);
    let axis_x = safe_right();
    let axis_y = normalize(cross(axis_x, camera.camera_forward.xyz));
    let puff = r3 > 0.86;
    let size = select(puff, 14.0 + 28.0 * r0, 2.8 + 8.0 * r0);
    let half_size = float2(size);
    let opacity = select(puff, 0.028 + 0.045 * r1, 0.16 + 0.20 * r1)
        * clamp(atmosphere.strength.x, 0.0, 1.25);
    let color = lerp(float3(0.66, 0.74, 0.84), float3(0.92, 0.95, 1.0), r2);

    float2 corners[4] = {
        float2(-1.0, -1.0),
        float2( 1.0, -1.0),
        float2(-1.0,  1.0),
        float2( 1.0,  1.0)};
    let local = corners[vertex_index];
    let world_vertex = world + axis_x * local.x * half_size.x + axis_y * local.y * half_size.y;
    let clip = mul(camera.view_proj, float4(world_vertex, 1.0));
    let distance = length(world - camera.camera_pos_time.xyz);
    let near_fade = smoothstep(18.0, 70.0, distance);
    let far_fade = 1.0 - smoothstep(1500.0, 2200.0, distance);

    result_out.position = clip;
    result_out.local = local;
    result_out.opacity = opacity * near_fade * far_fade;
    result_out.color = color;
    return result_out;
}

[shader("fragment")]
float4 fs_main(VertexOut input) : SV_Target0 {
    let radius = length(input.local);
    let core = 1.0 - smoothstep(0.16, 0.92, radius);
    let halo = (1.0 - smoothstep(0.55, 1.0, radius)) * 0.34;
    let alpha = input.opacity * max(core, halo);
    if (alpha < 0.0025) {
        discard;
    }
    return float4(input.color, alpha);
}
