// WP05 source port; offline compiler/reflection and runtime parity pending.
// Reference: crates/jka-client-core/src/snow.wgsl
struct CameraUniform {
    column_major float4x4 view_proj;
    float4 camera_pos_time;
    float4 clip_plane;
    uint4 render_flags;
    float4 camera_forward;

};

struct SnowParticle {
    float4 position_state;
    float4 velocity_seed;
    float4 misc;

};

struct SnowRenderUniform {
    float4 appearance; // min size, max size, opacity, viewport height
    float4 color;
    float4 motion;     // reserved, near fade end, far fade start, far fade end

};

[[vk::binding(0, 0)]] ConstantBuffer<CameraUniform> camera;
[[vk::binding(0, 1)]] StructuredBuffer<SnowParticle> particles;
[[vk::binding(1, 1)]] ConstantBuffer<SnowRenderUniform> snow;

struct SnowOut {
    float4 position : SV_Position;
    [[vk::location(0)]] float2 local : TEXCOORD0;
    [[vk::location(1)]] float opacity : TEXCOORD1;
    [[vk::location(2)]] float sparkle : TEXCOORD2;

};

[shader("vertex")]
SnowOut vs_main(uint vertex_index : SV_VulkanVertexID, uint instance_index : SV_VulkanInstanceID) {
    SnowOut result_out;
    let particle = particles[instance_index];
    if (particle.position_state.w < 0.5) {
        result_out.position = float4(2.5, 2.5, 0.0, 1.0);
        result_out.local = float2(0.0);
        result_out.opacity = 0.0;
        result_out.sparkle = 0.0;
        return result_out;
    }

    float2 corners[4] = {
        float2(-1.0, -1.0),
        float2(-1.0,  1.0),
        float2( 1.0, -1.0),
        float2( 1.0,  1.0)};
    let local = corners[vertex_index];
    let position = particle.position_state.xyz;
    let to_camera_raw = camera.camera_pos_time.xyz - position;
    let distance = max(length(to_camera_raw), 0.001);
    let to_camera = to_camera_raw / distance;

    var right = cross(float3(0.0, 1.0, 0.0), to_camera);
    if (dot(right, right) < 1.0e-6) {
        right = float3(1.0, 0.0, 0.0);
    } else {
        right = normalize(right);
    }
    let up = normalize(cross(to_camera, right));

    // Tumble phase advances in the compute state, so `r_we freeze` freezes
    // rotation as well as translation instead of leaving a shader-time animation.
    let angle = particle.misc.w;
    let s = sin(angle);
    let c = cos(angle);
    let rotated = float2(local.x * c - local.y * s, local.x * s + local.y * c);

    let focal = max(camera.view_proj[1][1], 0.1);
    let pixel_world = 2.0 * distance / (focal * max(snow.appearance.w, 1.0));
    let authored_size = lerp(snow.appearance.x, snow.appearance.y, particle.misc.y);
    // Keep distant flakes at least ~1 pixel wide, but never inflate them enough
    // to become giant white cards. Opacity below compensates for this LOD floor.
    let size = min(max(authored_size, pixel_world * 1.05), authored_size * 2.0);
    let world = position + (right * rotated.x + up * rotated.y) * size;
    let clip = mul(camera.view_proj, float4(world, 1.0));
    if (clip.w <= 0.01) {
        result_out.position = float4(2.5, 2.5, 0.0, 1.0);
        result_out.local = float2(0.0);
        result_out.opacity = 0.0;
        result_out.sparkle = 0.0;
        return result_out;
    }

    let near_fade = smoothstep(18.0, snow.motion.y, distance);
    let far_fade = 1.0 - smoothstep(snow.motion.z, snow.motion.w, distance);
    let size_compensation = sqrt(clamp(authored_size / max(size, 0.001), 0.25, 1.0));
    result_out.position = clip;
    result_out.local = local;
    result_out.opacity = snow.appearance.z * near_fade * far_fade * size_compensation;
    result_out.sparkle = lerp(0.78, 1.08, particle.misc.z);
    return result_out;
}

[shader("fragment")]
float4 fs_main(SnowOut input) : SV_Target0 {
    let p = input.local;
    let radius = length(p);

    // Three crossed arms read as a flake nearby; at distance MSAA/pixel coverage
    // naturally collapses them into the soft bright speck snow should become.
    let d0 = abs(p.y);
    let d1 = abs(dot(p, float2(0.8660254, 0.5)));
    let d2 = abs(dot(p, float2(0.8660254, -0.5)));
    let arm_distance = min(d0, min(d1, d2));
    let aa = clamp(fwidth(arm_distance) * 1.5, 0.025, 0.16);
    let arms = 1.0 - smoothstep(0.075 - aa, 0.19 + aa, arm_distance);
    let radial = 1.0 - smoothstep(0.58, 1.0, radius);
    let core = 1.0 - smoothstep(0.0, 0.34, radius);
    let profile = max(arms * radial, core * 0.72);
    let alpha = input.opacity * profile;
    // Keep derivatives above the non-uniform discard for WGSL derivative-uniformity.
    if (radius > 1.0 || alpha < 0.004) { discard; }
    return float4(snow.color.rgb * input.sparkle, alpha);
}
