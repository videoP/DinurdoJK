struct CameraUniform {
    view_proj: mat4x4<f32>,
    camera_pos_time: vec4<f32>,
    clip_plane: vec4<f32>,
    render_flags: vec4<u32>,
    camera_forward: vec4<f32>,
};

struct AtmosphereUniform {
    wind_time: vec4<f32>,    // wind X/Z, effect-local time, absolute time
    strength: vec4<f32>,     // spacedust strength
};

@group(0) @binding(0) var<uniform> camera: CameraUniform;
@group(1) @binding(0) var<uniform> atmosphere: AtmosphereUniform;

// @djk-include common/hash.wgsl#hash_u32

fn nearest_periodic(base: vec3<f32>, period: vec3<f32>) -> vec3<f32> {
    let cell = floor((camera.camera_pos_time.xyz - base) / period + vec3<f32>(0.5));
    return base + cell * period;
}

fn triangle_wave(cycles: f32) -> f32 {
    // Cheap periodic -1..1 motion for thousands of particles. The visual job is
    // irregular drift, not a physically meaningful sine, so avoid transcendental
    // work in a vertex shader that executes four times per particle.
    return 1.0 - 4.0 * abs(fract(cycles) - 0.5);
}

fn safe_right() -> vec3<f32> {
    var right = cross(camera.camera_forward.xyz, vec3<f32>(0.0, 1.0, 0.0));
    if (dot(right, right) < 1e-5) {
        right = vec3<f32>(1.0, 0.0, 0.0);
    }
    return normalize(right);
}

struct VertexOut {
    @builtin(position) position: vec4<f32>,
    @location(0) local: vec2<f32>,
    @location(1) opacity: f32,
    @location(2) color: vec3<f32>,
};

@vertex
fn vs_main(
    @builtin(vertex_index) vertex_index: u32,
    @builtin(instance_index) instance_index: u32,
) -> VertexOut {
    var out: VertexOut;
    let seed = hash_u32(instance_index * 747796405u + 2891336453u);
    let r0 = hash01(seed ^ 0x68bc21ebu);
    let r1 = hash01(seed ^ 0x02e5be93u);
    let r2 = hash01(seed ^ 0x967a889bu);
    let r3 = hash01(seed ^ 0x368cc8b7u);
    let time = atmosphere.wind_time.z;
    let wind = atmosphere.wind_time.xy;

    let period = vec3<f32>(2500.0, 1450.0, 2500.0);
    let phase = vec3<f32>(r0 * period.x, r1 * period.y, r2 * period.z);
    // Stock spacedust is stationary until wind is supplied. Keep that identity,
    // but add a tiny non-translating float so modern motes do not look pasted on.
    let drift = wind * 0.22 * time;
    let flutter = vec3<f32>(
        triangle_wave(time * (0.027 + r1 * 0.030) + r2),
        triangle_wave(time * (0.021 + r2 * 0.027) + r3),
        triangle_wave(time * (0.024 + r0 * 0.033) + r1 + 0.25)
    ) * (2.0 + 5.0 * r3);
    let base = phase + vec3<f32>(drift.x, 0.0, drift.y) + flutter;
    let world = nearest_periodic(base, period);
    let axis_x = safe_right();
    let axis_y = normalize(cross(axis_x, camera.camera_forward.xyz));
    let puff = r3 > 0.86;
    let size = select(2.8 + 8.0 * r0, 14.0 + 28.0 * r0, puff);
    let half_size = vec2<f32>(size);
    let opacity = select(0.16 + 0.20 * r1, 0.028 + 0.045 * r1, puff)
        * clamp(atmosphere.strength.x, 0.0, 1.25);
    let color = mix(vec3<f32>(0.66, 0.74, 0.84), vec3<f32>(0.92, 0.95, 1.0), r2);

    let corners = array<vec2<f32>, 4>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>( 1.0, -1.0),
        vec2<f32>(-1.0,  1.0),
        vec2<f32>( 1.0,  1.0)
    );
    let local = corners[vertex_index];
    let world_vertex = world + axis_x * local.x * half_size.x + axis_y * local.y * half_size.y;
    let clip = camera.view_proj * vec4<f32>(world_vertex, 1.0);
    let distance = length(world - camera.camera_pos_time.xyz);
    let near_fade = smoothstep(18.0, 70.0, distance);
    let far_fade = 1.0 - smoothstep(1500.0, 2200.0, distance);

    out.position = clip;
    out.local = local;
    out.opacity = opacity * near_fade * far_fade;
    out.color = color;
    return out;
}

@fragment
fn fs_main(input: VertexOut) -> @location(0) vec4<f32> {
    let radius = length(input.local);
    let core = 1.0 - smoothstep(0.16, 0.92, radius);
    let halo = (1.0 - smoothstep(0.55, 1.0, radius)) * 0.34;
    let alpha = input.opacity * max(core, halo);
    if (alpha < 0.0025) {
        discard;
    }
    return vec4<f32>(input.color, alpha);
}
