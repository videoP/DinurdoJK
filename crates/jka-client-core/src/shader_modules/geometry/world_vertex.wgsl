// Shared WGSL source fragments. Expanded at their original declaration positions by shader_source_codegen.rs.
// Sections may require declarations in the consumer; see shader_modules/README.md.

// @djk-section VertexIn
struct VertexIn {
    @location(0) position: vec3<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) lightmap_uv: vec2<f32>,
    @location(5) normal: vec3<f32>,
    @location(3) color: vec4<f32>,
    @location(4) static_ao: f32,
};
// @djk-endsection

// @djk-section autosprite_input
fn autosprite_input(original: VertexIn) -> VertexIn {
    var input = original;
    if (original.normal.z == -1337.0) {
        let right = normalize(vec3<f32>(
            camera.unjittered_view_proj[0].x,
            camera.unjittered_view_proj[1].x,
            camera.unjittered_view_proj[2].x));
        let up = normalize(vec3<f32>(
            camera.unjittered_view_proj[0].y,
            camera.unjittered_view_proj[1].y,
            camera.unjittered_view_proj[2].y));
        input.position = original.position + right * original.normal.x + up * original.normal.y;
        input.normal = -normalize(camera.camera_forward.xyz);
    }
    return input;
}

fn billboard_oct_decode(e: vec2<f32>) -> vec3<f32> {
    var n = vec3<f32>(e, 1.0 - abs(e.x) - abs(e.y));
    if (n.z < 0.0) {
        n.x = (1.0 - abs(e.y)) * select(-1.0, 1.0, e.x >= 0.0);
        n.y = (1.0 - abs(e.x)) * select(-1.0, 1.0, e.y >= 0.0);
    }
    return normalize(n);
}

fn autosprite2_input(original: VertexIn) -> VertexIn {
    var input = original;
    var major = original.normal;
    var half_width = original.lightmap_uv.x;
    var prepared = original.lightmap_uv.y == -1337.0;
    // Lightmapped quads preserve their actual UVs: the long axis is oct-packed
    // into normal.xy and signed half-width into normal.z + 8192.
    if (!prepared && original.normal.z > 2048.0) {
        major = billboard_oct_decode(original.normal.xy);
        half_width = original.normal.z - 8192.0;
        prepared = true;
    }
    if (prepared) {
        let minor = cross(major, camera.camera_forward.xyz);
        let length_sq = dot(minor, minor);
        if (length_sq > 0.000001) {
            input.position = original.position + minor * (half_width * inverseSqrt(length_sq));
            input.normal = normalize(cross(major, minor));
        } else {
            input.normal = normalize(major);
        }
    }
    return input;
}
// @djk-endsection

// @djk-section moved_shader_input
fn moved_shader_input(original: VertexIn) -> VertexIn {
    var input = original;
    let scale = wave_value(material.wave_funcs.z, material.deform_move_wave, shader_stage_time());
    input.position += material.deform_move_vector.xyz * scale;
    return input;
}
// @djk-endsection

// @djk-section VertexIn_2
struct VertexIn {
    @location(0) position: vec3<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) lightmap_uv: vec2<f32>,
    @location(5) normal: vec3<f32>,
    @location(3) color: vec4<f32>,
};
// @djk-endsection

// @djk-section world_specular_alpha
// TaystJK rd-vanilla RB_CalcSpecularAlpha: the legacy BSP light position
// (-960, 1980, 96) is converted from JKA XYZ to render-space [x,z,-y].
// Generate the byte-normalized fourth-power alpha at each vertex, then interpolate.
fn world_specular_alpha(position: vec3<f32>, normal: vec3<f32>, viewer: vec3<f32>) -> f32 {
    let light_delta = vec3<f32>(-960.0, 96.0, -1980.0) - position;
    let view_delta = viewer - position;
    let light = light_delta * inverseSqrt(max(dot(light_delta, light_delta), 1e-12));
    let view = view_delta * inverseSqrt(max(dot(view_delta, view_delta), 1e-12));
    let n = normal * inverseSqrt(max(dot(normal, normal), 1e-12));
    let reflected = 2.0 * dot(n, light) * n - light;
    let l = clamp(dot(reflected, view), 0.0, 1.0);
    let l2 = l * l;
    return floor(l2 * l2 * 255.0) / 255.0;
}
// @djk-endsection
