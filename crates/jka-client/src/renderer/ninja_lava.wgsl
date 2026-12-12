// r_lavaPromotion host: the promoted `surfaceparm lava` sheet shaded by the private
// Fluid Ninja lava material (jka_ninja::lava_material_wgsl, prepended). Renderer space
// is Y-up; the material works in UE world centimetres (BSP Z-up x 2.54).

struct Camera {
    view_proj: mat4x4<f32>,
    camera_pos_time: vec4<f32>,
}
@group(0) @binding(0) var<uniform> camera: Camera;

struct LavaActivity {
    centre_radius: vec4<f32>,
    phase_strength: vec4<f32>,
}
struct LavaParams {
    // x: material Time (s); y unused; zw: pawn-trail window origin (UE cm).
    time_origin: vec4<f32>,
    // x: window size; y: crust flow reduction; z: any activity; w: acid emission.
    window: vec4<f32>,
    activity: array<LavaActivity, 8>,
    lod_times: vec4<f32>, // enabled, medium/far snapshot time
    // Acid: r_slimeColor rgb; w 1: use the pool's source hue (r_slimeSourceHints).
    acid_color: vec4<f32>,
}
@group(1) @binding(0) var<uniform> lava: LavaParams;
@group(1) @binding(1) var lava_tile: texture_2d<f32>;
@group(1) @binding(2) var lava_tile_sampler: sampler;
@group(1) @binding(3) var lava_flow: texture_2d<f32>;
@group(1) @binding(4) var lava_flow_sampler: sampler;
@group(1) @binding(5) var lava_sim: texture_2d<f32>;
@group(1) @binding(6) var lava_sim_sampler: sampler;
@group(1) @binding(7) var lava_lod_medium: texture_2d<f32>;
@group(1) @binding(8) var lava_lod_far: texture_2d<f32>;

const LAVA_CM_PER_UNIT: f32 = 2.54;

struct LavaVertexOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) world_cm: vec3<f32>,
    // Classic entity light grid at the vertex (OpenJK R_SetupEntityLightingGrid,
    // 0..1): ambient, directed, and the UE-axis direction toward the light.
    @location(1) ambient: vec3<f32>,
    @location(2) directed: vec3<f32>,
    @location(3) light_dir: vec3<f32>,
    @location(4) slope: vec2<f32>, // activity dh/dx, dh/dy
    @location(5) flow_shift: vec2<f32>,
    @location(6) base_z: f32,
    @location(7) tint: vec3<f32>,
}

fn lava_ue_cm(render: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(render.x, -render.z, render.y) * LAVA_CM_PER_UNIT;
}

fn lava_sim_uv(world_xy_cm: vec2<f32>) -> vec2<f32> {
    return (world_xy_cm - lava.time_origin.zw) / lava.window.x + vec2<f32>(0.5);
}

// Local world-space events (bubbles, upwelling), never repeated with the global
// fluid tile. phase_strength: x normalized age, y strength, z kind (1 upwell),
// w size (bubble amplitude scale). Vertex: height (cm) and analytic gradient.
fn lava_activity(world: vec3<f32>) -> vec3<f32> {
    var result = vec3<f32>(0.0);
    if (lava.window.z == 0.0) { return result; }
    for (var k = 0u; k < select(4u, 8u, FLUID_ACID); k++) {
        let e = lava.activity[k];
        if (e.phase_strength.y <= 0.0 || abs(world.z - e.centre_radius.z) > 40.0) { continue; }
        let d = world.xy - e.centre_radius.xy;
        let radius = max(e.centre_radius.w, 1.0);
        let q = dot(d, d) / (radius * radius);
        if (q >= 1.0) { continue; }
        let t = e.phase_strength.x;
        var amplitude = 0.0;
        if (e.phase_strength.z > 0.5) {
            amplitude = 42.0 * sin(3.14159265 * clamp(t, 0.0, 1.0));
        } else {
            // Dome grows until rupture, collapses rapidly, then settles.
            let grow = smoothstep(0.0, 0.55, t);
            let collapse = 1.0 - smoothstep(0.55, 0.68, t);
            let settling = smoothstep(0.55, 0.68, t) * (1.0 - smoothstep(0.68, 1.0, t));
            amplitude = (55.0 * grow * collapse - 12.0 * settling) * e.phase_strength.w;
        }
        let falloff = 1.0 - q;
        if FLUID_ACID { amplitude *= select(0.56, 0.32, e.phase_strength.z > 0.5); }
        let gradient = -4.0 * amplitude * falloff * d / (radius * radius);
        result += e.phase_strength.y * vec3<f32>(amplitude * falloff * falloff, gradient);
        if FLUID_ACID && e.phase_strength.z < 0.5 && t > 0.55 {
            // Rupture sends a compact outward wave, with analytic derivative.
            let age = clamp((t - 0.55) / 0.45, 0.0, 1.0);
            let rr = sqrt(q);
            let u = (rr - mix(0.23, 0.84, age)) / 0.16;
            let rim = max(1.0 - u*u, 0.0);
            let a = 8.0 * sin(3.14159265 * age) * e.phase_strength.w * falloff;
            let dhdr = -4.0 * a * rim * u / 0.16 - 2.0 * rr * 8.0 * sin(3.14159265 * age) * e.phase_strength.w * rim * rim;
            let grad = dhdr * d / max(rr * radius * radius, 1e-4);
            result += e.phase_strength.y * vec3<f32>(a * rim * rim, grad);
        }
    }
    // Keep overlapping events within the existing mesh culling margin.
    if (abs(result.x) > 100.0) {
        result = vec3<f32>(clamp(result.x, -100.0, 100.0), 0.0, 0.0);
    }
    return result;
}

// Integer lattice hash (exact at any world coordinate, unlike a sin hash).
fn lava_hash(c: vec2<i32>) -> f32 {
    var h = (bitcast<u32>(c.x) * 0x8da6b343u) ^ (bitcast<u32>(c.y) * 0xd8163841u);
    h = (h ^ (h >> 15u)) * 0x2c1b3c6du;
    h = (h ^ (h >> 12u)) * 0x297a2d39u;
    return f32(h >> 8u) / 16777216.0;
}
fn lava_value_noise(p: vec2<f32>) -> f32 {
    let i = vec2<i32>(floor(p));
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    return mix(mix(lava_hash(i), lava_hash(i + vec2<i32>(1, 0)), u.x),
        mix(lava_hash(i + vec2<i32>(0, 1)), lava_hash(i + vec2<i32>(1, 1)), u.x), u.y);
}

// Molten coverage of the events at a fragment: x heat 0..1, y temperature 0..1.
// Each event exposes molten lava over a ragged region (radial profile + two noise
// octaves, seeded per event) whose threshold falls while it heats and rises again
// while it cools. Crust re-forms first where the material is already dark and at
// the noisy rim; hot cracks near the centre go out last, so there is no uniform fade.
fn lava_activity_heat(world: vec3<f32>, crust: f32) -> vec2<f32> {
    var heat = 0.0;
    var temperature = 0.0;
    for (var k = 0u; k < 4u; k++) {
        let e = lava.activity[k];
        // Fragments are displaced (material WPO + event height): wider band than the vertex.
        if (e.phase_strength.y <= 0.0 || abs(world.z - e.centre_radius.z) > 200.0) { continue; }
        let d = world.xy - e.centre_radius.xy;
        let radius = max(e.centre_radius.w, 1.0);
        let q = dot(d, d) / (radius * radius);
        if (q >= 1.0) { continue; }
        let t = e.phase_strength.x;
        var open = 0.0;
        var close = 0.0;
        var peak = 0.0;
        if (e.phase_strength.z > 0.5) {
            open = smoothstep(0.0, 0.4, t);
            close = smoothstep(0.45, 1.0, t);
            peak = 0.65;
        } else {
            open = smoothstep(0.3, 0.58, t);
            close = smoothstep(0.62, 1.0, t);
            peak = 0.9;
        }
        let seed = fract(e.centre_radius.xy * 0.0137) * 97.0;
        let noise = 0.62 * lava_value_noise(d / 38.0 + seed) + 0.38 * lava_value_noise(d / 13.0 + seed.yx * 1.7);
        let hot = (1.0 - sqrt(q)) * 0.75 + noise * 0.45 - crust * 0.35;
        // Cooling ends above the largest `hot` (1.2): nothing is left at t = 1.
        let threshold = mix(mix(1.3, 0.05, open), 1.3, close);
        let cover = smoothstep(threshold, threshold + 0.12, hot);
        let local = e.phase_strength.y * peak * cover * (1.0 - 0.35 * close);
        if (local > heat) {
            heat = local;
            temperature = smoothstep(threshold, threshold + 0.45, hot);
        }
    }
    return vec2<f32>(saturate(heat), temperature);
}

// Blend by world position, NOT the chunk's selected index range: all shared
// border vertices must evaluate identical displacement even across LOD seams.
fn lava_displacement_density(position: vec3<f32>, xy: vec2<f32>, time: f32) -> f32 {
    if (lava.lod_times.x == 0.0) {
        return textureSampleLevel(lava_tile, lava_tile_sampler, ninja_lava_tile1_uv(xy, time), 0.0).b;
    }
    let d = distance(position, camera.camera_pos_time.xyz);
    if (d <= 4096.0) {
        return textureSampleLevel(lava_tile, lava_tile_sampler, ninja_lava_tile1_uv(xy, time), 0.0).b;
    }
    if (d >= 8704.0) {
        return textureSampleLevel(lava_lod_far, lava_tile_sampler, ninja_lava_tile1_uv(xy, lava.lod_times.z), 0.0).b;
    }
    let medium = textureSampleLevel(lava_lod_medium, lava_tile_sampler, ninja_lava_tile1_uv(xy, lava.lod_times.y), 0.0).b;
    if (d < 4608.0) {
        let live = textureSampleLevel(lava_tile, lava_tile_sampler, ninja_lava_tile1_uv(xy, time), 0.0).b;
        return mix(live, medium, smoothstep(4096.0, 4608.0, d));
    }
    if (d <= 8192.0) { return medium; }
    let far = textureSampleLevel(lava_lod_far, lava_tile_sampler, ninja_lava_tile1_uv(xy, lava.lod_times.z), 0.0).b;
    return mix(medium, far, smoothstep(8192.0, 8704.0, d));
}

@vertex
fn lava_vertex(@location(0) position: vec3<f32>, @location(1) normal: vec3<f32>,
    @location(2) ambient: vec3<f32>, @location(3) directed: vec3<f32>,
    @location(4) light_dir: vec3<f32>, @location(5) tint: vec3<f32>) -> LavaVertexOut {
    let world_cm = lava_ue_cm(position);
    let normal_ws = normalize(vec3<f32>(normal.x, -normal.z, normal.y));
    let time = lava.time_origin.x;
    let activity_sample = lava_activity(world_cm);
    // Inward sampling displacement makes the visible crust spread outward
    // around a rising dome, without modifying the repeating global tile.
    let flow_shift = activity_sample.yz * select(40.0, 12.0, FLUID_ACID);
    let tile_density = lava_displacement_density(position, world_cm.xy + flow_shift, time);
    let sim = ninja_lava_sim(lava_sim, lava_sim_sampler, lava_sim_uv(world_cm.xy));
    var wpo = vec3<f32>(0.0);
    if FLUID_ACID {
        wpo = normal_ws * (clamp(tile_density, 0.0, 1.0) - 0.5) * 24.0;
        // Enhanced water wake trail (idle texel B = 1): wading and impacts carve a shallow
        // furrow that closes as the trail field relaxes.
        wpo += normal_ws * (clamp(sim.b, 0.0, 1.0) - 1.0) * 28.0;
    } else {
        wpo = ninja_lava_wpo_cm(sim.b, tile_density, normal_ws);
    }
    let displaced = world_cm + wpo + vec3<f32>(0.0, 0.0, activity_sample.x);
    let render = vec3<f32>(displaced.x, displaced.z, -displaced.y) / LAVA_CM_PER_UNIT;
    var out: LavaVertexOut;
    out.clip = camera.view_proj * vec4<f32>(render, 1.0);
    out.world_cm = displaced;
    out.ambient = ambient;
    out.directed = directed;
    out.light_dir = light_dir;
    out.slope = activity_sample.yz;
    out.flow_shift = flow_shift;
    out.base_z = world_cm.z;
    out.tint = tint;
    return out;
}

fn lava_shade_at(world_cm: vec3<f32>, flow_shift: vec2<f32>, slope: vec2<f32>, front: bool) -> NinjaLavaSurface {
    var s = ninja_lava_surface(lava_flow, lava_flow_sampler, lava_tile, lava_tile_sampler,
        lava_sim, lava_sim_sampler,
        NinjaLavaInputs(world_cm.xy + flow_shift, lava.time_origin.x, lava_sim_uv(world_cm.xy),
            select(-1.0, 1.0, front), lava.window.y));
    if (lava.window.z > 0.0) {
        // Tone map: Color 2 (molten) .. black (crust); its red channel is the molten share.
        let crust = 1.0 - saturate(s.base_color.r / NINJA_LAVA_COLOR2.r);
        let activity = lava_activity_heat(world_cm, crust);
        // Cooler molten at the closing rim is deeper red. Never darken the material:
        // as the region closes, the underlying pattern (and its crust) shows through.
        let molten = NINJA_LAVA_COLOR2 * mix(0.2, 0.65, activity.y) * activity.x;
        s.base_color = max(s.base_color, molten);
        s.emissive = max(s.emissive, molten * NINJA_LAVA_EMISSIVE_MULT);
        s.normal_ts -= vec3<f32>(slope, 0.0) * select(-1.0, 1.0, front);
    }
    return s;
}

fn lava_shade(in: LavaVertexOut, front: bool) -> NinjaLavaSurface {
    if FLUID_ACID { return acid_shade(in, front); }
    return lava_shade_at(in.world_cm, in.flow_shift, in.slope, front);
}

const LAVA_PI: f32 = 3.14159265;

// UE BRDF.ush D_GGX, Vis_SmithJointApprox, F_Schlick; EnvBRDFApprox (mobile).
fn lava_d_ggx(a2: f32, noh: f32) -> f32 {
    let d = (noh * a2 - noh) * noh + 1.0;
    return a2 / (LAVA_PI * d * d);
}
fn lava_vis_smith_joint_approx(a2: f32, nov: f32, nol: f32) -> f32 {
    let a = sqrt(a2);
    let v = nol * (nov * (1.0 - a) + a);
    let l = nov * (nol * (1.0 - a) + a);
    return 0.5 / max(v + l, 1e-5);
}
fn lava_f_schlick(f0: vec3<f32>, voh: f32) -> vec3<f32> {
    let fc = pow(1.0 - voh, 5.0);
    return saturate(50.0 * f0.g) * fc + (1.0 - fc) * f0;
}
fn lava_env_brdf_approx(f0: vec3<f32>, roughness: f32, nov: f32) -> vec3<f32> {
    let c0 = vec4<f32>(-1.0, -0.0275, -0.572, 0.022);
    let c1 = vec4<f32>(1.0, 0.0425, 1.04, -0.04);
    let r = roughness * c0 + c1;
    let a004 = min(r.x * r.x, exp2(-9.28 * nov)) * r.x + r.y;
    let ab = vec2<f32>(-1.04, 1.04) * a004 + r.zw;
    return f0 * ab.x + saturate(50.0 * f0.g) * ab.y;
}

// MSM_DefaultLit with the map's classic light grid standing in for UE's lights:
// directed = the directional term (JKA scale: diffuse = BaseColor * directed * NoL),
// ambient = uniform sky (Lambert diffuse + EnvBRDF specular). BaseColor is
// saturated as UE's GBuffer does. The graph normal is tangent space of an
// upward sheet whose UVs follow world X/Y, so tangent = world axes.
fn lava_lit(in: LavaVertexOut, s: NinjaLavaSurface) -> vec3<f32> {
    let base = saturate(s.base_color);
    let n = normalize(s.normal_ts);
    let eye_cm = lava_ue_cm(camera.camera_pos_time.xyz);
    let v = normalize(eye_cm - in.world_cm);
    let l = normalize(in.light_dir + vec3<f32>(0.0, 0.0, 1e-4));
    let roughness = clamp(s.roughness, 0.02, 1.0);
    let a2 = pow(roughness, 4.0);
    let f0 = vec3<f32>(0.08 * s.specular);
    let nol = saturate(dot(n, l));
    let nov = saturate(abs(dot(n, v)) + 1e-5);
    let h = normalize(v + l);
    let noh = saturate(dot(n, h));
    let voh = saturate(dot(v, h));
    let specular = lava_d_ggx(a2, noh) * lava_vis_smith_joint_approx(a2, nov, nol) * lava_f_schlick(f0, voh);
    let direct = (base + LAVA_PI * specular) * in.directed * nol;
    let ambient = (base + lava_env_brdf_approx(f0, roughness, nov)) * in.ambient;
    return direct + ambient;
}

// Scene-linear radiance: lit surface + Emissive.
@fragment
fn lava_fragment(in: LavaVertexOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let s = lava_shade(in, front);
    return vec4<f32>(lava_lit(in, s) + s.emissive, 1.0);
}

// Authored-glow source: Emissive only (the bloom input of the replaced glow stages).
@fragment
fn lava_glow_fragment(in: LavaVertexOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let s = lava_shade(in, front);
    return vec4<f32>(s.emissive, 1.0);
}

// r_showtris lava bit: flat orange lines over the displaced mesh.
@fragment
fn lava_wire_fragment() -> @location(0) vec4<f32> {
    return select(vec4<f32>(1.0, 0.45, 0.0, 1.0), vec4<f32>(0.35, 1.0, 0.1, 1.0), FLUID_ACID);
}
