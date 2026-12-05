// Full-resolution resolved scene depth used by SSR.
//
// The linear-depth prepass holds BSP and depth-writing entities, but not grass,
// promoted ocean or other main-pass-only depth writers. SSR resolves the final
// depth here to reject reflections under those. Fog does not use this.

@group(0) @binding(0) var scene_depth: texture_depth_2d;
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
    return max(textureLoad(scene_depth, pixel, 0), 0.0);
}
