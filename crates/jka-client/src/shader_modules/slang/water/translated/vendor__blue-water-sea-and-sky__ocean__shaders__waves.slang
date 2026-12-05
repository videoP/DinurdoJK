// WP04 translated source fragment: vendor/blue-water-sea-and-sky/ocean/shaders/waves.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.



struct WaveUniforms {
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
    float4 shore_heights;
    float4 shore_exposure;
    float4 shore_waves;
    float4 shore;
    float4 shore_fetch[16];
};struct HullSea {
    float4 slots[32];
    float4 waves[2];
    float4 swell[16];
    float4 origin;
    float4 count;
    float4 clock;
};[[vk::binding(0, 2)]] Texture2DArray<float4> field_displacement : register(t0, space2);
[[vk::binding(1, 2)]] Texture2DArray<float4> field_derivatives : register(t1, space2);
[[vk::binding(2, 2)]] Texture2DArray<float4> field_extras : register(t2, space2);
[[vk::binding(3, 2)]] SamplerState field_sampler : register(s3, space2);
[[vk::binding(4, 2)]] ConstantBuffer<WaveUniforms> waves : register(b4, space2);
[[vk::binding(5, 2)]] ConstantBuffer<HullSea> hull_sea : register(b5, space2);


[[vk::binding(6, 2)]] Texture2D<float4> shore_heights : register(t6, space2);
[[vk::binding(7, 2)]] Texture2D<float4> shore_exposure : register(t7, space2);
[[vk::binding(8, 2)]] SamplerState shore_sampler : register(s8, space2);

static const float PI = 3.141592653589793;
static const uint GROUP_SEED = 101u;
static const float GROUP_EDGE = 0.06;

static const float OLDEST = 6.0;

static const int INVERSION_STEPS = 6;
static const float INVERSION_DAMPING = 0.7;

float2 field_uv(float2 xz, int i) {
    return xz / waves.tile[i] + 0.5 / waves.info.z;
}









static const float SCATTER_CELL = 0.93;
static const uint SCATTER_SEED = 211u;
static const float SCATTER_FLOOR = 0.02;



struct Scatter {
    float2 uv_a;
    float2 uv_b;
    float2 uv_c;
    float3 weights;
};float2 scatter_shift(float2 vertex, int i) {
    let x = int(vertex.x);
    let y = int(vertex.y);
    let seed = noise_seed(SCATTER_SEED + uint(i));
    return float2(noise_hash(x, y, seed), noise_hash(x, y, seed ^ 0x5bd1e995u));
}

Scatter scatter(float2 xz, int i) {
    let uv = field_uv(xz, i);
    if (i >= 2) {
        return Scatter(uv, uv, uv, float3(1.0, 0.0, 0.0));
    }
    let p = float2(xz.x * 0.8 - xz.y * 0.6, xz.x * 0.6 + xz.y * 0.8) / (waves.tile[i] * SCATTER_CELL);
    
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
    let kept = select(raised < float3(max(raised.x, max(raised.y, raised.z)) * SCATTER_FLOOR), float3(0.0), raised);
    return Scatter(uv + scatter_shift(first, i), uv + scatter_shift(second, i), uv + scatter_shift(third, i),
        kept / length(kept));
}


struct Copies {
    float4 a;
    float4 b;
    float4 c;
};Copies copies_level(Texture2DArray<float4> map, Scatter at, int i, float level) {
    var read = Copies(float4(0.0), float4(0.0), float4(0.0));
    if (at.weights.x > 0.0) {
        read.a = wp_sample_level(map, field_sampler, at.uv_a, i, level);
    }
    if (at.weights.y > 0.0) {
        read.b = wp_sample_level(map, field_sampler, at.uv_b, i, level);
    }
    if (at.weights.z > 0.0) {
        read.c = wp_sample_level(map, field_sampler, at.uv_c, i, level);
    }
    return read;
}


Copies copies_grad(Texture2DArray<float4> map, Scatter at, int i, float2 dx, float2 dy) {
    var read = Copies(float4(0.0), float4(0.0), float4(0.0));
    if (at.weights.x > 0.0) {
        read.a = wp_sample_grad(map, field_sampler, at.uv_a, i, dx, dy);
    }
    if (at.weights.y > 0.0) {
        read.b = wp_sample_grad(map, field_sampler, at.uv_b, i, dx, dy);
    }
    if (at.weights.z > 0.0) {
        read.c = wp_sample_grad(map, field_sampler, at.uv_c, i, dx, dy);
    }
    return read;
}


float4 mix_zero(Copies read, Scatter at) {
    return read.a * at.weights.x + read.b * at.weights.y + read.c * at.weights.z;
}


float4 mix_mean(Copies read, Scatter at) {
    let shares = at.weights * at.weights;
    return read.a * shares.x + read.b * shares.y + read.c * shares.z;
}



float mix_variance(Copies extras, Copies derivatives, Scatter at) {
    let shares = at.weights * at.weights;
    return max(extras.a.z - dot(derivatives.a.xy, derivatives.a.xy), 0.0) * shares.x
        + max(extras.b.z - dot(derivatives.b.xy, derivatives.b.xy), 0.0) * shares.y
        + max(extras.c.z - dot(derivatives.c.xy, derivatives.c.xy), 0.0) * shares.z;
}




float breaking_group(float2 xz, float foam, float bubbles, int i) {
    let group = waves.groups[i];
    let wind = waves.wind.xy;
    let fresh = clamp(bubbles / max(foam, 1e-5), exp(-OLDEST), 1.0);
    let born = waves.wind.z + log(fresh) * group.w;
    let along = dot(xz, wind) - born * group.z;
    let across = dot(xz, float2(-wind.y, wind.x));
    let cut = waves.wind.w;
    return smoothstep(cut - GROUP_EDGE, cut + GROUP_EDGE, value_noise(float2(along, across) * group.xy, GROUP_SEED + uint(i)));
}




struct Shore {
    float4 scales;
    float depth;
    float arriving;
};static const float SHORE_BREAKING = 0.42;
static const float SHORE_DEEP = 1.0e4;
static const float SHORE_OPEN_KM = 100.0;

static const float SHORE_FETCH_LEAST_KM = 0.05;
static const float SHORE_FETCH_LAST = 15.0;


static const float SURF_GRAVITY = 9.81;
static const float SURF_GENTLEST = 0.005;
static const float SURF_TEAR = 22.0;

static const float SURF_RESIDUE = 0.3;


static const float SURF_LINE_MEAN = 0.434;
static const float SURF_TORN_MEAN = 0.65;

bool shore_inside(float2 uv) {
    return all(uv >= float2(0.0)) && all(uv <= float2(1.0));
}

float2 shore_height(float2 uv) {
    let height = wp_sample_level(shore_heights, shore_sampler, uv, 0.0).rg;
    return float2(height.x / max(height.y, 0.5), height.y);
}

Shore shore_at(float2 xz) {
    if (waves.shore.x < 0.5) {
        return Shore(float4(1.0), SHORE_DEEP, 0.0);
    }
    let heights_uv = (xz - waves.shore_heights.xy) * waves.shore_heights.zw;
    var depth = SHORE_DEEP;
    if (shore_inside(heights_uv)) {
        let height = shore_height(heights_uv);
        depth = select(height.y >= 0.5, -height.x, SHORE_DEEP);
    }
    let exposure_uv = (xz - waves.shore_exposure.xy) * waves.shore_exposure.zw;
    var fetch = float2(SHORE_OPEN_KM);
    if (shore_inside(exposure_uv)) {
        fetch = wp_sample_level(shore_exposure, shore_sampler, exposure_uv, 0.0).rg;
    }
    
    let entry = clamp(log(max(fetch.x, 1e-4) / SHORE_FETCH_LEAST_KM) / log(SHORE_OPEN_KM / SHORE_FETCH_LEAST_KM)
        * SHORE_FETCH_LAST, 0.0, SHORE_FETCH_LAST);
    let below = min(uint(entry), uint(SHORE_FETCH_LAST) - 1u);
    var scales = lerp(waves.shore_fetch[below], waves.shore_fetch[below + 1u], entry - float(below));
    
    let fill = 1.0 - exp(-max(fetch.y, 0.0) * waves.shore.z);
    scales.w = min(fill / (1.0 - exp(-SHORE_OPEN_KM * waves.shore.z)), 1.0);
    let arriving = length(waves.shore_waves * scales);
    
    scales = min(scales, SHORE_BREAKING * max(depth, 0.0) / max(waves.shore_waves, float4(1e-3)));
    return Shore(scales, depth, arriving);
}



float shore_whitecaps(Shore shore) {
    let open = dot(waves.shore_waves.xyz, waves.shore_waves.xyz);
    if (waves.shore.x < 0.5 || open <= 0.0) {
        return 1.0;
    }
    let kept = shore.scales.xyz * waves.shore_waves.xyz;
    return dot(kept, kept) / open;
}


float shore_slope(float2 xz, float bed) {
    let size = float2(wp_dims(shore_heights));
    let uv = (xz - waves.shore_heights.xy) * waves.shore_heights.zw;
    let du = float2(1.0 / size.x, 0.0);
    let dv = float2(0.0, 1.0 / size.y);
    let right = shore_height(uv + du);
    let left = shore_height(uv - du);
    let next = shore_height(uv + dv);
    let prev = shore_height(uv - dv);
    let forward_valid = float2(right.y, next.y) >= float2(0.5);
    let backward_valid = float2(left.y, prev.y) >= float2(0.5);
    let forward = select(forward_valid, float2(right.x, next.x), float2(bed));
    let backward = select(backward_valid, float2(left.x, prev.x), float2(bed));
    
    let steps = float2(select(forward_valid.x && backward_valid.x, 2.0, 1.0),
        select(forward_valid.y && backward_valid.y, 2.0, 1.0));
    return length((forward - backward) * size * waves.shore_heights.zw / steps);
}








float2 surf(float2 xz, Shore shore, float across, float along) {
    let breaking = shore.arriving / SHORE_BREAKING;
    let frequency = waves.shore.y;
    if (breaking < 0.1 || shore.depth <= 0.0 || shore.depth >= breaking || frequency <= 0.0) {
        return float2(0.0);
    }
    let depth = shore.depth;
    let slope = clamp(shore_slope(xz, -depth), SURF_GENTLEST, 1.0);
    let phase = waves.shore.w + frequency * 2.0 * sqrt(depth) / (slope * sqrt(SURF_GRAVITY));
    let spacing = 6.2831853 * sqrt(SURF_GRAVITY * depth) / frequency;
    let resolved = smoothstep(2.0, 6.0, spacing / max(across, 1e-3));
    let wp_line = lerp(SURF_LINE_MEAN, smoothstep(0.35, 0.85, 0.5 + 0.5 * cos(phase)), resolved);
    let which = floor(phase / 6.2831853 + 0.5);
    let tear = value_noise(xz / SURF_TEAR + float2(which * 7.31, which * 3.17), 613u);
    let tear_shown = (1.0 - smoothstep(SURF_TEAR * 0.25, SURF_TEAR * 0.6, along)) * resolved;
    let fresh = wp_line * lerp(SURF_TORN_MEAN, smoothstep(0.2, 0.5, tear), tear_shown);
    let zone = smoothstep(1.0, 0.75, depth / breaking);
    return float2(lerp(SURF_RESIDUE, 1.0, fresh), fresh) * zone;
}


float2 surf_at(float2 xz, float across, float along) {
    if (waves.shore.x < 0.5) {
        return float2(0.0);
    }
    return surf(xz, shore_at(xz), across, along);
}



float4 long_wave(Texture2DArray<float4> map, float2 xz, float fine) {
    let level = clamp(max(fine, hull_sea.origin.z), 0.0, waves.info.x);
    let at = scatter(xz, 0);
    return mix_zero(copies_level(map, at, 0, level), at) * hull_sea.origin.w;
}


bool hull_sea_everywhere() {
    return hull_sea.count.y > 0.5;
}



float hull_weight(float2 xz) {
    if (hull_sea_everywhere()) {
        return 1.0;
    }
    var keep = 1.0;
    let count = int(hull_sea.count.x);
    for (var i = 0; i < count; i++) {
        let a = hull_sea.slots[i * 2];
        let b = hull_sea.slots[i * 2 + 1];
        let relative = xz - a.xy;
        let t = clamp(dot(relative, a.zw), -b.x, b.x);
        let distance = length(relative - a.zw * t);
        keep *= 1.0 - b.w * (1.0 - smoothstep(b.y, b.z, distance));
    }
    return 1.0 - keep;
}


float3 hull_weight_gradient(float2 xz) {
    if (hull_sea_everywhere()) {
        return float3(1.0, 0.0, 0.0);
    }
    var keep = 1.0;
    var gradient = float2(0.0);
    let count = int(hull_sea.count.x);
    for (var i = 0; i < count; i++) {
        let a = hull_sea.slots[i * 2];
        let b = hull_sea.slots[i * 2 + 1];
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


struct HullBlend {
    float lowpass;
    float sea;
    float2 lowpass_gradient;
    float2 sea_gradient;
};HullBlend hull_blend(float w, float2 gradient) {
    let n = rsqrt(1.0 - w * 2.0 + w * w * 2.0);
    let dn = (1.0 - w * 2.0) * n * n * n;
    return HullBlend(n * (1.0 - w) - 1.0, n * w, gradient * (dn * (1.0 - w) - n), gradient * (dn * w + n));
}










float swell_keep(int j, float free) {
    let share = select(j == 0, hull_sea.count.z, hull_sea.count.w) * (1.0 - hull_sea.clock.x);
    return sqrt(max(1.0 - free * free * (1.0 - share), 0.0));
}




float swell_freedom(float2 at) {
    if (!hull_sea_everywhere()) {
        return 0.0;
    }
    var free = 1.0;
    let count = int(hull_sea.count.x);
    for (var i = 0; i < count; i++) {
        let a = hull_sea.slots[i * 2];
        let b = hull_sea.slots[i * 2 + 1];
        let relative = at - a.xy;
        let t = clamp(dot(relative, a.zw), -b.x, b.x);
        free *= smoothstep(b.y, b.z, length(relative - a.zw * t));
    }
    return lerp(free, 1.0, hull_sea.clock.x);
}



float swell_component_height(float4 wave, float2 relative, float scale, float spacing) {
    let k = length(wave.xy);
    let fade = select(spacing > 0.0, 1.0 - smoothstep(PI / 2.0, PI, spacing * k), 1.0);
    return wave.z * scale * fade * sin(dot(wave.xy, relative) + wave.w);
}




float hull_height(float2 at, float spacing, float shelter) {
    let relative = at - hull_sea.origin.xy;
    let free = swell_freedom(at);
    var height = 0.0;
    for (var j = 0; j < 2; j++) {
        height += swell_component_height(hull_sea.waves[j], relative, swell_keep(j, free), spacing);
    }
    if (free > 0.0) {
        for (var i = 0; i < 16; i++) {
            height += swell_component_height(hull_sea.swell[i], relative, free, spacing);
        }
    }
    return height * lerp(1.0, shelter, free);
}




float4 swell_component_surface(float4 wave, float2 relative, float scale, float footprint) {
    let k = length(wave.xy);
    let amplitude = wave.z * scale;
    let phase = dot(wave.xy, relative) + wave.w;
    let resolved = exp(pow(footprint * k, 2.0) / -8.0);
    let steepness = amplitude * k;
    return float4(amplitude * sin(phase), wave.xy * (amplitude * cos(phase) * resolved),
        steepness * steepness * 0.5 * (1.0 - resolved * resolved));
}




float4 hull_sea_surface(float2 at, float footprint, float shelter) {
    let relative = at - hull_sea.origin.xy;
    let free = swell_freedom(at);
    var result = float4(0.0);
    for (var j = 0; j < 2; j++) {
        result += swell_component_surface(hull_sea.waves[j], relative, swell_keep(j, free), footprint);
    }
    if (free > 0.0) {
        for (var i = 0; i < 16; i++) {
            result += swell_component_surface(hull_sea.swell[i], relative, free, footprint);
        }
    }
    let kept = lerp(1.0, shelter, free);
    return result * float4(kept, kept, kept, kept * kept);
}


bool hull_sea_active() {
    return hull_sea.count.x > 0.5 || hull_sea_everywhere();
}




float3 displacement(float2 xz, float spacing) {
    let shore = shore_at(xz);
    var sum = float3(0.0);
    for (var i = 0; i < int(waves.info.y); i++) {
        let level = clamp(log2(spacing * waves.texels[i]), 0.0, waves.info.x);
        let fade = 1.0 - smoothstep(waves.longest[i] * 0.25, waves.longest[i] * 0.5, spacing);
        let at = scatter(xz, i);
        sum += mix_zero(copies_level(field_displacement, at, i, level), at).xyz * (fade * shore.scales[i]);
    }
    if (!hull_sea_active()) {
        return sum;
    }
    let long_fade = 1.0 - smoothstep(waves.longest[0] * 0.25, waves.longest[0] * 0.5, spacing);
    let long = long_wave(field_displacement, xz, log2(spacing * waves.texels[0])).xyz * (long_fade * shore.scales.x);
    let blend = hull_blend(hull_weight(xz), float2(0.0));
    let moved = sum + long * blend.lowpass;
    return float3(moved.x, moved.y + blend.sea * hull_height(xz + moved.xz, spacing, shore.scales.w), moved.z);
}




struct HullSurface {
    float2 slope;
    float3 strain;
    float2 world;
    float variance;
};HullSurface hull_surface(float2 xz, float2 at, float footprint, Shore shore) {
    let weight = hull_weight_gradient(xz);
    let blend = hull_blend(weight.x, weight.yz);
    let level = log2(footprint * waves.texels[0]);
    let derivatives = long_wave(field_derivatives, xz, level) * shore.scales.x;
    let extras = long_wave(field_extras, xz, level) * shore.scales.x;
    let height = long_wave(field_displacement, xz, level).y * shore.scales.x;
    let sea = hull_sea_surface(at, footprint, shore.scales.w);
    return HullSurface(
        derivatives.xy * blend.lowpass,
        float3(derivatives.zw, extras.x) * blend.lowpass,
        sea.yz * blend.sea + blend.lowpass_gradient * height + blend.sea_gradient * sea.x,
        sea.w * blend.sea * blend.sea,
    );
}


float2 horizontal(float2 at, float4 scales) {
    var sum = float2(0.0);
    for (var i = 0; i < int(waves.info.y); i++) {
        let copies = scatter(at, i);
        sum += mix_zero(copies_level(field_displacement, copies, i, 0.0), copies).xz * scales[i];
    }
    return sum;
}






float drawn_height_at(float2 xz, float spacing) {
    var grid = xz;
    var moved = displacement(grid, spacing);
    for (var step = 0; step < INVERSION_STEPS; step++) {
        let target_point = xz - moved.xz;
        if (step == 0) {
            grid = target_point;
        } else {
            grid += (target_point - grid) * INVERSION_DAMPING;
        }
        moved = displacement(grid, spacing);
    }
    return moved.y;
}




float height_at(float2 xz) {
    let shore = shore_at(xz);
    let hulls = hull_blend(hull_weight(xz), float2(0.0));
    let lowpass = hulls.lowpass * shore.scales.x;
    var long = long_wave(field_displacement, xz, 0.0).xz * lowpass;
    var grid = xz;
    for (var step = 0; step < INVERSION_STEPS; step++) {
        let target_point = xz - (horizontal(grid, shore.scales) + long);
        if (step == 0) {
            grid = target_point;
            long = long_wave(field_displacement, grid, 0.0).xz * lowpass;
        } else {
            grid += (target_point - grid) * INVERSION_DAMPING;
        }
    }
    var height = 0.0;
    for (var i = 0; i < int(waves.info.y); i++) {
        let at = scatter(grid, i);
        height += mix_zero(copies_level(field_displacement, at, i, 0.0), at).y * shore.scales[i];
    }
    return height + long_wave(field_displacement, grid, 0.0).y * lowpass
        + hull_height(xz, 0.0, shore.scales.w) * hulls.sea;
}


