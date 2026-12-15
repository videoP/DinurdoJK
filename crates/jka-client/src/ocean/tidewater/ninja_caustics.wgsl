// r_tidewaterCaustics 1 (DinurdoJK): Fluid Ninja's lake caustics on Tidewater
// geometry below the camera pool's plane, multiplied into the resolved scene
// (as source_underwater.wgsl's r_lakeUnderwaterCaustics, sim off). Positions
// are Tidewater metres (Y up, plane at 0); the Ninja function takes JKA cm.

struct Params {
    inverse_view_projection: mat4x4<f32>,
    camera: vec4<f32>, // xyz eye, metres; w gain (r_tidewaterNinjaCausticsGain)
    size: vec4<f32>,   // scene width, height, time (s), debug (r_tidewaterCaustics 2)
}

@group(0) @binding(0) var<uniform> params: Params;
@group(0) @binding(1) var scene_depth: DEPTH_TYPE;
// Fluid Ninja caustics volume (T_Caustics_Animated_02); W repeats.
@group(0) @binding(2) var caustics_volume: texture_3d<f32>;
@group(0) @binding(3) var repeat_linear: sampler;
@group(0) @binding(4) var wake_placeholder: texture_2d<f32>;
@group(0) @binding(5) var clamp_linear: sampler;

@vertex
fn vertex(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    let uv = vec2<f32>(f32((index << 1u) & 2u), f32(index & 2u));
    return vec4<f32>(uv * vec2<f32>(2.0, -2.0) + vec2<f32>(-1.0, 1.0), 0.0, 1.0);
}

@fragment
fn fragment(@builtin(position) clip: vec4<f32>) -> @location(0) vec4<f32> {
    let p = vec2<i32>(clip.xy);
    let depth = textureLoad(scene_depth, p, 0);
    // Reversed Z: nothing drawn (sky) is 0.
    let debug = params.size.w > 0.5;
    if depth <= 0.0 { return select(vec4<f32>(0.5), vec4<f32>(0.15, 0.15, 0.5, 1.0), debug); }
    let ndc = (vec2<f32>(p) + 0.5) / params.size.xy * vec2<f32>(2.0, -2.0) + vec2<f32>(-1.0, 1.0);
    let world_h = params.inverse_view_projection * vec4<f32>(ndc, depth, 1.0);
    let world = world_h.xyz / world_h.w;
    if world.y >= 0.0 { return select(vec4<f32>(0.5), vec4<f32>(0.15, 0.5, 0.15, 1.0), debug); }
    let distance = length(world - params.camera.xyz);
    let footprint = distance * 100.0 * 2.0 / params.size.y;
    let raw = ninja_lake_caustics(caustics_volume, repeat_linear, wake_placeholder, wake_placeholder,
        clamp_linear, vec2<f32>(0.5), false, vec2<f32>(world.x, -world.z) * 100.0,
        -world.y * 100.0, distance * 100.0, params.size.z,
        vec2<f32>(footprint, 0.0), vec2<f32>(0.0, footprint));
    // Host gain on the deviation from 1: the lake function's few-percent swing
    // vanishes under the open-ocean medium.
    // 2x modulate blend: the target gets 2 * output, so write k / 2 (k <= 2).
    let k = clamp(vec3<f32>(1.0) + (raw - vec3<f32>(1.0)) * params.camera.w, vec3<f32>(0.0), vec3<f32>(2.0));
    // Debug: red below the plane, the caustic factor's deviation from 1 amplified 8x
    // (bright red lines = caustics; flat red = factor ~1, nothing to see in mode 1).
    let amplified = clamp(vec3<f32>(1.0) + (k - vec3<f32>(1.0)) * 8.0, vec3<f32>(0.0), vec3<f32>(2.0));
    return select(vec4<f32>(k * 0.5, 1.0), vec4<f32>(vec3<f32>(1.0, 0.3, 0.3) * amplified * 0.5, 1.0), debug);
}
