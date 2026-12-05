// WP04 source candidate, offline assembled before translation.
// Dependency-expanded declaration candidate; not exact live host composition
#include "../translated/wp04_compat.slang"








static const float wp_naval_ocean_spray_haze_PI = 3.141592653589793;

static const float wp_naval_ocean_spray_haze_SPRAY_ASYMMETRY = 0.75;

static const float wp_naval_ocean_spray_haze_SPRAY_SKY_SHARE = 0.55;



float wp_naval_ocean_spray_haze_spray_column(float y, float scale) {
    return select(y > 0.0, scale * (1.0 - exp(-y / scale)), y);
}



float wp_naval_ocean_spray_haze_spray_depth(float3 eye, float3 wp_point, float4 haze) {
    if (haze.x <= 0.0) {
        return 0.0;
    }
    let a = eye.y - haze.z;
    let b = wp_point.y - haze.z;
    let span = distance(eye, wp_point);
    let rise = b - a;
    if (abs(rise) < 1e-3) {
        return haze.x * span * select(a > 0.0, exp(-a / haze.y), 1.0);
    }
    return haze.x * span * (wp_naval_ocean_spray_haze_spray_column(b, haze.y) - wp_naval_ocean_spray_haze_spray_column(a, haze.y)) / rise;
}




float3 wp_naval_ocean_spray_haze_spray_light(float3 sky, float3 sun, float3 view, float3 sun_direction) {
    let g = wp_naval_ocean_spray_haze_SPRAY_ASYMMETRY;
    
    let cosine = dot(-sun_direction, view);
    let phase = (1.0 - g * g) / (4.0 * wp_naval_ocean_spray_haze_PI * pow(1.0 + g * g - 2.0 * g * cosine, 1.5));
    return sky * wp_naval_ocean_spray_haze_SPRAY_SKY_SHARE + sun * phase;
}








float wp_naval_ocean_noise_noise_hash(int x, int y, uint seed_mix) {
    let h0 = (asuint(x) * 0x27d4eb2du) ^ (asuint(y) * 0x165667b1u) ^ seed_mix;
    let h1 = (h0 ^ (h0 >> 15u)) * 0x85ebca6bu;
    let h2 = (h1 ^ (h1 >> 13u)) * 0xc2b2ae35u;
    return float(h2 ^ (h2 >> 16u)) * (1.0 / 4294967296.0);
}

uint wp_naval_ocean_noise_noise_seed(uint seed) {
    return seed * 0x9e3779b9u;
}


float wp_naval_ocean_noise_value_noise(float2 p, uint seed) {
    let mixed = wp_naval_ocean_noise_noise_seed(seed);
    let cell = floor(p);
    let f = p - cell;
    let s = f * f * (3.0 - 2.0 * f);
    let x = int(cell.x);
    let y = int(cell.y);
    let top = lerp(wp_naval_ocean_noise_noise_hash(x, y, mixed), wp_naval_ocean_noise_noise_hash(x + 1, y, mixed), s.x);
    let bottom = lerp(wp_naval_ocean_noise_noise_hash(x, y + 1, mixed), wp_naval_ocean_noise_noise_hash(x + 1, y + 1, mixed), s.x);
    return lerp(top, bottom, s.y);
}













struct wp_naval_ocean_waves_WaveUniforms {
    float4 tile;
    float4 texels;
    float4 longest;
    float4 slopes;
    float4 slope_lengths;
    float4 gates;
    float4 gust_shares;
    float4 groups[3];
    float4 tail;
    float4 info;
    float4 wind;
    float4 gusts;
    float4 sea;
    float4 slick_shares;
    float4 wp_naval_ocean_waves_shore_heights;
    float4 wp_naval_ocean_waves_shore_exposure;
    float4 shore_waves;
    float4 shore;
    float4 shore_fetch[16];
};struct wp_naval_ocean_waves_HullSea {
    float4 slots[32];
    float4 wp_naval_ocean_waves_waves[2];
    float4 swell[16];
    float4 origin;
    float4 count;
    float4 clock;
};[[vk::binding(0, 2)]] Texture2DArray<float4> wp_naval_ocean_waves_field_displacement : register(t0, space2);
[[vk::binding(1, 2)]] Texture2DArray<float4> wp_naval_ocean_waves_field_derivatives : register(t1, space2);
[[vk::binding(2, 2)]] Texture2DArray<float4> wp_naval_ocean_waves_field_extras : register(t2, space2);
[[vk::binding(3, 2)]] SamplerState wp_naval_ocean_waves_field_sampler : register(s3, space2);
[[vk::binding(4, 2)]] ConstantBuffer<wp_naval_ocean_waves_WaveUniforms> wp_naval_ocean_waves_waves : register(b4, space2);
[[vk::binding(5, 2)]] ConstantBuffer<wp_naval_ocean_waves_HullSea> wp_naval_ocean_waves_hull_sea : register(b5, space2);


[[vk::binding(6, 2)]] Texture2D<float4> wp_naval_ocean_waves_shore_heights : register(t6, space2);
[[vk::binding(7, 2)]] Texture2D<float4> wp_naval_ocean_waves_shore_exposure : register(t7, space2);
[[vk::binding(8, 2)]] SamplerState wp_naval_ocean_waves_shore_sampler : register(s8, space2);

static const float wp_naval_ocean_waves_PI = 3.141592653589793;
static const uint wp_naval_ocean_waves_GROUP_SEED = 101u;
static const float wp_naval_ocean_waves_GROUP_EDGE = 0.06;

static const float wp_naval_ocean_waves_OLDEST = 6.0;

static const int wp_naval_ocean_waves_INVERSION_STEPS = 6;
static const float wp_naval_ocean_waves_INVERSION_DAMPING = 0.7;

float2 wp_naval_ocean_waves_field_uv(float2 xz, int i) {
    return xz / wp_naval_ocean_waves_waves.tile[i] + 0.5 / wp_naval_ocean_waves_waves.info.z;
}









static const float wp_naval_ocean_waves_SCATTER_CELL = 0.93;
static const uint wp_naval_ocean_waves_SCATTER_SEED = 211u;
static const float wp_naval_ocean_waves_SCATTER_FLOOR = 0.02;



struct wp_naval_ocean_waves_Scatter {
    float2 uv_a;
    float2 uv_b;
    float2 uv_c;
    float3 weights;
};float2 wp_naval_ocean_waves_scatter_shift(float2 vertex, int i) {
    let x = int(vertex.x);
    let y = int(vertex.y);
    let seed = wp_naval_ocean_noise_noise_seed(wp_naval_ocean_waves_SCATTER_SEED + uint(i));
    return float2(wp_naval_ocean_noise_noise_hash(x, y, seed), wp_naval_ocean_noise_noise_hash(x, y, seed ^ 0x5bd1e995u));
}

wp_naval_ocean_waves_Scatter wp_naval_ocean_waves_scatter(float2 xz, int i) {
    let uv = wp_naval_ocean_waves_field_uv(xz, i);
    if (i >= 2) {
        return wp_naval_ocean_waves_Scatter(uv, uv, uv, float3(1.0, 0.0, 0.0));
    }
    let p = float2(xz.x * 0.8 - xz.y * 0.6, xz.x * 0.6 + xz.y * 0.8) / (wp_naval_ocean_waves_waves.tile[i] * wp_naval_ocean_waves_SCATTER_CELL);
    
    let skewed = float2(p.x - p.y * 0.57735027, p.y * 1.15470054);
    let base = floor(skewed);
    let f = skewed - base;
    let z = 1.0 - f.x - f.y;
    var barycentric = float3(-z, 1.0 - f.y, 1.0 - f.x);
    var first = base + float2(1.0, 1.0);
    if (z > 0.0) {
        barycentric = float3(z, f.y, f.x);
        first = base;
    }
    let second = base + select(z > 0.0, float2(0.0, 1.0), float2(1.0, 0.0));
    let third = base + select(z > 0.0, float2(1.0, 0.0), float2(0.0, 1.0));
    let squared = barycentric * barycentric;
    let raised = squared * barycentric;
    let kept = select(raised < float3(max(raised.x, max(raised.y, raised.z)) * wp_naval_ocean_waves_SCATTER_FLOOR), float3(0.0), raised);
    return wp_naval_ocean_waves_Scatter(uv + wp_naval_ocean_waves_scatter_shift(first, i), uv + wp_naval_ocean_waves_scatter_shift(second, i), uv + wp_naval_ocean_waves_scatter_shift(third, i),
        kept / length(kept));
}


struct wp_naval_ocean_waves_Copies {
    float4 a;
    float4 b;
    float4 c;
};wp_naval_ocean_waves_Copies wp_naval_ocean_waves_copies_level(Texture2DArray<float4> map, wp_naval_ocean_waves_Scatter at, int i, float level) {
    var read = wp_naval_ocean_waves_Copies(float4(0.0), float4(0.0), float4(0.0));
    if (at.weights.x > 0.0) {
        read.a = wp_sample_level(map, wp_naval_ocean_waves_field_sampler, at.uv_a, i, level);
    }
    if (at.weights.y > 0.0) {
        read.b = wp_sample_level(map, wp_naval_ocean_waves_field_sampler, at.uv_b, i, level);
    }
    if (at.weights.z > 0.0) {
        read.c = wp_sample_level(map, wp_naval_ocean_waves_field_sampler, at.uv_c, i, level);
    }
    return read;
}


wp_naval_ocean_waves_Copies wp_naval_ocean_waves_copies_grad(Texture2DArray<float4> map, wp_naval_ocean_waves_Scatter at, int i, float2 dx, float2 dy) {
    var read = wp_naval_ocean_waves_Copies(float4(0.0), float4(0.0), float4(0.0));
    if (at.weights.x > 0.0) {
        read.a = wp_sample_grad(map, wp_naval_ocean_waves_field_sampler, at.uv_a, i, dx, dy);
    }
    if (at.weights.y > 0.0) {
        read.b = wp_sample_grad(map, wp_naval_ocean_waves_field_sampler, at.uv_b, i, dx, dy);
    }
    if (at.weights.z > 0.0) {
        read.c = wp_sample_grad(map, wp_naval_ocean_waves_field_sampler, at.uv_c, i, dx, dy);
    }
    return read;
}


float4 wp_naval_ocean_waves_mix_zero(wp_naval_ocean_waves_Copies read, wp_naval_ocean_waves_Scatter at) {
    return read.a * at.weights.x + read.b * at.weights.y + read.c * at.weights.z;
}


float4 wp_naval_ocean_waves_mix_mean(wp_naval_ocean_waves_Copies read, wp_naval_ocean_waves_Scatter at) {
    let shares = at.weights * at.weights;
    return read.a * shares.x + read.b * shares.y + read.c * shares.z;
}



float wp_naval_ocean_waves_mix_variance(wp_naval_ocean_waves_Copies extras, wp_naval_ocean_waves_Copies derivatives, wp_naval_ocean_waves_Scatter at) {
    let shares = at.weights * at.weights;
    return max(extras.a.z - dot(derivatives.a.xy, derivatives.a.xy), 0.0) * shares.x
        + max(extras.b.z - dot(derivatives.b.xy, derivatives.b.xy), 0.0) * shares.y
        + max(extras.c.z - dot(derivatives.c.xy, derivatives.c.xy), 0.0) * shares.z;
}




float wp_naval_ocean_waves_breaking_group(float2 xz, float foam, float bubbles, int i) {
    let group = wp_naval_ocean_waves_waves.groups[i];
    let wind = wp_naval_ocean_waves_waves.wind.xy;
    let fresh = clamp(bubbles / max(foam, 1e-5), exp(-wp_naval_ocean_waves_OLDEST), 1.0);
    let born = wp_naval_ocean_waves_waves.wind.z + log(fresh) * group.w;
    let along = dot(xz, wind) - born * group.z;
    let across = dot(xz, float2(-wind.y, wind.x));
    let cut = wp_naval_ocean_waves_waves.wind.w;
    return smoothstep(cut - wp_naval_ocean_waves_GROUP_EDGE, cut + wp_naval_ocean_waves_GROUP_EDGE, wp_naval_ocean_noise_value_noise(float2(along, across) * group.xy, wp_naval_ocean_waves_GROUP_SEED + uint(i)));
}




struct wp_naval_ocean_waves_Shore {
    float4 scales;
    float depth;
    float arriving;
};static const float wp_naval_ocean_waves_SHORE_BREAKING = 0.42;
static const float wp_naval_ocean_waves_SHORE_DEEP = 1.0e4;
static const float wp_naval_ocean_waves_SHORE_OPEN_KM = 100.0;

static const float wp_naval_ocean_waves_SHORE_FETCH_LEAST_KM = 0.05;
static const float wp_naval_ocean_waves_SHORE_FETCH_LAST = 15.0;


static const float wp_naval_ocean_waves_SURF_GRAVITY = 9.81;
static const float wp_naval_ocean_waves_SURF_GENTLEST = 0.005;
static const float wp_naval_ocean_waves_SURF_TEAR = 22.0;

static const float wp_naval_ocean_waves_SURF_RESIDUE = 0.3;


static const float wp_naval_ocean_waves_SURF_LINE_MEAN = 0.434;
static const float wp_naval_ocean_waves_SURF_TORN_MEAN = 0.65;

bool wp_naval_ocean_waves_shore_inside(float2 uv) {
    return all(uv >= float2(0.0)) && all(uv <= float2(1.0));
}

float2 wp_naval_ocean_waves_shore_height(float2 uv) {
    let height = wp_sample_level(wp_naval_ocean_waves_shore_heights, wp_naval_ocean_waves_shore_sampler, uv, 0.0).rg;
    return float2(height.x / max(height.y, 0.5), height.y);
}

wp_naval_ocean_waves_Shore wp_naval_ocean_waves_shore_at(float2 xz) {
    if (wp_naval_ocean_waves_waves.shore.x < 0.5) {
        return wp_naval_ocean_waves_Shore(float4(1.0), wp_naval_ocean_waves_SHORE_DEEP, 0.0);
    }
    let heights_uv = (xz - wp_naval_ocean_waves_waves.shore_heights.xy) * wp_naval_ocean_waves_waves.shore_heights.zw;
    var depth = wp_naval_ocean_waves_SHORE_DEEP;
    if (wp_naval_ocean_waves_shore_inside(heights_uv)) {
        let height = wp_naval_ocean_waves_shore_height(heights_uv);
        depth = select(height.y >= 0.5, -height.x, wp_naval_ocean_waves_SHORE_DEEP);
    }
    let exposure_uv = (xz - wp_naval_ocean_waves_waves.shore_exposure.xy) * wp_naval_ocean_waves_waves.shore_exposure.zw;
    var fetch = float2(wp_naval_ocean_waves_SHORE_OPEN_KM);
    if (wp_naval_ocean_waves_shore_inside(exposure_uv)) {
        fetch = wp_sample_level(wp_naval_ocean_waves_shore_exposure, wp_naval_ocean_waves_shore_sampler, exposure_uv, 0.0).rg;
    }
    
    let entry = clamp(log(max(fetch.x, 1e-4) / wp_naval_ocean_waves_SHORE_FETCH_LEAST_KM) / log(wp_naval_ocean_waves_SHORE_OPEN_KM / wp_naval_ocean_waves_SHORE_FETCH_LEAST_KM)
        * wp_naval_ocean_waves_SHORE_FETCH_LAST, 0.0, wp_naval_ocean_waves_SHORE_FETCH_LAST);
    let below = min(uint(entry), uint(wp_naval_ocean_waves_SHORE_FETCH_LAST) - 1u);
    var scales = lerp(wp_naval_ocean_waves_waves.shore_fetch[below], wp_naval_ocean_waves_waves.shore_fetch[below + 1u], entry - float(below));
    
    let fill = 1.0 - exp(-max(fetch.y, 0.0) * wp_naval_ocean_waves_waves.shore.z);
    scales.w = min(fill / (1.0 - exp(-wp_naval_ocean_waves_SHORE_OPEN_KM * wp_naval_ocean_waves_waves.shore.z)), 1.0);
    let arriving = length(wp_naval_ocean_waves_waves.shore_waves * scales);
    
    scales = min(scales, wp_naval_ocean_waves_SHORE_BREAKING * max(depth, 0.0) / max(wp_naval_ocean_waves_waves.shore_waves, float4(1e-3)));
    return wp_naval_ocean_waves_Shore(scales, depth, arriving);
}



float wp_naval_ocean_waves_shore_whitecaps(wp_naval_ocean_waves_Shore shore) {
    let open = dot(wp_naval_ocean_waves_waves.shore_waves.xyz, wp_naval_ocean_waves_waves.shore_waves.xyz);
    if (wp_naval_ocean_waves_waves.shore.x < 0.5 || open <= 0.0) {
        return 1.0;
    }
    let kept = shore.scales.xyz * wp_naval_ocean_waves_waves.shore_waves.xyz;
    return dot(kept, kept) / open;
}


float wp_naval_ocean_waves_shore_slope(float2 xz, float bed) {
    let size = float2(wp_dims(wp_naval_ocean_waves_shore_heights));
    let uv = (xz - wp_naval_ocean_waves_waves.shore_heights.xy) * wp_naval_ocean_waves_waves.shore_heights.zw;
    let du = float2(1.0 / size.x, 0.0);
    let dv = float2(0.0, 1.0 / size.y);
    let right = wp_naval_ocean_waves_shore_height(uv + du);
    let left = wp_naval_ocean_waves_shore_height(uv - du);
    let next = wp_naval_ocean_waves_shore_height(uv + dv);
    let prev = wp_naval_ocean_waves_shore_height(uv - dv);
    let forward_valid = float2(right.y, next.y) >= float2(0.5);
    let backward_valid = float2(left.y, prev.y) >= float2(0.5);
    let forward = select(forward_valid, float2(right.x, next.x), float2(bed));
    let backward = select(backward_valid, float2(left.x, prev.x), float2(bed));
    
    let steps = float2(select(forward_valid.x && backward_valid.x, 2.0, 1.0),
        select(forward_valid.y && backward_valid.y, 2.0, 1.0));
    return length((forward - backward) * size * wp_naval_ocean_waves_waves.shore_heights.zw / steps);
}








float2 wp_naval_ocean_waves_surf(float2 xz, wp_naval_ocean_waves_Shore shore, float across, float along) {
    let breaking = shore.arriving / wp_naval_ocean_waves_SHORE_BREAKING;
    let frequency = wp_naval_ocean_waves_waves.shore.y;
    if (breaking < 0.1 || shore.depth <= 0.0 || shore.depth >= breaking || frequency <= 0.0) {
        return float2(0.0);
    }
    let depth = shore.depth;
    let slope = clamp(wp_naval_ocean_waves_shore_slope(xz, -depth), wp_naval_ocean_waves_SURF_GENTLEST, 1.0);
    let phase = wp_naval_ocean_waves_waves.shore.w + frequency * 2.0 * sqrt(depth) / (slope * sqrt(wp_naval_ocean_waves_SURF_GRAVITY));
    let spacing = 6.2831853 * sqrt(wp_naval_ocean_waves_SURF_GRAVITY * depth) / frequency;
    let resolved = smoothstep(2.0, 6.0, spacing / max(across, 1e-3));
    let wp_line = lerp(wp_naval_ocean_waves_SURF_LINE_MEAN, smoothstep(0.35, 0.85, 0.5 + 0.5 * cos(phase)), resolved);
    let which = floor(phase / 6.2831853 + 0.5);
    let tear = wp_naval_ocean_noise_value_noise(xz / wp_naval_ocean_waves_SURF_TEAR + float2(which * 7.31, which * 3.17), 613u);
    let tear_shown = (1.0 - smoothstep(wp_naval_ocean_waves_SURF_TEAR * 0.25, wp_naval_ocean_waves_SURF_TEAR * 0.6, along)) * resolved;
    let fresh = wp_line * lerp(wp_naval_ocean_waves_SURF_TORN_MEAN, smoothstep(0.2, 0.5, tear), tear_shown);
    let zone = smoothstep(1.0, 0.75, depth / breaking);
    return float2(lerp(wp_naval_ocean_waves_SURF_RESIDUE, 1.0, fresh), fresh) * zone;
}


float2 wp_naval_ocean_waves_surf_at(float2 xz, float across, float along) {
    if (wp_naval_ocean_waves_waves.shore.x < 0.5) {
        return float2(0.0);
    }
    return wp_naval_ocean_waves_surf(xz, wp_naval_ocean_waves_shore_at(xz), across, along);
}



float4 wp_naval_ocean_waves_long_wave(Texture2DArray<float4> map, float2 xz, float fine) {
    let level = clamp(max(fine, wp_naval_ocean_waves_hull_sea.origin.z), 0.0, wp_naval_ocean_waves_waves.info.x);
    let at = wp_naval_ocean_waves_scatter(xz, 0);
    return wp_naval_ocean_waves_mix_zero(wp_naval_ocean_waves_copies_level(map, at, 0, level), at) * wp_naval_ocean_waves_hull_sea.origin.w;
}


bool wp_naval_ocean_waves_hull_sea_everywhere() {
    return wp_naval_ocean_waves_hull_sea.count.y > 0.5;
}



float wp_naval_ocean_waves_hull_weight(float2 xz) {
    if (wp_naval_ocean_waves_hull_sea_everywhere()) {
        return 1.0;
    }
    var keep = 1.0;
    let count = int(wp_naval_ocean_waves_hull_sea.count.x);
    for (var i = 0; i < count; i++) {
        let a = wp_naval_ocean_waves_hull_sea.slots[i * 2];
        let b = wp_naval_ocean_waves_hull_sea.slots[i * 2 + 1];
        let relative = xz - a.xy;
        let t = clamp(dot(relative, a.zw), -b.x, b.x);
        let distance = length(relative - a.zw * t);
        keep *= 1.0 - b.w * (1.0 - smoothstep(b.y, b.z, distance));
    }
    return 1.0 - keep;
}


float3 wp_naval_ocean_waves_hull_weight_gradient(float2 xz) {
    if (wp_naval_ocean_waves_hull_sea_everywhere()) {
        return float3(1.0, 0.0, 0.0);
    }
    var keep = 1.0;
    var gradient = float2(0.0);
    let count = int(wp_naval_ocean_waves_hull_sea.count.x);
    for (var i = 0; i < count; i++) {
        let a = wp_naval_ocean_waves_hull_sea.slots[i * 2];
        let b = wp_naval_ocean_waves_hull_sea.slots[i * 2 + 1];
        let relative = xz - a.xy;
        let t = clamp(dot(relative, a.zw), -b.x, b.x);
        let offset = relative - a.zw * t;
        let distance = length(offset);
        let span = max(b.z - b.y, 1e-3);
        let s = clamp((distance - b.y) / span, 0.0, 1.0);
        let w = b.w * (1.0 - s * s * (3.0 - 2.0 * s));
        let rate = b.w * s * (1.0 - s) * -6.0 / span / max(distance, 1e-3);
        gradient = gradient * (1.0 - w) - offset * rate * keep;
        keep *= 1.0 - w;
    }
    return float3(1.0 - keep, -gradient);
}


struct wp_naval_ocean_waves_HullBlend {
    float lowpass;
    float sea;
    float2 lowpass_gradient;
    float2 sea_gradient;
};wp_naval_ocean_waves_HullBlend wp_naval_ocean_waves_hull_blend(float w, float2 gradient) {
    let n = rsqrt(1.0 - w * 2.0 + w * w * 2.0);
    let dn = (1.0 - w * 2.0) * n * n * n;
    return wp_naval_ocean_waves_HullBlend(n * (1.0 - w) - 1.0, n * w, gradient * (dn * (1.0 - w) - n), gradient * (dn * w + n));
}










float wp_naval_ocean_waves_swell_keep(int j, float free) {
    let share = select(j == 0, wp_naval_ocean_waves_hull_sea.count.z, wp_naval_ocean_waves_hull_sea.count.w) * (1.0 - wp_naval_ocean_waves_hull_sea.clock.x);
    return sqrt(max(1.0 - free * free * (1.0 - share), 0.0));
}




float wp_naval_ocean_waves_swell_freedom(float2 at) {
    if (!wp_naval_ocean_waves_hull_sea_everywhere()) {
        return 0.0;
    }
    var free = 1.0;
    let count = int(wp_naval_ocean_waves_hull_sea.count.x);
    for (var i = 0; i < count; i++) {
        let a = wp_naval_ocean_waves_hull_sea.slots[i * 2];
        let b = wp_naval_ocean_waves_hull_sea.slots[i * 2 + 1];
        let relative = at - a.xy;
        let t = clamp(dot(relative, a.zw), -b.x, b.x);
        free *= smoothstep(b.y, b.z, length(relative - a.zw * t));
    }
    return lerp(free, 1.0, wp_naval_ocean_waves_hull_sea.clock.x);
}



float wp_naval_ocean_waves_swell_component_height(float4 wave, float2 relative, float scale, float spacing) {
    let k = length(wave.xy);
    let fade = select(spacing > 0.0, 1.0 - smoothstep(wp_naval_ocean_waves_PI / 2.0, wp_naval_ocean_waves_PI, spacing * k), 1.0);
    return wave.z * scale * fade * sin(dot(wave.xy, relative) + wave.w);
}




float wp_naval_ocean_waves_hull_height(float2 at, float spacing, float shelter) {
    let relative = at - wp_naval_ocean_waves_hull_sea.origin.xy;
    let free = wp_naval_ocean_waves_swell_freedom(at);
    var height = 0.0;
    for (var j = 0; j < 2; j++) {
        height += wp_naval_ocean_waves_swell_component_height(wp_naval_ocean_waves_hull_sea.waves[j], relative, wp_naval_ocean_waves_swell_keep(j, free), spacing);
    }
    if (free > 0.0) {
        for (var i = 0; i < 16; i++) {
            height += wp_naval_ocean_waves_swell_component_height(wp_naval_ocean_waves_hull_sea.swell[i], relative, free, spacing);
        }
    }
    return height * lerp(1.0, shelter, free);
}




float4 wp_naval_ocean_waves_swell_component_surface(float4 wave, float2 relative, float scale, float footprint) {
    let k = length(wave.xy);
    let amplitude = wave.z * scale;
    let phase = dot(wave.xy, relative) + wave.w;
    let resolved = exp(pow(footprint * k, 2.0) / -8.0);
    let steepness = amplitude * k;
    return float4(amplitude * sin(phase), wave.xy * (amplitude * cos(phase) * resolved),
        steepness * steepness * 0.5 * (1.0 - resolved * resolved));
}




float4 wp_naval_ocean_waves_hull_sea_surface(float2 at, float footprint, float shelter) {
    let relative = at - wp_naval_ocean_waves_hull_sea.origin.xy;
    let free = wp_naval_ocean_waves_swell_freedom(at);
    var result = float4(0.0);
    for (var j = 0; j < 2; j++) {
        result += wp_naval_ocean_waves_swell_component_surface(wp_naval_ocean_waves_hull_sea.waves[j], relative, wp_naval_ocean_waves_swell_keep(j, free), footprint);
    }
    if (free > 0.0) {
        for (var i = 0; i < 16; i++) {
            result += wp_naval_ocean_waves_swell_component_surface(wp_naval_ocean_waves_hull_sea.swell[i], relative, free, footprint);
        }
    }
    let kept = lerp(1.0, shelter, free);
    return result * float4(kept, kept, kept, kept * kept);
}


bool wp_naval_ocean_waves_hull_sea_active() {
    return wp_naval_ocean_waves_hull_sea.count.x > 0.5 || wp_naval_ocean_waves_hull_sea_everywhere();
}




float3 wp_naval_ocean_waves_displacement(float2 xz, float spacing) {
    let shore = wp_naval_ocean_waves_shore_at(xz);
    var sum = float3(0.0);
    for (var i = 0; i < int(wp_naval_ocean_waves_waves.info.y); i++) {
        let level = clamp(log2(spacing * wp_naval_ocean_waves_waves.texels[i]), 0.0, wp_naval_ocean_waves_waves.info.x);
        let fade = 1.0 - smoothstep(wp_naval_ocean_waves_waves.longest[i] * 0.25, wp_naval_ocean_waves_waves.longest[i] * 0.5, spacing);
        let at = wp_naval_ocean_waves_scatter(xz, i);
        sum += wp_naval_ocean_waves_mix_zero(wp_naval_ocean_waves_copies_level(wp_naval_ocean_waves_field_displacement, at, i, level), at).xyz * (fade * shore.scales[i]);
    }
    if (!wp_naval_ocean_waves_hull_sea_active()) {
        return sum;
    }
    let long_fade = 1.0 - smoothstep(wp_naval_ocean_waves_waves.longest[0] * 0.25, wp_naval_ocean_waves_waves.longest[0] * 0.5, spacing);
    let long = wp_naval_ocean_waves_long_wave(wp_naval_ocean_waves_field_displacement, xz, log2(spacing * wp_naval_ocean_waves_waves.texels[0])).xyz * (long_fade * shore.scales.x);
    let blend = wp_naval_ocean_waves_hull_blend(wp_naval_ocean_waves_hull_weight(xz), float2(0.0));
    let moved = sum + long * blend.lowpass;
    return float3(moved.x, moved.y + blend.sea * wp_naval_ocean_waves_hull_height(xz + moved.xz, spacing, shore.scales.w), moved.z);
}




struct wp_naval_ocean_waves_HullSurface {
    float2 slope;
    float3 strain;
    float2 world;
    float variance;
};wp_naval_ocean_waves_HullSurface wp_naval_ocean_waves_hull_surface(float2 xz, float2 at, float footprint, wp_naval_ocean_waves_Shore shore) {
    let weight = wp_naval_ocean_waves_hull_weight_gradient(xz);
    let blend = wp_naval_ocean_waves_hull_blend(weight.x, weight.yz);
    let level = log2(footprint * wp_naval_ocean_waves_waves.texels[0]);
    let derivatives = wp_naval_ocean_waves_long_wave(wp_naval_ocean_waves_field_derivatives, xz, level) * shore.scales.x;
    let extras = wp_naval_ocean_waves_long_wave(wp_naval_ocean_waves_field_extras, xz, level) * shore.scales.x;
    let height = wp_naval_ocean_waves_long_wave(wp_naval_ocean_waves_field_displacement, xz, level).y * shore.scales.x;
    let sea = wp_naval_ocean_waves_hull_sea_surface(at, footprint, shore.scales.w);
    return wp_naval_ocean_waves_HullSurface(
        derivatives.xy * blend.lowpass,
        float3(derivatives.zw, extras.x) * blend.lowpass,
        sea.yz * blend.sea + blend.lowpass_gradient * height + blend.sea_gradient * sea.x,
        sea.w * blend.sea * blend.sea,
    );
}


float2 wp_naval_ocean_waves_horizontal(float2 at, float4 scales) {
    var sum = float2(0.0);
    for (var i = 0; i < int(wp_naval_ocean_waves_waves.info.y); i++) {
        let copies = wp_naval_ocean_waves_scatter(at, i);
        sum += wp_naval_ocean_waves_mix_zero(wp_naval_ocean_waves_copies_level(wp_naval_ocean_waves_field_displacement, copies, i, 0.0), copies).xz * scales[i];
    }
    return sum;
}






float wp_naval_ocean_waves_drawn_height_at(float2 xz, float spacing) {
    var grid = xz;
    var moved = wp_naval_ocean_waves_displacement(grid, spacing);
    for (var step = 0; step < wp_naval_ocean_waves_INVERSION_STEPS; step++) {
        let target_point = xz - moved.xz;
        if (step == 0) {
            grid = target_point;
        } else {
            grid += (target_point - grid) * wp_naval_ocean_waves_INVERSION_DAMPING;
        }
        moved = wp_naval_ocean_waves_displacement(grid, spacing);
    }
    return moved.y;
}




float wp_naval_ocean_waves_height_at(float2 xz) {
    let shore = wp_naval_ocean_waves_shore_at(xz);
    let hulls = wp_naval_ocean_waves_hull_blend(wp_naval_ocean_waves_hull_weight(xz), float2(0.0));
    let lowpass = hulls.lowpass * shore.scales.x;
    var long = wp_naval_ocean_waves_long_wave(wp_naval_ocean_waves_field_displacement, xz, 0.0).xz * lowpass;
    var grid = xz;
    for (var step = 0; step < wp_naval_ocean_waves_INVERSION_STEPS; step++) {
        let target_point = xz - (wp_naval_ocean_waves_horizontal(grid, shore.scales) + long);
        if (step == 0) {
            grid = target_point;
            long = wp_naval_ocean_waves_long_wave(wp_naval_ocean_waves_field_displacement, grid, 0.0).xz * lowpass;
        } else {
            grid += (target_point - grid) * wp_naval_ocean_waves_INVERSION_DAMPING;
        }
    }
    var height = 0.0;
    for (var i = 0; i < int(wp_naval_ocean_waves_waves.info.y); i++) {
        let at = wp_naval_ocean_waves_scatter(grid, i);
        height += wp_naval_ocean_waves_mix_zero(wp_naval_ocean_waves_copies_level(wp_naval_ocean_waves_field_displacement, at, i, 0.0), at).y * shore.scales[i];
    }
    return height + wp_naval_ocean_waves_long_wave(wp_naval_ocean_waves_field_displacement, grid, 0.0).y * lowpass
        + wp_naval_ocean_waves_hull_height(xz, 0.0, shore.scales.w) * hulls.sea;
}

























struct wp_naval_ocean_sky_environment_SkyEnvironment {
    float2 texel_size;
    float max_mip;
    float generation;
    float3 light_direction;
    float light_intensity;
    float3 light_color;
    float night;
    float3 sun_direction;
    float moon_phase;
    float3 moon_direction;
    float moon_illumination;
};static const float wp_naval_ocean_sky_environment_PI = 3.141592653589793;


static const float wp_naval_ocean_sky_environment_CUBEUV_R0 = 1.0;
static const float wp_naval_ocean_sky_environment_CUBEUV_M0 = -2.0;
static const float wp_naval_ocean_sky_environment_CUBEUV_R1 = 0.8;
static const float wp_naval_ocean_sky_environment_CUBEUV_M1 = -1.0;
static const float wp_naval_ocean_sky_environment_CUBEUV_R4 = 0.4;
static const float wp_naval_ocean_sky_environment_CUBEUV_M4 = 2.0;
static const float wp_naval_ocean_sky_environment_CUBEUV_R5 = 0.305;
static const float wp_naval_ocean_sky_environment_CUBEUV_M5 = 3.0;
static const float wp_naval_ocean_sky_environment_CUBEUV_R6 = 0.21;
static const float wp_naval_ocean_sky_environment_CUBEUV_M6 = 4.0;
static const float wp_naval_ocean_sky_environment_CUBEUV_MIN_MIP_LEVEL = 4.0;
static const float wp_naval_ocean_sky_environment_CUBEUV_MIN_TILE_SIZE = 16.0;


float wp_naval_ocean_sky_environment_cube_uv_face(float3 direction) {
    let a = abs(direction);
    if (a.x > a.z) {
        if (a.x > a.y) {
            return select(direction.x > 0.0, 0.0, 3.0);
        }
        return select(direction.y > 0.0, 1.0, 4.0);
    }
    if (a.z > a.y) {
        return select(direction.z > 0.0, 2.0, 5.0);
    }
    return select(direction.y > 0.0, 1.0, 4.0);
}


float2 wp_naval_ocean_sky_environment_cube_uv_face_uv(float3 direction, float face) {
    var uv: float2 = (float2)0;
    if (face == 0.0) {
        uv = float2(direction.z, direction.y) / abs(direction.x);
    } else if (face == 1.0) {
        uv = float2(-direction.x, -direction.z) / abs(direction.y);
    } else if (face == 2.0) {
        uv = float2(-direction.x, direction.y) / abs(direction.z);
    } else if (face == 3.0) {
        uv = float2(-direction.z, direction.y) / abs(direction.x);
    } else if (face == 4.0) {
        uv = float2(-direction.x, direction.z) / abs(direction.y);
    } else {
        uv = float2(direction.x, direction.y) / abs(direction.z);
    }
    return 0.5 * (uv + 1.0);
}



float wp_naval_ocean_sky_environment_cube_uv_roughness_to_mip(float roughness) {
    if (roughness >= wp_naval_ocean_sky_environment_CUBEUV_R1) {
        return (wp_naval_ocean_sky_environment_CUBEUV_R0 - roughness) * (wp_naval_ocean_sky_environment_CUBEUV_M1 - wp_naval_ocean_sky_environment_CUBEUV_M0) / (wp_naval_ocean_sky_environment_CUBEUV_R0 - wp_naval_ocean_sky_environment_CUBEUV_R1) + wp_naval_ocean_sky_environment_CUBEUV_M0;
    } else if (roughness >= wp_naval_ocean_sky_environment_CUBEUV_R4) {
        return (wp_naval_ocean_sky_environment_CUBEUV_R1 - roughness) * (wp_naval_ocean_sky_environment_CUBEUV_M4 - wp_naval_ocean_sky_environment_CUBEUV_M1) / (wp_naval_ocean_sky_environment_CUBEUV_R1 - wp_naval_ocean_sky_environment_CUBEUV_R4) + wp_naval_ocean_sky_environment_CUBEUV_M1;
    } else if (roughness >= wp_naval_ocean_sky_environment_CUBEUV_R5) {
        return (wp_naval_ocean_sky_environment_CUBEUV_R4 - roughness) * (wp_naval_ocean_sky_environment_CUBEUV_M5 - wp_naval_ocean_sky_environment_CUBEUV_M4) / (wp_naval_ocean_sky_environment_CUBEUV_R4 - wp_naval_ocean_sky_environment_CUBEUV_R5) + wp_naval_ocean_sky_environment_CUBEUV_M4;
    } else if (roughness >= wp_naval_ocean_sky_environment_CUBEUV_R6) {
        return (wp_naval_ocean_sky_environment_CUBEUV_R5 - roughness) * (wp_naval_ocean_sky_environment_CUBEUV_M6 - wp_naval_ocean_sky_environment_CUBEUV_M5) / (wp_naval_ocean_sky_environment_CUBEUV_R5 - wp_naval_ocean_sky_environment_CUBEUV_R6) + wp_naval_ocean_sky_environment_CUBEUV_M5;
    }
    return -2.0 * log2(1.16 * roughness);
}



struct wp_naval_ocean_sky_environment_CubeUvPoint {
    float2 uv;
    float face;
};wp_naval_ocean_sky_environment_CubeUvPoint wp_naval_ocean_sky_environment_cube_uv_point(float3 direction) {
    let face = wp_naval_ocean_sky_environment_cube_uv_face(direction);
    return wp_naval_ocean_sky_environment_CubeUvPoint(wp_naval_ocean_sky_environment_cube_uv_face_uv(direction, face), face);
}


float2 wp_naval_ocean_sky_environment_cube_uv_point_texel(wp_naval_ocean_sky_environment_CubeUvPoint wp_point, float mip_int_in, float max_mip) {
    var face = wp_point.face;
    let filter_int = max(wp_naval_ocean_sky_environment_CUBEUV_MIN_MIP_LEVEL - mip_int_in, 0.0);
    let mip_int = max(mip_int_in, wp_naval_ocean_sky_environment_CUBEUV_MIN_MIP_LEVEL);
    let face_size = exp2(mip_int);
    var uv = wp_point.uv * (face_size - 2.0) + 1.0;
    if (face > 2.0) {
        uv.y += face_size;
        face -= 3.0;
    }
    uv.x += face * face_size;
    uv.x += filter_int * 3.0 * wp_naval_ocean_sky_environment_CUBEUV_MIN_TILE_SIZE;
    uv.y += 4.0 * (exp2(max_mip) - face_size);
    return uv;
}


float2 wp_naval_ocean_sky_environment_cube_uv_texel(float3 direction, float mip_int_in, float max_mip) {
    return wp_naval_ocean_sky_environment_cube_uv_point_texel(wp_naval_ocean_sky_environment_cube_uv_point(direction), mip_int_in, max_mip);
}

float3 wp_naval_ocean_sky_environment_cube_uv_point_bilinear(Texture2D<float4> atlas, SamplerState atlas_sampler, wp_naval_ocean_sky_environment_SkyEnvironment env, wp_naval_ocean_sky_environment_CubeUvPoint wp_point, float mip_int) {
    let uv = wp_naval_ocean_sky_environment_cube_uv_point_texel(wp_point, mip_int, env.max_mip) * env.texel_size;
    return wp_sample_level(atlas, atlas_sampler, uv, 0.0).rgb;
}

float3 wp_naval_ocean_sky_environment_cube_uv_bilinear(Texture2D<float4> atlas, SamplerState atlas_sampler, wp_naval_ocean_sky_environment_SkyEnvironment env, float3 direction, float mip_int) {
    return wp_naval_ocean_sky_environment_cube_uv_point_bilinear(atlas, atlas_sampler, env, wp_naval_ocean_sky_environment_cube_uv_point(direction), mip_int);
}



float2 wp_naval_ocean_sky_environment_env_level(wp_naval_ocean_sky_environment_SkyEnvironment env, float roughness) {
    let mip = clamp(wp_naval_ocean_sky_environment_cube_uv_roughness_to_mip(roughness), wp_naval_ocean_sky_environment_CUBEUV_M0, env.max_mip);
    return float2(floor(mip), frac(mip));
}


float3 wp_naval_ocean_sky_environment_env_radiance_level(Texture2D<float4> atlas, SamplerState atlas_sampler, wp_naval_ocean_sky_environment_SkyEnvironment env, float3 direction, float2 level) {
    let wp_point = wp_naval_ocean_sky_environment_cube_uv_point(direction);
    let color0 = wp_naval_ocean_sky_environment_cube_uv_point_bilinear(atlas, atlas_sampler, env, wp_point, level.x);
    if (level.y == 0.0) {
        return color0;
    }
    let color1 = wp_naval_ocean_sky_environment_cube_uv_point_bilinear(atlas, atlas_sampler, env, wp_point, level.x + 1.0);
    return lerp(color0, color1, level.y);
}




float3 wp_naval_ocean_sky_environment_env_radiance(Texture2D<float4> atlas, SamplerState atlas_sampler, wp_naval_ocean_sky_environment_SkyEnvironment env, float3 direction, float roughness) {
    return wp_naval_ocean_sky_environment_env_radiance_level(atlas, atlas_sampler, env, direction, wp_naval_ocean_sky_environment_env_level(env, roughness));
}




float3 wp_naval_ocean_sky_environment_env_irradiance(Texture2D<float4> atlas, SamplerState atlas_sampler, wp_naval_ocean_sky_environment_SkyEnvironment env, float3 normal) {
    return wp_naval_ocean_sky_environment_env_radiance(atlas, atlas_sampler, env, normal, 1.0) * wp_naval_ocean_sky_environment_PI;
}




float3 wp_naval_ocean_sky_environment_env_reflection_direction(float3 normal, float3 view, float roughness) {
    let mirror = reflect(-view, normal);
    let r2 = roughness * roughness;
    return normalize(lerp(mirror, normal, r2 * r2));
}



















struct wp_naval_clouds_shadow_CloudShadow {
    float3 sun_direction;
    float strength;
    float2 wind_offset;
    float2 camera;
    float size;
    float enabled;
    float2 padding;
    float4 clearing;
};static const float wp_naval_clouds_shadow_EXTENT = 40000.0;
static const float wp_naval_clouds_shadow_EDGE = 0.15;

static const float wp_naval_clouds_shadow_FLOOR = 0.0;


float3 wp_naval_clouds_shadow_shadow_uv(wp_naval_clouds_shadow_CloudShadow params, float3 position) {
    let sun = params.sun_direction;
    let ground = position.xz - sun.xz * (position.y / max(sun.y, 0.02));
    let edge = max(abs(ground.x - params.camera.x), abs(ground.y - params.camera.y)) / (wp_naval_clouds_shadow_EXTENT / 2.0);
    return float3((ground - params.wind_offset) / wp_naval_clouds_shadow_EXTENT, edge);
}

float wp_naval_clouds_shadow_shade(wp_naval_clouds_shadow_CloudShadow params, float value, float edge) {
    let t = clamp((edge - 1.0) / (1.0 - wp_naval_clouds_shadow_EDGE - 1.0), 0.0, 1.0);
    let fade = t * t * (3.0 - 2.0 * t);
    return lerp(1.0, lerp(wp_naval_clouds_shadow_FLOOR, 1.0, value), params.strength * fade * params.enabled);
}


float wp_naval_clouds_shadow_clear_berth(wp_naval_clouds_shadow_CloudShadow params, float3 position, float shadow) {
    if (params.clearing.w <= 0.0) {
        return shadow;
    }
    let clear = 1.0 - smoothstep(params.clearing.z, params.clearing.w, distance(position.xz, params.clearing.xy));
    return lerp(shadow, 1.0, clear);
}



float wp_naval_clouds_shadow_cloud_shadow(Texture2D<float4> map, SamplerState map_sampler, wp_naval_clouds_shadow_CloudShadow params, float3 position) {
    let at = wp_naval_clouds_shadow_shadow_uv(params, position);
    let size = params.size;
    let coord = at.xy * size - 0.5;
    let base = floor(coord);
    let f = coord - base;
    let f2 = f * f;
    let f3 = f2 * f;
    let one = 1.0 - f;
    let w0 = one * one * one / 6.0;
    let w1 = (f3 * 3.0 - f2 * 6.0 + 4.0) / 6.0;
    let w2 = (f3 * -3.0 + f2 * 3.0 + f * 3.0 + 1.0) / 6.0;
    let w3 = f3 / 6.0;
    let g0 = w0 + w1;
    let g1 = w2 + w3;
    let p0 = (base - 0.5 + w1 / g0) / size;
    let p1 = (base + 1.5 + w3 / g1) / size;
    let a = wp_sample_level(map, map_sampler, float2(p1.x, p1.y), 0.0).r;
    let b = wp_sample_level(map, map_sampler, float2(p0.x, p1.y), 0.0).r;
    let c = wp_sample_level(map, map_sampler, float2(p1.x, p0.y), 0.0).r;
    let d = wp_sample_level(map, map_sampler, float2(p0.x, p0.y), 0.0).r;
    return wp_naval_clouds_shadow_clear_berth(params, position, wp_naval_clouds_shadow_shade(params, lerp(lerp(a, b, g0.x), lerp(c, d, g0.x), g0.y), at.z));
}


float wp_naval_clouds_shadow_cloud_shadow_fast(Texture2D<float4> map, SamplerState map_sampler, wp_naval_clouds_shadow_CloudShadow params, float3 position) {
    let at = wp_naval_clouds_shadow_shadow_uv(params, position);
    return wp_naval_clouds_shadow_clear_berth(params, position, wp_naval_clouds_shadow_shade(params, wp_sample_level(map, map_sampler, at.xy, 0.0).r, at.z));
}



















struct wp_naval_shadow_ShadowMap {
    float4x4 matrix;
    float4 params;
    float4 state;
    float4 hulls;
};static const uint wp_naval_shadow_SHADOW_MAPS = 8u;
static const uint wp_naval_shadow_SHADOW_LAND_FIRST = 5u;



static const let wp_naval_shadow_SHADOW_ORDER = wp_array_3ae58f7b00(0u, 2u, 1u, 3u, 4u);
static const uint wp_naval_shadow_SHADOW_HELD = 3u;

struct wp_naval_shadow_Shadows {
    wp_naval_shadow_ShadowMap maps[8];
    float4 focus;
    float4 settings;
    float4 toward_light;
    float4 seam;
};[[vk::binding(1, 0)]] ConstantBuffer<wp_naval_shadow_Shadows> wp_naval_shadow_shadows : register(b1, space0);


[[vk::binding(2, 0)]] Texture2DArray<float> wp_naval_shadow_shadow_cascades : register(t2, space0);
[[vk::binding(3, 0)]] Texture2D<float> wp_naval_shadow_shadow_wide : register(t3, space0);

[[vk::binding(4, 0)]] SamplerComparisonState wp_naval_shadow_shadow_sampler : register(s4, space0);


struct wp_naval_shadow_SunOccluders {
    float4 axis_u;
    float4 axis_v;
    float4 axis_d;
    float4 params;
};[[vk::binding(8, 0)]] StructuredBuffer<uint> wp_naval_shadow_sun_occluder_texels : register(t8, space0);
[[vk::binding(9, 0)]] ConstantBuffer<wp_naval_shadow_SunOccluders> wp_naval_shadow_sun_occluders : register(b9, space0);
static const int wp_naval_shadow_SUN_OCCLUDER_SIZE = 256;


static const float wp_naval_shadow_SHADOW_EDGE_START = 0.9;
static const float wp_naval_shadow_SHADOW_EDGE_END = 0.98;

bool wp_naval_shadow_shadows_enabled() {
    return wp_naval_shadow_shadows.settings.z > 0.5;
}


bool wp_naval_shadow_shadow_land_on() {
    return wp_naval_shadow_shadows.settings.w > 0.5;
}


float3 wp_naval_shadow_shadow_light_direction() {
    return wp_naval_shadow_shadows.toward_light.xyz;
}



float3 wp_naval_shadow_shadow_coord(uint index, float3 position, float3 normal) {
    let map = wp_naval_shadow_shadows.maps[index];
    let projected = mul(float4(position + normal * map.params.z, 1.0), map.matrix);
    let coord = projected.xyz / projected.w;
    return float3(coord.xy, coord.z + map.params.w);
}




static const float wp_naval_shadow_SHADOW_FILTER_SCALE = 1.5;

float wp_naval_shadow_shadow_bspline(float x) {
    let a = abs(x);
    if (a < 1.0) {
        return (4.0 - 6.0 * a * a + 3.0 * a * a * a) / 6.0;
    }
    let b = max(2.0 - a, 0.0);
    return b * b * b / 6.0;
}



float wp_naval_shadow_shadow_filter_combine(float4 gathers[9], float2 f) {
    var g = gathers;
    var wx: float[6] = (float[6])0;
    var wy: float[6] = (float[6])0;
    var sx = 0.0;
    var sy = 0.0;
    for (var k = 0; k < 6; k++) {
        wx[k] = wp_naval_shadow_shadow_bspline((float(k) - 2.0 - f.x) / wp_naval_shadow_SHADOW_FILTER_SCALE);
        wy[k] = wp_naval_shadow_shadow_bspline((float(k) - 2.0 - f.y) / wp_naval_shadow_SHADOW_FILTER_SCALE);
        sx += wx[k];
        sy += wy[k];
    }
    var sum = 0.0;
    for (var by = 0; by < 3; by++) {
        for (var bx = 0; bx < 3; bx++) {
            
            let c = g[by * 3 + bx];
            let x0 = wx[bx * 2];
            let x1 = wx[bx * 2 + 1];
            let y0 = wy[by * 2];
            let y1 = wy[by * 2 + 1];
            sum += (c.w * x0 + c.z * x1) * y0 + (c.x * x0 + c.y * x1) * y1;
        }
    }
    return sum / (sx * sy);
}

float wp_naval_shadow_shadow_filter_wide(float3 coord, float size) {
    let p = coord.xy * size - 0.5;
    let base = floor(p);
    let uv = (base + 1.0) / size;
    let z = coord.z;
    return wp_naval_shadow_shadow_filter_combine(wp_array_6e5ea2a2e1(
        textureGatherCompare(wp_naval_shadow_shadow_wide, wp_naval_shadow_shadow_sampler, uv, z, int2(-2, -2)),
        textureGatherCompare(wp_naval_shadow_shadow_wide, wp_naval_shadow_shadow_sampler, uv, z, int2(0, -2)),
        textureGatherCompare(wp_naval_shadow_shadow_wide, wp_naval_shadow_shadow_sampler, uv, z, int2(2, -2)),
        textureGatherCompare(wp_naval_shadow_shadow_wide, wp_naval_shadow_shadow_sampler, uv, z, int2(-2, 0)),
        textureGatherCompare(wp_naval_shadow_shadow_wide, wp_naval_shadow_shadow_sampler, uv, z, int2(0, 0)),
        textureGatherCompare(wp_naval_shadow_shadow_wide, wp_naval_shadow_shadow_sampler, uv, z, int2(2, 0)),
        textureGatherCompare(wp_naval_shadow_shadow_wide, wp_naval_shadow_shadow_sampler, uv, z, int2(-2, 2)),
        textureGatherCompare(wp_naval_shadow_shadow_wide, wp_naval_shadow_shadow_sampler, uv, z, int2(0, 2)),
        textureGatherCompare(wp_naval_shadow_shadow_wide, wp_naval_shadow_shadow_sampler, uv, z, int2(2, 2)),
    ), p - base);
}

float wp_naval_shadow_shadow_filter_cascade(int layer, float3 coord, float size) {
    let p = coord.xy * size - 0.5;
    let base = floor(p);
    let uv = (base + 1.0) / size;
    let z = coord.z;
    return wp_naval_shadow_shadow_filter_combine(wp_array_6e5ea2a2e1(
        textureGatherCompare(wp_naval_shadow_shadow_cascades, wp_naval_shadow_shadow_sampler, uv, layer, z, int2(-2, -2)),
        textureGatherCompare(wp_naval_shadow_shadow_cascades, wp_naval_shadow_shadow_sampler, uv, layer, z, int2(0, -2)),
        textureGatherCompare(wp_naval_shadow_shadow_cascades, wp_naval_shadow_shadow_sampler, uv, layer, z, int2(2, -2)),
        textureGatherCompare(wp_naval_shadow_shadow_cascades, wp_naval_shadow_shadow_sampler, uv, layer, z, int2(-2, 0)),
        textureGatherCompare(wp_naval_shadow_shadow_cascades, wp_naval_shadow_shadow_sampler, uv, layer, z, int2(0, 0)),
        textureGatherCompare(wp_naval_shadow_shadow_cascades, wp_naval_shadow_shadow_sampler, uv, layer, z, int2(2, 0)),
        textureGatherCompare(wp_naval_shadow_shadow_cascades, wp_naval_shadow_shadow_sampler, uv, layer, z, int2(-2, 2)),
        textureGatherCompare(wp_naval_shadow_shadow_cascades, wp_naval_shadow_shadow_sampler, uv, layer, z, int2(0, 2)),
        textureGatherCompare(wp_naval_shadow_shadow_cascades, wp_naval_shadow_shadow_sampler, uv, layer, z, int2(2, 2)),
    ), p - base);
}



float wp_naval_shadow_shadow_compare(uint index, float3 coord, bool soft) {
    let size = wp_naval_shadow_shadows.maps[index].params.x;
    if (index == 1u) {
        if (soft) {
            return wp_naval_shadow_shadow_filter_wide(coord, size);
        }
        return wp_compare_level(wp_naval_shadow_shadow_wide, wp_naval_shadow_shadow_sampler, coord.xy, coord.z);
    }
    let layer = select(index == 0u, 0, int(index) - 1);
    if (soft) {
        return wp_naval_shadow_shadow_filter_cascade(layer, coord, size);
    }
    return wp_compare_level(wp_naval_shadow_shadow_cascades, wp_naval_shadow_shadow_sampler, coord.xy, layer, coord.z);
}




float wp_naval_shadow_shadow_map_visibility(uint index, float3 position, float3 normal) {
    let coord = wp_naval_shadow_shadow_coord(index, position, normal);
    if (any(coord.xy < float2(0.0)) || any(coord.xy > float2(1.0)) || coord.z > 1.0) {
        return 1.0;
    }
    let filtered = wp_naval_shadow_shadow_compare(index, coord, wp_naval_shadow_shadows.settings.y > 0.5);
    return lerp(1.0, filtered, wp_naval_shadow_shadows.settings.x);
}




float wp_naval_shadow_shadow_cover(uint index, float3 position) {
    let projected = wp_naval_shadow_shadows.maps[index].mul(float4(position, 1.0), matrix);
    let coord = projected.xyz / projected.w;
    let edge = max(abs(coord.x - 0.5), abs(coord.y - 0.5)) * 2.0;
    let depth = select(coord.z >= 0.0 && coord.z <= 1.0, 1.0, 0.0);
    var cover = (1.0 - smoothstep(wp_naval_shadow_SHADOW_EDGE_START, wp_naval_shadow_SHADOW_EDGE_END, edge)) * depth;
    if (index == 0u) {
        cover *= 1.0 - smoothstep(0.0, 1.0, dot(wp_naval_shadow_shadows.seam.xyz, position) + wp_naval_shadow_shadows.seam.w);
    }
    return cover;
}




float wp_naval_shadow_shadow_near_share(float3 position) {
    return wp_naval_shadow_shadow_cover(0u, position) * wp_naval_shadow_shadows.maps[0].state.x;
}



float wp_naval_shadow_occluder_half(uint bits) {
    let magnitude = bits & 0x7fffu;
    return select(magnitude < 0x400u, 0.0, asfloat((magnitude + 0x1c000u) << 13u));
}



float wp_naval_shadow_occluder_texel(int x, int y, float depth) {
    let index = clamp(y, 0, wp_naval_shadow_SUN_OCCLUDER_SIZE - 1) * wp_naval_shadow_SUN_OCCLUDER_SIZE + clamp(x, 0, wp_naval_shadow_SUN_OCCLUDER_SIZE - 1);
    let pair = wp_naval_shadow_sun_occluder_texels[wp_naval_shadow_SUN_OCCLUDER_SIZE * wp_naval_shadow_SUN_OCCLUDER_SIZE + index / 2];
    let optical = wp_naval_shadow_occluder_half(select((index & 1) == 1, pair >> 16u, pair & 0xffffu));
    
    if (optical <= 0.0) {
        return 1.0;
    }
    let span = wp_naval_shadow_sun_occluder_texels[index];
    let front = wp_naval_shadow_sun_occluders.params.x - wp_naval_shadow_occluder_half(span & 0xffffu);
    let back = wp_naval_shadow_sun_occluders.params.y + wp_naval_shadow_occluder_half(span >> 16u);
    let share = clamp((depth - front) / max(back - front, 1.0), 0.0, 1.0);
    return exp(-optical * share);
}



float wp_naval_shadow_occluder_transmittance(float3 position) {
    if (wp_naval_shadow_sun_occluders.params.w < 0.5) {
        return 1.0;
    }
    let uv = float2(dot(position, wp_naval_shadow_sun_occluders.axis_u.xyz) + wp_naval_shadow_sun_occluders.axis_u.w,
        dot(position, wp_naval_shadow_sun_occluders.axis_v.xyz) + wp_naval_shadow_sun_occluders.axis_v.w);
    let edge = min(min(uv.x, 1.0 - uv.x), min(uv.y, 1.0 - uv.y));
    if (edge <= 0.0) {
        return 1.0;
    }
    let depth = dot(position, wp_naval_shadow_sun_occluders.axis_d.xyz) + wp_naval_shadow_sun_occluders.axis_d.w;
    let p = uv * float(wp_naval_shadow_SUN_OCCLUDER_SIZE) - 0.5;
    let base = int2(floor(p));
    let f = p - floor(p);
    let top = lerp(wp_naval_shadow_occluder_texel(base.x, base.y, depth), wp_naval_shadow_occluder_texel(base.x + 1, base.y, depth), f.x);
    let bottom = lerp(wp_naval_shadow_occluder_texel(base.x, base.y + 1, depth), wp_naval_shadow_occluder_texel(base.x + 1, base.y + 1, depth), f.x);
    
    return lerp(1.0, lerp(top, bottom, f.y), clamp(edge * 32.0, 0.0, 1.0) * wp_naval_shadow_shadows.settings.x);
}






float wp_naval_shadow_sun_shadow(float3 position, float3 normal) {
    if (!wp_naval_shadow_shadows_enabled()) {
        return 1.0;
    }
    return wp_naval_shadow_sun_shadow_maps(position, normal) * wp_naval_shadow_occluder_transmittance(position);
}



float wp_naval_shadow_sun_shadow_maps(float3 position, float3 normal) {
    if (!wp_naval_shadow_shadows_enabled()) {
        return 1.0;
    }
    
    var weights = wp_array_ef3af5ffeb(0.0, 0.0, 0.0, 0.0, 0.0);
    var rest = 1.0;
    var beyond = 1.0;
    for (var k = 0u; k < 5u; k++) {
        let i = wp_naval_shadow_SHADOW_ORDER[k];
        let share = wp_naval_shadow_shadow_cover(i, position) * wp_naval_shadow_shadows.maps[i].state.x;
        weights[k] = rest * share;
        rest *= 1.0 - share;
        if (k + 1u == wp_naval_shadow_SHADOW_HELD) {
            beyond = rest;
        }
    }
    
    
    var held = 0.0;
    var outside = rest;
    for (var k = 0u; k < 5u; k++) {
        if (weights[k] > 0.0) {
            let part = weights[k] * wp_naval_shadow_shadow_map_visibility(wp_naval_shadow_SHADOW_ORDER[k], position, normal);
            if (k < wp_naval_shadow_SHADOW_HELD) {
                held += part;
            } else {
                outside += part;
            }
        }
    }
    
    
    if (beyond > 0.0 && wp_naval_shadow_shadow_land_on()) {
        outside = min(outside, beyond * wp_naval_shadow_shadow_land(position, normal));
    }
    return held + outside;
}






float wp_naval_shadow_shadow_land_compare(uint index, float3 coord) {
    let layer = int(index) - 1;
    let d = 0.5 * wp_naval_shadow_shadows.maps[index].params.y;
    let z = coord.z;
    return 0.25 * (wp_compare_level(wp_naval_shadow_shadow_cascades, wp_naval_shadow_shadow_sampler, coord.xy + float2(-d, -d), layer, z)
        + wp_compare_level(wp_naval_shadow_shadow_cascades, wp_naval_shadow_shadow_sampler, coord.xy + float2(d, -d), layer, z)
        + wp_compare_level(wp_naval_shadow_shadow_cascades, wp_naval_shadow_shadow_sampler, coord.xy + float2(-d, d), layer, z)
        + wp_compare_level(wp_naval_shadow_shadow_cascades, wp_naval_shadow_shadow_sampler, coord.xy + float2(d, d), layer, z));
}



float wp_naval_shadow_shadow_land_visibility(uint index, float3 position, float3 normal) {
    let coord = wp_naval_shadow_shadow_coord(index, position, normal);
    if (any(coord.xy < float2(0.0)) || any(coord.xy > float2(1.0)) || coord.z > 1.0) {
        return 1.0;
    }
    var filtered: float = (float)0;
    if (wp_naval_shadow_shadows.settings.y > 0.5) {
        filtered = wp_naval_shadow_shadow_land_compare(index, coord);
    } else {
        filtered = wp_compare_level(wp_naval_shadow_shadow_cascades, wp_naval_shadow_shadow_sampler, coord.xy, int(index) - 1, coord.z);
    }
    return lerp(1.0, filtered, wp_naval_shadow_shadows.settings.x);
}



float wp_naval_shadow_shadow_land(float3 position, float3 normal) {
    var rest = 1.0;
    var result = 0.0;
    for (var i = wp_naval_shadow_SHADOW_LAND_FIRST; i < wp_naval_shadow_SHADOW_MAPS; i++) {
        if (wp_naval_shadow_shadows.maps[i].state.x < 0.5) {
            continue;
        }
        let share = wp_naval_shadow_shadow_cover(i, position);
        if (share > 0.0) {
            result += rest * share * wp_naval_shadow_shadow_land_visibility(i, position, normal);
            rest *= 1.0 - share;
            if (rest <= 0.0) {
                break;
            }
        }
    }
    return result + rest;
}




float wp_naval_shadow_shadow_land_share(float3 position) {
    if (!wp_naval_shadow_shadows_enabled() || !wp_naval_shadow_shadow_land_on()) {
        return 0.0;
    }
    var beyond = 1.0;
    for (var k = 0u; k < wp_naval_shadow_SHADOW_HELD; k++) {
        let i = wp_naval_shadow_SHADOW_ORDER[k];
        beyond *= 1.0 - wp_naval_shadow_shadow_cover(i, position) * wp_naval_shadow_shadows.maps[i].state.x;
    }
    var rest = 1.0;
    for (var i = wp_naval_shadow_SHADOW_LAND_FIRST; i < wp_naval_shadow_SHADOW_MAPS; i++) {
        if (wp_naval_shadow_shadows.maps[i].state.x > 0.5) {
            rest *= 1.0 - wp_naval_shadow_shadow_cover(i, position);
        }
    }
    return beyond * (1.0 - rest);
}




float wp_naval_shadow_water_shadow_map(uint index, float3 position, bool soft) {
    let coord = wp_naval_shadow_shadow_coord(index, position, float3(0.0, 1.0, 0.0));
    if (any(coord < float3(0.0)) || any(coord > float3(1.0))) {
        return 1.0;
    }
    if (wp_naval_shadow_shadows.maps[index].hulls.z > 0.5) {
        return lerp(1.0, wp_naval_shadow_water_view_shadow(index, coord), wp_naval_shadow_shadows.settings.x);
    }
    return lerp(1.0, wp_naval_shadow_shadow_compare(index, coord, soft), wp_naval_shadow_shadows.settings.x);
}








float wp_naval_shadow_water_view_shadow(uint index, float3 coord) {
    let map = wp_naval_shadow_shadows.maps[index];
    let layer = int(index) - 1;
    let p = coord.xy * map.params.x - 0.5;
    let base = floor(p);
    let f = p - base;
    let uv = (base + 1.0) / map.params.x;
    let lit = textureGatherCompare(wp_naval_shadow_shadow_cascades, wp_naval_shadow_shadow_sampler, uv, layer, coord.z);
    let past_first = textureGatherCompare(wp_naval_shadow_shadow_cascades, wp_naval_shadow_shadow_sampler, uv, layer, map.hulls.x);
    let past_last = textureGatherCompare(wp_naval_shadow_shadow_cascades, wp_naval_shadow_shadow_sampler, uv, layer, map.hulls.y);
    
    
    let visible = float4(1.0) - (float4(1.0) - lit) * past_first * (float4(1.0) - past_last);
    
    return lerp(lerp(visible.w, visible.z, f.x), lerp(visible.x, visible.y, f.x), f.y);
}











float wp_naval_shadow_water_sun_shadow(float3 position, uint quality) {
    if (!wp_naval_shadow_shadows_enabled() || quality == 0u) {
        return 1.0;
    }
    
    
    
    var rest = 1.0;
    var result = 0.0;
    
    var held = 0.0;
    var beyond = 1.0;
    for (var k = 0u; k < 5u; k++) {
        let i = wp_naval_shadow_SHADOW_ORDER[k];
        if (rest > 0.0 && wp_naval_shadow_shadows.maps[i].state.x >= 0.5) {
            let share = wp_naval_shadow_shadow_cover(i, position);
            if (share > 0.0) {
                result += rest * share * wp_naval_shadow_water_shadow_map(i, position, wp_naval_shadow_water_shadow_soft(i, quality));
                rest *= 1.0 - share;
            }
        }
        if (k + 1u == wp_naval_shadow_SHADOW_HELD) {
            held = result;
            beyond = rest;
        }
        if (rest <= 0.0 && k + 1u >= wp_naval_shadow_SHADOW_HELD) {
            break;
        }
    }
    
    
    var outside = result - held + rest;
    if (beyond > 0.0 && wp_naval_shadow_shadow_land_on()) {
        outside = min(outside, beyond * wp_naval_shadow_water_land_shadow(position));
    }
    return (held + outside) * wp_naval_shadow_occluder_transmittance(position);
}


float wp_naval_shadow_water_land_shadow(float3 position) {
    var rest = 1.0;
    var result = 0.0;
    for (var i = wp_naval_shadow_SHADOW_LAND_FIRST; i < wp_naval_shadow_SHADOW_MAPS; i++) {
        if (wp_naval_shadow_shadows.maps[i].state.x < 0.5) {
            continue;
        }
        let share = wp_naval_shadow_shadow_cover(i, position);
        if (share > 0.0) {
            result += rest * share * wp_naval_shadow_water_shadow_map(i, position, false);
            rest *= 1.0 - share;
            if (rest <= 0.0) {
                break;
            }
        }
    }
    return result + rest;
}




bool wp_naval_shadow_water_shadow_soft(uint index, uint quality) {
    return ((index == 0u || index == 2u) && quality >= 2u) || (index == 1u && quality >= 3u);
}









static const float wp_naval_aerial_volume_AERIAL_SLICES = 32.0;
static const float wp_naval_aerial_volume_AERIAL_NEAR = 20.0;
static const float wp_naval_aerial_volume_AERIAL_FAR = 450000.0;



struct wp_naval_aerial_volume_AerialSample {
    float3 inscatter;
    float3 transmittance;
};float wp_naval_aerial_volume_aerial_slice_distance(float k) {
    return wp_naval_aerial_volume_AERIAL_NEAR * pow(wp_naval_aerial_volume_AERIAL_FAR / wp_naval_aerial_volume_AERIAL_NEAR, k / (wp_naval_aerial_volume_AERIAL_SLICES - 1.0));
}



float wp_naval_aerial_volume_aerial_slice_of(float distance) {
    let k = log(max(distance, wp_naval_aerial_volume_AERIAL_NEAR) / wp_naval_aerial_volume_AERIAL_NEAR) / log(wp_naval_aerial_volume_AERIAL_FAR / wp_naval_aerial_volume_AERIAL_NEAR) * (wp_naval_aerial_volume_AERIAL_SLICES - 1.0);
    return clamp(k, 0.0, wp_naval_aerial_volume_AERIAL_SLICES - 1.0);
}


float wp_naval_aerial_volume_aerial_near_share(float distance) {
    return clamp(distance / wp_naval_aerial_volume_AERIAL_NEAR, 0.0, 1.0);
}


wp_naval_aerial_volume_AerialSample wp_naval_aerial_volume_aerial_sample(Texture3D<float4> volume, SamplerState volume_sampler, float2 uv, float distance) {
    let at = clamp(uv, float2(0.0), float2(1.0));
    let k = wp_naval_aerial_volume_aerial_slice_of(distance);
    let layers = 2.0 * wp_naval_aerial_volume_AERIAL_SLICES;
    let share = wp_naval_aerial_volume_aerial_near_share(distance);
    var air: wp_naval_aerial_volume_AerialSample = (wp_naval_aerial_volume_AerialSample)0;
    air.inscatter = wp_sample_level(volume, volume_sampler, float3(at, (k + 0.5) / layers), 0.0).rgb * share;
    let opacity = wp_sample_level(volume, volume_sampler, float3(at, (wp_naval_aerial_volume_AERIAL_SLICES + k + 0.5) / layers), 0.0).rgb;
    air.transmittance = 1.0 - opacity * share;
    return air;
}



















[[vk::binding(6, 0)]] Texture3D<float4> wp_naval_aerial_aerial_volume : register(t6, space0);
[[vk::binding(7, 0)]] SamplerState wp_naval_aerial_aerial_sampler : register(s7, space0);


wp_naval_aerial_volume_AerialSample wp_naval_aerial_aerial_at(float3 world) {
    let clip = wp_naval_camera_world_to_clip(world);
    let ndc = clip.xy / max(clip.w, 1e-6);
    let uv = float2(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5);
    return wp_naval_aerial_volume_aerial_sample(wp_naval_aerial_aerial_volume, wp_naval_aerial_aerial_sampler, uv, distance(world, wp_naval_camera_camera.position));
}


float3 wp_naval_aerial_aerial_apply(float3 color, float3 world) {
    let air = wp_naval_aerial_aerial_at(world);
    return color * air.transmittance + air.inscatter;
}



float3 wp_naval_aerial_aerial_apply_additive(float3 color, float3 world) {
    return color * wp_naval_aerial_aerial_at(world).transmittance;
}







struct wp_naval_camera_Camera {
    float4x4 view;
    float4x4 projection;
    float4x4 view_projection;
    float4x4 inverse_view;
    float4x4 inverse_projection;
    float4x4 inverse_view_projection;
    float3 position;
    float time;
    float4 viewport;
    float near;
    float far;
    float tan_half_fov_y;
    float aspect;
    float dt;
    uint frame;
    float curvature;
    uint padding;
};[[vk::binding(0, 0)]] ConstantBuffer<wp_naval_camera_Camera> wp_naval_camera_camera : register(b0, space0);





float3 wp_naval_camera_curved(float3 world) {
    let across = world.xz - wp_naval_camera_camera.position.xz;
    return float3(world.x, world.y - wp_naval_camera_camera.curvature * dot(across, across), world.z);
}

float4 wp_naval_camera_world_to_clip(float3 world) {
    return mul(float4(wp_naval_camera_curved(world), 1.0), wp_naval_camera_camera.view_projection);
}



float2 wp_naval_camera_ndc_from_pixel(float2 pixel) {
    let uv = pixel * wp_naval_camera_camera.viewport.zw;
    return float2(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0);
}


float3 wp_naval_camera_view_ray(float2 ndc) {
    let near_point = mul(float4(ndc, 1.0, 1.0), wp_naval_camera_camera.inverse_view_projection);
    return normalize(near_point.xyz / near_point.w - wp_naval_camera_camera.position);
}




float wp_naval_camera_view_depth(float depth) {
    return wp_naval_camera_camera.far * wp_naval_camera_camera.near / (depth * (wp_naval_camera_camera.far - wp_naval_camera_camera.near) + wp_naval_camera_camera.near);
}






































struct Spray {
    float4 wind;
    float4 spray;
    float4 haze;
    float4 levels[4];
    float4 fog_color;
    float4 fog;
};[[vk::binding(0, 1)]] ConstantBuffer<Spray> spray : register(b0, space1);

[[vk::binding(1, 1)]] Texture2D<float> scene_depth : register(t1, space1);
[[vk::binding(2, 1)]] Texture2D<float4> cloud_map : register(t2, space1);
[[vk::binding(3, 1)]] SamplerState cloud_sampler : register(s3, space1);
[[vk::binding(4, 1)]] ConstantBuffer<wp_naval_clouds_shadow_CloudShadow> cloud_params : register(b4, space1);

[[vk::binding(5, 1)]] Texture2D<float4> foam_map : register(t5, space1);
[[vk::binding(6, 1)]] SamplerState foam_sampler : register(s6, space1);

[[vk::binding(0, 3)]] Texture2D<float4> sky_atlas : register(t0, space3);
[[vk::binding(1, 3)]] SamplerState sky_sampler : register(s1, space3);
[[vk::binding(2, 3)]] ConstantBuffer<wp_naval_ocean_sky_environment_SkyEnvironment> sky_env : register(b2, space3);


static const uint GRID = 48u;
static const uint SLOTS = 3u;

static const float FINEST_CELL = 2.5;

static const float LIFE = 1.8;

static const float DRIFT_SHARE = 0.5;

static const float LIFT = 0.5;
static const float LIFT_SEA = 0.08;
static const float LIFT_TIME = 0.3;


static const float WIDTH_BORN = 0.5;
static const float WIDTH_GONE = 1.8;
static const float STRETCH = 2.0;
static const float STREAK_TIME = 0.35;


static const float LEVEL_GROWTH = 0.75;

static const float SOURCE_FROM = 0.12;
static const float SOURCE_FULL = 0.55;

static const float GATE_NONE = -1.0;
static const float GATE_FULL = 0.75;

static const float OPACITY = 0.42;

static const float SOFT_EDGE = 0.6;


static const float SKY_ALBEDO = 0.677;
static const float SKY_GAIN = 2.2;
static const float DIRECT_SCALE = 1.25 / 5.8;


float3 spray_hash(int2 cell, uint slot, uint life) {
    var v = uint3(asuint(cell.x), asuint(cell.y), slot * 0x9e3779b9u ^ life);
    v = v * 1664525u + 1013904223u;
    v.x += v.y * v.z;
    v.y += v.z * v.x;
    v.z += v.x * v.y;
    v ^= v >> uint3(16u);
    v.x += v.y * v.z;
    v.y += v.z * v.x;
    v.z += v.x * v.y;
    return float3(v >> uint3(8u)) * (1.0 / 16777216.0);
}



float breaking_at(float2 xz, float footprint) {
    var strain = 0.0;
    var fresh = 0.0;
    for (var i = 0; i < int(wp_naval_ocean_waves_waves.info.y); i++) {
        let copies = wp_naval_ocean_waves_scatter(xz, i);
        let level = clamp(log2(footprint * wp_naval_ocean_waves_waves.texels[i]), 0.0, wp_naval_ocean_waves_waves.info.x);
        let derivatives = wp_naval_ocean_waves_mix_zero(wp_naval_ocean_waves_copies_level(wp_naval_ocean_waves_field_derivatives, copies, i, level), copies);
        let extras = wp_naval_ocean_waves_mix_mean(wp_naval_ocean_waves_copies_level(wp_naval_ocean_waves_field_extras, copies, i, level), copies);
        let crests = select(i > 0, smoothstep(GATE_NONE, GATE_FULL, -strain * wp_naval_ocean_waves_waves.gates[i]), 1.0);
        fresh = max(fresh, extras.w * crests * wp_naval_ocean_waves_breaking_group(xz, extras.y, extras.w, i));
        strain += derivatives.z + derivatives.w;
    }
    return fresh;
}

struct SprayVertex {
    float4 clip : SV_Position;
    [[vk::location(0)]] float2 uv : TEXCOORD0;
    [[vk::location(1)]] nointerpolation float3 color : TEXCOORD1;
    [[vk::location(2)]] nointerpolation float opacity : TEXCOORD2;
    [[vk::location(3)]] nointerpolation float thin : TEXCOORD3;
    [[vk::location(4)]] nointerpolation float soft : TEXCOORD4;
    [[vk::location(5)]] nointerpolation float2 seed : TEXCOORD5;
    [[vk::location(6)]] float view_z : TEXCOORD6;
};SprayVertex culled() {
    var wp_out: SprayVertex = (SprayVertex)0;
    wp_out.clip = float4(2.0, 2.0, 2.0, 1.0);
    wp_out.uv = float2(0.0);
    wp_out.color = float3(0.0);
    wp_out.opacity = 0.0;
    wp_out.thin = 0.0;
    wp_out.soft = 1.0;
    wp_out.seed = float2(0.0);
    wp_out.view_z = 0.0;
    return wp_out;
}



float3 spray_fog(float3 color, float3 world) {
    if (spray.fog.w < 0.5) {
        return color;
    }
    return wp_naval_aerial_aerial_apply(color, world);
}




float3 wisp_radiance(float3 centre, float thin) {
    let to_camera = normalize(wp_naval_camera_camera.position - centre);
    let normal = normalize(to_camera + float3(0.0, 0.6, 0.0));
    let sun = sky_env.light_direction;
    let sky_mean = wp_naval_ocean_sky_environment_env_radiance(sky_atlas, sky_sampler, sky_env, float3(0.0, 1.0, 0.0), 1.0);
    let fill = sky_mean * SKY_ALBEDO * (1.0 + spray.spray.y) * SKY_GAIN * (thin * 0.4 + 0.6) * (0.82 + normal.y * 0.18);
    
    
    let ships = lerp(1.0, wp_naval_shadow_water_sun_shadow(centre, uint(spray.spray.w)), clamp(sky_env.light_intensity / 2.0, 0.0, 1.0));
    let sunlit = wp_naval_clouds_shadow_cloud_shadow_fast(cloud_map, cloud_sampler, cloud_params, centre) * smoothstep(-0.1, 0.05, sun.y) * ships;
    let beam = sky_env.light_color * sky_env.light_intensity * sunlit;
    let diffuse = clamp((dot(normal, sun) + 0.5) / 1.5, 0.0, 1.0);
    let toward = clamp(dot(-to_camera, sun), 0.0, 1.0);
    let glow = pow(toward, 4.0) * (thin * thin * 1.6 + 0.08);
    let lit = fill + beam * DIRECT_SCALE * (diffuse + glow);
    let veil = exp(-wp_naval_ocean_spray_haze_spray_depth(wp_naval_camera_camera.position, centre, spray.haze));
    return spray_fog(lit * veil + wp_naval_ocean_spray_haze_spray_light(sky_mean, beam, to_camera, sun) * (1.0 - veil), centre);
}

[shader("vertex")]
SprayVertex spindrift_vertex(uint corner_index : SV_VertexID, uint instance : SV_InstanceID) {
    let strength = spray.spray.x;
    let per_level = GRID * GRID * SLOTS;
    let level = min(instance / per_level, 3u);
    let rest = instance % per_level;
    let slot = rest % SLOTS;
    let cell_index = rest / SLOTS;
    let frame = spray.levels[level];
    let cell = frame.z;
    let corner = frame.xy + float2(float(cell_index % GRID), float(cell_index / GRID)) * cell;
    
    let distance = length(float3(corner.x + 0.5 * cell, 0.0, corner.y + 0.5 * cell) - wp_naval_camera_camera.position);
    let inner = select(level == 0u, 0.0, spray.levels[max(level, 1u) - 1u].w);
    let outer = frame.w;
    let band = select(level == 0u, 1.0, smoothstep(inner * 0.8, inner, distance))
        * (1.0 - smoothstep(outer * 0.8, outer, distance));
    if (strength <= 0.0 || band <= 0.0) {
        return culled();
    }
    
    let scale = pow(cell / FINEST_CELL, LEVEL_GROWTH);
    let drift = spray.wind.z * DRIFT_SHARE;
    let reach = cell * 2.0 + (WIDTH_GONE * STRETCH + drift * (LIFE * 1.3 + STREAK_TIME * 1.6)) * scale;
    let probe = wp_naval_camera_world_to_clip(float3(corner.x + 0.5 * cell, 1.0, corner.y + 0.5 * cell));
    
    let slack = reach / wp_naval_camera_camera.tan_half_fov_y;
    if (probe.w < -reach || any(abs(probe.xy) > float2(probe.w + slack))) {
        return culled();
    }
    
    let id = int2(floor(corner / cell + 0.5));
    let key = spray_hash(id, slot + level * SLOTS, 0u);
    let life = LIFE * (0.7 + 0.6 * key.x);
    let cycles = spray.wind.w / life + key.y;
    let lived = floor(cycles);
    let t = cycles - lived;
    let h = spray_hash(id, slot + level * SLOTS, uint(int(lived)) + 1u);
    let birth = corner + h.xy * cell;
    let source = smoothstep(SOURCE_FROM, SOURCE_FULL, breaking_at(birth, cell * 0.35));
    let envelope = smoothstep(0.0, 0.08, t) * pow(1.0 - t, 1.3);
    let opacity = OPACITY * min(strength, 1.0) * source * envelope * band;
    if (opacity < 1e-3) {
        return culled();
    }
    
    let age = t * life;
    let wind = spray.wind.xy;
    let gust = 0.75 + 0.5 * h.z;
    let crest = wp_naval_ocean_waves_displacement(birth, cell * 0.5);
    let carried = birth + crest.xz + wind * (drift * gust * age)
        + float2(-wind.y, wind.x) * ((h.z - 0.5) * cell * 0.4);
    let lift = (LIFT + LIFT_SEA * spray.spray.z) * (1.0 - exp(-age / LIFT_TIME)) * (1.0 - 0.6 * t);
    let width = lerp(WIDTH_BORN, WIDTH_GONE, sqrt(t)) * scale * (0.8 + 0.4 * key.z) * lerp(1.0, 1.6, saturate(strength - 1.0));
    let below = wp_naval_ocean_waves_displacement(carried, cell * 0.5).y;
    let centre = float3(carried.x, max(crest.y + lift, below + width * 0.35), carried.y);
    
    let to_eye = normalize(wp_naval_camera_camera.position - centre);
    let wind3 = float3(wind.x, 0.0, wind.y);
    let flat = wind3 - to_eye * dot(wind3, to_eye);
    let shown = length(flat);
    let along = select(shown > 1e-3, flat / max(shown, 1e-5), normalize(cross(to_eye, float3(0.0, 1.0, 0.0)) + float3(1e-5, 0.0, 0.0)));
    let across = normalize(cross(to_eye, along));
    let streak = width * STRETCH * (0.8 + 0.4 * h.y) + drift * gust * STREAK_TIME * scale;
    let length_m = lerp(width, streak, saturate(shown));
    let uv = float2(float(corner_index & 1u), float(corner_index >> 1u));
    let world = centre + along * ((uv.x - 0.5) * length_m) + across * ((uv.y - 0.5) * width);
    var wp_out: SprayVertex = (SprayVertex)0;
    wp_out.clip = wp_naval_camera_world_to_clip(world);
    wp_out.uv = uv;
    wp_out.color = wisp_radiance(centre, 0.3 + 0.6 * t);
    wp_out.opacity = opacity;
    wp_out.thin = t;
    wp_out.soft = max(width * SOFT_EDGE, 0.2);
    wp_out.seed = h.xy;
    wp_out.view_z = (wp_naval_camera_camera.view * float4(wp_naval_camera_curved(world), 1.0)).z;
    return wp_out;
}

[shader("fragment")]
[[vk::location(0)]] float4 spindrift_fragment(SprayVertex wp_input) : SV_Target0 {
    
    
    let across = (wp_input.uv.y - 0.5) / 0.26;
    let core = exp(-across * across);
    let ends = smoothstep(0.0, 0.25, wp_input.uv.x) * (1.0 - smoothstep(0.35, 1.0, wp_input.uv.x));
    let shape = wp_sample(foam_map, foam_sampler, wp_input.seed + float2(wp_input.uv.x * 0.3, wp_input.uv.y * 1.1));
    let torn = smoothstep(0.25, 0.8, shape.r * 0.65 + shape.a * 0.35 + 0.2 * (1.0 - wp_input.uv.x) - 0.15 * wp_input.thin);
    
    let depth = wp_load(scene_depth, int2(wp_input.clip.xy), 0);
    let near = wp_naval_camera_camera.near;
    let far = wp_naval_camera_camera.far;
    let behind = -near * far / (depth * (far - near) + near);
    let soft = saturate((wp_input.view_z - behind) / wp_input.soft);
    return float4(wp_input.color, wp_input.opacity * core * ends * torn * soft);
}

func wp_array_3ae58f7b00(a0: uint, a1: uint, a2: uint, a3: uint, a4: uint) -> uint[5] { var a: uint[5] = {a0, a1, a2, a3, a4}; return a; }
func wp_array_6e5ea2a2e1(a0: float4, a1: float4, a2: float4, a3: float4, a4: float4, a5: float4, a6: float4, a7: float4, a8: float4) -> float4[9] { var a: float4[9] = {a0, a1, a2, a3, a4, a5, a6, a7, a8}; return a; }
func wp_array_ef3af5ffeb(a0: float, a1: float, a2: float, a3: float, a4: float) -> float[5] { var a: float[5] = {a0, a1, a2, a3, a4}; return a; }
