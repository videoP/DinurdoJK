// WP04 translated source fragment: vendor/blue-water-sea-and-sky/sky/shaders/celestial.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.





static const float DISC_RADIUS = 0.01224744871391589;
static const float SUN_DISC = 1.35;
static const float3 SUN_LIMB = float3(0.5, 0.6, 0.72);
static const float CORONA = 0.045;
static const float CORONA_WIDTH = 0.003490658503988659;
static const float EDGE_PX = 0.8;
static const float MOON_HALO_WIDTH = 0.0020943951023931952;


static const float STAR_CELLS = 80.0;
static const float STAR_MARGIN = 0.003316125578789226;

static const int STAR_LAYERS = 4;
static const int STAR_LAYER_ROWS = 324;
static const float STAR_MORE = 10.0;
static const float STAR_MORE_FROM = 5.0;
static const float STAR_PEAK = 1.0;

static const float STAR_FLUX_EXPONENT = 0.7308241808752198;
static const float SPREAD_PX = 0.8;
static const float BRIGHT_SPREAD = 0.3;
static const float TWINKLE_ZENITH = 0.1;
static const float TWINKLE_HORIZON = 0.6;
static const float2 COLOR_FADE = float2(1.5, 5.5);
static const float COLOR_INDEX_LOW = -0.3;
static const float COLOR_INDEX_HIGH = 2.0;
static const float WARP_A = 0.31157;
static const float WARP_B = 0.08442;


static const float MILKY_WAY_ENCODING = 2.0;



static const float3 NIGHT_GLOW = float3(0.75, 1.15, 1.9);


float moon_cover(float3 direction, float3 moon, float pixel) {
    let offset = direction - moon;
    return smoothstep(-pixel * EDGE_PX, pixel * EDGE_PX, -(sqrt(dot(offset, offset)) - DISC_RADIUS * sky.discs.y));
}


float3 sun_disc(float3 direction, float pixel) {
    
    let radius = DISC_RADIUS * sky.discs.x;
    let corona_width = CORONA_WIDTH * sky.discs.x;
    let reach = radius + corona_width * 9.0;
    let offset = direction - sky.sun_direction;
    let angle2 = dot(offset, offset);
    if (angle2 >= reach * reach) {
        return float3(0.0);
    }
    let angle = sqrt(angle2);
    let r = min(angle / radius, 1.0);
    let mu = sqrt(1.0 - r * r);
    let limb = float3(1.0) - SUN_LIMB * (1.0 - mu);
    let edge = smoothstep(-pixel * EDGE_PX, pixel * EDGE_PX, -(angle - radius));
    let corona = exp(max(angle - radius, 0.0) / -corona_width) * CORONA;
    // Boost the solid disc, not the surrounding corona or the light it casts.
    // At low elevations the existing atmospheric transmittance can otherwise
    // make the disc almost indistinguishable from the forward-scattered sky.
    let low_sun = 1.0 - smoothstep(0.0, 0.25, sky.sun_direction.y);
    let disc_gain = lerp(1.6, 6.0, low_sun);
    return sky.sun_irradiance * ((limb * edge * disc_gain + corona) * SUN_DISC) * (1.0 - moon_cover(direction, sky.moon_direction, pixel));
}


static const uint MARIA_COUNT = 14u;
static const let MARIA = wp_array_6c74273c59(
    float4(-0.23, 0.54, 0.3, 0.26),
    float4(-0.72, 0.2, 0.19, 0.42),
    float4(-0.52, 0.02, 0.22, 0.28),
    float4(-0.37, -0.17, 0.13, 0.11),
    float4(0.27, 0.47, 0.18, 0.16),
    float4(0.5, 0.15, 0.24, 0.19),
    float4(0.8, 0.29, 0.09, 0.14),
    float4(0.74, -0.15, 0.12, 0.24),
    float4(0.54, -0.27, 0.1, 0.1),
    float4(-0.27, -0.37, 0.2, 0.17),
    float4(-0.57, -0.41, 0.1, 0.1),
    float4(-0.02, 0.82, 0.45, 0.06),
    float4(0.06, 0.24, 0.09, 0.07),
    float4(0.03, 0.04, 0.07, 0.05),
);
static const let MARIA_DEPTH = wp_array_9f78acac8a(1.0, 0.82, 0.78, 0.7, 0.86, 0.95, 1.0, 0.82, 0.82, 0.76, 0.9, 0.72, 0.8, 0.6);

static const let CRATERS = wp_array_7d83e74354(
    float4(-0.14, -0.69, 0.025, 0.75),
    float4(-0.34, 0.17, 0.027, 0.45),
    float4(-0.61, 0.14, 0.016, 0.4),
    float4(-0.67, 0.4, 0.014, 0.85),
    float4(0.86, -0.15, 0.025, 0.3),
    float4(0.7, 0.27, 0.012, 0.5),
    float4(-0.1, 0.78, 0.025, -0.3),
    float4(-0.93, -0.09, 0.04, -0.32),
);

float moon_rays(float2 p, float2 centre, float reach, float strength, float seed) {
    let v = p - centre;
    let d = length(v);
    let streak = smoothstep(0.3, 0.85, mx_noise_float3(float3(normalize(v) * 3.9, seed)));
    return streak * exp(d / -reach) * smoothstep(0.02, 0.07, d) * strength;
}

float moon_ejecta(float2 p, float scale, float share, float seed) {
    let grid = p * scale + seed;
    let cell = floor(grid);
    let hash = frac(sin(dot(cell, float2(127.1, 311.7))) * 43758.5453);
    let size = frac(hash * 13.7 + 0.31);
    let centre = cell + frac(float2(hash * 17.3, hash * 29.9)) * 0.6 + 0.2;
    let r = length(grid - centre) / (size * 0.25 + 0.08);
    return exp(r * r * -1.5) * (size * 0.22 + 0.08) * smoothstep(1.0 - share, 1.02 - share, hash);
}


float3 moon_albedo(float2 p, float pixels) {
    let coarse = smoothstep(20.0, 70.0, pixels);
    let detail = smoothstep(60.0, 220.0, pixels);
    let warped = p
        + float2(mx_noise_float2(p * 3.1), mx_noise_float2(p * 3.1 + 17.3)) * 0.09
        + float2(mx_noise_float2(p * 8.3 + 3.7), mx_noise_float2(p * 8.3 + 9.1)) * 0.035;
    let shore = mx_noise_float2(p * 12.7 + 4.1) * 0.1;
    var dark = 0.0;
    for (var i = 0u; i < MARIA_COUNT; i++) {
        let m = MARIA[i];
        let e = length((warped - m.xy) / m.zw) + shore;
        dark = max(dark, smoothstep(1.08, 0.74, e) * MARIA_DEPTH[i]);
    }
    dark *= mx_noise_float2(p * 6.1 + 11.7) * 0.16 + 0.92;
    let mottle = mx_noise_float2(p * 8.3 + 1.3) * 0.09 * coarse + mx_noise_float2(p * 21.5 + 8.2) * 0.05 * detail;
    var albedo = (1.0 - dark * 0.44) * (mottle + 1.0);
    for (var i = 0u; i < 8u; i++) {
        let c = CRATERS[i];
        let d = length(p - c.xy);
        let near = d / c.z;
        let far = d / (c.z * 3.0);
        albedo += exp(-(near * near)) * c.w * coarse + exp(-(far * far)) * (c.w * 0.2);
    }
    albedo += moon_rays(p, float2(-0.14, -0.69), 0.55, 0.26, 1.7) * (coarse * 0.5 + 0.5)
        + moon_rays(p, float2(-0.34, 0.17), 0.22, 0.14, 5.3) * coarse;
    let craters = (moon_ejecta(p, 21.0, 0.22, 0.0) + moon_ejecta(p, 53.0, 0.15, 7.3)) * detail;
    return lerp(float3(1.0, 0.98, 0.95), float3(0.93, 0.95, 1.0), dark) * (albedo + craters);
}


float3 moon_disc(float3 direction, float pixel) {
    
    let radius = DISC_RADIUS * sky.discs.y;
    let halo_width = MOON_HALO_WIDTH * sky.discs.y;
    let reach = radius + halo_width * 10.0;
    let offset = direction - sky.moon_direction;
    let angle2 = dot(offset, offset);
    if (angle2 >= reach * reach) {
        return float3(0.0);
    }
    let angle = sqrt(angle2);
    let edge = smoothstep(-pixel * EDGE_PX, pixel * EDGE_PX, -(angle - radius));
    var result = sky.moon_surface * sky.moon_glow * exp(max(angle - radius, 0.0) / -halo_width) * (1.0 - edge);
    if (edge > 0.0) {
        let p = float2(dot(offset, sky.moon_right), dot(offset, sky.moon_up)) / radius;
        let z = sqrt(max(1.0 - dot(p, p), 0.0));
        let rough = mx_noise_float2(p * 9.3 + 2.2) * 0.03 + mx_noise_float2(p * 23.1) * 0.01;
        let lit = max(dot(float3(p, z), sky.moon_sun) + rough, 0.0);
        let shade = lit / (lit + z + 1e-3) * 1.7 + lit * 0.15;
        let albedo = moon_albedo(p, (1.0 / pixel) * (radius * 2.0));
        result += sky.moon_surface * albedo * (sky.earthshine * pow(z, 0.4) + shade * sky.moon_opposition) * edge;
    }
    return result;
}


float3 moon_glow(float3 direction, float spread) {
    let offset = direction - sky.moon_direction;
    let angle2 = dot(offset, offset);
    let energy = sky.moon_surface * sky.moon_opposition * sky.moon_lit * (0.8 * DISC_RADIUS * DISC_RADIUS / 2.0) / (spread * spread);
    return energy * exp(angle2 / (spread * spread * -2.0));
}

float star_warp(float u) {
    let a = abs(u);
    return u * ((1.0 - a) * (a * WARP_B + WARP_A) + 1.0);
}

float star_warp_slope(float u) {
    let a = abs(u);
    return a * (2.0 * (WARP_B - WARP_A)) - a * a * (3.0 * WARP_B) + (1.0 + WARP_A);
}


float3 star_of(float4 texel, float2 local, float2 uv, float3 direction, float pixel) {
    let n = STAR_CELLS;
    let limit = sky.star_limit;
    if (texel.z >= limit + 0.5) {
        return float3(0.0);
    }
    let d = (local - texel.xy) * (2.0 / n) / float2(star_warp_slope(uv.x), star_warp_slope(uv.y));
    let u2 = uv.x * uv.x;
    let v2 = uv.y * uv.y;
    let c = u2 + v2 + 1.0;
    let angle2 = ((v2 + 1.0) * d.x * d.x + (u2 + 1.0) * d.y * d.y - uv.x * uv.y * d.x * d.y * 2.0) / (c * c);
    if (angle2 >= STAR_MARGIN * STAR_MARGIN) {
        return float3(0.0);
    }
    let flux = exp2(texel.z * -STAR_FLUX_EXPONENT) * STAR_PEAK * smoothstep(limit + 0.5, limit - 0.5, texel.z);
    let spread = pixel * SPREAD_PX * max(1.0, (1.5 - texel.z) * BRIGHT_SPREAD + 1.0);
    let fall = angle2 / (STAR_MARGIN * STAR_MARGIN);
    let image = exp(angle2 / (spread * spread * -2.0)) * (1.0 - fall * fall);
    let air = 1.0 - smoothstep(0.0, 0.5, direction.y);
    
    
    let hue = texel.w - select(texel.w >= STAR_MORE_FROM, STAR_MORE, 0.0);
    let seed = frac(texel.z * float2(71.37, 23.91) + float2(0.37, 0.11));
    let flicker = sin(sky.time * ((seed.x * 2.3 + 1.9) * (2.0 * PI)) + seed.y * 40.0) * 0.6
        + sin(sky.time * ((seed.y * 2.9 + 3.1) * (2.0 * PI)) + seed.x * 57.0) * 0.4;
    let twinkle = max(flicker * lerp(TWINKLE_ZENITH, TWINKLE_HORIZON, air * air) + 1.0, 0.15);
    let ramp_u = (hue - COLOR_INDEX_LOW) / (COLOR_INDEX_HIGH - COLOR_INDEX_LOW);
    let tint = wp_sample_level(star_ramp, linear_clamp, float2(ramp_u, 0.5), 0.0).rgb;
    let color = lerp(tint, float3(1.0), smoothstep(COLOR_FADE.x, COLOR_FADE.y, texel.z) * 0.6);
    return color * flux * image * twinkle;
}



float3 star_in_cell(float face, float2 cell, float2 local, float row, float2 uv, float3 direction, float pixel) {
    let n = STAR_CELLS;
    let at = int2(float2(face * (n + 1.0) + cell.x, cell.y + row));
    var texel = wp_load(star_grid, at, 0);
    var result = star_of(texel, local, uv, direction, pixel);
    for (var layer = 1; layer < STAR_LAYERS && texel.w >= STAR_MORE_FROM; layer++) {
        texel = wp_load(star_grid, at + int2(0, layer * STAR_LAYER_ROWS), 0);
        result += star_of(texel, local, uv, direction, pixel);
    }
    return result;
}


float3 stars(float3 galactic, float3 direction, float pixel) {
    let n = STAR_CELLS;
    let g = galactic;
    let a = abs(g);
    let x_major = a.x >= a.y && a.x >= a.z;
    let y_major = !x_major && a.y >= a.z;
    let major = select(x_major, a.x, select(y_major, a.y, a.z));
    let face = select(x_major, select(g.x >= 0.0, 0.0, 1.0), select(y_major, select(g.y >= 0.0, 2.0, 3.0), select(g.z >= 0.0, 4.0, 5.0)));
    let uv = select(x_major, g.yz, select(y_major, g.zx, g.xy)) / major;
    let grid = (float2(star_warp(uv.x), star_warp(uv.y)) + 1.0) * (n / 2.0);
    
    
    let whole = min(floor(grid), float2(n - 1.0));
    let in_whole = grid - whole;
    var result = star_in_cell(face, whole, in_whole, 0.0, uv, direction, pixel);
    let shifted = grid + 0.5;
    let half = floor(shifted);
    let in_half = shifted - half;
    result += star_in_cell(face, half, in_half, n + 1.0, uv, direction, pixel);
    result += star_in_cell(face, float2(half.x, whole.y), float2(in_half.x, in_whole.y), (n + 1.0) * 2.0, uv, direction, pixel);
    result += star_in_cell(face, float2(whole.x, half.y), float2(in_whole.x, in_half.y), (n + 1.0) * 3.0, uv, direction, pixel);
    return result * sky.star_gain;
}


float3 milky_way(float3 g, float level) {
    let at = float2(atan2(g.y, g.x) / (2.0 * PI) + 0.5, g.z * 0.5 + 0.5);
    let encoded = wp_sample_level(milky_way_map, milky_way_sampler, at, level).rgb;
    return encoded * encoded * MILKY_WAY_ENCODING;
}

float3 to_galactic(float3 direction) {
    return float3(dot(sky.galactic_x, direction), dot(sky.galactic_y, direction), dot(sky.galactic_z, direction));
}


float pixel_along(float3 direction) {
    let facing = max(dot(direction, sky.forward), 0.2);
    return sky.pixel_angle * (facing * sqrt(facing));
}


float3 celestial_radiance(float3 direction) {
    let pixel = pixel_along(direction);
    var result = sun_disc(direction, pixel) + moon_disc(direction, pixel);
    if (sky.night > 0.0 && direction.y > sky.star_horizon) {
        let galactic = to_galactic(direction);
        let s = stars(galactic, direction, pixel);
        
        
        result += (s + (milky_way(galactic, 0.0) + NIGHT_GLOW * sky.haze.z) * sky.milky_way) * (1.0 - moon_cover(direction, sky.moon_direction, pixel));
    }
    return result;
}


float3 celestial_diffuse_radiance(float3 direction) {
    var result = moon_glow(direction, sky.bake_spread) * sky.discs.z;
    if (sky.milky_way > 0.0) {
        result += (milky_way(to_galactic(direction), sky.bake_level) + NIGHT_GLOW * sky.haze.z) * sky.milky_way;
    }
    return result * smoothstep(-0.02, 0.02, direction.y);
}

func wp_array_6c74273c59(a0: float4, a1: float4, a2: float4, a3: float4, a4: float4, a5: float4, a6: float4, a7: float4, a8: float4, a9: float4, a10: float4, a11: float4, a12: float4, a13: float4) -> float4[14] { var a: float4[14] = {a0, a1, a2, a3, a4, a5, a6, a7, a8, a9, a10, a11, a12, a13}; return a; }
func wp_array_9f78acac8a(a0: float, a1: float, a2: float, a3: float, a4: float, a5: float, a6: float, a7: float, a8: float, a9: float, a10: float, a11: float, a12: float, a13: float) -> float[14] { var a: float[14] = {a0, a1, a2, a3, a4, a5, a6, a7, a8, a9, a10, a11, a12, a13}; return a; }
func wp_array_7d83e74354(a0: float4, a1: float4, a2: float4, a3: float4, a4: float4, a5: float4, a6: float4, a7: float4) -> float4[8] { var a: float4[8] = {a0, a1, a2, a3, a4, a5, a6, a7}; return a; }
