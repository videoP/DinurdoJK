// Mesh, bindings and optics inputs shared by the Fluid Ninja ocean surfaces
// (Coast, Ocean2) and their whirlpool funnel. The private Ninja materials own
// the displacement and the surface attributes; nothing here adds waves.
//
// The vertex stage places the patches of cdlod.rs, as cdlod.slang does for the
// other waters, without their extra levels of detail.
#import naval::camera::{camera, world_to_clip, curved}
#import naval_ocean::sky_environment::{SkyEnvironment, env_radiance, env_irradiance}
#import naval_ocean::screen_reflection::screen_space_reflection

const CDLOD_LEVELS: u32 = 10u;
struct NinjaSurface {
    // Per level of detail: where it starts to morph, 1 / the span, its vertex spacing (m).
    lod: array<vec4<f32>, CDLOD_LEVELS>,
    // rgb: fog colour, w: fog depth (m).
    fog_color: vec4<f32>,
    // x: fog mode (0 none, 1 authored global, 2 manual), y: distance scale.
    fog: vec4<f32>,
    // x: -1 no reflections, 0 sky only, 1 traced over the sky; y the longest ray (m).
    reflections: vec4<f32>,
}
@group(1) @binding(0) var<uniform> surface: NinjaSurface;
// The opaque scene behind the sea (colour and reversed depth).
@group(1) @binding(3) var scene_color: texture_2d<f32>;
@group(1) @binding(4) var scene_depth: texture_depth_2d;
@group(1) @binding(8) var scene_sampler: sampler;
@group(2) @binding(0) var sky_atlas: texture_2d<f32>;
@group(2) @binding(1) var sky_sampler: sampler;
@group(2) @binding(2) var<uniform> sky_env: SkyEnvironment;

// Screen-space reflection steps along the clipped ray.
const REFLECTION_STEPS: i32 = #REFLECTION_STEPS;
// The trace follows the ray this many roughness deviations below the mirror one.
const TRACE_BELOW: f32 = 1.0;
// Host calibration, not a UE term: this sky's sun and irradiance are ~4x brighter than the light
// JKA's baked lightmaps put on a beach. UE lights sand and water with one model, so its deep-water
// in-scatter is .26x the dry-sand luminance (PIE linear capture, tools/coast/capture_coast_light.py),
// i.e. in-scattered light ~.85x the sand's; unscaled, ours was 1.9x (costadelsol, -3268 8172 6730).
// The diffuse terms (in-scatter, BaseColor x Opacity) take the scene's scale; reflections and specular
// keep the sky's.
const NINJA_SCENE_LIGHT: f32 = 0.25;
// Water past the far plane keeps this share of the near plane's depth, divided by its distance: behind
// everything the far plane holds, before the sky (Tidewater's TW_HORIZON_CLIP_Z_SCALE).
const BEYOND_DEPTH: f32 = 0.001;

struct VertexIn {
    // Position in the patch, 0..1 (xz).
    @location(0) grid: vec3<f32>,
    // The patch: xy its corner (m), z its size, w its level + 8; w < 0: a plain rectangle, its depth.
    @location(1) node: vec4<f32>,
}

struct VertexOut {
    @builtin(position) clip: vec4<f32>,
    // Undisplaced native xz.
    @location(0) grid: vec2<f32>,
    // Displaced native position (plane-relative metres, y up).
    @location(1) world: vec3<f32>,
}

// cdlod.slang cdlodPlace: xy the vertex, z its spacing.
fn cdlod_place(node: vec4<f32>, grid: vec2<f32>) -> vec3<f32> {
    if node.w < 0.0 { return vec3<f32>(node.xy + grid * vec2<f32>(node.z, -node.w), node.z); }
    let first = u32((i32(node.w) & 31) - 8);
    let h = surface.lod[first].z;
    var w = floor(round(node.xy / h * 64.0) / 64.0 + grid * node.z / h + 1.0 / 256.0) * h;
    var spacing = h;
    for (var j = first; j < CDLOD_LEVELS; j++) {
        let m = surface.lod[j];
        let k = clamp((length(camera.position - vec3<f32>(w.x, 0.0, w.y)) - m.x) * m.y, 0.0, 1.0);
        spacing = m.z * (k + 1.0);
        if k <= 0.0 { break; }
        let cell = round(w / m.z);
        w = (cell - fract(cell * 0.5) * 2.0 * k) * m.z;
        // A partly collapsed level leaves every coarser level uncollapsed.
        if k < 1.0 { break; }
    }
    return vec3<f32>(w, spacing);
}

@vertex
fn vertex(input: VertexIn) -> VertexOut {
    let placed = cdlod_place(input.node, input.grid.xz);
    let grid = placed.xy;
    let world = vec3<f32>(grid.x, 0.0, grid.y) + ninja_displacement(grid, placed.z);
    var output: VertexOut;
    output.clip = world_to_clip(world);
    if output.clip.w > 0.0 { output.clip.z = max(output.clip.z, camera.near * BEYOND_DEPTH); }
    output.grid = grid;
    output.world = world;
    return output;
}

// Column behind open-sea pixels (sky / no receiver), UE cm: opaque, finite so
// behind_z and exp() stay well defined.
const NINJA_OPEN_DEEP_CM: f32 = 1.0e6;
struct NinjaBehind { depth: f32, weights: vec4<f32>, received: bool }
// Scene depth behind the water at `screen` (UE cm). Sky (cleared reversed-Z
// depth) is not a receiver: an open-sea column;
// linearised it read as a floor on the far plane and the sky showed through
// as a cyan band at a fixed view depth. When every texel lies in front of the
// water (sky walls with water continued past them) it is open sea too.
fn ninja_behind(screen: vec2<f32>, size: vec2<f32>, pixel_depth: f32, open_deep: f32) -> NinjaBehind {
    let raw = textureGather(scene_depth, scene_sampler, screen);
    let linear = select(100.0 * camera.near * camera.far / (raw * (camera.far - camera.near) + camera.near),
        vec4<f32>(open_deep), raw <= vec4<f32>(0.0));
    let gathered = river_slw_bilateral(screen, size, linear, vec4<f32>(1.0), pixel_depth, 0.0);
    let weights = gathered.weights * gathered.refraction_mask;
    let received = dot(weights, vec4<f32>(1.0)) > 0.0;
    return NinjaBehind(select(open_deep, gathered.scene_depth, received), weights, received);
}
