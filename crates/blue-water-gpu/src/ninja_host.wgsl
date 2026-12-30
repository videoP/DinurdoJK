// Mesh, bindings and optics inputs shared by the Fluid Ninja ocean surfaces
// (Coast, Ocean2) and their whirlpool funnel. The private Ninja materials own
// the displacement and the surface attributes; nothing here adds waves.
//
// The vertex stage is the camera-centred clipmap of
// vendor/blue-water-sea-and-sky/ocean/shaders/surface.wgsl (MIT, Bill Yang):
// its snapping, geomorph and far-plane guard, without that ocean's waves.
#import naval::camera::{camera, world_to_clip, curved}
#import naval_ocean::sky_environment::{SkyEnvironment, env_radiance, env_irradiance}
#import naval_ocean::screen_reflection::screen_space_reflection

struct NinjaSurface {
    // Per clipmap level: xy snapped centre, z cell (m), w 1 / cell.
    frames: array<vec4<f32>, 10>,
    // x: segments per level edge, y: levels, zw: the clipmap's centre (x, z).
    clipmap: vec4<f32>,
    // x: the finest level drawn, y: how far it has morphed onto the next.
    detail: vec4<f32>,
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
const SKIRT_ROWS: f32 = 6.0;
// The share of the far plane water beyond it is drawn at.
const BEYOND_DEPTH: f32 = 0.995;

struct VertexIn {
    // Lattice position (x, z) in the level's frame, metres at unit cell.
    @location(0) position: vec2<f32>,
    // x: clipmap level (levels and up for the horizon ring), y: the horizon ring's vertex spacing (m).
    @location(1) level: vec2<f32>,
}

struct VertexOut {
    @builtin(position) clip: vec4<f32>,
    // Undisplaced native xz.
    @location(0) grid: vec2<f32>,
    // Displaced native position (plane-relative metres, y up).
    @location(1) world: vec3<f32>,
}

fn floor_mod(x: vec2<f32>, y: f32) -> vec2<f32> {
    return x - y * floor(x / y);
}

@vertex
fn vertex(input: VertexIn) -> VertexOut {
    let levels = i32(surface.clipmap.y);
    let segments = surface.clipmap.x;
    let level = i32(clamp(input.level.x, 0.0, f32(levels - 1)));
    let horizon = input.level.x > f32(levels) - 0.5;
    let frame = surface.frames[level];
    let finer = surface.frames[max(level - 1, 0)];
    let cell = frame.z;
    // Multiplying by the exact reciprocal keeps the lattice arithmetic exact.
    let lattice = input.position * frame.w;
    // A ring's inner edge sits on the finer level's outer edge, wherever that level snapped.
    let inner = max(abs(lattice.x), abs(lattice.y)) <= segments / 4.0 && level > 0 && !horizon;
    let index = lattice + select(vec2<f32>(0.0), (finer.xy - frame.xy) * frame.w, inner);
    let snapped = frame.xy + index * cell;
    // Geomorph by true distance from the centre; the outer row is always fully morphed. The finest level drawn
    // also morphs as a whole as the view draws back.
    let reach = max(abs(snapped.x - surface.clipmap.z), abs(snapped.y - surface.clipmap.w)) / (cell * (segments / 2.0));
    let receding = select(0.0, surface.detail.y, level == i32(surface.detail.x));
    let morph = select(max(smoothstep(0.6, 0.85, reach), receding), 0.0, horizon);
    let grid = snapped - floor_mod(index, 2.0) * morph * cell;
    let spacing = select(cell * (morph + 1.0), input.level.y, horizon);
    let world = vec3<f32>(grid.x, 0.0, grid.y) + ninja_displacement(grid, spacing);
    var output: VertexOut;
    output.clip = world_to_clip(world);
    // Water beyond the far plane is drawn along its own line of sight just inside it, each skirt row
    // behind the one before: it covers the pixels it would, behind what the far plane holds.
    let skirt = max(input.level.x - f32(levels), 0.0);
    let line = curved(world) - camera.position;
    let limit = camera.far * (BEYOND_DEPTH + (0.9995 - BEYOND_DEPTH) * skirt / SKIRT_ROWS);
    if length(line) > limit {
        output.clip = camera.view_projection * vec4<f32>(camera.position + line * (limit / length(line)), 1.0);
    }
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
