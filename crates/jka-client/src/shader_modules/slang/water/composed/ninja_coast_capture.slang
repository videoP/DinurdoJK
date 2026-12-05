// WP04 source candidate, offline assembled before translation.
// Exact concatenation
#include "../translated/wp04_compat.slang"






static const float wp_naval_ocean_underwater_ray_REFRACTION = 1.333;

static const float wp_naval_ocean_underwater_ray_FORWARD = 0.55;

static const float wp_naval_ocean_underwater_ray_SUNLIT = 0.45;




float3 wp_naval_ocean_underwater_ray_water_light(float3 view, float3 pigment, float3 sun_direction, float3 sun_color) {
    let bent = float3(sun_direction.x, 0.0, sun_direction.z) / wp_naval_ocean_underwater_ray_REFRACTION;
    let sun_in_water = float3(bent.x, sqrt(max(1.0 - dot(bent, bent), 0.0)), bent.z);
    let g2 = wp_naval_ocean_underwater_ray_FORWARD * wp_naval_ocean_underwater_ray_FORWARD;
    let lobe = (1.0 - g2) / pow(1.0 + g2 - dot(view, sun_in_water) * 2.0 * wp_naval_ocean_underwater_ray_FORWARD, 1.5);
    let tint = sun_color / max(max(sun_color.r, max(sun_color.g, sun_color.b)), 1e-3);
    let daylight = smoothstep(-0.05, 0.25, sun_direction.y) * wp_naval_ocean_underwater_ray_SUNLIT;
    return pigment * (tint * lobe * daylight + 1.0);
}



static const float wp_naval_ocean_underwater_ray_WATER_SCATTERING = 0.07;




float3 wp_naval_ocean_underwater_ray_diffuse_attenuation(float3 beam) {
    return max(beam - float3(wp_naval_ocean_underwater_ray_WATER_SCATTERING), beam * 0.2);
}







float3 wp_naval_ocean_underwater_ray_water_path_light(float3 view, float depth, float distance, float3 pigment, float3 beam, float3 sun_direction, float3 sun_color) {
    let diffuse = wp_naval_ocean_underwater_ray_diffuse_attenuation(beam);
    let rate = max(beam - diffuse * view.y, float3(1e-4));
    let optical = max(rate * distance, float3(1e-4));
    let path = (1.0 - exp(-optical)) / optical * beam * distance;
    return wp_naval_ocean_underwater_ray_water_light(view, pigment, sun_direction, sun_color) * exp(-diffuse * max(depth, 0.0)) * path;
}


struct wp_naval_ocean_underwater_ray_ScreenRay {
    float3 view;
    float3 world;
    float3 start;
    float to_near;
};wp_naval_ocean_underwater_ray_ScreenRay wp_naval_ocean_underwater_ray_screen_ray(float2 uv, float4x4 inverse_projection, float4x4 camera_world, float near) {
    
    let on_ray = mul(float4(uv.x * 2.0 - 1.0, uv.y * -2.0 + 1.0, 0.5, 1.0), inverse_projection);
    let view_ray = normalize(on_ray.xyz / on_ray.w);
    let world = normalize((mul(float4(view_ray, 0.0), camera_world)).xyz);
    let to_near = near / -view_ray.z;
    let start = (mul(float4(view_ray * to_near, 1.0), camera_world)).xyz;
    return wp_naval_ocean_underwater_ray_ScreenRay(view_ray, world, start, to_near);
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







struct CaptureParams {
    float4 domain;
    float4 eye_time;
    float4 config;
    float4 frame;
    float4 shore;
};
[[vk::binding(0, 0)]] ConstantBuffer<CaptureParams> capture : register(b0, space0);
[[vk::binding(1, 0)]] [vk::image_format("rgba16f")] RWTexture2D<float4> output_crest : register(u1, space0);
[[vk::binding(2, 0)]] StructuredBuffer<float4> contact_points : register(t2, space0);
[[vk::binding(3, 0)]] RWStructuredBuffer<uint> contact_flags : register(u3, space0);
[[vk::binding(4, 0)]] Texture2D<float4> previous_vd : register(t4, space0);
[[vk::binding(5, 0)]] Texture2D<float4> previous_pd : register(t5, space0);
[[vk::binding(6, 0)]] Texture2D<float4> previous_painter : register(t6, space0);
[[vk::binding(7, 0)]] Texture2D<float4> terrain : register(t7, space0);
[[vk::binding(8, 0)]] Texture2D<float4> tile1 : register(t8, space0);
[[vk::binding(9, 0)]] Texture2D<float4> tile2 : register(t9, space0);
[[vk::binding(10, 0)]] SamplerState clamp_sampler : register(s10, space0);
[[vk::binding(11, 0)]] SamplerState repeat_sampler : register(s11, space0);
float2 capture_uv(float2 xz) {
    let d=(xz-capture.domain.xy)/capture.domain.z;
    return float2(d.x,-d.y)+0.5;
}
float3 capture_cm(float3 p) {
    return float3(p.x*100.0,-p.z*100.0,p.y*100.0+capture.frame.x);
}
float3 capture_macro(float2 grid, float spacing) {
    if (capture.config.x < 0.5) { return float3(0.0); }
    let d=wp_naval_ocean_waves_displacement(grid,spacing);
    let scale=jka_crest_scale_from_bounds(jka_crest_bounds[0],1.0,0.0,3.0);
    return float3(d.x*scale,d.y,d.z*scale)*capture_wet(capture_uv(grid));
}

float capture_wet(float2 uv) {
    let share=1.0-smoothstep(0.45,0.5,max(abs(uv.x-0.5),abs(uv.y-0.5)));
    let bed=wp_sample_level(terrain, clamp_sampler, uv, 0.0);
    return lerp(1.0, select(bed.w>0.5, smoothstep(0.0,100.0,-bed.x), 1.0), share);
}
[shader("compute")]
[numthreads(8, 8, 1)]
void crest(uint3 id : SV_DispatchThreadID, uint lane : SV_GroupIndex, uint3 tile : SV_GroupID) {
    let dims=wp_dims(output_crest);
    let h=capture.domain.z/float(max(dims.x,dims.y));
    if (capture.config.x > 0.5) {
        capture_fill_crest_stencil(lane,tile,dims,h);
    }
    GroupMemoryBarrierWithGroupSync();
    if (any(id.xy>=dims)) {return;}
    var density=0.0;
    if (capture.config.x > 0.5) {
        density=capture_crest_density(id,h)*capture_wet((float2(id.xy)+0.5)/float2(dims));
    }
    wp_store(output_crest, int2(id.xy), float4(0.0,0.0,density,0.0));
}

float2 capture_height(float2 world_xz, bool actor_contact) {
    let spacing=capture.config.z;
    
    
    var grid=world_xz;
    for(var i=0;i<12;i++) {grid=lerp(grid, world_xz-capture_macro(grid,spacing).xz, 0.6);}
    let d=capture_macro(grid,spacing);
    let w=float3(grid.x+d.x,d.y,grid.y+d.z);
    let uv=capture_uv(w.xz);
    var share=1.0-smoothstep(0.45,0.5,max(abs(uv.x-0.5),abs(uv.y-0.5)));
    
    
    
    if (actor_contact) {
        share *= 1.0 - smoothstep(25.0, 45.0, distance(w, capture.eye_time.xyz));
        if (capture.shore.x > 0.0) {
            let bed = wp_sample_level(terrain, clamp_sampler, uv, 0.0);
            share *= select(bed.w > 0.5, 1.0 - smoothstep(capture.shore.x, capture.shore.x * capture.shore.y, -bed.x), 0.0);
        }
        if (share <= 0.0) { return float2(d.y, length(w.xz-world_xz)); }
    }
    let f=NinjaCoastFrame(capture.frame.x,capture.frame.y,ninja_coast_swell_rotation());
    let mesh=float3(w.x*100.0,-w.z*100.0,capture.frame.z);
    let wpo=ninja_coast_wpo_cm(previous_vd,previous_pd,previous_painter,terrain,tile1,tile2,clamp_sampler,
        repeat_sampler,uv,mesh,capture_cm(capture.eye_time.xyz),capture.eye_time.w,f,!actor_contact || capture.shore.z > 0.5);
    var rise = mesh.z+wpo.z-f.clamp_cm;
    if (actor_contact) {
        let bed = wp_sample_level(terrain, clamp_sampler, uv, 0.0);
        if (bed.w > 0.5 && bed.x > 250.0) { rise = min(rise, -100.0); }
    }
    
    return float2(d.y+rise*0.01*share,length(w.xz-world_xz));
}
[shader("compute")]
[numthreads(64, 1, 1)]
void contacts(uint3 id : SV_DispatchThreadID) {
    if (id.x>=uint(capture.config.y)) {return;}
    let p=contact_points[id.x];
    let h=capture_height(p.xy, true);
    contact_flags[id.x]=select(p.z<=h.x && h.x<=p.w && h.y<=0.2, 1u, 0u);
}
[[vk::binding(0, 3)]] RWStructuredBuffer<float4> eye_result : register(u0, space3);
[shader("compute")]
[numthreads(1, 1, 1)]
void eye_height() {
    let h=capture_height(capture.eye_time.xz, false);
    eye_result[1]=float4(h,1.0,0.0);
}
struct NinjaProbeParams {
    float4x4 inverse_projection;
    float4x4 camera_world;
    float4 camera;
};

[[vk::binding(1, 3)]] ConstantBuffer<NinjaProbeParams> water_probe : register(b1, space3);
[[vk::binding(2, 3)]] [vk::image_format("rgba16f")] RWTexture2D<float4> probe_out : register(u2, space3);
[[vk::binding(3, 3)]] RWStructuredBuffer<float4> probe_eye : register(u3, space3);


[shader("compute")]
[numthreads(1, 1, 1)]
void underwater_eye_height() {
    let h = capture_height(water_probe.camera.xz, false);
    probe_eye[0] = float4(h, 0.0, 0.0);
}
[shader("compute")]
[numthreads(8, 8, 1)]
void underwater_probe(uint3 id : SV_DispatchThreadID) {
    let size=wp_dims(probe_out);
    if (any(id.xy>=size)) {return;}
    if (water_probe.camera.w<=0.0) {
        wp_store(probe_out, id.xy, float4(-1.0,-1.0,0.0,1.0));return;
    }
    let ray=wp_naval_ocean_underwater_ray_screen_ray((float2(id.xy)+0.5)/float2(size),water_probe.inverse_projection,water_probe.camera_world,water_probe.camera.w);
    let eye=water_probe.camera.xyz;
    let h=capture_height(ray.start.xz, false);
    let e=probe_eye[0].xy;
    let depth=select(h.y<=0.2 && jka_water_column_contains(ray.start), h.x-ray.start.y, -1.0);
    let eye_depth=select(e.y<=0.2 && jka_water_column_contains(eye), e.x-eye.y, -1.0);
    wp_store(probe_out, id.xy, float4(depth,eye_depth,0.0,1.0));
}





float2 ninja_coast_swell_rotation() {
    let travel = float2(capture.config.w, capture.frame.w);
    let w = float2(travel.x, -travel.y);
    if (dot(w, w) < 1e-8) { return float2(1.0, 0.0); }
    let s = normalize(w);
    let r = float2(0.70710678, -0.70710678);
    return float2(dot(r, s), r.x * s.y - r.y * s.x);
}







groupshared float3 crest_stencil[100];
void capture_fill_crest_stencil(uint lane, uint3 tile, uint2 dims, float h) {
    
    
    for (var n=lane; n<100u; n+=64u) {
        let local=int2(int(n%10u)-1,int(n/10u)-1);
        let sample_pixel=int2(tile.xy*8u)+local;
        let uv=(float2(sample_pixel)+0.5)/float2(dims)-0.5;
        let xz=capture.domain.xy+float2(uv.x,-uv.y)*capture.domain.z;
        crest_stencil[n]=wp_naval_ocean_waves_displacement(xz,h);
    }
}
float capture_crest_density(uint3 id, float h) {
    let cell=(id.y%8u+1u)*10u+(id.x%8u+1u);
    let center=crest_stencil[cell];
    let a=(crest_stencil[cell+1u].xz-crest_stencil[cell-1u].xz)/(2.0*h);
    
    let b=(crest_stencil[cell-10u].xz-crest_stencil[cell+10u].xz)/(2.0*h);
    let jac=(1.0+a.x)*(1.0+b.y)-a.y*b.x;
    return jka_crest_spilling_cue(jac,center.y,wp_naval_ocean_waves_waves.sea.x);
}





float jka_crest_scale_from_bounds(float4 bounds, float fft_mix, float analytic, float mode) {
    if (mode < 0.5) { return 1.0; }
    let band_bound = dot(bounds.xyz, float3(1.732051, 1.732051, 1.0));
    var bound = band_bound;
    var budget = 0.9;
    if (mode > 2.5) {
        bound = max(band_bound, bounds.w);
        
        
        
        if (fft_mix > 0.0 && bound <= 0.0) { return 0.00006103515625; }
    } else if (mode > 1.5) {
        if (bounds.w > 0.0) { bound = bounds.w; }
        budget = 1.15;
    }
    return min(1.0, budget / max(bound * fft_mix + analytic, 1e-5));
}





float jka_crest_jacobian(float3 strain) {
    return (1.0 + strain.x) * (1.0 + strain.y) - strain.z * strain.z;
}
float jka_crest_spilling_cue(float jacobian, float height_metres, float significant_height) {
    let high = smoothstep(0.0, 0.22, height_metres / max(significant_height, 0.1));
    return (1.0 - smoothstep(0.15, 0.7, jacobian)) * high;
}




[[vk::binding(9, 2)]] StructuredBuffer<float4> jka_crest_bounds : register(t9, space2);

float jka_crest_scale(float4 wave, float4 motion, float mode) {
    return jka_crest_scale_from_bounds(jka_crest_bounds[0], motion.z,
        abs(wave.w * wave.z * motion.y), mode);
}






struct NinjaRiverSimChannels {
    float2 velocity;
    float density;
    float wetmap;
    float pressure;
    float divergence;
};NinjaRiverSimChannels ninja_river_sim_channels(float4 vd, float4 pd, float inverse_density_on_alpha) {
    
    
    return NinjaRiverSimChannels(vd.rg, select(inverse_density_on_alpha > 0.0, vd.a, vd.b),
        (1.0 - inverse_density_on_alpha) * vd.a, pd.r, pd.g);
}

struct NinjaRiverFlowParams {
    float strength;
    float speed;
    float uv_tile;
    float2 uv_tile_xy;
    float2 panning;
    float velocity_clamp;
    float velocity_masked_by_density;
    float density_clamp;
    float density_pow;
    float density_mult;
    float density_mask_pow;
    float normal_const;
    float normal_velocity_boost;
};struct NinjaRiverFlowResolved {
    float min_density_mask_const_b;
    bool input_range_is_0_to_1;
    float subtract_3_const_b;
    float sample0_bias;
    float sample0_scale;
    float sample1_bias;
    float sample1_scale;
    float uv_offset_randomize;
    float3 color_add;
    bool density_invert;
};struct NinjaRiverFlow {
    float3 raw;
    float3 masked;
    float combined_density;
};struct NinjaRiverFlowPhases {
    float2 uv0;
    float2 uv1;
    float blend;
};float2 ninja_river_flow_base_uv(float2 world_xy_cm, float pan_time, NinjaRiverFlowParams p, NinjaRiverFlowResolved r) {
    let tiling = p.uv_tile * p.uv_tile_xy;
    return (world_xy_cm * 0.0001 + p.panning * pan_time) * tiling
        + float2(r.uv_offset_randomize);
}


NinjaRiverFlowPhases ninja_river_flow_phases(float2 base_uv, float phase_time, float2 velocity, float density, NinjaRiverFlowParams p, NinjaRiverFlowResolved r) {
    let mask = min(max(1.0 - p.velocity_masked_by_density, density), r.min_density_mask_const_b);
    let v = clamp(velocity, float2(-p.velocity_clamp), float2(p.velocity_clamp));
    let wp_naval_ocean_waves_displacement = p.strength * (mask * -v);
    let t = phase_time * p.speed;
    let phase0 = frac(t);
    let phase1 = frac(t + 0.5);
    let uv = select(r.input_range_is_0_to_1, base_uv * 2.0 - float2(r.subtract_3_const_b), base_uv);
    let uv0 = ((uv + wp_naval_ocean_waves_displacement * (phase0 - 0.5)) + float2(r.sample0_bias)) * r.sample0_scale;
    let uv1 = ((uv + wp_naval_ocean_waves_displacement * (phase1 - 0.5)) + float2(r.sample1_bias)) * r.sample1_scale;
    return NinjaRiverFlowPhases(uv0, uv1, abs((phase0 - 0.5) * 2.0));
}



float3 ninja_river_flow_raw(Texture2D<float4> tex, SamplerState samp, NinjaRiverFlowPhases phases) {
    let a = wp_sample(tex, samp, phases.uv0).rgb;
    let b = wp_sample(tex, samp, phases.uv1).rgb;
    return lerp(a, b, phases.blend);
}




NinjaRiverFlow ninja_river_large_white_flow(float3 raw, float density, float masked_tile_density, NinjaRiverFlowParams p, NinjaRiverFlowResolved r) {
    let d = min(density + masked_tile_density, p.density_clamp);
    return ninja_river_flow_density(raw, d, d, p, r, 1.0);
}




NinjaRiverFlow ninja_river_flow_density(float3 raw, float d, float combined_density, NinjaRiverFlowParams p, NinjaRiverFlowResolved r, float water_depth_factor) {
    let base = select(r.density_invert, float3(1.0) - raw, raw);
    let f = max(r.color_add, pow(base, float3(p.density_pow)) * p.density_mult)
        * water_depth_factor * pow(d, p.density_mask_pow);
    return NinjaRiverFlow(raw, f, combined_density);
}




float3 ninja_river_height_normal_samples(float center, float x, float y, float intensity) {
    return cross(float3(1.0, 0.0, (x - center) * intensity),
        float3(0.0, 1.0, (y - center) * intensity));
}

float3 ninja_river_height_normal(Texture2D<float4> tex, SamplerState samp, float2 uv, float offset, float intensity, float4 channel) {
    let c = dot(wp_sample(tex, samp, uv), channel);
    let x = dot(wp_sample(tex, samp, uv + float2(offset, 0.0)), channel);
    let y = dot(wp_sample(tex, samp, uv + float2(0.0, offset)), channel);
    return ninja_river_height_normal_samples(c, x, y, intensity);
}



float3 ninja_river_height_normal_level(Texture2D<float4> tex, SamplerState samp, float2 uv, float offset, float intensity, float4 channel) {
    let c = dot(wp_sample_level(tex, samp, uv, 0.0), channel);
    let x = dot(wp_sample_level(tex, samp, uv + float2(offset, 0.0), 0.0), channel);
    let y = dot(wp_sample_level(tex, samp, uv + float2(0.0, offset), 0.0), channel);
    return ninja_river_height_normal_samples(c, x, y, intensity);
}




float ninja_river_sine_height(float sample_r, float frequency, float weight, float limit, float sine_period, float4 channel) {
    let angle = max(min(sample_r * frequency, limit), -limit);
    let h = sample_r * weight + sin(angle * (6.283185307179586 / sine_period));
    return dot(float4(h), channel);
}

float3 ninja_river_sine_height_normal(Texture2D<float4> tex, SamplerState samp, float2 uv, float offset, float intensity, float4 channel, float frequency, float weight, float limit, float sine_period) {
    let c = ninja_river_sine_height(wp_sample(tex, samp, uv).r, frequency, weight, limit, sine_period, channel);
    let x = ninja_river_sine_height(wp_sample(tex, samp, uv + float2(offset, 0.0)).r, frequency, weight, limit, sine_period, channel);
    let y = ninja_river_sine_height(wp_sample(tex, samp, uv + float2(0.0, offset)).r, frequency, weight, limit, sine_period, channel);
    return ninja_river_height_normal_samples(c, x, y, intensity);
}



float2 ninja_river_tile1_uv(float2 mesh_uv, float2 tile_xy, float tiling, float2 offset, float2 pan, float time) {
    return mesh_uv * (tiling * tile_xy * tile_xy) + offset + pan * time;
}
float2 ninja_river_tile2_uv(float2 mesh_uv, float2 tile_xy, float tiling, float2 pan, float time) {
    return mesh_uv * (tiling * tile_xy) + pan * time;
}



float3 ninja_river_tile_normal(float3 n1, float3 n2, float tile2_mult, float2 velocity, float masked_by_velocity, float density_multiplier, float height_mask) {
    let vmask = max(1.0 - saturate(abs(velocity.x * velocity.y)), 1.0 - masked_by_velocity);
    return (n1 + n2 * tile2_mult) * density_multiplier * vmask * height_mask;
}

struct NinjaRiverNormalTerms {
    float3 combined;
    float flatten_amount;
    float3 additional;
};NinjaRiverNormalTerms ninja_river_normal_terms(float3 base_sim_normal, float3 tile_normal, NinjaRiverFlow flow, float2 velocity, NinjaRiverFlowParams p, float speed_power_const_exponent) {
    let speed = length(velocity);
    let rg = pow(flow.raw.rg, float2(0.45)) * 2.0 - float2(1.0);
    let density_mask = saturate(pow(flow.combined_density, p.density_pow));
    let strength = pow(speed, speed_power_const_exponent) * (p.normal_velocity_boost * 0.5) + p.normal_const;
    let combined = base_sim_normal + tile_normal + float3(rg * density_mask * strength, 1.0);
    let s = saturate(speed);
    return NinjaRiverNormalTerms(combined, 0.5, combined * float3(s, s, 1.0));
}



float ninja_river_edge_mask(float2 uv, float exponent, float horizontal, float vertical, float sine_period) {
    let w = pow(sin(uv * (0.5 * 6.283185307179586 / sine_period)), float2(exponent));
    return min(max(w.x, 1.0 - horizontal), max(w.y, 1.0 - vertical));
}




float ninja_river_wetmap_foam(float wetmap, float raw_flow_b, float edge_mask, float nearest_surface_cm, float foam_color, float detail_pow, float detail_mult) {
    let distance_nonnegative = max(nearest_surface_cm, 0.0);
    var r = 1.0;
    if (distance_nonnegative > 0.0) {
        r = saturate(2.0 / distance_nonnegative);
    }
    let band = edge_mask * (((1.0 - r) * r) * 50.0)
        * (saturate(wetmap) * (1.0 - saturate(pow(wetmap, 0.05))));
    return band * foam_color + band * (pow(raw_flow_b, detail_pow) * detail_mult);
}

struct NinjaRiverColorParams {
    float sim_velocity_mult;
    float sim_velocity_pow;
    float sim_velocity_clamp;
    float flow_velocity_pow;
    float flow_velocity_mult;
    float flow_velocity_clamp;
    float low_velocity_pow;
    float low_velocity_mult;
    float color_mult;
    float color_pow;
    float color_velocity_mult;
    float color_velocity_pow;
    float color_velocity_clamp;
    float color_velocity_fade_distance_cm;
    float foam_color;
    float foam_detail_pow;
    float foam_detail_mult;
};float ninja_river_velocity_flow_color(NinjaRiverSimChannels sim, float flow_b, NinjaRiverColorParams p) {
    let v = abs(sim.velocity.x * sim.velocity.y);
    let drive = min(pow((max(sim.divergence, 0.0) * 2.0 + v * 0.25)
        * p.sim_velocity_mult, p.sim_velocity_pow), p.sim_velocity_clamp);
    return min(pow(drive * flow_b, p.flow_velocity_pow) * p.flow_velocity_mult,
        p.flow_velocity_clamp) + pow(flow_b, p.low_velocity_pow) * p.low_velocity_mult;
}



NinjaRiverFlowParams ninja_lake_flow_params() {
    return NinjaRiverFlowParams(
        0.4,   
        1.3,   
        40.0,  
        float2(1.0, 1.0),
        float2(0.0, -0.008), 
        5.0,   
        0.0,   
        1.0,   
        1.6,   
        80.0,  
        1.0,   
        -0.3,  
        -1.0   
    );
}


NinjaRiverFlowResolved ninja_lake_flow_resolved() {
    return NinjaRiverFlowResolved(1.0, false, 1.0, 1.0, 0.5, 1.0, 0.5, 0.0, float3(0.002), false);
}
NinjaRiverColorParams ninja_lake_color_params() {
    
    
    
    return NinjaRiverColorParams(1.4, 2.4, 5.0, 1.4, 100.0, 100.0, 1.0, 0.0,
        0.5, 1.0, 0.04, 2.0, 10.0, 2000.0, 0.5, 2.0, 8.0);
}



float2 ninja_lake_foam_terms(NinjaRiverSimChannels sim, float flow_b, float density) {
    let c = ninja_lake_color_params();
    let amplified = ninja_river_velocity_flow_color(sim, flow_b, c);
    let body = 0.1875 * amplified * (pow(max(density, 0.0), c.color_pow) * c.color_mult);
    let tint = min(pow(abs(sim.velocity.x * sim.velocity.y), c.color_velocity_pow) * c.color_velocity_mult,
        c.color_velocity_clamp);
    return float2(body, tint);
}








float ninja_dense_wake_coverage_from_raw(NinjaRiverSimChannels sim, float3 raw) {
    let p = ninja_lake_flow_params();
    let r = ninja_lake_flow_resolved();
    let divergence_mask = saturate((1.0 - pow(saturate(-sim.divergence), 0.1)) * 4.0);
    let flow = ninja_river_flow_density(raw, 1.0, 1.0, p, r, divergence_mask);
    return saturate(ninja_lake_foam_terms(sim, flow.masked.b, 1.0).x);
}



float4 ninja_dense_wake_over(float3 color, float opacity, float wake, float3 foam_color) {
    let base = saturate(opacity);
    let w = saturate(wake);
    if (w <= 0.0) { return float4(color, base); }
    let retained = base * (1.0 - w);
    let coverage = w + retained;
    return float4((foam_color * w + color * retained) / coverage, coverage);
}




float3 ninja_river_large_white_color(NinjaRiverSimChannels sim, NinjaRiverFlow flow, NinjaRiverColorParams p, float3 color1, float camera_distance_cm, bool amplify_flow, bool add_velocity, float wetmap_foam, float altitude_luma) {
    var f = flow.masked.b;
    if (amplify_flow) { f = ninja_river_velocity_flow_color(sim, f, p); }
    var result = color1 * (f + pow(flow.combined_density, p.color_pow) * p.color_mult);
    if (add_velocity) {
        let v = min(pow(abs(sim.velocity.x * sim.velocity.y), p.color_velocity_pow)
            * p.color_velocity_mult, p.color_velocity_clamp);
        let fade = 1.0 - saturate((camera_distance_cm - p.color_velocity_fade_distance_cm)
            / p.color_velocity_fade_distance_cm);
        result += float3(v * fade);
    }
    return (result + float3(wetmap_foam)) * altitude_luma;
}

struct NinjaRiverRoughnessParams {
    float flow_mult;
    float flow_clamp;
    float main_roughness;
    float map_tiling;
    float map_clamp;
    float map_pow;
    float map_kill_radius_cm;
};float2 ninja_river_roughness_uv(float2 world_xy_cm, NinjaRiverRoughnessParams p) {
    return world_xy_cm * 0.0001 * p.map_tiling;
}




float ninja_river_large_white_roughness(float sim_density, float masked_flow_b, float final_graph_normal_x, float roughness_tex_r, float pixel_depth_cm, float two_sided_sign, float fluid_sim_roughness_mult, NinjaRiverRoughnessParams p) {
    let detail = min(pow(max(final_graph_normal_x, roughness_tex_r), p.map_pow), p.map_clamp)
        * saturate(pixel_depth_cm * (0.01 / p.map_kill_radius_cm));
    let flow = min(masked_flow_b * p.flow_mult, p.flow_clamp);
    return min(max(sim_density * fluid_sim_roughness_mult, flow + p.main_roughness + detail), two_sided_sign);
}






float ninja_river_medium_white_distance_density(float combined_density, float signed_distance_cm, float radius_cm, float exponent, float multiplier, float high_clamp) {
    let distance_density = min(pow(saturate(radius_cm / signed_distance_cm), exponent) * multiplier, high_clamp);
    return max(combined_density, distance_density);
}



float3 ninja_river_distance_color(float nearest_surface_cm, float radius_cm, float exponent, float multiplier, float high_clamp, float3 hue) {
    let d = max(nearest_surface_cm, 0.0);
    var q = 1.0;
    if (d > 0.0) { q = saturate(radius_cm / d); }
    return hue * min(pow(q, exponent) * multiplier, high_clamp);
}



float ninja_river_clear_tile_strength(float strength, float tile_density, float tile_mask_strength) {
    return strength * (tile_mask_strength * tile_density);
}
float2 ninja_river_clear_tile_uv_scale(float2 tiling, float tile_density, float threshold, float masked_tile) {
    return tiling - float2(round(saturate(tile_density * threshold)) * masked_tile);
}



float ninja_river_clear_water_depth(float scene_depth_without_water_cm, float pixel_depth_cm, float graph_wpo_correction_cm, float soften_depth_range, float soften_exponent) {
    return pow(saturate((scene_depth_without_water_cm - pixel_depth_cm - graph_wpo_correction_cm)
        / soften_depth_range), soften_exponent);
}
float ninja_river_clear_roughness(float raw_roughness, float water_depth_factor) {
    return max(pow(1.0 - water_depth_factor, 10.0), raw_roughness);
}


NinjaRiverFlowParams ninja_river_large_white_1_flow() {
    return NinjaRiverFlowParams(
        2.0, 
        1.2, 
        25.0, 
        float2(1.0, 1.0), 
        float2(-0.005, 0.005), 
        5.0, 
        0.7, 
        1.0, 
        2.0, 
        2000.0, 
        3.0, 
        -10.0, 
        -2.0, 
    );
}
NinjaRiverColorParams ninja_river_large_white_1_color() {
    return NinjaRiverColorParams(
        1.0, 
        10.0, 
        1.0, 
        0.75, 
        2.0, 
        10.0, 
        0.5, 
        0.1, 
        2.0, 
        3.0, 
        0.08, 
        1.0, 
        2.0, 
        10000.0, 
        0.1, 
        0.65, 
        40.0, 
    );
}
NinjaRiverRoughnessParams ninja_river_large_white_1_roughness() {
    return NinjaRiverRoughnessParams(
        1.0, 
        0.2, 
        0.03, 
        0.5, 
        0.1, 
        1.5, 
        200.0, 
    );
}
NinjaRiverFlowParams ninja_river_large_white_2_flow() {
    return NinjaRiverFlowParams(
        2.0, 
        1.2, 
        25.0, 
        float2(1.0, 1.0), 
        float2(-0.005, 0.005), 
        5.0, 
        0.7, 
        1.0, 
        2.0, 
        2000.0, 
        3.0, 
        2.0, 
        4.0, 
    );
}
NinjaRiverColorParams ninja_river_large_white_2_color() {
    return NinjaRiverColorParams(
        1.0, 
        3.0, 
        1.0, 
        0.5, 
        4.0, 
        10.0, 
        0.5, 
        0.25, 
        1.0, 
        2.0, 
        0.05, 
        1.0, 
        0.5, 
        10000.0, 
        0.1, 
        0.5, 
        50.0, 
    );
}
NinjaRiverRoughnessParams ninja_river_large_white_2_roughness() {
    return NinjaRiverRoughnessParams(
        5.0, 
        0.2, 
        0.01, 
        0.5, 
        0.1, 
        1.5, 
        200.0, 
    );
}
NinjaRiverFlowParams ninja_river_large_white_3_flow() {
    return NinjaRiverFlowParams(
        2.0, 
        1.2, 
        25.0, 
        float2(1.0, 1.0), 
        float2(-0.005, 0.005), 
        3.0, 
        0.7, 
        1.0, 
        1.6, 
        2000.0, 
        4.0, 
        2.0, 
        2.0, 
    );
}
NinjaRiverColorParams ninja_river_large_white_3_color() {
    return NinjaRiverColorParams(
        1.0, 
        4.0, 
        1.0, 
        0.3, 
        1.0, 
        10.0, 
        0.5, 
        0.5, 
        -0.5, 
        2.0, 
        0.08, 
        1.0, 
        2.0, 
        10000.0, 
        0.1, 
        0.5, 
        50.0, 
    );
}
NinjaRiverRoughnessParams ninja_river_large_white_3_roughness() {
    return NinjaRiverRoughnessParams(
        10.0, 
        0.2, 
        0.02, 
        0.5, 
        0.1, 
        1.5, 
        200.0, 
    );
}
NinjaRiverFlowParams ninja_river_large_white_4_flow() {
    return NinjaRiverFlowParams(
        1.5, 
        1.5, 
        25.0, 
        float2(1.0, 1.0), 
        float2(-0.005, 0.005), 
        4.0, 
        0.7, 
        10.0, 
        1.6, 
        500.0, 
        2.5, 
        -5.0, 
        -1.0, 
    );
}
NinjaRiverColorParams ninja_river_large_white_4_color() {
    return NinjaRiverColorParams(
        1.0, 
        2.0, 
        1.0, 
        0.5, 
        1.0, 
        10.0, 
        1.0, 
        0.0, 
        -0.5, 
        1.0, 
        0.1, 
        1.0, 
        2.0, 
        10000.0, 
        0.1, 
        1.0, 
        8.0, 
    );
}
NinjaRiverRoughnessParams ninja_river_large_white_4_roughness() {
    return NinjaRiverRoughnessParams(
        2.0, 
        0.2, 
        0.02, 
        0.5, 
        0.1, 
        1.5, 
        200.0, 
    );
}












struct NinjaCoastFrame {
    float clamp_cm;
    float sim_z_cm;
    float2 tile_rotation;
};struct NinjaCoastMaterial {
    float3 base_color;
    float3 emissive;
    float3 normal;
    float roughness;
    float opacity;
    float specular;
    float refraction;
    float2 sim_velocity;
    float tile_density;
};struct NinjaCoastVolume {
    float3 scattering;
    float3 absorption;
    float phase;
    float3 color_scale;
};float ninja_coast_pow(float x, float y) { return pow(max(x, 0.0), y); }
float3 ninja_coast_pow3(float3 x, float y) { return pow(max(x, float3(0.0)), float3(y)); }

float ninja_coast_signed_pow(float x, float y) { return sign(x) * pow(abs(x), y); }






float ninja_coast_nearest_surface_cm(float3 world_cm, float4 bed, NinjaCoastFrame f) {
    if (bed.w < 0.5) { return 1.0e4; }
    let nz = sqrt(max(1.0 - dot(bed.yz, bed.yz), 1.0e-4));
    return (world_cm.z - (f.clamp_cm + bed.x)) * nz;
}



float2 ninja_coast_tile_frame(float2 world_xy_cm, NinjaCoastFrame f) {
    let c = f.tile_rotation;
    return float2(c.x * world_xy_cm.x + c.y * world_xy_cm.y, -c.y * world_xy_cm.x + c.x * world_xy_cm.y);
}
float2 ninja_coast_tile1_uv(float2 world_xy_cm, float time, NinjaCoastFrame f) {
    return ninja_coast_tile_frame(world_xy_cm, f) * 0.0001 + float2(-0.03, 0.03) * time; 
}
float2 ninja_coast_tile2_uv(float2 world_xy_cm, float time, NinjaCoastFrame f) {
    return ninja_coast_tile_frame(world_xy_cm, f) * 0.0001 * 1.4 + float2(0.01, 0.04) * time; 
}

float ninja_coast_tile_camera_fade(float camera_cm) {
    return saturate((camera_cm - 2000.0) / 2000.0 * 2.0);
}



float ninja_coast_tile_density(float t1_r, float t2_r, float camera_cm) {
    let combined = ninja_coast_pow(t1_r + 0.5 * ninja_coast_pow(t2_r, 0.2), 8.0) * 0.5;
    return combined * ninja_coast_tile_camera_fade(camera_cm);
}









float3 ninja_coast_wpo_cm(Texture2D<float4> vd, Texture2D<float4> pd, Texture2D<float4> painter, Texture2D<float4> terrain, Texture2D<float4> tile1, Texture2D<float4> tile2, SamplerState clamp_sampler, SamplerState wrap_sampler, float2 uv, float3 mesh_cm, float3 eye_cm, float time, NinjaCoastFrame f, bool tile_map) {
    let n = float3(0.0, 0.0, 1.0); 
    let v = wp_sample_level(vd, clamp_sampler, uv, 0.0);
    let pressure = wp_sample_level(pd, clamp_sampler, uv, 0.0).r; 
    
    let height_field = wp_sample_level(painter, clamp_sampler, uv, 0.0).a * 100.0;
    let bed = wp_sample_level(terrain, clamp_sampler, uv, 0.0);
    
    let kill_min = 10000.0 - f.sim_z_cm; 
    let below = 1.0 - smoothstep(kill_min, kill_min + 20.0, height_field);
    
    
    let above = select(10000.0 < mesh_cm.z, 1.0, 0.0);
    let dynamic_max = max(below, above) * (max(ninja_coast_nearest_surface_cm(mesh_cm, bed, f), 0.0) * 0.5);
    
    let distort = clamp(n * (ninja_coast_signed_pow(1.0 - pressure, 1.0) * 10.0) + n * 10.0,
        float3(-200.0), float3(dynamic_max - 14.0)); 
    let mesh = n * (-20.0 * ninja_coast_pow(1.0 - v.b, 1.0)) - distort; 
    
    let camera = distance(mesh_cm, eye_cm);
    var tile = float3(0.0);
    if (tile_map) {
        let t1 = wp_sample_level(tile1, wrap_sampler, ninja_coast_tile1_uv(mesh_cm.xy, time, f), 0.0).r;
        let t2 = wp_sample_level(tile2, wrap_sampler, ninja_coast_tile2_uv(mesh_cm.xy, time, f), 0.0).r;
        tile = clamp(n * (20.0 * ninja_coast_signed_pow(ninja_coast_tile_density(t1, t2, camera), 0.4)),
            float3(-100.0), float3(100.0)); 
    }
    
    let motion = float3(v.rg * -2.0, length(v.rg) * -2.0);
    let distorted = (mesh + tile) * n - motion;
    
    return distorted + n * (height_field - (mesh_cm.z - f.sim_z_cm));
}


float3 ninja_coast_flatten_normal(float3 n, float flatness) {
    return lerp(n, float3(0.0, 0.0, 1.0), flatness);
}
float3 ninja_coast_blend_normals(float3 base, float3 additional) {
    let b = float3(base.xy, base.z + 1.0);
    let a = float3(-additional.xy, additional.z);
    return normalize(b * dot(b, a) - b.z * a);
}

NinjaRiverFlowParams ninja_coast_flow_params() {
    return NinjaRiverFlowParams(
        0.35, 
        0.8,  
        30.0, 
        float2(1.0, 1.0),
        float2(0.0, 0.01), 
        5.0,  
        0.0,  
        1.0,  
        1.2,  
        80.0, 
        1.0,  
        -0.5, 
        -0.25 
    );
}


NinjaRiverFlowResolved ninja_coast_flow_resolved() {
    return NinjaRiverFlowResolved(1.0, false, 1.0, 1.0, 0.5, 1.0, 0.5, 0.0, float3(0.002), false);
}
NinjaRiverColorParams ninja_coast_color_params() {
    return NinjaRiverColorParams(1.0, 2.0, 5.0, 1.0, 5.0, 100.0, 0.5, 1.0,
        0.2, 1.0, 0.02, 1.7, 10.0, 2000.0, 0.5, 2.0, 8.0);
}








static const uint NINJA_COAST_LITE_FLOW = 128u;
static const uint NINJA_COAST_LITE_TILE_NORMALS = 256u;

static const uint NINJA_COAST_PROBE_TILE_DENSITY = 512u;
static const uint NINJA_COAST_PROBE_ROUGHNESS_MAP = 1024u;

static const uint NINJA_COAST_LITE_NO_TILE_MAP = 2048u;

NinjaCoastMaterial ninja_coast_shade(Texture2D<float4> vd, Texture2D<float4> pd, Texture2D<float4> terrain, Texture2D<float4> flow_map, Texture2D<float4> roughness_map, Texture2D<float4> tile1, Texture2D<float4> tile2, SamplerState clamp_sampler, SamplerState wrap_sampler, float2 uv, float3 world_cm, float3 eye_cm, float pixel_depth_cm, float time, float two_sided_sign, NinjaCoastFrame f, float share, uint lite, float tile_gain, float open_crest) {
    
    
    
    
    var vd_s = float4(0.0);
    var pd_s = float4(0.0);
    var nearest = 1.0e4;
    var sim_raw = float3(0.0, 0.0, 1.0);
    if (share > 0.0) {
        vd_s = wp_sample_level(vd, clamp_sampler, uv, 0.0);
        pd_s = wp_sample_level(pd, clamp_sampler, uv, 0.0);
        let bed = wp_sample_level(terrain, clamp_sampler, uv, 0.0);
        nearest = lerp(1.0e4, ninja_coast_nearest_surface_cm(world_cm, bed, f), share);
        
        
        sim_raw = ninja_river_height_normal_level(pd, clamp_sampler, uv, 0.001, -10.0, float4(0.0, 1.0, 0.0, 0.0));
    }
    let sim = ninja_river_sim_channels(vd_s * share, pd_s * share, 0.0);
    let camera = distance(world_cm, eye_cm);
    let uv1 = ninja_coast_tile1_uv(world_cm.xy, time, f);
    let uv2 = ninja_coast_tile2_uv(world_cm.xy, time, f);
    var t1_r = 0.3;
    var t2_r = 0.3;
    if ((lite & (NINJA_COAST_PROBE_TILE_DENSITY | NINJA_COAST_LITE_NO_TILE_MAP)) == 0u) {
        t1_r = wp_sample(tile1, wrap_sampler, uv1).r;
        t2_r = wp_sample(tile2, wrap_sampler, uv2).r;
    }
    
    var tile_density = ninja_coast_tile_density(t1_r, t2_r, camera) * tile_gain;
    if ((lite & NINJA_COAST_LITE_NO_TILE_MAP) != 0u) { tile_density = 0.0; }
    
    let density = min(sim.density + tile_density, 1.0);
    
    
    let df_ratio = select(nearest <= 0.0, select(nearest == 0.0, 1.0, 0.0), saturate(8.0 / nearest));
    let distance_field = min(ninja_coast_pow(df_ratio, 2.0) * 5.0, 8.0);
    let flow_density = max(density, distance_field); 

    let p = ninja_coast_flow_params();
    let r = ninja_coast_flow_resolved();
    let phases = ninja_river_flow_phases(ninja_river_flow_base_uv(world_cm.xy, time, p, r), time,
        sim.velocity, flow_density, p, r);
    var raw = wp_sample_level(flow_map, wrap_sampler, float2(0.5), 32.0).rgb;
    if ((lite & NINJA_COAST_LITE_FLOW) == 0u) { raw = ninja_river_flow_raw(flow_map, wrap_sampler, phases); }
    
    let divergence_mask = saturate((1.0 - ninja_coast_pow(saturate(-sim.divergence), 0.1)) * 4.0);
    let pressure_mask = ninja_coast_pow(saturate(sim.pressure * 0.25), 4.0);
    let camera_mask = ninja_coast_pow(1.0 - saturate((camera - 10000.0) / 10000.0), 0.5);
    let flow = ninja_river_flow_density(raw, flow_density, density, p, r,
        divergence_mask * pressure_mask * camera_mask);

    
    let sim_normal = float3(sim_raw.xy * share, sim_raw.z);
    
    
    
    
    
    let tile_fade = lerp(1.0, ninja_coast_tile_camera_fade(camera), share);
    var tile_normal = float3(0.0, 0.0, 1.5) * tile_fade;
    if ((lite & NINJA_COAST_LITE_TILE_NORMALS) == 0u) {
        let n1 = ninja_river_height_normal(tile1, wrap_sampler, uv1, 0.002, 14.0, float4(1.0, 0.0, 0.0, 0.0));
        let n2 = ninja_river_height_normal(tile2, wrap_sampler, uv2, 0.002, 14.0, float4(1.0, 0.0, 0.0, 0.0));
        tile_normal = (n1 + n2 * 0.5) * tile_fade;
    }
    let terms = ninja_river_normal_terms(sim_normal, tile_normal, flow, sim.velocity, p, 2.0);
    
    let normal = ninja_coast_blend_normals(ninja_coast_flatten_normal(terms.combined, terms.flatten_amount),
        terms.additional) * two_sided_sign;

    
    let c = ninja_coast_color_params();
    var rough_tex = float4(0.3);
    if ((lite & NINJA_COAST_PROBE_ROUGHNESS_MAP) == 0u) {
        rough_tex = wp_sample(roughness_map, wrap_sampler, world_cm.xy * 0.0001 * 0.4); 
    }
    
    let boost = max(1.0 - saturate((camera - 10000.0) / 5000.0), 0.1)
        * ninja_coast_pow(saturate((camera - 2000.0) / 2000.0), 2.0)
        * (20.0 * (tile_density * raw.b)) * saturate(ninja_coast_pow3(rough_tex.rgb, 1.2) * 2.0);
    
    
    
    
    
    
    var open_boost = float3(0.0);
    var open_body = 0.0;
    if (open_crest > 0.0) {
        open_body = saturate(open_crest * 0.25);
        let lace = saturate(raw.b * 2.0) * saturate(ninja_coast_pow3(rough_tex.rgb, 1.2) * 6.0);
        open_boost = 20.0 * open_crest * lace + float3(open_body);
    }
    
    let edge = ninja_river_edge_mask(uv, 1.0, 1.0, 1.0, 1.0);
    let wet_foam = ninja_river_wetmap_foam(sim.wetmap, raw.b, edge, nearest, c.foam_color,
        c.foam_detail_pow, c.foam_detail_mult);
    
    let near = 1.0 - saturate((camera - c.color_velocity_fade_distance_cm) / c.color_velocity_fade_distance_cm);
    let proximity = min(5.0 * saturate(1.0 / max(nearest, 1.0e-6)), 1.0); 
    let velocity_tint = near * proximity * min(ninja_coast_pow(abs(sim.velocity.x * sim.velocity.y),
        c.color_velocity_pow) * c.color_velocity_mult, c.color_velocity_clamp);
    
    let amplified = ninja_river_velocity_flow_color(sim, flow.masked.b, c);
    let body = float3(0.6) * (amplified * (ninja_coast_pow(density, c.color_pow) * c.color_mult));
    let raw_color = float3(boost) + float3(wet_foam) + float3(velocity_tint) + body + open_boost; 

    
    
    
    let detail = min(ninja_coast_pow(max(normal.x, rough_tex.r), 1.0), 0.16)
        * saturate(pixel_depth_cm * (0.01 / 70.0));
    let surface_roughness = min(flow.masked.b * 0.4, 0.3) + max(tile_density * 0.02 + detail + 0.03, -999.0);
    let roughness = min(max(sim.density * 0.05, surface_roughness), two_sided_sign);

    
    
    var opacity = (1.0 - proximity) * ((min(ninja_coast_pow(density, 0.7), 1.0) - 0.5) * 0.5);
    
    
    opacity = max(opacity, max(saturate(max(open_boost.r, max(open_boost.g, open_boost.b)) * 0.5 - 0.3) * 0.8 / 0.7,
        open_body * 0.25));
    
    return NinjaCoastMaterial(saturate(raw_color), raw_color * 0.025, normal,
        saturate(roughness), saturate(opacity), 0.5, ninja_coast_refraction_ior(normal, density, camera),
        sim.velocity, tile_density);
}







float ninja_coast_refraction_ior(float3 normal, float density, float camera_cm) {
    let fade = 1.0 - saturate((camera_cm - 2000.0) / 2000.0);
    let source = ninja_coast_pow(normal.x * normal.y, 0.25) * fade + fade * density; 
    return source * (0.01 * fade) + max(1.0, 1.0 - fade);
}



struct NinjaCoastCaustics {
    float2 flow_uv;
    float divergence;
    float shallow;
    float tile_mask;
    float fade;
};NinjaCoastCaustics ninja_coast_caustics_inputs(Texture2D<float4> pd, SamplerState clamp_sampler, float2 uv, float3 world_cm, float3 eye_cm, float pixel_depth_cm, float scene_depth_cm, float extent_cm, NinjaCoastMaterial m, float share) {
    let behind = pixel_depth_cm - scene_depth_cm;                   
    let camera_vector = normalize(eye_cm - world_cm);               
    let projected = camera_vector * behind + world_cm;              
    
    let pd_uv = uv + (projected.xy - world_cm.xy) / extent_cm + float2(0.1 * (m.refraction - 1.0));
    var divergence = 0.0;
    if (share > 0.0) { divergence = wp_sample_level(pd, clamp_sampler, pd_uv, 0.0).g * share; }
    
    let tile_refraction = 0.002 * m.tile_density * 0.1;
    
    let flow_uv = projected.xy * 0.003 + float2(ninja_coast_pow(tile_refraction, 0.8) + 0.1 * divergence);
    
    let shallow = saturate((1.0 - pow(0.1, 0.01)) * abs(behind));
    let fade = 1.0 - saturate((distance(world_cm, eye_cm) - 3000.0) / 2000.0);
    return NinjaCoastCaustics(flow_uv, divergence, shallow, 1.0 - saturate(tile_refraction * 10.0), fade);
}











float3 ninja_coast_color_scale(Texture3D<float4> caustics, SamplerState wrap_sampler, NinjaCoastCaustics c, NinjaCoastMaterial m, float share, float time, float2 ddx, float2 ddy) {
    let base = float3(1.1);
    if (c.fade <= 0.0) { return base; }
    let strength = -0.5 * clamp(m.sim_velocity * share, float2(-3.0), float2(3.0)); 
    let phase0 = frac(time);
    let phase1 = frac(time + 0.5);
    let offset = float3(-0.05, 0.0, 1.2) * time;
    let uv0 = (c.flow_uv + strength * (phase0 - 0.5) + float2(1.0)) * 0.5;
    let uv1 = (c.flow_uv + strength * (phase1 - 0.5) + float2(1.0)) * 0.5;
    let gx = float3(ddx * 0.5, 0.0);
    let gy = float3(ddy * 0.5, 0.0);
    let a = wp_sample_grad(caustics, wrap_sampler, float3(uv0, 0.0) + offset, gx, gy).rgb;
    let b = wp_sample_grad(caustics, wrap_sampler, float3(uv1, 0.0) + offset, gx, gy).rgb;
    let flow = lerp(a, b, abs((phase0 - 0.5) * 2.0));
    let tile = flow * 2.0 * c.tile_mask + float3(4.0 * c.divergence);
    return base + max(tile * c.shallow, float3(-0.1)) * c.fade;
}




NinjaCoastVolume ninja_coast_volume() {
    return NinjaCoastVolume(float3(0.0005), 0.0048 * float3(1.0, 0.168087, 0.234213),
        0.0, float3(1.1));
}









struct NinjaWhitewaterParticle {
    float3 position;
    float age;
    float3 velocity;
    float lifetime;
    float4 color;
    float4 initial_color;
    float2 sprite_size;
    float initial_size;
    uint unique_id;
};float ninja_ww_sphere_mask(float2 uv) {
    let normalized = length(uv - float2(0.5)) / 0.5;
    return saturate((1.0 - normalized) / (1.0 - -3.0));
}








struct NinjaWhitewaterShade {
    float3 emissive;
    float opacity;
};NinjaWhitewaterShade ninja_ww_shade(float4 color, float2 uv, float camera_distance_cm, float3 atmospheric_light, bool front) {
    let near = saturate((camera_distance_cm - 200.0) / 500.0);
    let far = 1.0 - saturate((camera_distance_cm - 3500.0) / 5000.0);
    let opacity = color.a * ninja_ww_sphere_mask(uv) * min(near, far);
    let light = clamp(atmospheric_light, float3(0.0), float3(1.0));
    let lit = select(front, color.rgb, color.rgb * 0.15);
    return NinjaWhitewaterShade(light * lit, opacity);
}



struct JkaWaterBoundary {
    float4 bounds;
    float4 depth;
    uint4 counts;
    float4 scale;
    uint4 tiles;
    uint4 pvs[8];
    float4 triangles[512];
    float4 sky[16];
    uint4 candidates[128];
    float4 sky_uv;
    float4 sky_plane;
    float4 shelf;
};[[vk::binding(16, 1)]] ConstantBuffer<JkaWaterBoundary> jka_boundary : register(b16, space1);
[[vk::binding(22, 1)]] Texture2D<float4> jka_sky_roof : register(t22, space1);




bool jka_water_is_admitted_exterior(float2 grid) {
    let p = grid * jka_boundary.scale.x;
    let exterior = any(p < jka_boundary.bounds.xy) || any(p > jka_boundary.bounds.zw);
    return exterior && jka_boundary.counts.y > 0u && jka_water_contains(grid);
}



static const float JKA_WATER_COVER_REACH = 2048.0;





bool jka_water_covered(float2 grid, float height) {
    if (jka_boundary.sky_uv.z <= 0.0) { return false; }
    let uv = (grid * jka_boundary.scale.x - jka_boundary.sky_uv.xy) * jka_boundary.sky_uv.zw;
    if (any(uv < float2(0.0)) || any(uv >= float2(1.0))) { return false; }
    let cover = wp_load(jka_sky_roof, int2(uv * float2(wp_dims(jka_sky_roof))), 0).xy;
    let above = select(cover.x > height, cover.x, cover.y);
    return above > height && above < height + JKA_WATER_COVER_REACH;
}

float jka_water_sky_admission(float2 grid) {
    if (jka_water_is_admitted_exterior(grid)) { return 1.0; }
    return select(jka_water_covered(grid, jka_boundary.sky_plane.x + 8.0), 0.0, 1.0);
}
float jka_water_sun_admission(float2 grid) {
    return jka_water_sky_admission(grid);
}

bool jka_water_column_contains(float3 position) {
    return (jka_boundary.depth.y < 0.5 || position.y >= jka_boundary.depth.x)
        && jka_water_contains(position.xz);
}

bool jka_water_contains(float2 grid) {
    
    if (jka_boundary.counts.w == 2u) { return true; }
    let p = grid * jka_boundary.scale.x;
    let bounds = jka_boundary.bounds;
    if (any(p < bounds.xy) || any(p > bounds.zw)) {
        
        var found_x = false;
        var found_z = false;
        let xs = select(p.x < bounds.x, 1u, select(p.x > bounds.z, 2u, 0u));
        let zs = select(p.y < bounds.y, 3u, select(p.y > bounds.w, 4u, 0u));
        let xc = select(xs == 1u, bounds.x, bounds.z);
        let zc = select(zs == 3u, bounds.y, bounds.w);
        for (var i = 0u; i < jka_boundary.counts.y; i += 1u) {
            let s = jka_boundary.sky[i];
            let side = uint(s.w);
            if ((side == 1u && p.x <= s.x + 2.0 && p.y >= s.y && p.y <= s.z)
                || (side == 2u && p.x >= s.x - 2.0 && p.y >= s.y && p.y <= s.z)
                || (side == 3u && p.y <= s.x + 2.0 && p.x >= s.y && p.x <= s.z)
                || (side == 4u && p.y >= s.x - 2.0 && p.x >= s.y && p.x <= s.z)) {
                return true;
            }
            if (side == xs && zc >= s.y - 2.0 && zc <= s.z + 2.0) { found_x = true; }
            if (side == zs && xc >= s.y - 2.0 && xc <= s.z + 2.0) { found_z = true; }
        }
        return xs != 0u && zs != 0u && found_x && found_z;
    }
    let uv = clamp((p - bounds.xy) / max(bounds.zw - bounds.xy, float2(1e-4)),
        float2(0.0), float2(0.999999));
    if (jka_boundary.counts.z != 0u) {
        let xy = uint2(floor(uv * 32.0));
        let row = jka_boundary.pvs[xy.y >> 2u][xy.y & 3u];
        if ((row & (1u << xy.x)) == 0u) { return false; }
    }
    if (jka_boundary.counts.w == 1u || jka_boundary.counts.x == 0u) { return true; }
    let xy = uint2(floor(uv * 8.0));
    let tile = xy.y * 8u + xy.x;
    let code = (jka_boundary.tiles[tile >> 4u] >> ((tile & 15u) * 2u)) & 3u;
    if (code == 1u) { return false; }
    if (code == 2u) { return true; }
    let tolerance = jka_boundary.scale.y;
    for (var i = 0u; i < jka_boundary.counts.x; i += 1u) {
        if (jka_boundary.counts.w == 3u) {
            let word = tile * 8u + (i >> 5u);
            if ((jka_boundary.candidates[word >> 2u][word & 3u] & (1u << (i & 31u))) == 0u) { continue; }
        }
        let t0 = jka_boundary.triangles[i * 2u];
        let t1 = jka_boundary.triangles[i * 2u + 1u];
        let a = t0.xy;
        let b = t0.zw;
        let c = t1.xy;
        if (any(p < min(a, min(b, c)) - float2(tolerance))
            || any(p > max(a, max(b, c)) + float2(tolerance))) { continue; }
        let ab = b - a;
        let bc = c - b;
        let ca = a - c;
        let e0 = (ab.x * (p.y - a.y) - ab.y * (p.x - a.x)) / max(length(ab), 1e-4);
        let e1 = (bc.x * (p.y - b.y) - bc.y * (p.x - b.x)) / max(length(bc), 1e-4);
        let e2 = (ca.x * (p.y - c.y) - ca.y * (p.x - c.x)) / max(length(ca), 1e-4);
        if (all(float3(e0, e1, e2) >= float3(-tolerance))
            || all(float3(e0, e1, e2) <= float3(tolerance))) { return true; }
    }
    return false;
}


