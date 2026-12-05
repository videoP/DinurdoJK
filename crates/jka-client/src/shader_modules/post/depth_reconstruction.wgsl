// Shared WGSL source fragments. Expanded at their original declaration positions by shader_source_codegen.rs.
// Sections may require declarations in the consumer; see shader_modules/README.md.

// @djk-section world_ray
fn world_ray(uv: vec2<f32>) -> vec3<f32> {
    // Reversed-Z: unproject on the far plane (see post.wgsl world_ray).
    let ndc = vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.0, 1.0);
    var world_far = settings.inv_view_proj * ndc;
    world_far = world_far / max(abs(world_far.w), 1e-6);
    return normalize(world_far.xyz - settings.camera_pos_time.xyz);
}
// @djk-endsection

// @djk-section scene
fn scene(uv: vec2<f32>) -> vec3<f32> {
    return textureSample(
        scene_texture,
        scene_sampler,
        clamp(uv, vec2<f32>(0.0), vec2<f32>(1.0))
    ).rgb;
}
// @djk-endsection

// @djk-section depth_at_pixel
fn depth_at_pixel(pixel: vec2<i32>) -> f32 {
    let dims = textureDimensions(linear_depth_texture);
    let max_pixel = vec2<i32>(i32(dims.x) - 1, i32(dims.y) - 1);
    return textureLoad(linear_depth_texture, clamp(pixel, vec2<i32>(0), max_pixel), 0).x;
}

fn depth_at_uv(uv: vec2<f32>) -> f32 {
    let dims = textureDimensions(linear_depth_texture);
    let dims_f = vec2<f32>(f32(dims.x), f32(dims.y));
    let pixel = vec2<i32>(
        i32(clamp(uv.x, 0.0, 0.999999) * dims_f.x),
        i32(clamp(uv.y, 0.0, 0.999999) * dims_f.y)
    );
    return depth_at_pixel(pixel);
}
// @djk-endsection

// @djk-section valid_depth
fn valid_depth(depth: f32) -> bool {
    return depth > 0.0 && depth < 999999.0;
}
// @djk-endsection

// @djk-section world_position
fn world_position(uv: vec2<f32>, depth: f32) -> vec3<f32> {
    return settings.camera_pos_time.xyz + world_ray(uv) * depth;
}
// @djk-endsection

// @djk-section project_uv
fn project_uv(world: vec3<f32>) -> vec3<f32> {
    let clip = settings.view_proj * vec4<f32>(world, 1.0);
    if (clip.w <= 1e-5) {
        return vec3<f32>(-10.0, -10.0, -1.0);
    }
    let ndc = clip.xyz / clip.w;
    return vec3<f32>(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5, ndc.z);
}
// @djk-endsection

// @djk-section previous_uv
fn previous_uv(world: vec3<f32>) -> vec3<f32> {
    let clip = settings.prev_view_proj * vec4<f32>(world, 1.0);
    if (clip.w <= 1e-5) {
        return vec3<f32>(-1.0, -1.0, -1.0);
    }
    let ndc = clip.xyz / clip.w;
    return vec3<f32>(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5, ndc.z);
}
// @djk-endsection
