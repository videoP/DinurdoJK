struct CameraUniform {
    view_proj: mat4x4<f32>,
    camera_pos_time: vec4<f32>,
};

@group(0) @binding(0)
var<uniform> camera: CameraUniform;

// @djk-include diagnostics/geometry.wgsl#VsIn

@vertex
// @djk-include diagnostics/geometry.wgsl#vs_main

@fragment
fn fs_main() -> @location(0) vec4<f32> {
    return vec4<f32>(1.0, 0.72, 0.10, 0.28);
}
