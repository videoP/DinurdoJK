// Shared WGSL source fragments. Expanded at their original declaration positions by shader_source_codegen.rs.
// Sections may require declarations in the consumer; see shader_modules/README.md.

// @djk-section VsIn
struct VsIn {
    @location(0) position: vec3<f32>,
};

struct VsOut {
    @builtin(position) position: vec4<f32>,
};
// @djk-endsection

// @djk-section vs_main
fn vs_main(input: VsIn) -> VsOut {
    var out: VsOut;
    out.position = camera.view_proj * vec4<f32>(input.position, 1.0);
    return out;
}
// @djk-endsection
