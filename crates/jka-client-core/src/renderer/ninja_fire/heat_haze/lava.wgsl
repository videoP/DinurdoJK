// HeatHaze group 2 matches ninja_fire.wgsl. Only the hot-air mask differs.
// The shared lava/acid surface material expects a module-level fluid selector.
// This pass uses the molten lava variant, not the acid variant.
const FLUID_ACID: bool = false;

struct HazeUniform {
    params: vec4<f32>, // time, strength, inverse curl RMS, rise rate
    inv_size: vec4<f32>, // gather inverse size, scene inverse size
};
@group(2) @binding(0) var<uniform> haze: HazeUniform;
@group(2) @binding(1) var haze_source: texture_2d<f32>;
@group(2) @binding(2) var haze_curl: texture_3d<f32>;
@group(2) @binding(3) var haze_repeat: sampler;
@group(2) @binding(4) var haze_clamp: sampler;

struct Body {
    lo: vec4<f32>,
    hi: vec4<f32>,
    grid: vec4<f32>,
    dims: vec4<u32>,
};
struct Params {
    inv_view_proj: mat4x4<f32>,
    eye_height: vec4<f32>,
    count: vec4<u32>,
    bodies: array<Body, 16>,
};
// Binding 0 is the surface entry points' camera, unused by the haze.
@group(0) @binding(3) var<uniform> volume: Params;
@group(0) @binding(1) var<storage, read> exposure: array<f32>;
@group(0) @binding(2) var radial_depth: texture_2d<f32>;

@vertex
fn vertex_main(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let p = array(vec2<f32>(-1.0, -1.0), vec2<f32>(3.0, -1.0), vec2<f32>(-1.0, 3.0));
    return vec4<f32>(p[i], 0.0, 1.0);
}

fn ray_interval(eye: vec3<f32>, ray: vec3<f32>, b: Body) -> vec2<f32> {
    // Avoid NaNs for axis-aligned rays on the box faces.
    let safe_ray = select(ray, select(vec3<f32>(-1e-6), vec3<f32>(1e-6), ray >= vec3<f32>(0.0)), abs(ray) < vec3<f32>(1e-6));
    let a = (b.lo.xyz - eye) / safe_ray;
    let z = (b.hi.xyz - eye) / safe_ray;
    let lo = min(a, z);
    let hi = max(a, z);
    return vec2<f32>(max(max(lo.x, lo.y), lo.z), min(min(hi.x, hi.y), hi.z));
}

fn cell_weight(b: Body, c: vec2<i32>, h: f32) -> f32 {
    let dims = vec2<i32>(b.dims.xy);
    if (any(c < vec2<i32>(0)) || any(c >= dims)) { return 0.0; }
    let ceiling = exposure[b.dims.z + u32(c.y * dims.x + c.x)];
    // Negative cells are solid or capped. Blend weights, not ceiling heights,
    // so a high neighbouring ceiling cannot manufacture hot air under a cap.
    if (ceiling <= 0.0) { return 0.0; }
    return 1.0 - smoothstep(ceiling - 16.0, ceiling, h);
}

fn hot_air(b: Body, p: vec3<f32>) -> f32 {
    let h = p.y - b.grid.w;
    let g = (p.xz - b.grid.xy) / b.grid.z - vec2<f32>(0.5);
    let c = vec2<i32>(floor(g));
    let f = fract(g);
    let a = mix(cell_weight(b, c, h), cell_weight(b, c + vec2<i32>(1, 0), h), f.x);
    let z = mix(cell_weight(b, c + vec2<i32>(0, 1), h), cell_weight(b, c + vec2<i32>(1, 1), h), f.x);
    // Protect the visible lava surface: hot-air distortion ramps in above
    // the sheet, peaks in the lower-middle air, then fades into the sky.
    let height = h / max(volume.eye_height.w, 1.0);
    return mix(a, z, f.y) * smoothstep(0.025, 0.25, height)
        * (1.0 - smoothstep(0.35, 1.0, height));
}

@fragment
fn gather_main(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let debug = volume.count.y;
    // Independent of ray, material, depth and curl: confirms gather/resolve.
    if (debug == 5u) { return vec4<f32>(0.0, 2.0, 2.0, 0.65); }
    let uv = position.xy * haze.inv_size.xy;
    let pixel = vec2<i32>(position.xy);
    let depth = textureLoad(radial_depth, pixel, 0).r;
    let eye = volume.eye_height.xyz;
    // A point at an interior clip depth works with finite/infinite reverse Z.
    let clip = vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.5, 1.0);
    let world = volume.inv_view_proj * clip;
    let ray = normalize(world.xyz / world.w - eye);
    var strongest = 0.0;
    var sample_distance = 0.0;
    var near_distance = 0.0;
    var source_plane = eye.y;
    for (var i = 0u; i < volume.count.x; i += 1u) {
        let b = volume.bodies[i];
        let interval = ray_interval(eye, ray, b);
        let start = max(interval.x, 0.0);
        let end = min(interval.y, depth);
        if (end <= start) { continue; }
        // Cheap bounded approximation, not a lit volumetric march. A grazing
        // ray is capped so the visible heat stays subtle over large lava lakes.
        // Sample the whole visible interval, not only its first 96 units.
        // At grazing angles the old prefix often stayed in the almost-zero
        // top fade and never reached the hotter air nearer the surface.
        let span = end - start;
        let step = span / 6.0;
        var weight = 0.0;
        var distance_sum = 0.0;
        var first = end;
        for (var j = 0u; j < 6u; j += 1u) {
            let t = start + (f32(j) + 0.5) * step;
            let w = hot_air(b, eye + ray * t);
            weight += w;
            distance_sum += w * t;
            if (w > 0.01) { first = min(first, t); }
        }
        // A short, genuinely hot column is sufficient for visible refraction.
        let mask = clamp((weight / 6.0) * min(span, 96.0) / 40.0, 0.0, 1.0);
        if (mask > strongest && weight > 0.001) {
            strongest = mask;
            sample_distance = distance_sum / weight;
            near_distance = first;
            source_plane = b.grid.w;
        }
    }
    if (debug == 1u) {
        if (strongest <= 0.001) { discard; }
        return vec4<f32>(0.0, 3.0, 0.0, clamp(0.2 + strongest, 0.0, 0.95));
    }
    let p = eye + ray * sample_distance;
    // Project the representative hot-air sample down to its molten source.
    // Use the *same* animated material/flow uniforms and textures as lava.
    // Sample in uniform control flow (the flow map uses implicit derivatives).
    // The authored plane is a horizontal approximation to the displaced mesh.
    let source = lava_ue_cm(vec3<f32>(p.x, source_plane, p.z));
    let activity = lava_activity(source);
    let surface = lava_shade_at(source + vec3<f32>(0.0, 0.0, activity.x),
        activity.yz * 40.0, activity.yz, true);
    let molten = saturate(surface.emissive.r / (NINJA_LAVA_COLOR2.r * NINJA_LAVA_EMISSIVE_MULT));
    // Only the brightest molten regions emit appreciable haze; dark crust
    // is untouched. A soft threshold avoids flickering as the material moves.
    // Raw HDR emissive can be far below its theoretical maximum and still
    // appear bright after tone mapping. Keep zero-emissive crust excluded.
    let heat = smoothstep(0.025, 0.22, molten);
    if (debug == 2u) {
        if (strongest <= 0.001) { discard; }
        return vec4<f32>(2.0 * (1.0 - heat), 3.0 * heat, 0.0, 0.8);
    }
    if (debug != 3u) { strongest *= heat; }
    if (strongest < 0.004) { discard; }
    let t = haze.params.x;
    // Same normalized, tiling curl field as fire, anchored in the hot air.
    let curl_uv = p / 96.0 - vec3<f32>(0.0, haze.params.w * t, -0.25 * t);
    let curl = clamp(textureSampleLevel(haze_curl, haze_repeat, curl_uv, 0.0).xy * haze.params.z,
        vec2<f32>(-1.5), vec2<f32>(1.5));
    let aspect = haze.inv_size.x / haze.inv_size.y;
    // Coverage is applied once, in the resolve alpha below. Multiplying
    // offset by it as well makes thin columns and molten edges vanish (mask^2).
    // Screen-space angular distortion with a slow distance fade, rather than
    // a 1/distance offset that becomes subpixel over the far lava.
    let distance_fade = mix(1.0, 0.45, smoothstep(128.0, 2048.0, sample_distance));
    let amplitude = haze.params.y * 0.005 * distance_fade;
    // Retain the old absolute diagnostic amplitude even as normal haze weakens.
    let debug_amplitude = 0.030 * distance_fade;
    let offset = curl * vec2<f32>(aspect, 1.0)
        * select(amplitude, debug_amplitude, debug == 3u || debug == 4u);
    let size = vec2<i32>(textureDimensions(radial_depth));
    let moved = clamp(vec2<i32>((uv + offset) * vec2<f32>(size)), vec2<i32>(0), size - vec2<i32>(1));
    // As with fire, do not pull foreground geometry into the refraction.
    let valid = textureLoad(radial_depth, moved, 0).r >= near_distance;
    if (!valid) { discard; }
    let color = textureSampleLevel(haze_source, haze_clamp, uv + offset, 0.0).rgb;
    // Keep the ordinary effect local and modest; diagnostic modes make it
    // intentionally unmistakable without changing the default coverage.
    let opacity = select(strongest * 0.50, min(strongest * 2.0, 1.0), debug == 3u || debug == 4u);
    return vec4<f32>(color, opacity);
}

@fragment
fn apply_main(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let gathered = textureSampleLevel(haze_source, haze_clamp, position.xy * haze.inv_size.zw, 0.0);
    if (gathered.a < 0.004) { discard; }
    return gathered;
}
