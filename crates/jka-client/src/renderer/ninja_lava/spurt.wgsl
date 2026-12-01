// Standalone mesh shader. No full material graph or FLUID_ACID dependency.
// Match the molten appearance with a hot yellow/orange core and red edges.
struct Camera {
    view_proj: mat4x4<f32>,
    camera_pos_time: vec4<f32>,
}
@group(0) @binding(0) var<uniform> camera: Camera;

// Prefix of the existing lava uniform; only its first two vec4s are needed.
struct SplashLavaParams {
    time_origin: vec4<f32>,
    window: vec4<f32>,
}
@group(1) @binding(0) var<uniform> splash_lava: SplashLavaParams;
@group(1) @binding(1) var splash_tile: texture_2d<f32>;
@group(1) @binding(2) var splash_tile_sampler: sampler;
@group(1) @binding(5) var splash_sim: texture_2d<f32>;
@group(1) @binding(6) var splash_sim_sampler: sampler;

// Vertical component of Lava5 WPO for a horizontal sheet, matching the
// uploaded lava_material.wgsl. The CPU already accounts for the rupture dome.
// Sample at the anchor (zero own-bubble slope), not each mesh vertex's XY.
fn splash_surface_offset(anchor: vec3<f32>) -> f32 {
    let xy_cm = vec2<f32>(anchor.x, -anchor.z) * 2.54;
    let tile_uv = xy_cm * 0.0004 + vec2<f32>(0.001, -0.001) * splash_lava.time_origin.x;
    let sim_uv = (xy_cm - splash_lava.time_origin.zw) / max(splash_lava.window.x, 1.0) + vec2<f32>(0.5);
    let tile_b = textureSampleLevel(splash_tile, splash_tile_sampler, tile_uv, 0.0).b;
    let sim_b = textureSampleLevel(splash_sim, splash_sim_sampler, sim_uv, 0.0).b;
    return (clamp(sim_b * 40.0 - 10.0, -100.0, 100.0)
        + clamp(-80.0 * tile_b, -100.0, 100.0)) / 2.54;
}


struct LavaSpurtOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) normal: vec3<f32>,
    @location(1) heat: f32,
    @location(2) debug_mode: f32,
    @location(3) local_height: f32,
    @location(4) world: vec3<f32>,
}

fn lava_spurt_rotate(v: vec3<f32>, sc: vec2<f32>) -> vec3<f32> {
    return vec3<f32>(sc.y * v.x + sc.x * v.z, v.y, -sc.x * v.x + sc.y * v.z);
}

@vertex
fn lava_spurt_vertex(@location(0) position: vec3<f32>, @location(1) normal: vec3<f32>,
    @location(2) origin_size: vec4<f32>, @location(3) rotation_heat: vec4<f32>) -> LavaSpurtOut {
    // Wider, lower splash. Keep the baked bottom at the moving surface anchor.
    let local = position * vec3<f32>(1.0, 0.65, 1.0);
    let world = origin_size.xyz + vec3<f32>(0.0, splash_surface_offset(origin_size.xyz), 0.0)
        + lava_spurt_rotate(local, rotation_heat.xy) * origin_size.w;
    var out: LavaSpurtOut;
    out.clip = camera.view_proj * vec4<f32>(world, 1.0);
    out.normal = lava_spurt_rotate(normal * vec3<f32>(1.0, 1.0 / 0.65, 1.0), rotation_heat.xy);
    out.heat = rotation_heat.z;
    out.debug_mode = rotation_heat.w;
    out.local_height = clamp(local.y * 0.5 + 0.5, 0.0, 1.0);
    out.world = world;
    return out;
}

fn lava_spurt_hash(p: vec3<f32>) -> f32 {
    return fract(sin(dot(p, vec3<f32>(12.9898, 78.233, 37.719))) * 43758.5453);
}

fn lava_spurt_emissive(in: LavaSpurtOut, front: bool) -> vec3<f32> {
    // Orange-red molten splash with hotter orange cores, darker red edges,
    // cooler tips, and slight spatial variation so the mesh is not flat.
    let n = in.normal * inverseSqrt(max(dot(in.normal, in.normal), 0.000001))
        * select(-1.0, 1.0, front);
    let facing = clamp(dot(n, normalize(vec3<f32>(0.4, 1.0, 0.3))), 0.0, 1.0);
    let heat = clamp(in.heat, 0.0, 1.0);
    let noise = lava_spurt_hash(in.world * 0.12);
    let streak = 0.5 + 0.5 * sin(in.world.x * 0.11 + in.world.z * 0.07 + camera.camera_pos_time.w * 8.0);
    let variation = mix(noise, streak, 0.5);
    let tip_cool = smoothstep(0.45, 1.0, in.local_height) * (0.85 - 0.35 * heat);
    let edge = vec3<f32>(1.55, 0.18, 0.02);
    let mid = vec3<f32>(2.45, 0.58, 0.05);
    let core = vec3<f32>(3.70, 1.18, 0.09);
    let body = mix(edge, mid, clamp(0.35 + 0.35 * facing + 0.20 * variation, 0.0, 1.0));
    let hot = mix(body, core, clamp(0.20 + 0.40 * facing + 0.25 * heat + 0.15 * variation, 0.0, 1.0));
    return hot * mix(1.0, 0.72, tip_cool);
}

@fragment
fn lava_spurt_fragment(in: LavaSpurtOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    if in.debug_mode > 0.5 { return vec4<f32>(1.0, 0.0, 1.0, 1.0); }
    let emissive = lava_spurt_emissive(in, front);
    return vec4<f32>(emissive, 1.0);
}

@fragment
fn lava_spurt_glow(in: LavaSpurtOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    return vec4<f32>(lava_spurt_emissive(in, front), 1.0);
}
