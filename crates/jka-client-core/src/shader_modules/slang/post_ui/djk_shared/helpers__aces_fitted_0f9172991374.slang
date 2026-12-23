

float3 aces_fitted(float3 x) {
let a = 2.51;
    let b = 0.03;
    let c = 2.43;
    let d = 0.59;
    let e = 0.14;
    return clamp(
        (x * (a * x + float3(b))) / (x * (c * x + float3(d)) + float3(e)),
        float3(0.0),
        float3(1.0)
    );
}


float3 scene(float2 uv) {
return textureSample(
        scene_texture,
        scene_sampler,
        clamp(uv, float2(0.0), float2(1.0))
    ).rgb;
}


float bw_display_luminance(float3 c) {
return dot(c, float3(0.2126, 0.7152, 0.0722));
}


float3 bw_display_grade(float3 radiance, float exposure) {
let exposed = radiance * (exposure * LOOK_EXPOSURE);
    let lum = max(bw_display_luminance(exposed), 1e-5);
    return max(lerp(float3(lum), exposed, LOOK_SATURATION), float3(0.0)) * pow(lum / MIDDLE_GRAY, LOOK_CONTRAST - 1.0);
}


float3 bw_agx_contrast(float3 x) {
let x2 = x * x;
    let x4 = x2 * x2;
    return 15.5 * x4 * x2 - 40.14 * x4 * x + 31.96 * x4 - 6.868 * x2 * x + 0.4298 * x2 + 0.1191 * x - 0.00232;
}


float3 bw_agx(float3 color) {
let srgb_to_rec2020 = float3x3(
        float3(0.6274, 0.0691, 0.0164), float3(0.3293, 0.9195, 0.0880), float3(0.0433, 0.0113, 0.8956));
    let rec2020_to_srgb = float3x3(
        float3(1.6605, -0.1246, -0.0182), float3(-0.5876, 1.1329, -0.1006), float3(-0.0728, -0.0083, 1.1187));
    let inset = float3x3(
        float3(0.856627153315983, 0.137318972929847, 0.11189821299995),
        float3(0.0951212405381588, 0.761241990602591, 0.0767994186031903),
        float3(0.0482516061458583, 0.101439036467562, 0.811302368396859));
    let outset = float3x3(
        float3(1.1271005818144368, -0.1413297634984383, -0.14132976349843826),
        float3(-0.11060664309660323, 1.157823702216272, -0.11060664309660294),
        float3(-0.016493938717834573, -0.016493938717834257, 1.2519364065950405));
    let min_ev = -12.47393;
    let max_ev = 4.026069;
    var c = mul(color, srgb_to_rec2020);
    c = mul(c, inset);
    c = max(c, float3(1e-10));
    c = log2(c);
    c = clamp((c - min_ev) / (max_ev - min_ev), float3(0.0), float3(1.0));
    c = bw_agx_contrast(c);
    c = mul(c, outset);
    c = pow(max(float3(0.0), c), float3(2.2));
    c = mul(c, rec2020_to_srgb);
    return clamp(c, float3(0.0), float3(1.0));
}


// DJK_NINJA_DEMO_FILM


float3 ponlai_grade_desaturate(float3 rgb) {
let g = settings.ponlai_grade;
    let balance = float3x3(g[0].xyz, g[1].xyz, g[2].xyz);
    let b = mul(rgb, balance);
    let cool = smoothstep(g[3].z, g[3].w, (b.z - b.x) / max(max(max(b.x, b.y), b.z) - min(min(b.x, b.y), b.z), 0.000001));
    return rgb + (float3(dot(rgb, float3(0.2126, 0.7152, 0.0722))) - rgb) * (g[3].x * lerp(1.0, cool, g[3].y));
}


float3 ponlai_frame_grade(float3 input) {
let g = settings.ponlai_grade;
    let luma = float3(0.2126, 0.7152, 0.0722);
    var rgb = ponlai_grade_desaturate(max(input, float3(0.0)));
    rgb *= exp2(min(log2(max(dot(rgb, luma), 0.000001)) - log2(g[12].x), 0.0) * g[12].y);
    let tone_in = float3x3(g[4].xyz, g[5].xyz, g[6].xyz);
    let tone_out = float3x3(g[7].xyz, g[8].xyz, g[9].xyz);
    let x = max(mul(rgb, tone_in), float3(0.0));
    let n = g[10];
    let d = g[11];
    let curve = clamp((((x * n.x + float3(n.y)) * x + float3(n.z)) * x) / ((((x * d.x + float3(d.y)) * x + float3(d.z)) * x) + float3(1.0)), float3(0.0), float3(1.0));
    let y = clamp(mul(curve, tone_out), float3(0.0), float3(1.0));
    let graded = textureSampleLevel(ponlai_grade_lut, color_lut_sampler, sqrt(max(y, float3(0.0))) * 0.96875 + float3(0.015625), 0.0).rgb;
    rgb = graded * graded;
    let l = dot(rgb, luma);
    rgb = lerp(rgb, float3(l), g[13].x * smoothstep(g[13].y, g[13].z, l) * g[12].z);
    rgb = clamp(rgb, float3(0.0), float3(1.0));
    let code = lerp(rgb * 4.5, pow(max(rgb, float3(0.018)), float3(0.45)) * 1.099 - float3(0.099), step(float3(0.018), rgb));
    return djk_select(pow((code + float3(0.055)) / 1.055, float3(2.4)), code / 12.92, code <= float3(0.04045));
}


float3 display_mapping(float3 color) {
if ((settings.color.y == 6.0)) {
        return ponlai_frame_grade(color);
    }
    if ((settings.color.y == 5.0)) {
        return ninja_demo_film(color);
    }
    if ((settings.color.y > 3.5)) {
        return bw_agx(bw_display_grade(color, 1.0));
    }
    if ((settings.color.y > 0.0 && settings.color.y < 2.0)) {
        return lerp(color, aces_fitted(color), settings.color.y);
    }
    return color;
}


float3 native_night_readability(float3 color, float depth) {
let night = auto_exposure_state[0].reserved * settings.exposure_controls.y;
    if (night <= 0.0) { return color; }
    var world = djk_select(0.0,
        1.0 - smoothstep(1500.0, 12000.0, depth / 40.0), valid_depth(depth));
    
    if (settings.underwater.x > -1e20) { world = 1.0; }
    let shadows = 1.0 - smoothstep(0.02, 0.2, luminance(color));
    return color * exp2(lerp(-0.25, 1.25, world) * night * shadows);
}


float3 native_night_scene(float3 color, float2 uv) {
if (auto_exposure_state[0].reserved * settings.exposure_controls.y <= 0.0) { return color; }
    
    let dims = textureDimensions(ssr_visibility_texture);
    let pixel = int2(uv * float2(dims));
    return native_night_readability(color, resolved_scene_radial_depth(pixel));
}


float3 display_scene(float2 uv) {
var color = native_night_scene(scene(uv), uv)
        * exp2(settings.grain.w + (auto_exposure_state[0].exposure_ev * settings.exposure_controls.x));
    color = display_mapping(color);
    return pow(max(color, float3(0.0)), float3(1.0 / max(settings.color.x, 0.05)));
}


float3 purple_fringe_color(float2 uv, float3 color) {
let strength = max(settings.film.y, 0.0);
    if ((strength <= 0.001)) {
        return color;
    }

    let luma = luminance(color);
    let gradient = float2(ddx(luma), ddy(luma));
    let edge = length(gradient);
    let edge_dir = gradient / max(edge, 0.00001);
    let texel = float2(
        1.0 / max(settings.aa.y, 1.0),
        1.0 / max(settings.aa.z, 1.0)
    );

    
    
    
    let near_radius_px = 0.55 + strength * 0.020;
    let far_radius_px = 1.45 + strength * 0.050;
    let near_color = display_scene(uv + edge_dir * texel * near_radius_px);
    let far_color = display_scene(uv + edge_dir * texel * far_radius_px);
    let near_luma = luminance(near_color);
    let far_luma = luminance(far_color);
    let near_delta = max(near_luma - luma, 0.0);
    let far_delta = max(far_luma - luma, 0.0);
    let bright_luma = max(near_luma, far_luma);

    
    
    
    let spill = near_delta * 0.72 + far_delta * 0.28;
    let edge_gate = smoothstep(0.005, 0.080, max(edge, spill));
    let highlight_gate = smoothstep(0.38, 0.92, bright_luma);
    let dark_side_gate = smoothstep(0.003, 0.20, spill);
    let fringe = edge_gate * highlight_gate * dark_side_gate * strength * 0.060;

    
    
    
    let violet = float3(0.16, 0.035, 0.92);
    return color + violet * fringe;
}


float3 apply_rain_grade(float3 color, float amount) {
if ((amount <= 0.001)) {
        return color;
    }
    let luma = luminance(color);
    
    var graded = max((color - float3(0.40)) * (1.0 + 0.10 * amount) + float3(0.40), float3(0.0));
    
    let coolness = 1.0 - smoothstep(0.30, 0.95, luma);
    graded += float3(-0.006, 0.004, 0.016) * (coolness * amount);
    
    let chroma = max(graded.r, max(graded.g, graded.b)) - min(graded.r, min(graded.g, graded.b));
    let vivid = smoothstep(0.55, 0.85, chroma) * smoothstep(0.20, 0.50, luma);
    graded = lerp(float3(luminance(graded)), graded, 1.0 + 0.25 * amount * vivid);
    return clamp(graded, float3(0.0), float3(1.0));
}


float3 apply_color_lut(float3 color) {
let strength = clamp(settings.film.w, 0.0, 1.0);
    if ((strength <= 0.001)) {
        return color;
    }
    let scale = djk_select(1.0, max(1.0, max(color.r, max(color.g, color.b))), settings.color.y > 2.0);
    let input = clamp(color / scale, float3(0.0), float3(1.0));
    
    
    var coord_input = input;
    if ((settings.snow_haze.z > 1.5)) {
        coord_input = sqrt(input);
    }
    let coord = (coord_input * (COLOR_LUT_SIZE - 1.0) + float3(0.5)) / COLOR_LUT_SIZE;
    let graded = textureSample(color_lut_texture, color_lut_sampler, coord).rgb;
    return lerp(color, graded * scale, strength);
}


uint pcg_hash(uint input) {
let state = input * 747796405u + 2891336453u;
    let word = ((state >> ((state >> 28u) + 4u)) ^ state) * 277803737u;
    return (word >> 22u) ^ word;
}


float grain_hash(uint2 cell, uint frame, uint salt) {
let seed = cell.x * 1597334677u
        ^ cell.y * 3812015801u
        ^ frame * 2798796415u
        ^ salt;
    return float(pcg_hash(seed)) * (1.0 / 4294967295.0);
}


float3 film_grain(float3 color, float2 uv) {
let strength = clamp(settings.grain.x, 0.0, 1.0);
    if ((strength <= 0.001)) {
        return color;
    }

    
    
    
    let viewport = max(settings.aa.yz, float2(1.0));
    let size = max(settings.grain.y, 0.5);
    let pixel = floor(uv * viewport / size);
    let cell = uint2(pixel);
    let coarse_cell = uint2(floor(pixel * 0.47));
    let film_frame = uint(floor(max(settings.grain.z, 0.0) * 24.0));

    
    
    
    
    let fine = grain_hash(cell, film_frame, 0x68bc21ebu) - 0.5;
    let coarse = grain_hash(coarse_cell, film_frame, 0x02e5be93u) - 0.5;
    let band = (fine - coarse * 0.58) * 1.28;

    
    
    
    let dye = grain_hash(cell, film_frame, 0x967a889bu) - 0.5;
    let grain_rgb = float3(
        band + dye * 0.075,
        band - dye * 0.035,
        band + dye * 0.095
    );

    
    
    
    
    let luma = clamp(luminance(color), 0.0, 1.0);
    let density = sqrt(max(1.0 - luma, 0.0));
    let highlight_rolloff = 1.0 - smoothstep(0.72, 0.985, luma);
    let black_guard = lerp(0.74, 1.0, smoothstep(0.01, 0.10, luma));
    let amount = strength * 0.18 * density * highlight_rolloff * black_guard;

    return max(color + grain_rgb * amount, float3(0.0));
}


float depth_at_pixel(int2 pixel) {
let dims = textureDimensions(linear_depth_texture);
    let max_pixel = int2(int(dims.x) - 1, int(dims.y) - 1);
    return textureLoad(linear_depth_texture, clamp(pixel, int2(0), max_pixel), 0).x;
}


float depth_at_uv(float2 uv) {
let dims = textureDimensions(linear_depth_texture);
    let dims_f = float2(float(dims.x), float(dims.y));
    let pixel = int2(
        int(clamp(uv.x, 0.0, 0.999999) * dims_f.x),
        int(clamp(uv.y, 0.0, 0.999999) * dims_f.y)
    );
    return depth_at_pixel(pixel);
}
