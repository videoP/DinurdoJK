// MSAA form of ssr_visibility.wgsl.
//
// Resolve the closest covered reverse-Z sample after the complete opaque scene
// has rendered. The post/SSR shaders reconstruct world-space distance from this
// value and compare it with the BSP linear-depth prepass.

@group(0) @binding(0) var scene_depth: texture_depth_multisampled_2d;
@group(0) @binding(1) var prepass_depth: texture_depth_2d;

// @djk-include post/fullscreen.wgsl#VertexOut

@vertex
// @djk-include post/fullscreen.wgsl#vs_main

@fragment
fn fs_main(input: VertexOut) -> @location(0) f32 {
    let dims = textureDimensions(scene_depth);
    let dims_f = vec2<f32>(f32(dims.x), f32(dims.y));
    let maximum = vec2<i32>(i32(dims.x) - 1, i32(dims.y) - 1);
    let pixel = clamp(
        vec2<i32>(
            i32(clamp(input.uv.x, 0.0, 0.999999) * dims_f.x),
            i32(clamp(input.uv.y, 0.0, 0.999999) * dims_f.y)
        ),
        vec2<i32>(0),
        maximum
    );

    var nearest_depth = 0.0;
    let sample_count = textureNumSamples(scene_depth);
    for (var sample = 0u; sample < sample_count; sample = sample + 1u) {
        nearest_depth = max(nearest_depth, textureLoad(scene_depth, pixel, i32(sample)));
    }
    return nearest_depth;
}
