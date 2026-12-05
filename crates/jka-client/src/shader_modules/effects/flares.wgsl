// Shared WGSL source fragments. Expanded at their original declaration positions by shader_source_codegen.rs.
// Sections may require declarations in the consumer; see shader_modules/README.md.

// @djk-section Flare
struct Flare {
    origin_radius: vec4<f32>,
    color: vec4<f32>,
    normal: vec4<f32>,
    fog: vec4<f32>,
};
struct FlareState {
    visible: u32,
    last_frame: u32,
    fade_start: f32,
    pad: f32,
};
// @djk-endsection
