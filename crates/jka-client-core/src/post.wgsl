@group(0) @binding(0) var scene_texture: texture_2d<f32>;
@group(0) @binding(1) var scene_sampler: sampler;
@group(0) @binding(2) var<uniform> settings: PostSettings;
@group(0) @binding(3) var linear_depth_texture: texture_2d<f32>;
@group(0) @binding(4) var history_texture: texture_2d<f32>;
@group(0) @binding(5) var<storage, read> integrated_fog: array<vec4<f32>>;
@group(0) @binding(6) var bloom_half_texture: texture_2d<f32>;
@group(0) @binding(7) var bloom_quarter_texture: texture_2d<f32>;
@group(0) @binding(8) var bloom_eighth_texture: texture_2d<f32>;
@group(0) @binding(9) var color_lut_texture: texture_3d<f32>;
@group(0) @binding(10) var color_lut_sampler: sampler;
@group(0) @binding(11) var ssao_history_texture: texture_2d<f32>;
@group(0) @binding(12) var ssr_history_texture: texture_2d<f32>;
@group(0) @binding(13) var ssr_depth_texture: texture_2d<f32>;
@group(0) @binding(14) var dof_horizontal_texture: texture_2d<f32>;
@group(0) @binding(15) var cloud_detail_texture: texture_3d<f32>;
@group(0) @binding(16) var cloud_noise_sampler: sampler;
@group(0) @binding(17) var cloud_transfer_texture: texture_2d<f32>;
@group(0) @binding(18) var rain_occlusion_height: texture_2d<f32>;
@group(0) @binding(19) var rain_haze_mask: texture_2d<f32>;
@group(0) @binding(20) var cloud_weather_texture: texture_2d<f32>;
@group(0) @binding(21) var taa_motion_vectors: texture_2d<f32>;
@group(0) @binding(22) var taa_depth: texture_depth_2d;
@group(0) @binding(23) var reflection_policy_texture: texture_2d<f32>;
struct AutoExposureState {
    exposure_ev: f32,
    average_luminance: f32,
    target_ev: f32,
    reserved: f32, // native night factor (zero for the host scene meter)
};
@group(0) @binding(24) var<storage, read> auto_exposure_state: AutoExposureState;
@group(0) @binding(25) var ssr_visibility_texture: texture_2d<f32>;
// misc_skyportal camera depth (reversed-Z). Only read while
// settings.cloud_foreground.w > 0; see portal_radial_depth.
@group(0) @binding(26) var portal_depth_texture: texture_depth_2d;
@group(0) @binding(27) var jk2_gamma_lut: texture_2d<f32>;
@group(0) @binding(28) var tess_inside_probe: texture_2d<f32>;
// Ponlai's display-grade colour LUT (vendor/ponlai/grade.rgba16f), tone mapping 6.
@group(0) @binding(29) var ponlai_grade_lut: texture_3d<f32>;
// Sparse march output, read only by fs_cloud_resolve. It lives in its own bind
// group because the march pipeline renders into this texture and so must not
// have it bound; per-entry-point reachability keeps group 1 out of that
// pipeline layout entirely.
@group(1) @binding(0) var cloud_march_texture: texture_2d<f32>;
@group(1) @binding(1) var tess_cached_depth: texture_2d<f32>;

const FROXEL_X: u32 = 80u;
const FROXEL_Y: u32 = 45u;
const FROXEL_Z: u32 = 48u;
const FROXEL_NEAR: f32 = 4.0;
const FROXEL_FAR: f32 = 16384.0;

// @djk-include post/fullscreen.wgsl#VertexOut

@vertex
// @djk-include post/fullscreen.wgsl#vs_main

// Legacy OpenGL enables GL_DITHER by default before converting fragment colors
// to a fixed-point framebuffer. WGPU exposes no equivalent raster state, so do
// a tiny deterministic ordered dither immediately before the 8-bit sRGB
// presentation target. The amplitude approximates one sRGB code step in linear
// space from scene luminance; using one scalar offset preserves neutral fog hues.
// @djk-include post/color.wgsl#output_dither_srgb8

// Both post paths consume the same JK2MV-style encoded gamma/overbright LUT.
// JK2 HDR Math Only also uses this transfer; JKA/native HDR remain linear.
fn output_gamma_color(linear: vec3<f32>, gamma: f32) -> vec3<f32> {
    if (settings.snow_haze.z > 1.5) {
        // The single grading cube already contains JK2 output gamma.
        return linear;
    }
    if (settings.snow_haze.z > 0.5 && (abs(gamma - 1.0) > 0.001 || settings.snow_haze.w > 0.5)) {
        let uv = (sqrt(clamp(linear, vec3<f32>(0.0), vec3<f32>(1.0))) * 1023.0 + vec3<f32>(0.5)) / 1024.0;
        return vec3<f32>(
            textureSampleLevel(jk2_gamma_lut, color_lut_sampler, vec2<f32>(uv.r, 0.5), 0.0).r,
            textureSampleLevel(jk2_gamma_lut, color_lut_sampler, vec2<f32>(uv.g, 0.5), 0.0).r,
            textureSampleLevel(jk2_gamma_lut, color_lut_sampler, vec2<f32>(uv.b, 0.5), 0.0).r
        );
    }
    return pow(max(linear, vec3<f32>(0.0)), vec3<f32>(1.0 / gamma));
}
fn post_overbright_gain(color: vec3<f32>) -> vec3<f32> {
    // JK2 SDR output gain was baked into the LUT before color grading.
    return select(color, color * 2.0,
                  settings.snow_haze.w > 0.5 && settings.snow_haze.z < 0.5);
}

// @djk-include post/color.wgsl#luminance

fn aces_fitted(x: vec3<f32>) -> vec3<f32> {
    let a = 2.51;
    let b = 0.03;
    let c = 2.43;
    let d = 0.59;
    let e = 0.14;
    return clamp(
        (x * (a * x + vec3<f32>(b))) / (x * (c * x + vec3<f32>(d)) + vec3<f32>(e)),
        vec3<f32>(0.0),
        vec3<f32>(1.0)
    );
}

// @djk-include post/depth_reconstruction.wgsl#scene
// BLUE_WATER_DISPLAY_LIBRARY

// Ponlai's display grade over the whole frame (tone mapping 6, r_ponlaiFrameGrade): the dome's
// sdr_grade (renderer/environment/ponlai/bsp_display.wgsl: display-grade.frag with LOCAL_TONE_ON
// false, display.tone 0, vignette 0, the original LUT and BT.709 transfer). The dome reaches it
// exposed (raw x 2^EV / 2^P) and ungraded. The BT.709 codes are what upstream shows; decode them
// so the engine's linear output steps and sRGB target reproduce them.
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

fn display_mapping(color: vec3<f32>) -> vec3<f32> {
    if (settings.color.y == 6.0) {
        return ponlai_frame_grade(color);
    }
    if (settings.color.y == 5.0) {
        return ninja_demo_film(color);
    }
    if (settings.color.y > 3.5) {
        return bw_agx(bw_display_grade(color, 1.0));
    }
    if (settings.color.y > 0.0 && settings.color.y < 2.0) {
        return mix(color, aces_fitted(color), settings.color.y);
    }
    return color;
}

// Published upstream display policy (docs/lighting.md, "Night readability").
// The clear-sky reference drives dusk; camera direction and cloud cover do not.
fn native_night_readability(color: vec3<f32>, depth: f32) -> vec3<f32> {
    let night = auto_exposure_state.reserved * settings.exposure_controls.y;
    if night <= 0.0 { return color; }
    var world = select(0.0,
        1.0 - smoothstep(1500.0, 12000.0, depth / 40.0), valid_depth(depth));
    // Open deep water and the underside must take the same near-world grade.
    if settings.underwater.x > -1e20 { world = 1.0; }
    let shadows = 1.0 - smoothstep(0.02, 0.2, luminance(color));
    return color * exp2(mix(-0.25, 1.25, world) * night * shadows);
}

fn native_night_scene(color: vec3<f32>, uv: vec2<f32>) -> vec3<f32> {
    if auto_exposure_state.reserved * settings.exposure_controls.y <= 0.0 { return color; }
    // Use completed depth: promoted water draws after the linear prepass.
    let dims = textureDimensions(ssr_visibility_texture);
    let pixel = vec2<i32>(uv * vec2<f32>(dims));
    return native_night_readability(color, resolved_scene_radial_depth(pixel));
}

fn display_scene(uv: vec2<f32>) -> vec3<f32> {
    var color = native_night_scene(scene(uv), uv)
        * exp2(settings.grain.w + (auto_exposure_state.exposure_ev * settings.exposure_controls.x));
    color = display_mapping(color);
    return pow(max(color, vec3<f32>(0.0)), vec3<f32>(1.0 / max(settings.color.x, 0.05)));
}

fn purple_fringe_color(uv: vec2<f32>, color: vec3<f32>) -> vec3<f32> {
    // Highlight/lens fringing rather than the usual radial RGB split. Keep this
    // deliberately optional: it costs two scene samples only when enabled.
    let strength = max(settings.film.y, 0.0);
    if (strength <= 0.001) {
        return color;
    }

    let luma = luminance(color);
    let gradient = vec2<f32>(dpdx(luma), dpdy(luma));
    let edge = length(gradient);
    let edge_dir = gradient / max(edge, 0.00001);
    let texel = vec2<f32>(
        1.0 / max(settings.aa.y, 1.0),
        1.0 / max(settings.aa.z, 1.0)
    );

    // Two low-cost scales turn the old hard one-pixel outline into a narrow,
    // fading halo. Normal strengths remain around a pixel; deliberately huge
    // console values still widen the effect for debugging.
    let near_radius_px = 0.55 + strength * 0.020;
    let far_radius_px = 1.45 + strength * 0.050;
    let near_color = display_scene(uv + edge_dir * texel * near_radius_px);
    let far_color = display_scene(uv + edge_dir * texel * far_radius_px);
    let near_luma = luminance(near_color);
    let far_luma = luminance(far_color);
    let near_delta = max(near_luma - luma, 0.0);
    let far_delta = max(far_luma - luma, 0.0);
    let bright_luma = max(near_luma, far_luma);

    // Broad smooth gates avoid the binary-looking edge threshold from the first
    // version. The far contribution is weaker, so the fringe naturally decays
    // away from the high-contrast boundary instead of reading as an outline.
    let spill = near_delta * 0.72 + far_delta * 0.28;
    let edge_gate = smoothstep(0.005, 0.080, max(edge, spill));
    let highlight_gate = smoothstep(0.38, 0.92, bright_luma);
    let dark_side_gate = smoothstep(0.003, 0.20, spill);
    let fringe = edge_gate * highlight_gate * dark_side_gate * strength * 0.060;

    // Much cooler than magenta: blue-violet with only enough red to keep it from
    // reading as a pure blue glow. Do not subtract green; that was pushing the
    // previous version toward hot pink.
    let violet = vec3<f32>(0.16, 0.035, 0.92);
    return color + violet * fringe;
}
// Wet-weather grade: a faint cool cast in the shadows and mids, like the blue-grey
// of rain-washed air, a little more contrast, and extra pop only for colours that
// are already vivid (neon, signs, lit windows). It never invents a warm colour:
// any red or orange in the picture has to come from the lights themselves.
// `amount` is the wet-weather strength, already faded by how exposed the camera is
// to the rain, so a dry scene or a sheltered camera is untouched. Display-referred,
// so it runs after tone mapping/gamma and before the user's LUT.
fn apply_rain_grade(color: vec3<f32>, amount: f32) -> vec3<f32> {
    if (amount <= 0.001) {
        return color;
    }
    let luma = luminance(color);
    // Contrast about a dark mid-grey deepens the blacks a little.
    var graded = max((color - vec3<f32>(0.40)) * (1.0 + 0.10 * amount) + vec3<f32>(0.40), vec3<f32>(0.0));
    // Cool cast, strongest in the shadows and fading out toward the highlights.
    let coolness = 1.0 - smoothstep(0.30, 0.95, luma);
    graded += vec3<f32>(-0.006, 0.004, 0.016) * (coolness * amount);
    // Vividness: only genuinely saturated light gets a boost.
    let chroma = max(graded.r, max(graded.g, graded.b)) - min(graded.r, min(graded.g, graded.b));
    let vivid = smoothstep(0.55, 0.85, chroma) * smoothstep(0.20, 0.50, luma);
    graded = mix(vec3<f32>(luminance(graded)), graded, 1.0 + 0.25 * amount * vivid);
    return clamp(graded, vec3<f32>(0.0), vec3<f32>(1.0));
}

const COLOR_LUT_SIZE: f32 = 33.0;

fn apply_color_lut(color: vec3<f32>) -> vec3<f32> {
    let strength = clamp(settings.film.w, 0.0, 1.0);
    if (strength <= 0.001) {
        return color;
    }
    let scale = select(1.0, max(1.0, max(color.r, max(color.g, color.b))), settings.color.y > 2.0);
    let input = clamp(color / scale, vec3<f32>(0.0), vec3<f32>(1.0));
    // Sample texel centres so 0 and 1 map exactly to the endpoints of the
    // baked 33^3 cube while hardware trilinear filtering handles interpolation.
    var coord_input = input;
    if (settings.snow_haze.z > 1.5) {
        coord_input = sqrt(input);
    }
    let coord = (coord_input * (COLOR_LUT_SIZE - 1.0) + vec3<f32>(0.5)) / COLOR_LUT_SIZE;
    let graded = textureSample(color_lut_texture, color_lut_sampler, coord).rgb;
    return mix(color, graded * scale, strength);
}

fn pcg_hash(input: u32) -> u32 {
    let state = input * 747796405u + 2891336453u;
    let word = ((state >> ((state >> 28u) + 4u)) ^ state) * 277803737u;
    return (word >> 22u) ^ word;
}

fn grain_hash(cell: vec2<u32>, frame: u32, salt: u32) -> f32 {
    let seed = cell.x * 1597334677u
        ^ cell.y * 3812015801u
        ^ frame * 2798796415u
        ^ salt;
    return f32(pcg_hash(seed)) * (1.0 / 4294967295.0);
}

fn film_grain(color: vec3<f32>, uv: vec2<f32>) -> vec3<f32> {
    let strength = clamp(settings.grain.x, 0.0, 1.0);
    if (strength <= 0.001) {
        return color;
    }

    // Keep grain tied to output pixels instead of world/source resolution. A
    // discrete film-frame seed prevents the pattern from turning into high-rate
    // electronic noise when the renderer is running at thousands of FPS.
    let viewport = max(settings.aa.yz, vec2<f32>(1.0));
    let size = max(settings.grain.y, 0.5);
    let pixel = floor(uv * viewport / size);
    let cell = vec2<u32>(pixel);
    let coarse_cell = vec2<u32>(floor(pixel * 0.47));
    let film_frame = u32(floor(max(settings.grain.z, 0.0) * 24.0));

    // Cheap band-pass grain: subtract a lower-frequency component instead of
    // adding it. This avoids the cloudy/blotchy low-frequency noise common to
    // game grain while retaining a visible grain size with only a few integer
    // hashes and no grain texture/sample.
    let fine = grain_hash(cell, film_frame, 0x68bc21ebu) - 0.5;
    let coarse = grain_hash(coarse_cell, film_frame, 0x02e5be93u) - 0.5;
    let band = (fine - coarse * 0.58) * 1.28;

    // Real colour-film dye layers do not share perfectly identical grain. Add a
    // restrained decorrelated chroma component while keeping most energy in
    // luminance so it never turns into RGB television noise.
    let dye = grain_hash(cell, film_frame, 0x967a889bu) - 0.5;
    let grain_rgb = vec3<f32>(
        band + dye * 0.075,
        band - dye * 0.035,
        band + dye * 0.095
    );

    // Density-weighted approximation: grain becomes more apparent as image
    // density rises (toward shadows), then rolls away near paper-white/highlights.
    // This intentionally avoids per-channel log/exp density conversion to keep
    // the full-screen effect cheap enough for the high-FPS renderer.
    let luma = clamp(luminance(color), 0.0, 1.0);
    let density = sqrt(max(1.0 - luma, 0.0));
    let highlight_rolloff = 1.0 - smoothstep(0.72, 0.985, luma);
    let black_guard = mix(0.74, 1.0, smoothstep(0.01, 0.10, luma));
    let amount = strength * 0.18 * density * highlight_rolloff * black_guard;

    return max(color + grain_rgb * amount, vec3<f32>(0.0));
}

// @djk-include post/depth_reconstruction.wgsl#depth_at_pixel

// @djk-include post/depth_reconstruction.wgsl#valid_depth

fn world_ray(uv: vec2<f32>) -> vec3<f32> {
    // Camera depth is reversed-Z (near -> 1, far -> 0). Unproject on the FAR
    // plane: at z = 1 the point is ~1 unit from the camera, so subtracting the
    // camera position (map coordinates in the thousands, f32 spacing ~5e-4)
    // left ~1e-3 rad of per-pixel direction noise. That noise is ~0.5 world
    // units at 500 units of depth, the same size as a one-pixel tangent, so
    // depth-derived normals (contact shadows, puddles) flickered.
    let ndc = vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.0, 1.0);
    var world_far = settings.inv_view_proj * ndc;
    world_far = world_far / max(abs(world_far.w), 1e-6);
    return normalize(world_far.xyz - settings.camera_pos_time.xyz);
}

fn cloud_world_ray(uv: vec2<f32>) -> vec3<f32> {
    let ndc = vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 1.0, 1.0);
    var world_far = settings.cloud_inv_view_proj * ndc;
    world_far = world_far / max(abs(world_far.w), 1e-6);
    return normalize(world_far.xyz - settings.camera_pos_time.xyz);
}

// @djk-include post/depth_reconstruction.wgsl#world_position

fn srgb_to_linear_channel(c: f32) -> f32 {
    let value = select(clamp(c, 0.0, 1.0), max(c, 0.0), settings.color.y > 2.0);
    return select(
        pow((value + 0.055) / 1.055, 2.4),
        value / 12.92,
        value <= 0.04045
    );
}

fn linear_to_srgb_channel(c: f32) -> f32 {
    let value = max(c, 0.0);
    return select(
        1.055 * pow(value, 1.0 / 2.4) - 0.055,
        12.92 * value,
        value <= 0.0031308
    );
}

fn srgb_to_linear(color: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(
        srgb_to_linear_channel(color.r),
        srgb_to_linear_channel(color.g),
        srgb_to_linear_channel(color.b)
    );
}

fn linear_to_srgb(color: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(
        linear_to_srgb_channel(color.r),
        linear_to_srgb_channel(color.g),
        linear_to_srgb_channel(color.b)
    );
}

fn openjk_fog_texel_alpha(texel_x: f32) -> f32 {
    let x = clamp(texel_x, 0.0, 255.0);
    let table_index = floor(clamp(x / 32.0, 0.0, 1.0) * 255.0);
    let table_value = sqrt(table_index / 255.0);
    return floor(table_value * 255.0) / 255.0;
}

fn openjk_global_fog_alpha(forward_normalized: f32) -> f32 {
    // Matches the filtered 256x32 *fog texture used by RB_FogPass. For the
    // global row, OpenJK's +1/512 S bias cancels the texture half-texel.
    let texel = max(forward_normalized, 0.0) * 32.0;
    let x0 = floor(texel);
    let frac_x = fract(texel);
    return mix(
        openjk_fog_texel_alpha(x0),
        openjk_fog_texel_alpha(x0 + 1.0),
        frac_x
    );
}

fn policy_bits(pixel: vec2<i32>) -> u32 {
    let dims = textureDimensions(reflection_policy_texture);
    let maximum = vec2<i32>(i32(dims.x) - 1, i32(dims.y) - 1);
    let policy = textureLoad(
        reflection_policy_texture,
        clamp(pixel, vec2<i32>(0), maximum),
        0
    );
    return u32(round(clamp(policy.a, 0.0, 1.0) * 3.0));
}

fn ssr_receiver_at_pixel(pixel: vec2<i32>) -> bool {
    let dims = textureDimensions(reflection_policy_texture);
    let maximum = vec2<i32>(i32(dims.x) - 1, i32(dims.y) - 1);
    return textureLoad(reflection_policy_texture, clamp(pixel, vec2<i32>(0), maximum), 0).r >= 0.5;
}

// OpenJK BSP global fog (brushNum -1), drawn inside the scene pass after every
// world stage and depth-writing entity and before non-depth-writing entity FX
// (saber blades, sprites), which OpenJK never fogs: they have no fog pass. The
// amount comes from the linear-depth/policy prepass; fixed-function SrcAlpha /
// OneMinusSrcAlpha blending applies it without reading the scene attachment.
// settings.taa_params.w is the strength scale, negative for r_drawfog 2 EXP2.
fn legacy_global_fog_amount(position: vec2<f32>) -> f32 {
    let scale = abs(settings.taa_params.w);
    let depth_for_opaque = settings.legacy_fog.w;
    if (scale <= 0.0 || depth_for_opaque <= 0.001) {
        return 0.0;
    }
    let dims = textureDimensions(linear_depth_texture);
    let pixel = clamp(
        vec2<i32>(position),
        vec2<i32>(0),
        vec2<i32>(i32(dims.x) - 1, i32(dims.y) - 1)
    );
    let radial_depth = depth_at_pixel(pixel);
    // Bit 1: the frontmost opaque surface takes global fog. The prepass writes
    // it for fogged BSP surfaces (not q3map_nofog/sky) and for every
    // depth-writing entity, which OpenJK assigns the world's global fog.
    // Empty pixels beyond distanceCull already hold the fog-coloured clear.
    if (!valid_depth(radial_depth) || (policy_bits(pixel) & 2u) == 0u) {
        return 0.0;
    }
    let uv = (vec2<f32>(pixel) + vec2<f32>(0.5)) / vec2<f32>(f32(dims.x), f32(dims.y));
    let ray = world_ray(uv);
    let camera_forward = world_ray(vec2<f32>(0.5));
    // GL fog uses eye-plane depth, not radial distance.
    let forward_normalized = radial_depth * max(dot(ray, camera_forward), 0.0)
        / depth_for_opaque * scale;
    if (settings.taa_params.w < 0.0) {
        // r_drawfog 2: GL_EXP2 with density logtestExp2 / depthForOpaque,
        // i.e. transmittance 1/255 at depthForOpaque.
        return clamp(1.0 - exp(-5.5412635 * forward_normalized * forward_normalized), 0.0, 1.0);
    }
    // r_drawfog 1: RB_FogPass' filtered *fog texture.
    return openjk_global_fog_alpha(forward_normalized);
}

// sRGB scene: drawn through the UNORM alias, so the blend runs on the stored
// display-space values exactly like OpenJK's LDR framebuffer.
@fragment
fn fs_legacy_global_fog_encoded(input: VertexOut) -> @location(0) vec4<f32> {
    let color = clamp(settings.legacy_fog.rgb, vec3<f32>(0.0), vec3<f32>(1.0));
    return vec4<f32>(color, legacy_global_fog_amount(input.position.xy));
}

// Float scene: no display-space alias exists, so blend in linear space.
@fragment
fn fs_legacy_global_fog_linear(input: VertexOut) -> @location(0) vec4<f32> {
    let color = srgb_to_linear(clamp(settings.legacy_fog.rgb, vec3<f32>(0.0), vec3<f32>(1.0)));
    return vec4<f32>(color, legacy_global_fog_amount(input.position.xy));
}

fn camera_motion_blur(uv: vec2<f32>, color: vec3<f32>, depth: f32) -> vec3<f32> {
    let shutter_scale = max(settings.camera_fx.x, 0.0);
    if (shutter_scale <= 0.001 || !valid_depth(depth)) {
        return color;
    }

    // MiniEngine-style camera reprojection: reconstruct the static world point
    // from linear depth, project it through the previous camera, then integrate
    // along that screen-space velocity. The CPU scales the per-frame vector by
    // a fixed exposure interval so 2000+ FPS does not make the blur disappear.
    let world = world_position(uv, depth);
    let prev_clip = settings.motion_prev_view_proj * vec4<f32>(world, 1.0);
    if (prev_clip.w <= 1e-5) {
        return color;
    }
    let prev_ndc = prev_clip.xy / prev_clip.w;
    let prev_uv = vec2<f32>(prev_ndc.x * 0.5 + 0.5, 0.5 - prev_ndc.y * 0.5);
    if (any(prev_uv < vec2<f32>(-0.10)) || any(prev_uv > vec2<f32>(1.10))) {
        return color;
    }

    let viewport = max(settings.aa.yz, vec2<f32>(1.0));
    var motion_px = (prev_uv - uv) * viewport * shutter_scale;
    let length_px = length(motion_px);
    if (length_px < 0.35) {
        return color;
    }
    motion_px *= min(1.0, 40.0 / max(length_px, 0.0001));
    let motion_uv = motion_px / viewport;

    // Bevy's common quality setting uses two samples in each direction plus the
    // centre (five total). Use the same sample-count shape without allocating a
    // dedicated velocity texture for static BSP/camera motion.
    let a = scene(uv - motion_uv * 0.50);
    let b = scene(uv - motion_uv * 0.25);
    let c = scene(uv + motion_uv * 0.25);
    let d = scene(uv + motion_uv * 0.50);
    return (a + d) * 0.12 + (b + c) * 0.23 + color * 0.30;
}

fn dof_radius_px(depth: f32) -> f32 {
    let strength = clamp(settings.camera_fx.y, 0.0, 1.0);
    if (strength <= 0.001 || !valid_depth(depth)) {
        return 0.0;
    }
    let focus = max(settings.camera_fx.z, 32.0);
    let relative_defocus = abs(depth - focus) / max(depth, 32.0);
    let max_radius = mix(2.0, 14.0, strength);
    return smoothstep(0.015, 0.95, relative_defocus) * max_radius;
}

// @djk-include post/dof_resolve.wgsl#dof_resolve

fn depth_of_field(uv: vec2<f32>, color: vec3<f32>, depth: f32) -> vec3<f32> {
    let radius = dof_radius_px(depth);
    if (radius < 0.20) {
        return color;
    }
    let quality = settings.camera_fx.w;
    return dof_vertical_resolve(dof_horizontal_texture, scene_sampler, uv, color, radius, quality, settings.aa.z);
}

// @djk-include post/depth_reconstruction.wgsl#project_uv

fn surface_normal(pixel: vec2<i32>) -> vec3<f32> {
    let dims = textureDimensions(linear_depth_texture);
    let dims_f = vec2<f32>(f32(dims.x), f32(dims.y));
    let d0 = depth_at_pixel(pixel);
    if (!valid_depth(d0)) {
        return vec3<f32>(0.0, 1.0, 0.0);
    }
    let uv0 = (vec2<f32>(pixel) + vec2<f32>(0.5)) / dims_f;
    let px = pixel + vec2<i32>(1, 0);
    let py = pixel + vec2<i32>(0, 1);
    let dx_depth = depth_at_pixel(px);
    let dy_depth = depth_at_pixel(py);
    if (!valid_depth(dx_depth) || !valid_depth(dy_depth)) {
        return normalize(-world_ray(uv0));
    }
    let uvx = (vec2<f32>(px) + vec2<f32>(0.5)) / dims_f;
    let uvy = (vec2<f32>(py) + vec2<f32>(0.5)) / dims_f;
    // Camera-relative positions: adding camera_pos (map coordinates in the
    // thousands) before subtracting quantises the one-pixel tangents to the f32
    // spacing there, which stair-steps the normal across small surfaces.
    let r0 = world_ray(uv0) * d0;
    let r1 = world_ray(uvx) * dx_depth;
    let r2 = world_ray(uvy) * dy_depth;
    var n = normalize(cross(r1 - r0, r2 - r0));
    if (dot(n, -r0) < 0.0) {
        n = -n;
    }
    return n;
}

const TAA_DEFAULT_HISTORY_BLEND_RATE: f32 = 0.1;
const TAA_MIN_HISTORY_BLEND_RATE: f32 = 0.015;

fn taa_rcp(x: f32) -> f32 {
    return 1.0 / x;
}

fn taa_max3(x: vec3<f32>) -> f32 {
    return max(x.r, max(x.g, x.b));
}

fn taa_tonemap(color: vec3<f32>) -> vec3<f32> {
    return color * taa_rcp(taa_max3(color) + 1.0);
}

fn taa_reverse_tonemap(color: vec3<f32>) -> vec3<f32> {
    return color * taa_rcp(1.0 - taa_max3(color));
}

// Playdead YCoCg helpers used by Bevy's TAA resolve.
fn taa_rgb_to_ycocg(rgb: vec3<f32>) -> vec3<f32> {
    let y = (rgb.r / 4.0) + (rgb.g / 2.0) + (rgb.b / 4.0);
    let co = (rgb.r / 2.0) - (rgb.b / 2.0);
    let cg = (-rgb.r / 4.0) + (rgb.g / 2.0) - (rgb.b / 4.0);
    return vec3<f32>(y, co, cg);
}

fn taa_ycocg_to_rgb(ycocg: vec3<f32>) -> vec3<f32> {
    let r = ycocg.x + ycocg.y - ycocg.z;
    let g = ycocg.x + ycocg.z;
    let b = ycocg.x - ycocg.y - ycocg.z;
    return clamp(vec3<f32>(r, g, b), vec3<f32>(0.0), vec3<f32>(1.0));
}

fn taa_clip_towards_aabb_center(
    history_color: vec3<f32>,
    current_color: vec3<f32>,
    aabb_min: vec3<f32>,
    aabb_max: vec3<f32>
) -> vec3<f32> {
    let p_clip = 0.5 * (aabb_max + aabb_min);
    let e_clip = 0.5 * (aabb_max - aabb_min) + vec3<f32>(0.00000001);
    let v_clip = history_color - p_clip;
    let v_unit = v_clip / e_clip;
    let a_unit = abs(v_unit);
    let ma_unit = taa_max3(a_unit);
    if (ma_unit > 1.0) {
        return p_clip + (v_clip / ma_unit);
    }
    return history_color;
}

fn taa_pixel_from_uv(uv: vec2<f32>, dims: vec2<u32>) -> vec2<i32> {
    let p = vec2<i32>(vec2<f32>(dims) * clamp(uv, vec2<f32>(0.0), vec2<f32>(0.99999994)));
    return clamp(p, vec2<i32>(0), vec2<i32>(dims) - vec2<i32>(1));
}

fn taa_sample_current_nearest(uv: vec2<f32>) -> vec3<f32> {
    let dims = textureDimensions(scene_texture);
    var sample = textureLoad(scene_texture, taa_pixel_from_uv(uv, dims), 0).rgb;
    if (settings.taa_params.x > 0.5) {
        sample = taa_tonemap(sample);
    }
    return taa_rgb_to_ycocg(sample);
}

fn taa_sample_history_linear(u: f32, v: f32) -> vec3<f32> {
    return textureSample(history_texture, scene_sampler, vec2<f32>(u, v)).rgb;
}

fn taa_depth_nearest(uv: vec2<f32>) -> f32 {
    let dims = textureDimensions(taa_depth);
    return textureLoad(taa_depth, taa_pixel_from_uv(uv, dims), 0);
}

fn taa_motion_nearest(uv: vec2<f32>) -> vec2<f32> {
    let dims = textureDimensions(taa_motion_vectors);
    return textureLoad(taa_motion_vectors, taa_pixel_from_uv(uv, dims), 0).rg;
}

fn taa_history_confidence_nearest(uv: vec2<f32>) -> f32 {
    let dims = textureDimensions(history_texture);
    return textureLoad(history_texture, taa_pixel_from_uv(uv, dims), 0).a;
}

struct TaaResolve {
    color: vec3<f32>,
    history_confidence: f32,
};

fn taa_resolve_bevy(uv: vec2<f32>) -> TaaResolve {
    let texture_size = vec2<f32>(textureDimensions(scene_texture));
    let texel_size = 1.0 / texture_size;
    var current_color = textureLoad(
        scene_texture,
        taa_pixel_from_uv(uv, textureDimensions(scene_texture)),
        0
    ).rgb;
    if (settings.taa_params.x > 0.5) {
        current_color = taa_tonemap(current_color);
    }

    var out: TaaResolve;

    // Native weather has no persistent surface motion. Honor its marker at the
    // actual pixel before the closest-depth search can select adjacent terrain.
    if any(abs(taa_motion_nearest(uv)) > vec2<f32>(1.0)) {
        return TaaResolve(current_color, 1.0);
    }

    // Bevy's RESET specialization: current frame becomes history immediately,
    // with maximum stationary confidence for the next frame.
    if (settings.scene.w <= 0.5) {
        out.color = current_color;
        out.history_confidence = 1.0 / TAA_MIN_HISTORY_BLEND_RATE;
        return out;
    }

    // Bevy: pick the closest motion vector from the centre plus four diagonal
    // samples two texels away. Reversed-Z means the greatest depth is closest.
    let offset = texel_size * 2.0;
    let d_uv_tl = uv + vec2<f32>(-offset.x, offset.y);
    let d_uv_tr = uv + vec2<f32>( offset.x, offset.y);
    let d_uv_bl = uv + vec2<f32>(-offset.x,-offset.y);
    let d_uv_br = uv + vec2<f32>( offset.x,-offset.y);
    var closest_uv = uv;
    let d_tl = taa_depth_nearest(d_uv_tl);
    let d_tr = taa_depth_nearest(d_uv_tr);
    var closest_depth = taa_depth_nearest(uv);
    let d_bl = taa_depth_nearest(d_uv_bl);
    let d_br = taa_depth_nearest(d_uv_br);
    if (d_tl > closest_depth) {
        closest_uv = d_uv_tl;
        closest_depth = d_tl;
    }
    if (d_tr > closest_depth) {
        closest_uv = d_uv_tr;
        closest_depth = d_tr;
    }
    if (d_bl > closest_depth) {
        closest_uv = d_uv_bl;
        closest_depth = d_bl;
    }
    if (d_br > closest_depth) {
        closest_uv = d_uv_br;
    }
    let closest_motion_vector = taa_motion_nearest(closest_uv);
    let history_uv = uv - closest_motion_vector;

    // Bevy's five-tap Catmull-Rom history reconstruction (corner taps omitted).
    let sample_position = history_uv * texture_size;
    let texel_center = floor(sample_position - 0.5) + 0.5;
    let f = sample_position - texel_center;
    let w0 = f * (-0.5 + f * (1.0 - 0.5 * f));
    let w1 = 1.0 + f * f * (-2.5 + 1.5 * f);
    let w2 = f * (0.5 + f * (2.0 - 1.5 * f));
    let w3 = f * f * (-0.5 + 0.5 * f);
    let w12 = w1 + w2;
    let texel_position_0 = (texel_center - 1.0) * texel_size;
    let texel_position_3 = (texel_center + 2.0) * texel_size;
    let texel_position_12 = (texel_center + (w2 / w12)) * texel_size;
    var history_color = taa_sample_history_linear(texel_position_12.x, texel_position_0.y) * w12.x * w0.y;
    history_color += taa_sample_history_linear(texel_position_0.x, texel_position_12.y) * w0.x * w12.y;
    history_color += taa_sample_history_linear(texel_position_12.x, texel_position_12.y) * w12.x * w12.y;
    history_color += taa_sample_history_linear(texel_position_3.x, texel_position_12.y) * w3.x * w12.y;
    history_color += taa_sample_history_linear(texel_position_12.x, texel_position_3.y) * w12.x * w3.y;

    // Bevy's 3x3 YCoCg variance clipping.
    let s_tl = taa_sample_current_nearest(uv + vec2<f32>(-texel_size.x,  texel_size.y));
    let s_tm = taa_sample_current_nearest(uv + vec2<f32>( 0.0,           texel_size.y));
    let s_tr = taa_sample_current_nearest(uv + vec2<f32>( texel_size.x,  texel_size.y));
    let s_ml = taa_sample_current_nearest(uv + vec2<f32>(-texel_size.x,  0.0));
    let s_mm = taa_rgb_to_ycocg(current_color);
    let s_mr = taa_sample_current_nearest(uv + vec2<f32>( texel_size.x,  0.0));
    let s_bl = taa_sample_current_nearest(uv + vec2<f32>(-texel_size.x, -texel_size.y));
    let s_bm = taa_sample_current_nearest(uv + vec2<f32>( 0.0,          -texel_size.y));
    let s_br = taa_sample_current_nearest(uv + vec2<f32>( texel_size.x, -texel_size.y));
    let moment_1 = s_tl + s_tm + s_tr + s_ml + s_mm + s_mr + s_bl + s_bm + s_br;
    let moment_2 = (s_tl * s_tl) + (s_tm * s_tm) + (s_tr * s_tr) +
        (s_ml * s_ml) + (s_mm * s_mm) + (s_mr * s_mr) +
        (s_bl * s_bl) + (s_bm * s_bm) + (s_br * s_br);
    let mean = moment_1 / 9.0;
    let variance = (moment_2 / 9.0) - (mean * mean);
    let std_deviation = sqrt(max(variance, vec3<f32>(0.0)));
    history_color = taa_rgb_to_ycocg(history_color);
    history_color = taa_clip_towards_aabb_center(
        history_color,
        s_mm,
        mean - std_deviation,
        mean + std_deviation
    );
    history_color = taa_ycocg_to_rgb(history_color);

    var history_confidence = taa_history_confidence_nearest(uv);
    let pixel_motion_vector = abs(closest_motion_vector) * texture_size;
    if (pixel_motion_vector.x < 0.01 && pixel_motion_vector.y < 0.01) {
        history_confidence += 10.0;
    } else {
        history_confidence = 1.0;
    }

    var current_color_factor = clamp(
        1.0 / history_confidence,
        TAA_MIN_HISTORY_BLEND_RATE,
        TAA_DEFAULT_HISTORY_BLEND_RATE
    );

    if (any(clamp(history_uv, vec2<f32>(0.0), vec2<f32>(1.0)) != history_uv)) {
        current_color_factor = 1.0;
        history_confidence = 1.0;
    }

    current_color = mix(history_color, current_color, current_color_factor);
    out.color = current_color;
    out.history_confidence = history_confidence;
    return out;
}

fn taa_display_color(color: vec3<f32>) -> vec3<f32> {
    if (settings.taa_params.x > 0.5) {
        return taa_reverse_tonemap(color);
    }
    return color;
}

fn fxaa_color(uv: vec2<f32>, texel: vec2<f32>) -> vec3<f32> {

    let rgb_m = scene(uv);
    let rgb_nw = scene(uv + texel * vec2<f32>(-1.0, -1.0));
    let rgb_ne = scene(uv + texel * vec2<f32>( 1.0, -1.0));
    let rgb_sw = scene(uv + texel * vec2<f32>(-1.0,  1.0));
    let rgb_se = scene(uv + texel * vec2<f32>( 1.0,  1.0));

    let luma_m = luminance(rgb_m);
    let luma_nw = luminance(rgb_nw);
    let luma_ne = luminance(rgb_ne);
    let luma_sw = luminance(rgb_sw);
    let luma_se = luminance(rgb_se);
    let luma_min = min(luma_m, min(min(luma_nw, luma_ne), min(luma_sw, luma_se)));
    let luma_max = max(luma_m, max(max(luma_nw, luma_ne), max(luma_sw, luma_se)));
    if (luma_max - luma_min < max(0.0312, luma_max * 0.125)) {
        return rgb_m;
    }

    var dir = vec2<f32>(
        -((luma_nw + luma_ne) - (luma_sw + luma_se)),
         ((luma_nw + luma_sw) - (luma_ne + luma_se))
    );
    let reduce = max(
        (luma_nw + luma_ne + luma_sw + luma_se) * (0.25 * 0.125),
        1.0 / 128.0
    );
    let reciprocal_min = 1.0 / (min(abs(dir.x), abs(dir.y)) + reduce);
    dir = clamp(dir * reciprocal_min, vec2<f32>(-8.0), vec2<f32>(8.0)) * texel;

    let rgb_a = 0.5 * (
        scene(uv + dir * (1.0 / 3.0 - 0.5)) +
        scene(uv + dir * (2.0 / 3.0 - 0.5))
    );
    let rgb_b = rgb_a * 0.5 + 0.25 * (
        scene(uv + dir * -0.5) +
        scene(uv + dir * 0.5)
    );
    let luma_b = luminance(rgb_b);
    if (luma_b < luma_min || luma_b > luma_max) {
        return rgb_a;
    }
    return rgb_b;
}

struct BloomLevels {
    half: vec3<f32>,
    quarter: vec3<f32>,
    eighth: vec3<f32>,
    halation_half: f32,
    halation_quarter: f32,
};

fn bloom_levels(uv: vec2<f32>) -> BloomLevels {
    var levels: BloomLevels;
    let half = textureSample(bloom_half_texture, scene_sampler, uv);
    let quarter = textureSample(bloom_quarter_texture, scene_sampler, uv);
    levels.half = half.rgb;
    levels.quarter = quarter.rgb;
    levels.eighth = textureSample(bloom_eighth_texture, scene_sampler, uv).rgb;
    levels.halation_half = half.a;
    levels.halation_quarter = quarter.a;
    return levels;
}

fn bloom_color(levels: BloomLevels) -> vec3<f32> {
    // Keep bloom distinct from film halation: bloom is a faint, neutral optical
    // veil spread over a much wider radius, while halation owns the tighter
    // warm/red highlight halo. Reweighting the existing pyramid costs nothing.
    return levels.half * 0.18 + levels.quarter * 0.28 + levels.eighth * 0.54;
}

fn halation_red_levels(levels: BloomLevels) -> f32 {
    // Halation is always sourced from the independent modern-highlight channel,
    // even when RGB contains authored-only JKA Glow.
    return levels.halation_half * 0.72 + levels.halation_quarter * 0.28;
}

fn halation_red(uv: vec2<f32>) -> f32 {
    let half = textureSample(bloom_half_texture, scene_sampler, uv).a;
    let quarter = textureSample(bloom_quarter_texture, scene_sampler, uv).a;
    return half * 0.72 + quarter * 0.28;
}

fn apply_film_halation(color: vec3<f32>, red_return: f32) -> vec3<f32> {
    // Halation is red-sensitive emulsion/base scatter, not a second neutral
    // bloom. Suppress the direct highlight core a little so the low-resolution
    // return reads more like a red halo around bright sources than a red tint
    // painted onto the source itself.
    let source_luma = luminance(color);
    let core_suppression = 1.0 - smoothstep(0.72, 1.20, source_luma) * 0.52;
    let halo = red_return * core_suppression;
    return color + vec3<f32>(halo, halo * 0.11, halo * 0.018) * 0.40;
}

fn ssao_factor(pixel: vec2<i32>, centre_depth: f32) -> f32 {
    if (!valid_depth(centre_depth)) { return 1.0; }
    let sample_value = textureLoad(ssao_history_texture, pixel, 0);
    if (!valid_depth(sample_value.g)) { return 1.0; }
    return clamp(sample_value.r, 0.0, 1.0);
}

// Contact shadows: a screen-space depth march toward the map's sun, after Bevy's
// `ContactShadows` (bevy_pbr contact_shadows.rs / ssr raymarch.wesl).
//
// - The ray has a fixed WORLD length, so the shadow is the same size wherever the
//   camera is. It is marched in SCREEN space (uniform pixel steps), clipped to the
//   viewport rather than abandoned when a sample leaves it.
// - `march_behind_surfaces`: a surface further in front of the ray than the
//   thickness is not an occluder (the ray passes behind it and keeps going), and
//   a hit that penetrates most of the thickness fades out instead of popping.
// - Start jitter (interleaved gradient noise) turns step banding into fine noise.
// - The receiver itself is rejected geometrically: a sample only occludes if it
//   stands clear of the receiver's tangent plane (CONTACT_SHADOW_MIN_HEIGHT), so one
//   depth tap per step is enough (Bevy takes a bilinear and a nearest tap).
// - `r_contactShadowDebug 1` shows why the pass returned for each pixel.
const CONTACT_SHADOW_STEPS: i32 = 16;
// Bevy's defaults are length 0.3 m / thickness 0.1 m; at ~32 JKA units per metre
// (a 56-unit player is ~1.75 m) that is ~10 and ~3.2 units.
const CONTACT_SHADOW_LENGTH: f32 = 10.0; // world units toward the sun
const CONTACT_SHADOW_THICKNESS: f32 = 3.2;
// A sample is only an occluder if it stands at least this far above the receiver's
// tangent plane (plus a little per unit of depth). On baronshed_share (map origin
// ~43k units out) the ray's radial depth and the stored depth disagree by a few
// units that grow with range, so the floor sampled a few pixels along the ray read
// as "in front of" the ray and shadowed itself. Those false hits sat within ~1 unit
// of the receiver plane (measured p99 1.15); real occluders stand clear of it. The
// depth disagreement itself was never explained.
const CONTACT_SHADOW_MIN_HEIGHT: f32 = 1.5;
const CONTACT_SHADOW_STRENGTH: f32 = 0.5; // darkest multiplier is 1 - this

// Interleaved gradient noise (Jimenez 2014), static per pixel.
fn contact_shadow_noise(pixel: vec2<i32>) -> f32 {
    return fract(52.9829189 * fract(dot(vec2<f32>(pixel), vec2<f32>(0.06711056, 0.00583715))));
}

// Normal from depth that does not smear across silhouettes: on each axis take the
// neighbour with the smaller depth step, so a floor texel beside a wall base is
// not tilted by the wall.
fn contact_shadow_normal(pixel: vec2<i32>, p0: vec3<f32>, d0: f32) -> vec3<f32> {
    let dims = textureDimensions(linear_depth_texture);
    let dims_f = vec2<f32>(f32(dims.x), f32(dims.y));
    let dl = depth_at_pixel(pixel + vec2<i32>(-1, 0));
    let dr = depth_at_pixel(pixel + vec2<i32>(1, 0));
    let du = depth_at_pixel(pixel + vec2<i32>(0, -1));
    let dd = depth_at_pixel(pixel + vec2<i32>(0, 1));
    let ok_l = valid_depth(dl);
    let ok_r = valid_depth(dr);
    let ok_u = valid_depth(du);
    let ok_d = valid_depth(dd);
    if (!(ok_l || ok_r) || !(ok_u || ok_d)) {
        return normalize(settings.camera_pos_time.xyz - p0);
    }
    let use_left = ok_l && (!ok_r || abs(dl - d0) < abs(dr - d0));
    let use_up = ok_u && (!ok_d || abs(du - d0) < abs(dd - d0));
    let px = select(pixel + vec2<i32>(1, 0), pixel + vec2<i32>(-1, 0), use_left);
    let py = select(pixel + vec2<i32>(0, 1), pixel + vec2<i32>(0, -1), use_up);
    // Camera-relative so the one-pixel tangents are not quantised by the f32
    // spacing at map coordinates (see surface_normal).
    let r0 = world_ray((vec2<f32>(pixel) + vec2<f32>(0.5)) / dims_f) * d0;
    let rel_x = world_ray((vec2<f32>(px) + vec2<f32>(0.5)) / dims_f) * select(dr, dl, use_left);
    let rel_y = world_ray((vec2<f32>(py) + vec2<f32>(0.5)) / dims_f) * select(dd, du, use_up);
    let tx = select(rel_x - r0, r0 - rel_x, use_left);
    let ty = select(rel_y - r0, r0 - rel_y, use_up);
    var n = normalize(cross(tx, ty));
    if (dot(n, -r0) < 0.0) {
        n = -n;
    }
    return n;
}

// Diagnostic (r_contactShadowDebug 1): why the pass returned for a pixel.
// 0 marched (grey = the factor), 1 invalid depth (magenta), 2 faces away from the
// sun (blue), 3 origin behind the camera (yellow), 4 ray sub-pixel or off screen (red).
var<private> contact_shadow_reason: f32;

fn contact_shadow_debug_color(factor: f32) -> vec3<f32> {
    let r = contact_shadow_reason;
    if (r > 3.5) { return vec3<f32>(1.0, 0.0, 0.0); }
    if (r > 2.5) { return vec3<f32>(1.0, 1.0, 0.0); }
    if (r > 1.5) { return vec3<f32>(0.0, 0.2, 1.0); }
    if (r > 0.5) { return vec3<f32>(1.0, 0.0, 1.0); }
    return vec3<f32>(factor);
}

fn contact_shadow_factor(pixel: vec2<i32>, world: vec3<f32>, centre_depth: f32) -> f32 {
    contact_shadow_reason = 0.0;
    if (settings.scene.x <= 0.5 || !valid_depth(centre_depth)) {
        contact_shadow_reason = 1.0;
        return 1.0;
    }
    let camera = settings.camera_pos_time.xyz;
    // cloud_sun_direction is the direction the light travels (sun -> world).
    let toward_sun = -normalize(settings.cloud_sun_direction.xyz);
    let n = contact_shadow_normal(pixel, world, centre_depth);
    // Surfaces turned from the sun are already unlit; darkening them again is
    // the double-shadowing that made the old pass look dirty.
    let facing = smoothstep(0.02, 0.30, dot(n, toward_sun));
    if (facing <= 0.0) {
        contact_shadow_reason = 2.0;
        return 1.0;
    }

    // Ray endpoints. Lift the origin off the receiver, and pull the far end in
    // front of the camera plane so the projection below is well defined.
    let p0 = world + n * (1.0 + centre_depth * 0.001);
    var p1 = p0 + toward_sun * CONTACT_SHADOW_LENGTH;
    let c0 = settings.view_proj * vec4<f32>(p0, 1.0);
    if (c0.w <= 1.0) {
        contact_shadow_reason = 3.0;
        return 1.0;
    }
    var c1 = settings.view_proj * vec4<f32>(p1, 1.0);
    if (c1.w < 1.0) {
        p1 = mix(p0, p1, (c0.w - 1.0) / (c0.w - c1.w));
        c1 = settings.view_proj * vec4<f32>(p1, 1.0);
    }
    let ndc0 = c0.xy / c0.w;
    let ndc1 = c1.xy / c1.w;
    let inv_w0 = 1.0 / c0.w;
    let inv_w1 = 1.0 / max(c1.w, 1.0e-3);

    // Clip the ray to the viewport in screen space; s is the screen-space
    // parameter (0 at the origin, 1 at the far end).
    let delta = ndc1 - ndc0;
    let safe_delta = select(delta, vec2<f32>(1.0e-6), abs(delta) < vec2<f32>(1.0e-6));
    let edge = select(vec2<f32>(-1.0), vec2<f32>(1.0), safe_delta > vec2<f32>(0.0));
    let to_edge = (edge - ndc0) / safe_delta;
    let s_end = clamp(min(to_edge.x, to_edge.y), 0.0, 1.0);

    let dims = textureDimensions(linear_depth_texture);
    let dims_f = vec2<f32>(f32(dims.x), f32(dims.y));
    let length_px = length(delta * 0.5 * dims_f) * s_end;
    if (length_px < 2.0) {
        contact_shadow_reason = 4.0;
        return 1.0; // sub-pixel at this distance, or the ray is off screen
    }
    let steps = clamp(i32(length_px), 2, CONTACT_SHADOW_STEPS);
    let step_s = s_end / f32(steps);

    // Perspective-correct world interpolation: world/w is affine in screen space.
    let a0 = p0 * inv_w0;
    let a1 = p1 * inv_w1;
    // The distance term covers the ray-vs-surface depth offset, which grows with range.
    let thickness = CONTACT_SHADOW_THICKNESS + centre_depth * 0.015;
    let min_height = CONTACT_SHADOW_MIN_HEIGHT + centre_depth * 0.004;
    let jitter = 0.25 + 0.75 * contact_shadow_noise(pixel);

    var amount = 0.0;
    for (var i: i32 = 0; i < steps; i = i + 1) {
        let s = (f32(i) + jitter) * step_s;
        let ndc = mix(ndc0, ndc1, s);
        let uv = vec2<f32>(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5);
        let surface = depth_at_uv(uv);
        if (!valid_depth(surface)) {
            continue; // sky never occludes
        }
        let ray_world = mix(a0, a1, s) / mix(inv_w0, inv_w1, s);
        let to_ray = ray_world - camera;
        let ray_depth = length(to_ray);
        let penetration = ray_depth - surface;
        if (penetration <= 0.0 || penetration >= thickness) {
            continue; // in front of the surface, or passing well behind it
        }
        // Is this depth texel just the receiver itself? A genuine occluder stands
        // clear of the receiver's tangent plane; the floor seen a few pixels along
        // the ray does not.
        let sample_world = camera + world_ray(uv) * surface;
        if (dot(n, sample_world - world) < min_height) {
            continue;
        }
        // Bevy: shallow hits are fully dark, hits near the thickness limit fade out.
        let visibility = clamp((penetration / thickness - 0.5) * 2.0, 0.0, 1.0);
        // Ease out toward the end of the ray so the shadow has no hard cut-off.
        let along = clamp(distance(ray_world, p0) / CONTACT_SHADOW_LENGTH, 0.0, 1.0);
        amount = (1.0 - visibility) * (1.0 - smoothstep(0.55, 1.0, along));
        break;
    }
    return 1.0 - amount * facing * CONTACT_SHADOW_STRENGTH;
}

// Standing-water coverage at a world position, from the same field, shape and
// exposure rules as the material pass (weather_surface.wgsl). Walls and ceilings
// are rejected before the field is fetched.
fn post_puddle_amount(world: vec3<f32>, normal_y: f32) -> f32 {
    let accumulation = clamp(settings.rain.w, 0.0, 1.0);
    if (accumulation <= 0.001 || normal_y < 0.75
        || settings.rain_occlusion.z <= 0.0 || settings.rain_occlusion.w <= 0.0) {
        return 0.0;
    }
    let field = weather_sample_field(
        rain_occlusion_height,
        world,
        settings.rain_occlusion.xy,
        settings.rain_occlusion.zw,
        normal_y
    );
    if (field.exposure <= 0.001) {
        return 0.0;
    }
    let shape = weather_puddle_shape(field, world.xz, accumulation, settings.weather_look.x);
    return shape.coverage * field.exposure * smoothstep(0.75, 0.95, normal_y);
}

fn finalize_puddle_film(color: vec3<f32>, world: vec3<f32>, puddle: f32) -> vec3<f32> {
    let water = smoothstep(0.04, 0.78, puddle);
    if (water <= 0.001) {
        return color;
    }

    // This is intentionally a final clear-water film, not another material pass.
    // It runs after every authored JKA stage has already composited, so a glow or
    // filter stage can no longer paint a dry surface back over the puddle.
    let luma = luminance(color);
    let saturated = max(mix(vec3<f32>(luma), color, 1.045), vec3<f32>(0.0));
    let clear_wet = saturated * 0.80;
    let view_dir = normalize(settings.camera_pos_time.xyz - world);
    let grazing = 1.0 - clamp(abs(view_dir.y), 0.0, 1.0);
    let film_strength = min(water * mix(0.48, 0.30, grazing) * 2.0, 1.0);
    return mix(color, clear_wet, film_strength);
}

fn resolved_scene_radial_depth(pixel: vec2<i32>) -> f32 {
    let dims = textureDimensions(ssr_visibility_texture);
    let maximum = vec2<i32>(i32(dims.x) - 1, i32(dims.y) - 1);
    let clamped_pixel = clamp(pixel, vec2<i32>(0), maximum);
    let device_depth = textureLoad(ssr_visibility_texture, clamped_pixel, 0).x;
    if (device_depth <= 0.0) {
        return 1.0e30;
    }

    let dims_f = vec2<f32>(f32(dims.x), f32(dims.y));
    let uv = (vec2<f32>(clamped_pixel) + vec2<f32>(0.5)) / dims_f;
    let ndc = vec4<f32>(
        uv.x * 2.0 - 1.0,
        1.0 - uv.y * 2.0,
        device_depth,
        1.0
    );
    var world = settings.inv_view_proj * ndc;
    if (abs(world.w) <= 1.0e-6) {
        return 1.0e30;
    }
    world = world / world.w;
    return distance(world.xyz, settings.camera_pos_time.xyz);
}

fn bsp_frontmost_at_pixel(pixel: vec2<i32>) -> bool {
    let bsp_depth = depth_at_pixel(pixel);
    if (!valid_depth(bsp_depth)) {
        return false;
    }
    let scene_depth = resolved_scene_radial_depth(pixel);
    if (!valid_depth(scene_depth)) {
        return false;
    }

    // The old gate compared two reverse-Z samples with an absolute 1e-7
    // epsilon. That was unstable across camera jitter, MSAA coverage and target
    // recreation (alt-tab/resize), sometimes rejecting the entire fog post pass.
    // Compare in world-space distance instead. A later dynamic owner is normally
    // tens/hundreds of units closer; this small tolerance only absorbs raster
    // and polygon-offset differences for the same BSP surface.
    let tolerance = max(2.0, bsp_depth * 0.002);
    return scene_depth + tolerance >= bsp_depth;
}

struct SsrBilateralTap {
    value: vec4<f32>,
    weight: f32,
}

fn ssr_bilateral_tap(
    history_pixel: vec2<i32>,
    bilinear_weight: f32,
    centre_depth: f32
) -> SsrBilateralTap {
    let dims = textureDimensions(ssr_history_texture);
    let max_pixel = vec2<i32>(i32(dims.x) - 1, i32(dims.y) - 1);
    let pixel = clamp(history_pixel, vec2<i32>(0), max_pixel);
    let reflection = textureLoad(ssr_history_texture, pixel, 0);
    let sample_depth = textureLoad(ssr_depth_texture, pixel, 0).x;

    var result: SsrBilateralTap;
    result.value = vec4<f32>(0.0);
    result.weight = 0.0;
    if (!valid_depth(sample_depth)) {
        return result;
    }

    let depth_range = max(18.0, centre_depth * 0.025);
    let relative_delta = abs(sample_depth - centre_depth) / depth_range;
    var depth_weight = max(1.0 - relative_delta, 0.0);
    depth_weight *= depth_weight;
    result.weight = bilinear_weight * depth_weight;
    result.value = reflection * result.weight;
    return result;
}

// r_ssrDebug, carried as a magnitude on settings.scene.z the way
// r_contactShadowDebug rides on scene.x. 0 off, 1 resolved SSR radiance alone,
// 2 the blend weight as greyscale, 3 the raw half-resolution history ahead of
// every gate and filter, 4 the two full-resolution gates themselves.
//
// 3 and 4 are the pair that matters. Mode 3 is read before `ssr_receiver_at_pixel`
// and `bsp_frontmost_at_pixel` run, so it is purely what the SSR pass wrote; mode 4
// is purely those gates. A pattern in 3 was traced that way, a pattern only in 4 is
// the full-res rejection dithering, and a pattern in both is both.
// How much of the reflection budget the screen-space result is allowed to add on
// top of the probe/sky coat that bsp.wgsl has already applied. At 1.0 a wet
// surface would show both reflections at full strength and blow out; roughly half
// keeps the total near what the lerp used to produce.
const SSR_ADDITIVE_SHARE: f32 = 0.55;

fn ssr_debug_mode() -> u32 {
    let mode = u32(max(settings.scene.z - 1.0, 0.0) + 0.5);
    // 6 and 8 are not views: they render normally and only change how the SSR
    // pass is driven. 6 holds the temporal history invalid; 8 pins the per-pixel
    // step jitter to its midpoint.
    if (mode == 6u || mode == 8u || mode > 9u) {
        return 0u;
    }
    return mode;
}

fn ssr_history_coord(pixel: vec2<i32>) -> vec2<f32> {
    let full_viewport = max(settings.aa.yz, vec2<f32>(1.0));
    let uv = (vec2<f32>(pixel) + vec2<f32>(0.5)) / full_viewport;
    let history_dims_u = textureDimensions(ssr_history_texture);
    return uv * vec2<f32>(f32(history_dims_u.x), f32(history_dims_u.y)) - vec2<f32>(0.5);
}

// Point sample of the half-resolution history: no bilateral weights, no depth
// rejection, no gating, no blend. Whatever structure shows here is structure the
// SSR pass itself produced.
fn ssr_raw_history(pixel: vec2<i32>) -> vec4<f32> {
    let dims = textureDimensions(ssr_history_texture);
    let maximum = vec2<i32>(i32(dims.x) - 1, i32(dims.y) - 1);
    let coord = vec2<i32>(round(ssr_history_coord(pixel)));
    return textureLoad(ssr_history_texture, clamp(coord, vec2<i32>(0), maximum), 0);
}

fn temporal_ssr_color(pixel: vec2<i32>, centre_depth: f32, color: vec3<f32>, puddle: f32) -> vec3<f32> {
    let debug_mode = ssr_debug_mode();
    // In every debug view a pixel SSR does not reach reads black, so coverage is
    // as legible as content.
    let miss = select(color, vec3<f32>(0.0), debug_mode != 0u);
    if (settings.scene.z <= 0.5 || !valid_depth(centre_depth)) {
        return miss;
    }

    // Ahead of the gates on purpose. 7 is the march-outcome labelling from
    // ssr_temporal.wgsl, which has to be read unfiltered for the same reason: a
    // bilateral blend of two labels is a third colour that means nothing.
    if (debug_mode == 3u || debug_mode == 7u || debug_mode == 9u) {
        return max(ssr_raw_history(pixel).rgb, vec3<f32>(0.0));
    }
    if (debug_mode == 5u) {
        // Which of the SSR pass's two ways of producing nothing happened here.
        // `fs_main` in ssr_temporal.wgsl writes depth 0 only when it bails before
        // tracing - its own half-resolution `ssr_frontmost_at_uv` test, or an
        // invalid prepass depth - whereas a ray that traced and simply missed
        // still stores `centre_depth`. So red is "erased before tracing" and grey
        // is "traced, hit or miss". If the lattice is red, the half-res frontmost
        // test is cutting it; if the lattice is grey, the march is.
        let dims = textureDimensions(ssr_depth_texture);
        let maximum = vec2<i32>(i32(dims.x) - 1, i32(dims.y) - 1);
        let coord = clamp(vec2<i32>(round(ssr_history_coord(pixel))), vec2<i32>(0), maximum);
        let stored = textureLoad(ssr_depth_texture, coord, 0).x;
        if (stored <= 0.0) {
            return vec3<f32>(1.0, 0.0, 0.0);
        }
        // Flat, deliberately: a depth ramp drawn as `fract(depth / 256)` paints its
        // own stripes across any receding floor, which is indistinguishable from the
        // artifact this view exists to find.
        return vec3<f32>(0.0, 1.0, 0.0);
    }
    if (debug_mode == 4u) {
        // red: the cached policy says this surface is not an SSR receiver.
        // blue: the frontmost test rejected it (a later/dynamic owner of the pixel).
        // green: both passed, so SSR is allowed here.
        if (!ssr_receiver_at_pixel(pixel)) {
            return vec3<f32>(1.0, 0.0, 0.0);
        }
        if (!bsp_frontmost_at_pixel(pixel)) {
            return vec3<f32>(0.0, 0.0, 1.0);
        }
        return vec3<f32>(0.0, 1.0, 0.0);
    }

    // Gate again at full display resolution. The SSR history is half-res and
    // bilinear upsampling can otherwise pull a neighboring BSP reflection over
    // a player/ocean silhouette even when the half-res source texel was cleared.
    // Entities write SSR-ineligible policy in the prepass; the frontmost test
    // still covers non-prepass geometry such as grass and promoted ocean.
    if (!ssr_receiver_at_pixel(pixel) || !bsp_frontmost_at_pixel(pixel)) {
        return miss;
    }

    let full_viewport = max(settings.aa.yz, vec2<f32>(1.0));
    let uv = (vec2<f32>(pixel) + vec2<f32>(0.5)) / full_viewport;
    let history_dims_u = textureDimensions(ssr_history_texture);
    let history_dims = vec2<f32>(f32(history_dims_u.x), f32(history_dims_u.y));
    let history_coord = uv * history_dims - vec2<f32>(0.5);
    let base = vec2<i32>(floor(history_coord));
    let f = fract(history_coord);

    let taps = array<SsrBilateralTap, 4>(
        ssr_bilateral_tap(base, (1.0 - f.x) * (1.0 - f.y), centre_depth),
        ssr_bilateral_tap(base + vec2<i32>(1, 0), f.x * (1.0 - f.y), centre_depth),
        ssr_bilateral_tap(base + vec2<i32>(0, 1), (1.0 - f.x) * f.y, centre_depth),
        ssr_bilateral_tap(base + vec2<i32>(1, 1), f.x * f.y, centre_depth)
    );

    var accumulated = vec4<f32>(0.0);
    var total_weight = 0.0;
    for (var i = 0u; i < 4u; i = i + 1u) {
        accumulated += taps[i].value;
        total_weight += taps[i].weight;
    }
    if (total_weight <= 1e-5) {
        return miss;
    }

    let resolved = accumulated / total_weight;
    let water = smoothstep(0.04, 0.78, puddle);
    let reflection_weight = clamp(resolved.a, 0.0, mix(0.60, 0.94, water));
    if (debug_mode == 1u) {
        return max(resolved.rgb, vec3<f32>(0.0));
    }
    if (debug_mode == 2u) {
        return vec3<f32>(reflection_weight);
    }
    // Bevy's SSR composite (crates/bevy_pbr/src/ssr.wesl) adds specular to a
    // fragment that carries no reflection of its own:
    //     indirect  = ssr_rgb * brdf * fade
    //     indirect += env_specular * (1 - (1 - ssr_miss) * fade)
    //     result    = fragment.rgb + indirect
    // SSR and the environment probe share one budget, so a gate never switches a
    // reflection off - it only moves weight between the two sources, and no gate
    // can produce a seam.
    //
    // `mix(color, ssr, w)` did something different and wrong: it faded out the
    // whole lit pixel, diffuse included, and replaced it with raw reflected scene.
    // A surface SSR skipped kept its probe/sky coat while its neighbour had 94% of
    // everything overwritten, which is the hard edge along the eligibility mask.
    //
    // Adding instead of lerping makes the composite continuous at w = 0, so every
    // gate (receiver policy, frontmost test, a missed ray) is now invisible by
    // construction. `reflection_weight` is already a Fresnel-shaped specular term
    // from `strength` in ssr_temporal.wgsl, so it is the right thing to scale by.
    //
    // The coat is still added in bsp.wgsl, so SSR and the probe both contribute
    // where a ray hits. SSR_ADDITIVE_SHARE splits that budget by hand instead of
    // by the shared-budget arithmetic above, which needs the coat on its own
    // render target before post can occlude it.
    return color + max(resolved.rgb, vec3<f32>(0.0))
        * (reflection_weight * SSR_ADDITIVE_SHARE);
}

fn reflection_debug_color(pixel: vec2<i32>, centre_depth: f32, _base: vec3<f32>) -> vec3<f32> {
    if (!valid_depth(centre_depth) || !bsp_frontmost_at_pixel(pixel)) {
        return vec3<f32>(0.0);
    }

    let dims_u = textureDimensions(reflection_policy_texture);
    let maximum = vec2<i32>(i32(dims_u.x) - 1, i32(dims_u.y) - 1);
    let policy = textureLoad(
        reflection_policy_texture,
        clamp(pixel, vec2<i32>(0), maximum),
        0
    );
    let quality = u32(settings.taa_params.z + 0.5);

    // G is not merely "planar capable": the depth prepass writes it only when
    // this surface actually won one of the finite realtime planar slots.
    if (quality >= 3u && policy.g >= 0.5) {
        return vec3<f32>(1.0, 0.05, 0.85);
    }

    // SSR is a current-frame/temporal result, so only promote the candidate to
    // green when the depth-aware history resolve carries a valid hit weight.
    if (quality >= 2u && policy.r >= 0.5 && settings.scene.z > 0.5) {
        let full_viewport = max(settings.aa.yz, vec2<f32>(1.0));
        let uv = (vec2<f32>(pixel) + vec2<f32>(0.5)) / full_viewport;
        let history_dims_u = textureDimensions(ssr_history_texture);
        let history_dims = vec2<f32>(f32(history_dims_u.x), f32(history_dims_u.y));
        let history_coord = uv * history_dims - vec2<f32>(0.5);
        let base_pixel = vec2<i32>(floor(history_coord));
        let f = fract(history_coord);
        let taps = array<SsrBilateralTap, 4>(
            ssr_bilateral_tap(base_pixel, (1.0 - f.x) * (1.0 - f.y), centre_depth),
            ssr_bilateral_tap(base_pixel + vec2<i32>(1, 0), f.x * (1.0 - f.y), centre_depth),
            ssr_bilateral_tap(base_pixel + vec2<i32>(0, 1), (1.0 - f.x) * f.y, centre_depth),
            ssr_bilateral_tap(base_pixel + vec2<i32>(1, 1), f.x * f.y, centre_depth)
        );
        var accumulated_alpha = 0.0;
        var total_weight = 0.0;
        for (var i = 0u; i < 4u; i = i + 1u) {
            accumulated_alpha += taps[i].value.a;
            total_weight += taps[i].weight;
        }
        if (total_weight > 1e-5 && accumulated_alpha / total_weight > 0.01) {
            return vec3<f32>(0.05, 1.0, 0.18);
        }
    }

    // A valid local cubemap/probe is the stable fallback after a failed SSR ray.
    let packed_policy_bits = u32(round(clamp(policy.a, 0.0, 1.0) * 3.0));
    if (quality >= 1u && (packed_policy_bits & 1u) != 0u) {
        return vec3<f32>(0.06, 0.20, 1.0);
    }
    if (quality >= 2u && policy.r >= 0.5) {
        return vec3<f32>(0.18, 0.18, 0.18);
    }
    return vec3<f32>(0.0);
}

fn froxel_value(x: u32, y: u32, z: u32) -> vec4<f32> {
    let cx = min(x, FROXEL_X - 1u);
    let cy = min(y, FROXEL_Y - 1u);
    let cz = min(z, FROXEL_Z - 1u);
    let index = cz * FROXEL_X * FROXEL_Y + cy * FROXEL_X + cx;
    return integrated_fog[index];
}

fn sample_integrated_fog(uv: vec2<f32>, depth: f32) -> vec4<f32> {
    let fx = clamp(uv.x, 0.0, 0.999999) * f32(FROXEL_X - 1u);
    let fy = clamp(uv.y, 0.0, 0.999999) * f32(FROXEL_Y - 1u);
    let normalized_z = clamp(
        log(max(depth, FROXEL_NEAR) / FROXEL_NEAR) / log(FROXEL_FAR / FROXEL_NEAR),
        0.0,
        1.0
    );
    let fz = clamp(
        normalized_z * f32(FROXEL_Z) - 1.0,
        0.0,
        f32(FROXEL_Z - 1u)
    );

    let x0 = u32(floor(fx));
    let y0 = u32(floor(fy));
    let z0 = u32(floor(fz));
    let x1 = min(x0 + 1u, FROXEL_X - 1u);
    let y1 = min(y0 + 1u, FROXEL_Y - 1u);
    let z1 = min(z0 + 1u, FROXEL_Z - 1u);
    let tx = fract(fx);
    let ty = fract(fy);
    let tz = fract(fz);

    let c000 = froxel_value(x0, y0, z0);
    let c100 = froxel_value(x1, y0, z0);
    let c010 = froxel_value(x0, y1, z0);
    let c110 = froxel_value(x1, y1, z0);
    let c001 = froxel_value(x0, y0, z1);
    let c101 = froxel_value(x1, y0, z1);
    let c011 = froxel_value(x0, y1, z1);
    let c111 = froxel_value(x1, y1, z1);
    let c00 = mix(c000, c100, tx);
    let c10 = mix(c010, c110, tx);
    let c01 = mix(c001, c101, tx);
    let c11 = mix(c011, c111, tx);
    let c0 = mix(c00, c10, ty);
    let c1 = mix(c01, c11, ty);
    return mix(c0, c1, tz);
}

fn apply_volumetric_fog(
    color: vec3<f32>,
    uv: vec2<f32>,
    depth: f32
) -> vec3<f32> {
    if (settings.scene.y <= 0.5 || !valid_depth(depth)) {
        return color;
    }
    // linear_depth includes depth-writing entities, so a player integrates fog
    // only up to itself rather than through to the BSP behind it.
    let volume = sample_integrated_fog(uv, min(depth, FROXEL_FAR));
    let transmittance = clamp(volume.a, 0.0, 1.0);
    return color * transmittance + max(volume.rgb, vec3<f32>(0.0));
}

// The whole ray, for a pixel with no surface: the extra layer froxel_fog.wgsl
// writes past the depth slices.
fn apply_sky_volumetric_fog(color: vec3<f32>, uv: vec2<f32>) -> vec3<f32> {
    if (settings.scene.y <= 0.5) {
        return color;
    }
    let grid = clamp(uv, vec2<f32>(0.0), vec2<f32>(0.999999)) * vec2<f32>(f32(FROXEL_X - 1u), f32(FROXEL_Y - 1u));
    let cell = vec2<u32>(floor(grid));
    let t = fract(grid);
    let base = FROXEL_Z * FROXEL_X * FROXEL_Y + cell.y * FROXEL_X + cell.x;
    let volume = mix(
        mix(integrated_fog[base], integrated_fog[base + 1u], t.x),
        mix(integrated_fog[base + FROXEL_X], integrated_fog[base + FROXEL_X + 1u], t.x),
        t.y
    );
    return color * clamp(volume.a, 0.0, 1.0) + max(volume.rgb, vec3<f32>(0.0));
}

// The rendered ocean is not in the linear-depth prepass, so water seen over no
// receiver (open sea, an unfloored pool) has no depth. Intersect its ray with
// the promoted water plane instead; the CPU only supplies the plane while the
// ocean is rendered there. Returns 0 where there is no such water.
fn void_water_distance(ray: vec3<f32>) -> f32 {
    let extent = settings.underwater.w;
    let eye = settings.camera_pos_time.xyz;
    if (extent <= 0.0 || ray.y > -1.0e-4 || eye.y <= settings.underwater.z) {
        return 0.0;
    }
    let distance_to_plane = (settings.underwater.z - eye.y) / ray.y;
    let hit = eye + ray * distance_to_plane;
    if (max(abs(hit.x - settings.cloud_foreground.y), abs(hit.z - settings.cloud_foreground.z)) > extent) {
        return 0.0;
    }
    return min(distance_to_plane, 999990.0);
}

// Atmosphere for a pixel with no depth: the void ocean, otherwise the sky.
// Without it the haze stops at the last surface and far hills read as cut-outs.
fn apply_void_atmosphere(color: vec3<f32>, uv: vec2<f32>) -> vec3<f32> {
    let hazy = settings.legacy_weather.w > 0.5;
    if (settings.scene.y <= 0.5 && !hazy) {
        return color;
    }
    let ray = world_ray(uv);
    let water = void_water_distance(ray);
    var result = color;
    if (water > 0.0) {
        result = apply_volumetric_fog(result, uv, water);
    } else {
        result = apply_sky_volumetric_fog(result, uv);
    }
    if (hazy) {
        result = apply_precipitation_haze(result, uv, water, ray.y);
    }
    return result;
}

fn precipitation_haze_field(uv: vec2<f32>) -> vec2<f32> {
    let mask_dims = textureDimensions(rain_haze_mask, 0);
    if (mask_dims.x == 0u || mask_dims.y == 0u) {
        return vec2<f32>(1.0, 0.5);
    }
    let field = textureSampleLevel(
        rain_haze_mask,
        scene_sampler,
        clamp(uv, vec2<f32>(0.0), vec2<f32>(1.0)),
        0.0
    ).rg;
    return clamp(field, vec2<f32>(0.0), vec2<f32>(1.0));
}

// Height above the eye over which precipitation haze thins by 1/e on rays that
// reach the sky. About the top of the simulated rain volume. Same as
// froxel_fog.wgsl.
const PRECIPITATION_HAZE_HEIGHT: f32 = 1200.0;

// Hazy distance past `start`. A ray to the sky (no valid depth) integrates the
// height falloff to infinity: unbounded at the horizon, where it meets the haze
// of the farthest surface, and thin overhead.
fn precipitation_travel(depth: f32, ray_y: f32, start: f32) -> f32 {
    if (valid_depth(depth)) {
        return max(depth - start, 0.0);
    }
    let climb = max(ray_y, 1.0e-4) / PRECIPITATION_HAZE_HEIGHT;
    return exp(-climb * start) / climb;
}

// Shared depth-aware 2D precipitation: the rain formulas are left intact,
// and snow adds only its own extinction/air tint. Both use the same shelter
// field and post draw. No snow fullscreen pass is introduced.
fn apply_precipitation_haze(color: vec3<f32>, uv: vec2<f32>, depth: f32, ray_y: f32) -> vec3<f32> {
    let rain_enabled = settings.rain.x > 0.5;
    let snow_clouds = clamp(settings.snow_haze.x, 0.0, 5.0);
    if (!rain_enabled && snow_clouds <= 0.001) {
        return color;
    }

    let haze_field = precipitation_haze_field(uv);
    let exposure = haze_field.x;
    if (exposure <= 0.001) {
        return color;
    }
    // The droplets are lit by the sky, so a night sky must not leave them glowing.
    let air_light = settings.legacy_weather.x;
    var result = color;
    if (rain_enabled) {
        // Individual streaks only need to sell the near/mid field. At distance, cheap
        // atmospheric extinction conveys the enormous number of unresolved droplets.
        // Tint from the authored sun color so sunset/storm lighting is preserved instead
        // of turning the world into generic gray fog.
        let intensity = clamp(settings.rain.y, 0.0, 1.0);
        // Haze is a property of the authored rain strength, not a separate user
        // control. Rust supplies the preset-derived value in settings.rain.z.
        let haze_strength = clamp(settings.rain.z, 0.0, 1.0);
        let gust = haze_field.y;
        // Still intentionally cheap depth haze, not the froxel volumetric system.
        // Heavy rain starts a little nearer and ramps density non-linearly so it
        // reads as a real downpour without adding another volumetric pass.
        let heavy = smoothstep(0.72, 1.0, intensity);
        let haze_start = mix(768.0, 620.0, heavy);
        let distance = precipitation_travel(depth, ray_y, haze_start);
        let density = mix(0.000110, 0.000335, intensity) * mix(1.0, 1.34, heavy) * haze_strength;
        // Replace the old independent sine curtain with the same low-frequency
        // GodotGrass gust field that bends grass and angles the rain. The field was
        // already evaluated in the 64-wide haze pass and packed into haze_field.y.
        let curtain = mix(0.78, 1.0, gust);
        let extinction = 1.0 - exp(-distance * density * curtain);
        let maximum = mix(0.31, 0.74, intensity) * mix(1.0, 1.10, heavy) * haze_strength;
        let amount = clamp(extinction, 0.0, maximum) * exposure;

        // Rain air is a cool blue-grey. It only borrows the sun's brightness, never its
        // colour: a warm sun must not turn distant walls pink.
        let sun_tint = max(settings.cloud_sun_color.rgb, vec3<f32>(0.04));
        let sun_brightness = clamp(luminance(sun_tint), 0.0, 1.0);
        let rain_air = vec3<f32>(0.39, 0.47, 0.57) * mix(0.94, 1.0, sun_brightness);
        let scene_luma = luminance(color);
        let haze_color = rain_air * mix(0.62, 1.08, clamp(scene_luma, 0.0, 1.0)) * air_light;
        result = mix(result, haze_color, amount);
    }

    if (snow_clouds > 0.001) {
        // Match the froxel snow scale: sqrt stacked cloud count, nearer
        // atmospheric onset than rain, and bounded optical depth.
        // Flakes handle nearby turbulence; the haze stays low-frequency.
        let travel = precipitation_travel(depth, ray_y, 490.0);
        let density = 0.000145 * sqrt(snow_clouds);
        let curtain = mix(0.90, 1.0, haze_field.y);
        let extinction = 1.0 - exp(-travel * density * curtain);
        let maximum = clamp(0.40 + 0.105 * (snow_clouds - 1.0), 0.0, 0.78);
        let amount = min(extinction, maximum) * exposure;
        // Cold, high-albedo flakes scatter a pale blue-white ambience without
        // turning every background solid white under a strong warm sun.
        let sun_brightness = clamp(luminance(max(settings.cloud_sun_color.rgb,
            vec3<f32>(0.04))), 0.0, 1.0);
        let snow_air = vec3<f32>(0.78, 0.84, 0.91) * mix(0.77, 0.93, sun_brightness) * air_light;
        result = mix(result, snow_air, amount);
    }
    return result;
}

// Cheap distance-domain atmosphere for the modernized legacy r_we clouds.
// This intentionally stays out of the froxel volume: spacedust needs only
// one exponential, and acid rain can reuse rain's shelter mask.
fn apply_legacy_weather_air(color_in: vec3<f32>, uv: vec2<f32>, depth: f32) -> vec3<f32> {
    var color = color_in;
    let space = clamp(settings.legacy_weather.y, 0.0, 1.25);
    let acid = clamp(settings.legacy_weather.z, 0.0, 1.0);
    let has_surface = valid_depth(depth);

    if (space > 0.001 && has_surface) {
        // Spacedust is particulate, not terrestrial fog. Keep its depth veil
        // restrained so black space stays black and the motes remain the read.
        let travel = max(depth - 820.0, 0.0);
        let extinction = 1.0 - exp(-travel * 0.000075 * space);
        let amount = min(extinction, 0.12 * min(space, 1.0));
        let cold_dust = vec3<f32>(0.18, 0.225, 0.29);
        color = mix(color, cold_dust, amount);
    }

    if (acid > 0.001) {
        // Acid rain shares rain's low-resolution outdoor/shelter classification;
        // it must disappear promptly when the camera moves under cover.
        let field = precipitation_haze_field(uv);
        let exposure = field.x;
        if (exposure > 0.001) {
            let travel = select(1050.0, max(depth - 310.0, 0.0), has_surface);
            let extinction = 1.0 - exp(-travel * 0.00036 * acid);
            let ceiling = select(0.24, 0.42, has_surface);
            let amount = min(extinction, ceiling) * exposure;
            let luma = clamp(luminance(color), 0.0, 1.0);
            let toxic_air = vec3<f32>(0.18, 0.35, 0.145) * mix(0.72, 1.04, luma);
            color = mix(color, toxic_air, amount);
        }
    }

    return color;
}

// Pipeline-overridable feature mask for fs_main (`PostFeatures` in
// renderer/post/pipelines.rs). Each bit gates a branch that is already an exact
// identity when its uniform is off, so a pipeline built for the current uniform
// draws the same image while unused branches compile out (fewer registers,
// higher occupancy). The default enables everything: the general pipeline.
override POST_FEATURES: u32 = 0xffffffffu;
const POST_FEATURE_FXAA: u32 = 1u;
const POST_FEATURE_MOTION_BLUR: u32 = 2u;
const POST_FEATURE_DOF: u32 = 4u;
const POST_FEATURE_DEPTH_EFFECTS: u32 = 8u;
const POST_FEATURE_CLOUDS: u32 = 16u;
const POST_FEATURE_WEATHER_AIR: u32 = 32u;
const POST_FEATURE_BLOOM: u32 = 64u;
const POST_FEATURE_HALATION: u32 = 128u;
const POST_FEATURE_NIGHT: u32 = 256u;
const POST_FEATURE_REFLECTION_DEBUG: u32 = 1024u;

fn post_feature(bit: u32) -> bool {
    return (POST_FEATURES & bit) != 0u;
}

// Shared by full, rain-only and temporal post. Unlike the TAA history pixel
// helper, this retains the original depth-pixel conversion before clamping.
fn post_depth_pixel(uv: vec2<f32>) -> vec2<i32> {
    let dims = textureDimensions(linear_depth_texture);
    let dims_f = vec2<f32>(f32(dims.x), f32(dims.y));
    let max_pixel = vec2<i32>(i32(dims.x) - 1, i32(dims.y) - 1);
    let raw_pixel = vec2<i32>(
        i32(uv.x * dims_f.x),
        i32(uv.y * dims_f.y)
    );
    return clamp(raw_pixel, vec2<i32>(0), max_pixel);
}

fn post_exposed_display(input_color: vec3<f32>) -> vec3<f32> {
    var color = input_color;
    color *= exp2(settings.grain.w + (auto_exposure_state.exposure_ev * settings.exposure_controls.x));
    return display_mapping(color);
}

fn post_vignette(input_color: vec3<f32>, uv: vec2<f32>) -> vec3<f32> {
    var color = input_color;
    if (settings.film.z > 0.5) {
        let edge = smoothstep(0.28, 0.78, distance(uv, vec2<f32>(0.5)));
        color *= 1.0 - edge * 0.28;
    }
    return color;
}

fn full_post_common(input: VertexOut) -> vec4<f32> {
    let gamma = max(settings.color.x, 0.05);
    let bloom_enabled = settings.color.z > 0.5;
    let ssao_enabled = settings.color.w > 0.5;
    let halation_enabled = settings.film.x > 0.5;
    let fxaa_enabled = settings.aa.x > 0.5;
    let viewport = max(settings.aa.yz, vec2<f32>(1.0));
    let texel = 1.0 / viewport;

    let pixel = post_depth_pixel(input.uv);
    let centre_depth = depth_at_pixel(pixel);

    var color = scene(input.uv);

    if (post_feature(POST_FEATURE_REFLECTION_DEBUG) && settings.taa_params.y > 0.5) {
        color = reflection_debug_color(pixel, centre_depth, color);
        return vec4<f32>(color, 1.0);
    }

    if (post_feature(POST_FEATURE_FXAA) && fxaa_enabled) {
        color = fxaa_color(input.uv, texel);
    }

    if (post_feature(POST_FEATURE_MOTION_BLUR)) {
        color = camera_motion_blur(input.uv, color, centre_depth);
    }
    if (post_feature(POST_FEATURE_DOF)) {
        color = depth_of_field(input.uv, color, centre_depth);
    }

    // Without the bit, puddles, SSR, contact shadows, SSAO, volumetric/void/sky
    // fog and haze are all off, and both branches would return `color`.
    if (post_feature(POST_FEATURE_DEPTH_EFFECTS)) {
        if (valid_depth(centre_depth)) {
            let world = world_position(input.uv, centre_depth);
            let normal = surface_normal(pixel);
            let puddle = post_puddle_amount(world, normal.y);
            color = finalize_puddle_film(color, world, puddle);
            color = temporal_ssr_color(pixel, centre_depth, color, puddle);
            let contact_factor = contact_shadow_factor(pixel, world, centre_depth);
            if (settings.scene.x > 1.5) {
                return vec4<f32>(contact_shadow_debug_color(contact_factor), 1.0);
            }
            color *= contact_factor;
            if (ssao_enabled) {
                color *= ssao_factor(pixel, centre_depth);
            }
            color = apply_volumetric_fog(color, input.uv, centre_depth);
            if (settings.legacy_weather.w > 0.5) {
                color = apply_precipitation_haze(color, input.uv, centre_depth, 0.0);
            }
        } else {
            color = apply_void_atmosphere(color, input.uv);
        }
    }

    if (post_feature(POST_FEATURE_WEATHER_AIR)) {
        color = apply_legacy_weather_air(color, input.uv, centre_depth);
    }

    if (settings.color.y == 5.0) {
        color += textureSampleLevel(bloom_half_texture, scene_sampler, input.uv, 0.0).rgb;
    } else if (post_feature(POST_FEATURE_BLOOM) && bloom_enabled) {
        let levels = bloom_levels(input.uv);
        // Rain scatters light: lamps and signs bloom wider in wet air.
        color += bloom_color(levels) * (0.32 * (1.0 + 0.6 * settings.weather_look.y));
        if (halation_enabled) {
            let red_return = halation_red_levels(levels);
            color = apply_film_halation(color, red_return);
        }
    } else if (post_feature(POST_FEATURE_HALATION) && halation_enabled) {
        let red_return = halation_red(input.uv);
        color = apply_film_halation(color, red_return);
    }

    if (post_feature(POST_FEATURE_NIGHT)) {
        color = native_night_scene(color, input.uv);
    }
    color = post_exposed_display(color);

    color = output_gamma_color(color, gamma);
    color = purple_fringe_color(input.uv, color);
    color = apply_rain_grade(color, settings.weather_look.y);
    color = apply_color_lut(color);
    color = post_vignette(color, input.uv);
    color = film_grain(color, input.uv);
    // Final framebuffer overbright after all color transforms, as in #1349.
    color = post_overbright_gain(color);
    if (abs(settings.color.y - 3.0) > 0.25) {
        color = output_dither_srgb8(color, input.position.xy);
    }
    return vec4<f32>(color, 1.0);
}

@fragment
fn fs_main(input: VertexOut) -> @location(0) vec4<f32> {
    return full_post_common(input);
}

// Thermal replaces the whole display grade: none of the visible-light post
// stack (SSR, fog, clouds, bloom, LUT, grain) means anything in long-wave IR,
// and skipping it keeps the textures and lighting from leaking through.
@fragment
fn fs_main_thermal(input: VertexOut) -> @location(0) vec4<f32> {
    let color = thermal_post_color(input.uv, input.position.xy);
    return vec4<f32>(select(color, color * 2.0, settings.snow_haze.w > 0.5), 1.0);
}

// Real infrared photography detects *reflected* near-IR illumination, not
// emitted thermal radiation. This is a fast, material-aware approximation:
// one scene sample plus one policy/depth load, with no extra post passes.
@fragment
fn fs_main_nir(input: VertexOut) -> @location(0) vec4<f32> {
    return vec4<f32>(nir_photo_color(input.uv), 1.0);
}

// Specialized A/B path for frames where rain is the only spatial post effect.
// It deliberately preserves rain's depth haze/froxel composite, final puddle film,
// wet-weather grade and compact display grading while avoiding unrelated post work.
@fragment
fn fs_rain_only(input: VertexOut) -> @location(0) vec4<f32> {
    let gamma = max(settings.color.x, 0.05);
    let pixel = post_depth_pixel(input.uv);
    let centre_depth = depth_at_pixel(pixel);

    var color = scene(input.uv);
    if (valid_depth(centre_depth)) {
        let world = world_position(input.uv, centre_depth);
        let normal = surface_normal(pixel);
        let puddle = post_puddle_amount(world, normal.y);
        color = finalize_puddle_film(color, world, puddle);
        color = apply_volumetric_fog(color, input.uv, centre_depth);
        if (settings.legacy_weather.w > 0.5) {
            color = apply_precipitation_haze(color, input.uv, centre_depth, 0.0);
        }
    } else {
        color = apply_void_atmosphere(color, input.uv);
    }
    color = apply_legacy_weather_air(color, input.uv, centre_depth);

    color = native_night_scene(color, input.uv);
    color = post_exposed_display(color);
    color = output_gamma_color(color, gamma);
    color = apply_rain_grade(color, settings.weather_look.y);
    color = apply_color_lut(color);
    color = post_vignette(color, input.uv);
    color = post_overbright_gain(color);
    if (abs(settings.color.y - 3.0) > 0.25) {
        color = output_dither_srgb8(color, input.position.xy);
    }
    return vec4<f32>(color, 1.0);
}

struct TaaFragmentOut {
    @location(0) display: vec4<f32>,
    @location(1) history: vec4<f32>,
};

fn taa_post_common(input: VertexOut) -> TaaFragmentOut {
    let gamma = max(settings.color.x, 0.05);
    let bloom_enabled = settings.color.z > 0.5;
    let ssao_enabled = settings.color.w > 0.5;
    let halation_enabled = settings.film.x > 0.5;
    let fxaa_enabled = settings.aa.x > 0.5;
    let viewport = max(settings.aa.yz, vec2<f32>(1.0));
    let texel = 1.0 / viewport;

    let pixel = post_depth_pixel(input.uv);
    let centre_depth = depth_at_pixel(pixel);

    if (settings.taa_params.y > 0.5) {
        let debug_color = reflection_debug_color(pixel, centre_depth, scene(input.uv));
        var debug_out: TaaFragmentOut;
        debug_out.display = vec4<f32>(debug_color, 1.0);
        debug_out.history = vec4<f32>(debug_color, 1.0);
        return debug_out;
    }

    let taa = taa_resolve_bevy(input.uv);
    let temporal_history = taa.color;
    var color = taa_display_color(taa.color);

    if (fxaa_enabled) {
        color = fxaa_color(input.uv, texel);
    }

    color = camera_motion_blur(input.uv, color, centre_depth);
    color = depth_of_field(input.uv, color, centre_depth);

    if (valid_depth(centre_depth)) {
        let world = world_position(input.uv, centre_depth);
        let normal = surface_normal(pixel);
        let puddle = post_puddle_amount(world, normal.y);
        color = finalize_puddle_film(color, world, puddle);
        color = temporal_ssr_color(pixel, centre_depth, color, puddle);
        let contact_factor = contact_shadow_factor(pixel, world, centre_depth);
        if (settings.scene.x > 1.5) {
            let debug_color = vec4<f32>(contact_shadow_debug_color(contact_factor), 1.0);
            return TaaFragmentOut(debug_color, debug_color);
        }
        color *= contact_factor;
        if (ssao_enabled) {
            color *= ssao_factor(pixel, centre_depth);
        }
        color = apply_volumetric_fog(color, input.uv, centre_depth);
        if (settings.legacy_weather.w > 0.5) {
            color = apply_precipitation_haze(color, input.uv, centre_depth, 0.0);
        }
    } else {
        color = apply_void_atmosphere(color, input.uv);
    }

    color = apply_legacy_weather_air(color, input.uv, centre_depth);

    if (settings.color.y == 5.0) {
        color += textureSampleLevel(bloom_half_texture, scene_sampler, input.uv, 0.0).rgb;
    } else if (bloom_enabled) {
        let levels = bloom_levels(input.uv);
        // Rain scatters light: lamps and signs bloom wider in wet air.
        color += bloom_color(levels) * (0.32 * (1.0 + 0.6 * settings.weather_look.y));
        if (halation_enabled) {
            let red_return = halation_red_levels(levels);
            color = apply_film_halation(color, red_return);
        }
    } else if (halation_enabled) {
        let red_return = halation_red(input.uv);
        color = apply_film_halation(color, red_return);
    }

    color = native_night_scene(color, input.uv);
    color = post_exposed_display(color);

    color = output_gamma_color(color, gamma);
    color = purple_fringe_color(input.uv, color);
    color = apply_rain_grade(color, settings.weather_look.y);
    color = apply_color_lut(color);
    color = post_vignette(color, input.uv);
    color = film_grain(color, input.uv);
    color = post_overbright_gain(color);
    var out: TaaFragmentOut;
    // Dither every SDR presentation (an Rgba16Float scene still quantizes at
    // the 8-bit swapchain; only native HDR output, tone_mapping 3, skips it),
    // while temporal history must always stay free of the ordered pattern.
    var display_color = color;
    if (abs(settings.color.y - 3.0) > 0.25) {
        display_color = output_dither_srgb8(color, input.position.xy);
    }
    out.display = vec4<f32>(display_color, 1.0);
    out.history = vec4<f32>(temporal_history, taa.history_confidence);
    return out;
}

@fragment
fn fs_main_taa(input: VertexOut) -> TaaFragmentOut {
    return taa_post_common(input);
}

// The camera is not jittered while thermal is on (draw.rs), so the heat field
// is already stable. History just tracks the raw scene so switching thermal
// off resumes TAA from a current frame instead of a stale one.
@fragment
fn fs_main_taa_thermal(input: VertexOut) -> TaaFragmentOut {
    var current = textureLoad(scene_texture, taa_pixel_from_uv(input.uv, textureDimensions(scene_texture)), 0).rgb;
    if (settings.taa_params.x > 0.5) {
        current = taa_tonemap(current);
    }
    var out: TaaFragmentOut;
    let thermal = thermal_post_color(input.uv, input.position.xy);
    out.display = vec4<f32>(select(thermal, thermal * 2.0, settings.snow_haze.w > 0.5), 1.0);
    out.history = vec4<f32>(current, 1.0);
    return out;
}

// NIR has no moving heat field. Just like the separate LWIR TAA entry,
// preserve current scene history for an instant return to normal vision.
@fragment
fn fs_main_taa_nir(input: VertexOut) -> TaaFragmentOut {
    var current = textureLoad(scene_texture, taa_pixel_from_uv(input.uv, textureDimensions(scene_texture)), 0).rgb;
    if (settings.taa_params.x > 0.5) { current = taa_tonemap(current); }
    var out: TaaFragmentOut;
    out.display = vec4<f32>(nir_photo_color(input.uv), 1.0);
    out.history = vec4<f32>(current, 1.0);
    return out;
}

// PHOTOGRAPHIC_NEAR_IR_LIBRARY
// Reflected near-infrared approximation (Heron material-aware NIR approach;
// not copied code). No thermal physics: bright skin/foliage, dark sky/water,
// original scene illumination/shadow detail and monochrome photographic tone.
// The world prepass writes estimated NIR reflectance to policy.b only in mode 6;
// entity policy.b still identifies props (.81) versus warm bodies (.83+).
fn nir_photo_color(uv: vec2<f32>) -> vec3<f32> {
    let dims = vec2<i32>(textureDimensions(linear_depth_texture));
    let pixel = clamp(vec2<i32>(uv * vec2<f32>(dims)), vec2<i32>(0), dims - vec2<i32>(1));
    let depth = textureLoad(linear_depth_texture, pixel, 0).x;
    let rgb = max(scene(uv), vec3<f32>(0.0));
    let visible = luminance(rgb);
    var reflected = 0.0;
    if (!valid_depth(depth)) {
        // Clear NIR skies are nearly black (little backscatter). Preserve
        // very bright solar discs and flashes rather than painting them black.
        reflected = 0.018 + 0.12 * smoothstep(0.4, 1.3, visible)
            + 0.85 * smoothstep(1.4, 5.0, visible);
    } else {
        let policy = textureLoad(reflection_policy_texture, pixel, 0);
        var reflectance = clamp(policy.b, 0.02, 0.80);
        // Model policy B is deliberately outside the world reflectance range.
        if (policy.r < 0.5 && policy.b > 0.822) {
            // Existing Ghoul2 chest/head proximity is *anatomical* here, not
            // its thermal heat value: bright living skin/body and dark eyes,
            // while keeping visible high-frequency detail in the final grade.
            let anatomy = clamp((policy.b - 0.83) / 0.17, 0.0, 1.0);
            reflectance = 0.64 + 0.19 * anatomy;
        } else if (policy.r < 0.5 && policy.b > 0.804) {
            reflectance = 0.40; // MD3 props / weapons, no invented skin
        }
        // Scene luminance supplies received lighting and baked/dynamic
        // shadows. Material reflectance is a separate input; we do NOT just
        // desaturate RGB or use thermal heat. Preserve some texture contrast.
        let irradiance = clamp(sqrt(visible * 1.55), 0.08, 1.38);
        let photographic_detail = clamp(visible / (visible + 0.55), 0.0, 1.0);
        reflected = reflectance * irradiance * (0.82 + 0.30 * photographic_detail);
    }
    // Monochrome negative with compressed highlights and strong black point.
    // One rational film shoulder; no per-pixel convolution or temporal noise.
    let exposure = max(reflected * 1.28 - 0.026, 0.0);
    let film = clamp(exposure * (1.0 + exposure * 0.42)
        / (exposure * (1.0 + exposure * 0.42) + 0.27), 0.0, 1.0);
    let gamma = max(settings.color.x, 0.05);
    let linear = pow(vec3<f32>(film), vec3<f32>(1.0 / gamma));
    // Match the thermal display path's optional overbright (8-bit/HDR).
    return select(linear, linear * 2.0, settings.snow_haze.w > 0.5);
}

// THERMAL_VISION_LIBRARY
// Stylised long-wave IR view (r_thermalVision). Heat is a smooth scalar built
// from what the prepass knows about each pixel, never from its visible color:
//   world    - q3map material baseline (thermal BSP prepass, policy.b <= 0.8),
//              warmed by sun-facing orientation and a depth-aware low-pass of
//              the received light, plus slow world-anchored soak blotches;
//   props    - models without heat sources (policy.b 0.81): a little above
//              ambient;
//   bodies   - Ghoul2 skeletons with a chest/head (policy.b 0.83..1.0): AvP
//              (1999) heat-source distance, see thermal_body_heat;
//   emitters - lit saber blades (CPU screen capsules, thermal_saber_heat),
//              authored JKA `glow` stages (thermal_glow_heat), and as a
//              fallback any very bright HDR pixel (muzzle flash, explosions).
// Air between camera and surface pulls heat toward ambient, warm things bloom
// a halo into their surroundings, and the result goes through a sensor stage
// (softness, 30 Hz noise, column pattern) and a palette. Palettes are display
// (sRGB) colors decoded for the sRGB output target.

const THERMAL_SKY_HEAT: f32 = 0.03;
const THERMAL_AIR_HEAT: f32 = 0.11;
const THERMAL_PROP_HEAT: f32 = 0.19; // align generic props with BSP metal
const THERMAL_CLASS_WORLD: u32 = 0u;
const THERMAL_CLASS_PROP: u32 = 1u;
const THERMAL_CLASS_BODY: u32 = 2u;

struct ThermalTap {
    depth: f32,
    lum: f32,
    heat: f32,
    // 0..1: how strongly this pixel radiates a halo (bodies, emitters).
    warm: f32,
    class_id: u32,
};

fn thermal_class(policy: vec4<f32>) -> u32 {
    // Entities never set R (SSR eligible); the thermal BSP prepass caps B at
    // 0.8 (byte 204), cold models write 0.81 (207), bodies 0.83+ (212+).
    if (policy.r < 0.5 && policy.b > 0.822) { return THERMAL_CLASS_BODY; }
    if (policy.r < 0.5 && policy.b > 0.804) { return THERMAL_CLASS_PROP; }
    return THERMAL_CLASS_WORLD;
}

// AvP (1999) kshape.c PredatorThermalVisionPolygon_Construct. The model
// prepass stores alpha, the distance to the nearest heat source (chest, head)
// normalised to 1024 mm, as B = 0.83 + 0.17 * (1 - alpha). AvP adds
// GetSin(CloakingPhase) >> 3 (a +-1/8 pulse, 2 s period) and colours by
// alpha^2 over five bands: red, yellow, green, cyan, blue. Those bands land on
// the Predator palette's 0.875 (red) .. 0.25 (blue) stops.
fn thermal_body_heat(policy_b: f32) -> f32 {
    let distance = 1.0 - clamp((policy_b - 0.83) / 0.17, 0.0, 1.0);
    let alpha = min(distance + 0.125 * sin(settings.camera_pos_time.w * 3.14159265), 1.0);
    return 0.875 - 0.625 * alpha * alpha;
}

// Fraction of a surface's heat contrast lost to the air in front of it.
fn thermal_air_fade(depth: f32) -> f32 {
    return 0.78 * (1.0 - exp(-depth / 2600.0));
}

fn thermal_emitter(lum: f32) -> f32 {
    return smoothstep(2.2, 7.0, lum);
}

fn thermal_tap(pixel: vec2<i32>) -> ThermalTap {
    let dims = vec2<i32>(textureDimensions(linear_depth_texture));
    let p = clamp(pixel, vec2<i32>(0), dims - vec2<i32>(1));
    var out: ThermalTap;
    out.depth = textureLoad(linear_depth_texture, p, 0).x;
    let uv = (vec2<f32>(p) + vec2<f32>(0.5)) / vec2<f32>(dims);
    out.lum = luminance(max(textureSampleLevel(scene_texture, scene_sampler, uv, 0.0).rgb, vec3<f32>(0.0)));
    let emitter = thermal_emitter(out.lum);
    if (!valid_depth(out.depth)) {
        // Sky is the coldest thing in view; the sun or an explosion against it
        // still radiates.
        out.heat = mix(THERMAL_SKY_HEAT, 1.0, emitter);
        out.warm = emitter;
        out.class_id = THERMAL_CLASS_WORLD;
        return out;
    }
    let policy = textureLoad(reflection_policy_texture, p, 0);
    out.class_id = thermal_class(policy);
    var heat = clamp(policy.b, 0.0, 0.8);
    var fade = thermal_air_fade(out.depth);
    var warm = 0.0;
    if (out.class_id == THERMAL_CLASS_BODY) {
        heat = thermal_body_heat(policy.b);
        // Far hotter than the air, so a body keeps its contrast much further.
        fade *= 0.5;
        // The chest and head glow; limbs out at AvP's blue band barely do.
        warm = (1.0 - fade) * clamp((heat - 0.25) / 0.625, 0.0, 1.0);
    } else if (out.class_id == THERMAL_CLASS_PROP) {
        heat = THERMAL_PROP_HEAT;
    }
    heat = mix(heat, THERMAL_AIR_HEAT, fade);
    out.heat = mix(heat, 1.0, emitter);
    out.warm = max(warm, emitter);
    return out;
}

// Lit saber blades are additive FX with no depth, and an idle blade is not
// bright enough for the HDR fallback (only a swing's stacked trail was). The
// CPU projects every lit blade to a screen capsule for the clouds
// (cloud_foreground_uniform; packed while thermal is on too). A blade is
// plasma: a white-hot core and a hot glow out to its drawn glow radius.
fn thermal_saber_heat(uv: vec2<f32>, depth: f32) -> f32 {
    let count = u32(settings.cloud_foreground.x);
    let pixel = uv * max(settings.aa.yz, vec2<f32>(1.0));
    var heat = 0.0;
    for (var i = 0u; i < count; i = i + 1u) {
        let segment = settings.cloud_blades[i * 2u];
        let extent = settings.cloud_blades[i * 2u + 1u];
        // Geometry in front of the blade's nearest point hides it.
        if (valid_depth(depth) && depth < extent.y - 4.0) {
            continue;
        }
        let along = segment.zw - segment.xy;
        let h = clamp(dot(pixel - segment.xy, along) / max(dot(along, along), 1.0e-4), 0.0, 1.0);
        let distance_px = length(pixel - (segment.xy + along * h));
        let core = 1.0 - smoothstep(extent.x * 0.22, extent.x * 0.45, distance_px);
        let glow = 1.0 - smoothstep(extent.x * 0.3, extent.x * 1.8, distance_px);
        heat = max(heat, max(core, glow * glow * 0.75));
    }
    return heat;
}

// Authored JKA Dynamic Glow: stages with the `glow` keyword (lamps, screens,
// saber and flame FX that carry it) are JKA's own emissive marker. Thermal
// forces the authored-only glow pyramid on (post/settings.rs), so the bloom
// levels hold just those stages: the half level is the source, the coarser
// levels its heat halo.
fn thermal_glow_heat(uv: vec2<f32>) -> vec2<f32> {
    if (settings.color.z < 0.5) {
        return vec2<f32>(0.0);
    }
    let half = luminance(textureSampleLevel(bloom_half_texture, scene_sampler, uv, 0.0).rgb);
    let wide = luminance(textureSampleLevel(bloom_quarter_texture, scene_sampler, uv, 0.0).rgb * 0.6
        + textureSampleLevel(bloom_eighth_texture, scene_sampler, uv, 0.0).rgb * 0.4);
    // Small additive bulbs are diluted at half resolution; strengthen the
    // heat core without making the ordinary gameplay glow pyramid brighter.
    return vec2<f32>(smoothstep(0.015, 0.22, half), smoothstep(0.008, 0.22, wide));
}

fn thermal_lattice(c: vec3<i32>) -> f32 {
    let h = pcg_hash(u32(c.x) * 73856093u ^ u32(c.y) * 19349663u ^ u32(c.z) * 83492791u);
    return f32(h) * (1.0 / 4294967295.0);
}

fn thermal_value_noise(p: vec3<f32>) -> f32 {
    let cell = floor(p);
    let f = p - cell;
    let u = f * f * (vec3<f32>(3.0) - 2.0 * f);
    let c = vec3<i32>(cell);
    let x00 = mix(thermal_lattice(c), thermal_lattice(c + vec3<i32>(1, 0, 0)), u.x);
    let x10 = mix(thermal_lattice(c + vec3<i32>(0, 1, 0)), thermal_lattice(c + vec3<i32>(1, 1, 0)), u.x);
    let x01 = mix(thermal_lattice(c + vec3<i32>(0, 0, 1)), thermal_lattice(c + vec3<i32>(1, 0, 1)), u.x);
    let x11 = mix(thermal_lattice(c + vec3<i32>(0, 1, 1)), thermal_lattice(c + vec3<i32>(1, 1, 1)), u.x);
    return mix(mix(x00, x10, u.y), mix(x01, x11, u.y), u.z);
}

fn thermal_heat(uv: vec2<f32>, pixel: vec2<i32>) -> f32 {
    let scale = max(settings.aa.z / 1080.0, 0.5);
    let centre = thermal_tap(pixel);

    // Sensor softness: a tent over the four diagonals at about one 1080p
    // pixel. Thermal imagers are soft, and it keeps thin geometry from
    // sparkling.
    let r = i32(max(round(scale), 1.0));
    var heat = (centre.heat * 2.0
        + thermal_tap(pixel + vec2<i32>(-r, -r)).heat
        + thermal_tap(pixel + vec2<i32>(r, -r)).heat
        + thermal_tap(pixel + vec2<i32>(-r, r)).heat
        + thermal_tap(pixel + vec2<i32>(r, r)).heat) / 6.0;

    // Two staggered six-tap rings (about 5 and 12 1080p pixels) feed the heat
    // halo and a depth-aware low-pass of the lighting.
    var ring_weight = 0.0;
    var warm_weight = 0.0;
    var warm_heat = 0.0;
    var light_sum = centre.lum;
    var light_weight = 1.0;
    for (var i = 0u; i < 12u; i = i + 1u) {
        let outer = i >= 6u;
        let angle = f32(i) * 1.0471976 + select(0.0, 0.5235988, outer);
        let radius = select(5.0, 12.0, outer) * scale;
        let offset = vec2<i32>(round(vec2<f32>(cos(angle), sin(angle)) * radius));
        let tap = thermal_tap(pixel + offset);
        let w = select(1.0, 0.6, outer);
        ring_weight += w;
        warm_weight += tap.warm * w;
        warm_heat += tap.warm * tap.heat * w;
        if (tap.class_id == THERMAL_CLASS_WORLD && valid_depth(tap.depth)
            && abs(tap.depth - centre.depth) < centre.depth * 0.06 + 4.0) {
            light_sum += tap.lum;
            light_weight += 1.0;
        }
    }

    // Bodies carry their whole gradient from the prepass; only the world gets
    // screen-space detail.
    if (valid_depth(centre.depth) && centre.class_id == THERMAL_CLASS_WORLD) {
        let contrast = 1.0 - thermal_air_fade(centre.depth);
        let normal = surface_normal(pixel);
        let toward_sun = -normalize(settings.cloud_sun_direction.xyz);
        let sun = clamp(settings.cloud_sun_direction.w / 250.0, 0.0, 1.0)
            * clamp(dot(normal, toward_sun), 0.0, 1.0)
            * step(0.02, toward_sun.y);
        // Received light, low-passed so it is lighting, not texture.
        let lighting = light_sum / light_weight;
        let world = world_position(uv, centre.depth);
        let soak = thermal_value_noise(world / 220.0) * 0.7
            + thermal_value_noise(world / 60.0) * 0.3 - 0.5;
        let detail = 0.07 * sun
            + 0.11 * (lighting / (lighting + 0.6))
            + 0.025 * normal.y
            + 0.09 * soak;
        heat += detail * contrast;
    }

    // Heat bloom: warm neighbours lift their surroundings toward their own
    // heat, never pull a hotter pixel down. A body keeps its own gradient.
    if (warm_weight > 0.0 && centre.class_id != THERMAL_CLASS_BODY) {
        let halo_heat = warm_heat / warm_weight * 0.85;
        let coverage = warm_weight / ring_weight;
        heat = max(heat, mix(heat, halo_heat, pow(coverage, 0.75) * 0.85));
    }

    // Emitters sit on top of everything else (their halos included).
    let glow = thermal_glow_heat(uv);
    heat = max(heat, mix(heat, 0.78, glow.y * 0.8));
    heat = max(heat, mix(heat, 1.0, glow.x));
    heat = max(heat, mix(heat, 1.0, thermal_saber_heat(uv, centre.depth)));

    // Camera collision-medium classification: lava wins over water for
    // overlapping volumes. Native BSP water is cold even when enhanced ocean
    // rendering is disabled; lava makes the entire view white-hot.
    if (settings.exposure_controls.w > 1.5) {
        heat = 0.96 + 0.04 * heat;
    } else if (settings.exposure_controls.w > 0.5) {
        heat = 0.045 + heat * 0.15;
    }
    return clamp(heat, 0.0, 1.0);
}

// Uniformly spaced display-space color stops.
fn thermal_ramp9(t: f32, stops: array<vec3<f32>, 9>) -> vec3<f32> {
    var s = stops;
    let x = clamp(t, 0.0, 1.0) * 8.0;
    let i = min(u32(x), 7u);
    return mix(s[i], s[i + 1u], x - f32(i));
}

fn thermal_palette(heat: f32, mode: u32) -> vec3<f32> {
    let t = clamp(heat, 0.0, 1.0);
    if (mode == 2u) { return vec3<f32>(pow(t, 0.85)); } // white hot
    if (mode == 3u) { return vec3<f32>(1.0 - pow(t, 0.85)); } // black hot
    if (mode == 4u) { // ironbow
        return thermal_ramp9(t, array<vec3<f32>, 9>(
            vec3<f32>(0.00, 0.00, 0.04), vec3<f32>(0.10, 0.02, 0.28),
            vec3<f32>(0.33, 0.02, 0.50), vec3<f32>(0.60, 0.04, 0.50),
            vec3<f32>(0.84, 0.18, 0.30), vec3<f32>(0.96, 0.42, 0.08),
            vec3<f32>(1.00, 0.66, 0.06), vec3<f32>(1.00, 0.86, 0.36),
            vec3<f32>(1.00, 1.00, 0.92)));
    }
    // Predator: indigo/blue cold world, cyan-green halo, yellow-orange-red
    // bodies, white-hot emitters.
    return thermal_ramp9(t, array<vec3<f32>, 9>(
        vec3<f32>(0.02, 0.00, 0.10), vec3<f32>(0.05, 0.03, 0.38),
        vec3<f32>(0.05, 0.20, 0.80), vec3<f32>(0.00, 0.55, 0.90),
        vec3<f32>(0.05, 0.80, 0.45), vec3<f32>(0.70, 0.92, 0.10),
        vec3<f32>(1.00, 0.75, 0.00), vec3<f32>(1.00, 0.25, 0.02),
        vec3<f32>(1.00, 0.95, 0.85)));
}

fn thermal_srgb_decode(c: vec3<f32>) -> vec3<f32> {
    let v = clamp(c, vec3<f32>(0.0), vec3<f32>(1.0));
    return select(pow((v + vec3<f32>(0.055)) / 1.055, vec3<f32>(2.4)), v / 12.92, v <= vec3<f32>(0.04045));
}

fn thermal_post_color(uv: vec2<f32>, position: vec2<f32>) -> vec3<f32> {
    let mode = u32(round(settings.exposure_controls.z));
    let viewport = max(settings.aa.yz, vec2<f32>(1.0));
    let scale = max(viewport.y / 1080.0, 0.5);
    let dims = vec2<i32>(textureDimensions(linear_depth_texture));
    let pixel = clamp(vec2<i32>(uv * vec2<f32>(dims)), vec2<i32>(0), dims - vec2<i32>(1));
    var heat = thermal_heat(uv, pixel);
    let gamma = max(settings.color.x, 0.05);
    if (mode == 5u) {
        return pow(thermal_srgb_decode(vec3<f32>(heat)), vec3<f32>(1.0 / gamma));
    }

    // Microbolometer noise: temporal at a 30 Hz sensor rate (per rendered
    // frame it reads as shimmer at high FPS) plus a fixed column pattern.
    let cell = vec2<u32>(position / max(round(scale), 1.0));
    let sensor_frame = u32(floor(max(settings.camera_pos_time.w, 0.0) * 30.0));
    heat += (grain_hash(cell, sensor_frame, 0x5bd1e995u) - 0.5) * 0.022;
    heat += (grain_hash(vec2<u32>(cell.x, 0u), 0u, 0x27d4eb2fu) - 0.5) * 0.010;
    var rgb = thermal_palette(heat, mode);

    if (mode == 1u || mode == 4u) {
        // Alternate sensor rows slightly darker, and a slow refresh band.
        let row = u32(position.y) / u32(max(round(scale), 1.0));
        rgb *= select(1.0, 0.9, (row & 1u) == 1u);
        let band = fract(uv.y - settings.camera_pos_time.w * 0.11) - 0.5;
        rgb *= 1.0 + 0.07 * exp(-band * band * 180.0);
    }
    let from_centre = (uv - vec2<f32>(0.5)) * vec2<f32>(viewport.x / viewport.y, 1.0);
    rgb *= 1.0 - 0.5 * smoothstep(0.55, 1.05, length(from_centre));
    return pow(thermal_srgb_decode(rgb), vec3<f32>(1.0 / gamma));
}
