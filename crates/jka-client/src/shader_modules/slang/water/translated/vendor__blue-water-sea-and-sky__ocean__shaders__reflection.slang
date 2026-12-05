// WP04 translated source fragment: vendor/blue-water-sea-and-sky/ocean/shaders/reflection.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.



static const float WATER_F0 = 0.02;
static const float INV_SQRT_2PI = 0.3989422804014327;
static const float PI = 3.141592653589793;

static const float COX_MUNK_ALONG = 3.16e-3;
static const float COX_MUNK_ACROSS = 1.92e-3;
static const float COX_MUNK_ACROSS_CALM = 3e-3;

static const float FOOTPRINT = 0.25;
static const float FOOTPRINT_LIMIT = 0.1;

static const float SUN_DISC_VARIANCE = 9.37890625e-6;

static const float TAP_BLUR = 0.5;
static const float TAP_SPREAD = 0.3;

static const float TRACE_BELOW = 1.0;


float schlick(float cosine) {
    return WATER_F0 + (1.0 - WATER_F0) * pow(1.0 - clamp(cosine, 1e-4, 1.0), 5.0);
}

float along_wind_share(float wind_speed) {
    let u = max(wind_speed, 0.0);
    let along = u * COX_MUNK_ALONG;
    let across = u * COX_MUNK_ACROSS + COX_MUNK_ACROSS_CALM;
    return along / (along + across);
}



float footprint_variance(float3 normal) {
    let slope = normal.xz / max(normal.y, 0.05);
    let across = ddx(slope);
    let down = ddy(slope);
    return min((dot(across, across) + dot(down, down)) * FOOTPRINT, FOOTPRINT_LIMIT);
}


float2 wind_variances(float total, float wind_speed) {
    let along = along_wind_share(wind_speed);
    return float2(total * along, total * (1.0 - along));
}

float azimuth_variance(float2 variances, float2 wind, float2 azimuth) {
    let along = dot(azimuth, wind);
    return lerp(variances.y, variances.x, along * along);
}


float inverse_mills(float t) {
    let bound = abs(t) * (2.319 / 1.4142135623730951) + sqrt(t * t * (1.52 / 2.0) + 4.0);
    let density = exp(t * t * -0.5);
    return select(t >= 0.0, density * INV_SQRT_2PI / (1.0 - density / bound), bound * INV_SQRT_2PI);
}

struct VisibleSlopes {
    float mean;
    float variance;
};VisibleSlopes visible_slopes(float cotangent, float variance) {
    let sigma = sqrt(max(variance, 1e-8));
    let t = max(cotangent / sigma, -2.0);
    let mills = inverse_mills(t);
    let total = max(mills + t, 1e-3);
    let mean = max(sigma / total, -cotangent + sigma * 0.05);
    let spread = variance * (1.0 + mills / total - 1.0 / (total * total));
    return VisibleSlopes(mean, min(max(spread, 0.0), variance));
}


float beckmann_lambda(float cosine, float variance) {
    let c = clamp(cosine, 1e-4, 1.0);
    let t = max(c / (sqrt(max(1.0 - c * c, 1e-8)) * sqrt(max(variance, 1e-8))), 1e-3);
    let bound = t * (2.319 / 1.4142135623730951) + sqrt(t * t * (1.52 / 2.0) + 4.0);
    return max(exp(t * t * -0.5) * (INV_SQRT_2PI - t / bound) / t, 0.0);
}


float mean_fresnel(float cosine, float sigma) {
    let grazing = pow(1.0 - clamp(cosine, 1e-4, 1.0), exp(sigma * -2.69) * 5.0);
    return WATER_F0 + (1.0 - WATER_F0) * grazing / (pow(sigma, 1.5) * 22.7 + 1.0);
}



float pmrem_roughness(float angle) {
    var blur = wp_array_b7a4d0e81d(
        float2(0.0185, 0.1), float2(0.0412, 0.15), float2(0.0827, 0.2), float2(0.1175, 0.3),
        float2(0.1775, 0.4), float2(0.2583, 0.5), float2(0.356, 0.6), float2(0.466, 0.7),
        float2(0.579, 0.8), float2(0.7208, 1.0),
    );
    var roughness = blur[0].y;
    for (var i = 1; i < 10; i++) {
        let lower = blur[i - 1];
        let upper = blur[i];
        roughness += clamp((angle - lower.x) / (upper.x - lower.x), 0.0, 1.0) * (upper.y - lower.y);
    }
    return roughness;
}

struct ReflectionLobe {
    float3 facet;
    float3 direction;
    float3 up;
    float in_plane;
    float across;
    float sigma_view;
    float3 traced;
};float fresnel_falloff(float cosine) {
    let c = clamp(cosine, 0.0, 1.0);
    return pow(1.0 - c, 4.0) * (5.0 * (1.0 - WATER_F0)) / schlick(c);
}



ReflectionLobe reflection_lobe(float3 view, float3 normal, float2 variances, float2 wind) {
    let cosine = dot(normal, view);
    let tangent = view - normal * cosine;
    let sine = max(length(tangent), 1e-5);
    let toward = tangent / sine;
    let azimuth = normalize(float2(toward.x, toward.z) + float2(1e-6, 0.0));
    let in_plane_variance = azimuth_variance(variances, wind, azimuth);
    let across_variance = max(variances.x + variances.y - in_plane_variance, 0.0);
    let shift = fresnel_falloff(cosine) * in_plane_variance;
    let visible = visible_slopes(cosine / sine - shift, in_plane_variance);
    let facet = normalize(normal + toward * (visible.mean - shift));
    let direction = reflect(-view, facet);
    let up = normalize(facet - direction * dot(facet, direction) + float3(0.0, 1e-6, 0.0));
    
    let mean = visible.mean - shift;
    let turn = 2.0 / (mean * mean + 1.0);
    let in_plane = sqrt(visible.variance) * turn;
    let below = in_plane * TRACE_BELOW;
    return ReflectionLobe(
        facet,
        direction,
        up,
        in_plane,
        sqrt(across_variance) * max(dot(facet, view), 0.0) * 2.0,
        sqrt(in_plane_variance),
        direction * cos(below) - up * sin(below),
    );
}


float3 lobe_tap(Texture2D<float4> atlas, SamplerState atlas_sampler, SkyEnvironment env, ReflectionLobe lobe, float turn, float2 level) {
    let ray = lobe.direction * cos(turn) + lobe.up * sin(turn);
    return env_radiance_level(atlas, atlas_sampler, env, normalize(float3(ray.x, max(ray.y, 0.0), ray.z)), level);
}



float3 sky_lobe(Texture2D<float4> atlas, SamplerState atlas_sampler, SkyEnvironment env, ReflectionLobe lobe) {
    let blur = max(lobe.across, lobe.in_plane * TAP_BLUR);
    let tap_step = sqrt(max((lobe.in_plane * lobe.in_plane - blur * blur) * 2.0, 0.0));
    let elongated = tap_step > blur * TAP_SPREAD;
    let level = env_level(env, pmrem_roughness(select(elongated, blur, max(lobe.in_plane, lobe.across))));
    if (!elongated) {
        return lobe_tap(atlas, atlas_sampler, env, lobe, 0.0, level);
    }
    var sky = lobe_tap(atlas, atlas_sampler, env, lobe, -tap_step, level) * 0.25;
    sky += lobe_tap(atlas, atlas_sampler, env, lobe, 0.0, level) * 0.5;
    sky += lobe_tap(atlas, atlas_sampler, env, lobe, tap_step, level) * 0.25;
    return sky;
}



float glitter_density(float3 normal, float3 view, float3 sun, float2 variances, float2 wind) {
    let half_vector = normalize(sun + view);
    let flat_wind = float3(wind.x, 0.0, wind.y);
    let along = normalize(flat_wind - normal * dot(normal, flat_wind));
    let across = cross(normal, along);
    let cosine = max(dot(normal, half_vector), 1e-3);
    let slope_along = dot(half_vector, along) / cosine;
    let slope_across = dot(half_vector, across) / cosine;
    let along_variance = variances.x + SUN_DISC_VARIANCE;
    let across_variance = variances.y + SUN_DISC_VARIANCE;
    return exp((slope_along * slope_along / along_variance + slope_across * slope_across / across_variance) * -0.5)
        / (sqrt(along_variance * across_variance) * 2.0 * PI);
}




float3 sun_glitter(float3 normal, float3 view, float3 sun, float3 irradiance, float2 variances, float2 wind) {
    let half_vector = normalize(sun + view);
    let cosine = max(dot(normal, half_vector), 1e-3);
    let density = glitter_density(normal, view, sun, variances, wind);
    let to_view = dot(normal, view);
    let to_sun = dot(normal, sun);
    let spread = variances + float2(SUN_DISC_VARIANCE);
    let view_heading = normalize(float2(view.x, view.z) + float2(1e-6, 0.0));
    let sun_heading = normalize(float2(sun.x, sun.z) + float2(1e-6, 0.0));
    let masking = 1.0 / (1.0 + beckmann_lambda(to_view, azimuth_variance(spread, wind, view_heading))
        + beckmann_lambda(to_sun, azimuth_variance(spread, wind, sun_heading)));
    let above = smoothstep(0.0, 0.02, to_sun) * smoothstep(-0.02, 0.03, sun.y);
    let cosine2 = cosine * cosine;
    return irradiance * (schlick(dot(view, half_vector)) * density * masking * above / (max(to_view, 0.01) * (cosine2 * cosine2) * 4.0));
}










float glitter_glints(float2 xz, float area, float density, float time) {
    let level = log2(sqrt(max(area, 1e-8)));
    let lower = floor(level);
    let size = exp2(lower);
    let glints = lerp(glint_cell(xz, size, density, time), glint_cell(xz, size * 2.0, density, time), level - lower);
    return lerp(1.0, glints, smoothstep(GLINT_FADE_START, GLINT_FADE_END, sqrt(area)));
}


static const float GLINT_FACETS = 400.0;

static const float GLINT_DISC_SLOPES = 1.17e-4;

static const float GLINT_TWINKLE = 4.0;
static const float GLINT_HOLD = 0.6;

static const float GLINT_DENSE = 4096.0;
static const float GLINT_FEWEST = 1e-5;

static const float GLINT_FADE_START = 0.1;
static const float GLINT_FADE_END = 0.4;


float glint_cell(float2 xz, float size, float density, float time) {
    let expected = density * GLINT_DISC_SLOPES * GLINT_FACETS * size * size;
    if (expected > GLINT_DENSE || expected < GLINT_FEWEST) {
        return 1.0;
    }
    let cell = floor(xz / size);
    let clock = time * GLINT_TWINKLE + glint_hash(cell, 17u);
    let slot = floor(clock);
    let now = glint_count(expected, cell, glint_salt(slot));
    let next = glint_count(expected, cell, glint_salt(slot + 1.0));
    return lerp(now, next, smoothstep(GLINT_HOLD, 1.0, clock - slot)) / expected;
}

uint glint_salt(float slot) {
    return uint(int(slot) & 0xffff) * 977u + 3u;
}


float glint_hash(float2 cell, uint salt) {
    var h = (asuint(int(cell.x)) * 0x8da6b343u) ^ (asuint(int(cell.y)) * 0xd8163841u) ^ (salt * 0xcb1ab31fu);
    h ^= h >> 16u;
    h *= 0x7feb352du;
    h ^= h >> 15u;
    h *= 0x846ca68bu;
    h ^= h >> 16u;
    return (float(h >> 8u) + 0.5) / 16777216.0;
}


float glint_count(float expected, float2 cell, uint salt) {
    let u = glint_hash(cell, salt);
    if (expected > 10.0) {
        let v = glint_hash(cell, salt + 7919u);
        return max(expected + sqrt(expected) * sqrt(-2.0 * log(u)) * cos(2.0 * PI * v), 0.0);
    }
    var p = exp(-expected);
    var cdf = p;
    var k = 0.0;
    for (var i = 1; i < 40; i++) {
        if (u <= cdf) {
            break;
        }
        p *= expected / float(i);
        cdf += p;
        k = float(i);
    }
    return k;
}

float luminance(float3 color) {
    return dot(color, float3(0.2126, 0.7152, 0.0722));
}


float3 soft_knee(float3 radiance, float knee) {
    return radiance / (1.0 + luminance(radiance) / max(knee, 1e-4));
}




float3 luminance_ceiling(float3 radiance, float ceiling) {
    return radiance * min(1.0, ceiling / max(luminance(radiance), 1e-6));
}

func wp_array_b7a4d0e81d(a0: float2, a1: float2, a2: float2, a3: float2, a4: float2, a5: float2, a6: float2, a7: float2, a8: float2, a9: float2) -> float2[10] { var a: float2[10] = {a0, a1, a2, a3, a4, a5, a6, a7, a8, a9}; return a; }
