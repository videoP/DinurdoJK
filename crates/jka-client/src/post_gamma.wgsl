struct GammaSettings {
    values: vec4<f32>, // gamma, LUT strength, vignette, manual exposure EV
    flags: vec4<f32>, // x: HDR scene, y: LUT headroom, z: output overbright, w: JK2 SDR LUT mode
    ponlai: vec4<f32>, // x: 1 applies Ponlai's frame grade
    ponlai_grade: array<vec4<f32>, 14>, // post.wgsl PostSettings.ponlai_grade layout
};

@group(0) @binding(0) var scene_texture: texture_2d<f32>;
@group(0) @binding(1) var scene_sampler: sampler;
@group(0) @binding(2) var<uniform> settings: GammaSettings;
@group(0) @binding(3) var color_lut_texture: texture_3d<f32>;
@group(0) @binding(4) var color_lut_sampler: sampler;
@group(0) @binding(5) var jk2_gamma_lut: texture_2d<f32>;
// Ponlai's display-grade colour LUT (vendor/ponlai/grade.rgba16f).
@group(0) @binding(6) var ponlai_grade_lut: texture_3d<f32>;
const JK2_GAMMA_LUT_SIZE: f32 = 1024.0;

fn jk2_gamma_lut_rgb(linear: vec3<f32>) -> vec3<f32> {
    let uv = (sqrt(clamp(linear, vec3<f32>(0.0), vec3<f32>(1.0))) * (JK2_GAMMA_LUT_SIZE - 1.0) + vec3<f32>(0.5)) / JK2_GAMMA_LUT_SIZE;
    return vec3<f32>(
        textureSampleLevel(jk2_gamma_lut, color_lut_sampler, vec2<f32>(uv.r, 0.5), 0.0).r,
        textureSampleLevel(jk2_gamma_lut, color_lut_sampler, vec2<f32>(uv.g, 0.5), 0.0).r,
        textureSampleLevel(jk2_gamma_lut, color_lut_sampler, vec2<f32>(uv.b, 0.5), 0.0).r
    );
}

const COLOR_LUT_SIZE: f32 = 33.0;

// Ponlai's display grade (r_ponlaiFrameGrade), the same function as post.wgsl `ponlai_frame_grade`
// (tone mapping 6), so the compact pass grades the frame without the full post shader.
fn ponlai_grade_desaturate(rgb: vec3<f32>) -> vec3<f32> {
    let g = settings.ponlai_grade;
    let balance = mat3x3<f32>(g[0].xyz, g[1].xyz, g[2].xyz);
    let b = balance * rgb;
    let cool = smoothstep(g[3].z, g[3].w, (b.z - b.x) / max(max(max(b.x, b.y), b.z) - min(min(b.x, b.y), b.z), 0.000001));
    return rgb + (vec3<f32>(dot(rgb, vec3<f32>(0.2126, 0.7152, 0.0722))) - rgb) * (g[3].x * mix(1.0, cool, g[3].y));
}

fn ponlai_frame_grade(input: vec3<f32>) -> vec3<f32> {
    let g = settings.ponlai_grade;
    let luma = vec3<f32>(0.2126, 0.7152, 0.0722);
    var rgb = ponlai_grade_desaturate(max(input, vec3<f32>(0.0)));
    rgb *= exp2(min(log2(max(dot(rgb, luma), 0.000001)) - log2(g[12].x), 0.0) * g[12].y);
    let tone_in = mat3x3<f32>(g[4].xyz, g[5].xyz, g[6].xyz);
    let tone_out = mat3x3<f32>(g[7].xyz, g[8].xyz, g[9].xyz);
    let x = max(tone_in * rgb, vec3<f32>(0.0));
    let n = g[10];
    let d = g[11];
    let curve = clamp((((x * n.x + vec3<f32>(n.y)) * x + vec3<f32>(n.z)) * x) / ((((x * d.x + vec3<f32>(d.y)) * x + vec3<f32>(d.z)) * x) + vec3<f32>(1.0)), vec3<f32>(0.0), vec3<f32>(1.0));
    let y = clamp(tone_out * curve, vec3<f32>(0.0), vec3<f32>(1.0));
    let graded = textureSampleLevel(ponlai_grade_lut, color_lut_sampler, sqrt(max(y, vec3<f32>(0.0))) * 0.96875 + vec3<f32>(0.015625), 0.0).rgb;
    rgb = graded * graded;
    let l = dot(rgb, luma);
    rgb = mix(rgb, vec3<f32>(l), g[13].x * smoothstep(g[13].y, g[13].z, l) * g[12].z);
    rgb = clamp(rgb, vec3<f32>(0.0), vec3<f32>(1.0));
    let code = mix(rgb * 4.5, pow(max(rgb, vec3<f32>(0.018)), vec3<f32>(0.45)) * 1.099 - vec3<f32>(0.099), step(vec3<f32>(0.018), rgb));
    return select(pow((code + vec3<f32>(0.055)) / 1.055, vec3<f32>(2.4)), code / 12.92, code <= vec3<f32>(0.04045));
}

// @djk-include post/fullscreen.wgsl#VertexOut

@vertex
// @djk-include post/fullscreen.wgsl#vs_main

// Legacy OpenGL enables GL_DITHER by default before converting fragment colors
// to a fixed-point framebuffer. WGPU exposes no equivalent raster state, so do
// a tiny deterministic ordered dither immediately before the 8-bit sRGB
// presentation target. The amplitude approximates one sRGB code step in linear
// space from scene luminance; using one scalar offset preserves neutral fog hues.
// @djk-include post/color.wgsl#output_dither_srgb8

fn apply_color_lut(color: vec3<f32>) -> vec3<f32> {
    let strength = clamp(settings.values.y, 0.0, 1.0);
    if (strength <= 0.001) {
        return color;
    }
    let scale = select(1.0, max(1.0, max(color.r, max(color.g, color.b))), settings.flags.y > 0.5);
    let input = clamp(color / scale, vec3<f32>(0.0), vec3<f32>(1.0));
    var coord_input = input;
    if (settings.flags.w > 1.5) {
        coord_input = sqrt(input);
    }
    let coord = (coord_input * (COLOR_LUT_SIZE - 1.0) + vec3<f32>(0.5)) / COLOR_LUT_SIZE;
    let graded = textureSample(color_lut_texture, color_lut_sampler, coord).rgb;
    return mix(color, graded * scale, strength);
}

@fragment
fn fs_main(input: VertexOut) -> @location(0) vec4<f32> {
    let color = textureSample(
        scene_texture,
        scene_sampler,
        clamp(input.uv, vec2<f32>(0.0), vec2<f32>(1.0))
    ).rgb;
    let gamma = max(settings.values.x, 0.05);
    var corrected = color * exp2(settings.values.w);
    if (settings.ponlai.x > 0.5) {
        corrected = ponlai_frame_grade(corrected);
    }
    // JK2MV applies gamma/overbright in encoded display space. Reproduce that
    // via a precomputed transfer lookup rather than six full-screen pow calls.
    // The CPU selects the transfer by output policy, not scene precision.
    // JKA and native HDR keep their existing linear-space presentation.
    let jk2_sdr = settings.flags.w > 0.5;
    if (!(jk2_sdr && settings.flags.w > 1.5)) {
        // If the grading cube contains JK2's transfer, skip this entirely.
        if (jk2_sdr && (abs(gamma - 1.0) > 0.001 || settings.flags.z > 0.5)) {
            corrected = jk2_gamma_lut_rgb(corrected);
        } else if (abs(gamma - 1.0) > 0.001) {
            corrected = pow(max(corrected, vec3<f32>(0.0)), vec3<f32>(1.0 / gamma));
        }
    }
    corrected = apply_color_lut(corrected);
    if (settings.values.z > 0.5) {
        let edge = smoothstep(0.28, 0.78, distance(input.uv, vec2<f32>(0.5)));
        corrected *= 1.0 - edge * 0.28;
    }
    // The JK2 SDR branch already applied the output shift before sRGB decode.
    // Keep OpenJK's existing linear output gain for JKA and native HDR.
    if (settings.flags.z > 0.5 && !jk2_sdr) {
        corrected *= 2.0;
    }
    // Dither every SDR presentation; a float scene still quantizes at the
    // 8-bit swapchain. Only native HDR output (flags.y) skips it.
    if (settings.flags.y < 0.5) {
        corrected = output_dither_srgb8(corrected, input.position.xy);
    }
    return vec4<f32>(corrected, 1.0);
}
