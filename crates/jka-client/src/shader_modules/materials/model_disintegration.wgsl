// Shared WGSL source fragments. Expanded at their original declaration positions by shader_source_codegen.rs.
// Sections may require declarations in the consumer; see shader_modules/README.md.

// @djk-section is_disintegration
fn is_disintegration(tag: f32) -> bool {
    return (tag >= -22.01 && tag <= -20.99)
        || (tag >= -20.01 && tag <= -18.99);
}

fn disintegration_threshold2(tag: f32) -> f32 {
    let progress = select(tag + 22.0, tag + 20.0, tag > -20.5);
    let radius = clamp(progress, 0.0, 1.0) * 1500.0 * 0.045;
    return radius * radius;
}

fn disintegration_keep(tag: f32, world: vec3<f32>, hit: vec3<f32>) -> bool {
    let diff = hit - world;
    return dot(diff, diff) >= disintegration_threshold2(tag);
}

// RF_DISINTEGRATE1: surviving skinned body, progressively charred in the
// original squared-distance bands (+60, +150, +180).
fn disintegration_body_color(
    color: vec4<f32>, tag: f32, world: vec3<f32>, hit: vec3<f32>,
) -> vec4<f32> {
    let diff = hit - world;
    let d2 = dot(diff, diff);
    let threshold2 = disintegration_threshold2(tag);
    if (d2 < threshold2) { discard; }
    var shade = 1.0;
    if (d2 < threshold2 + 60.0) {
        shade = 0.0;
    } else if (d2 < threshold2 + 150.0) {
        shade = 111.0 / 255.0;
    } else if (d2 < threshold2 + 180.0) {
        shade = 175.0 / 255.0;
    }
    return vec4<f32>(color.rgb * shade, 1.0);
}

// RF_DISINTEGRATE2: TaystJK's burn material is drawn wherever the expanding
// disintegration front has not yet consumed the surface.
fn disintegration_burn_color(
    color: vec4<f32>, tag: f32, world: vec3<f32>, hit: vec3<f32>,
) -> vec4<f32> {
    if (!disintegration_keep(tag, world, hit)) { discard; }
    return vec4<f32>(color.rgb, clamp(color.a, 0.0, 1.0));
}
// @djk-endsection
