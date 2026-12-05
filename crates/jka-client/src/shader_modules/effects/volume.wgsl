// Shared WGSL source fragments. Expanded at their original declaration positions by shader_source_codegen.rs.
// Sections may require declarations in the consumer; see shader_modules/README.md.

// @djk-section hv_max_steps
fn hv_max_steps() -> f32 { return 196.0; }
// @djk-endsection

// @djk-section hv_max_distance
fn hv_max_distance() -> f32 { return 30000.0 / HV_CM_PER_MAP_UNIT; }
// @djk-endsection

// @djk-section hv_box_axes
fn hv_box_axes() -> mat3x3<f32> {
    return mat3x3<f32>(vec3<f32>(1.0, 0.0, 0.0), vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(0.0, 0.0, 1.0));
}
// @djk-endsection
