// WP04 source candidate, offline assembled before translation.
// Dependency-expanded declaration candidate; not exact live host composition
#include "../translated/wp04_compat.slang"










static const float3 wp_naval_ocean_water_body_BACKSCATTER = float3(0.00323, 0.00395, 0.00565);
static const float wp_naval_ocean_water_body_LEE_G0 = 0.089;
static const float wp_naval_ocean_water_body_LEE_G1 = 0.125;
static const float wp_naval_ocean_water_body_INTERNAL_RETURN = 1.7;

static const float wp_naval_ocean_water_body_SKY_FRESNEL = 0.066;
static const float wp_naval_ocean_water_body_REFRACTION_SQUARED = 1.776889;

static const float wp_naval_ocean_water_body_MEAN_COSINE = 0.85;

static const float wp_naval_ocean_water_body_SUBMERGED_LIGHT = 0.97;


float3 wp_naval_ocean_water_body_subsurface_reflectance(float3 absorption, float3 scatter) {
    let ratio = scatter / max(absorption + scatter, float3(1e-6));
    let reflectance = ratio * (ratio * wp_naval_ocean_water_body_LEE_G1 + wp_naval_ocean_water_body_LEE_G0);
    return reflectance / (1.0 - reflectance * wp_naval_ocean_water_body_INTERNAL_RETURN);
}



float3 wp_naval_ocean_water_body_upwelling(float3 reflectance, float3 sun, float3 sun_irradiance, float3 sky, float lit) {
    let height = max(sun.y, 0.0);
    let sunlit = reflectance * sun_irradiance * (height * (1.0 - wp_naval_ocean_reflection_schlick(height)));
    return sunlit * lit + reflectance * sky * (1.0 - wp_naval_ocean_water_body_SKY_FRESNEL);
}


float3 wp_naval_ocean_water_body_column_transmittance(float3 absorption, float3 scatter, float column, float3 view) {
    let attenuation = absorption + scatter;
    return exp(-(attenuation * (column * (1.0 + abs(view.y) / wp_naval_ocean_water_body_MEAN_COSINE))));
}



float3 wp_naval_ocean_water_body_water_body(float3 scene, float3 deep, float3 through) {
    return (scene * through * wp_naval_ocean_water_body_SUBMERGED_LIGHT + deep * (1.0 - through)) / wp_naval_ocean_water_body_REFRACTION_SQUARED;
}











static const float wp_naval_ocean_reflection_WATER_F0 = 0.02;
static const float wp_naval_ocean_reflection_INV_SQRT_2PI = 0.3989422804014327;
static const float wp_naval_ocean_reflection_PI = 3.141592653589793;

static const float wp_naval_ocean_reflection_COX_MUNK_ALONG = 3.16e-3;
static const float wp_naval_ocean_reflection_COX_MUNK_ACROSS = 1.92e-3;
static const float wp_naval_ocean_reflection_COX_MUNK_ACROSS_CALM = 3e-3;

static const float wp_naval_ocean_reflection_FOOTPRINT = 0.25;
static const float wp_naval_ocean_reflection_FOOTPRINT_LIMIT = 0.1;

static const float wp_naval_ocean_reflection_SUN_DISC_VARIANCE = 9.37890625e-6;

static const float wp_naval_ocean_reflection_TAP_BLUR = 0.5;
static const float wp_naval_ocean_reflection_TAP_SPREAD = 0.3;

static const float wp_naval_ocean_reflection_TRACE_BELOW = 1.0;


float wp_naval_ocean_reflection_schlick(float cosine) {
    return wp_naval_ocean_reflection_WATER_F0 + (1.0 - wp_naval_ocean_reflection_WATER_F0) * pow(1.0 - clamp(cosine, 1e-4, 1.0), 5.0);
}

float wp_naval_ocean_reflection_along_wind_share(float wind_speed) {
    let u = max(wind_speed, 0.0);
    let along = u * wp_naval_ocean_reflection_COX_MUNK_ALONG;
    let across = u * wp_naval_ocean_reflection_COX_MUNK_ACROSS + wp_naval_ocean_reflection_COX_MUNK_ACROSS_CALM;
    return along / (along + across);
}



float wp_naval_ocean_reflection_footprint_variance(float3 normal) {
    let slope = normal.xz / max(normal.y, 0.05);
    let across = ddx(slope);
    let down = ddy(slope);
    return min((dot(across, across) + dot(down, down)) * wp_naval_ocean_reflection_FOOTPRINT, wp_naval_ocean_reflection_FOOTPRINT_LIMIT);
}


float2 wp_naval_ocean_reflection_wind_variances(float total, float wind_speed) {
    let along = wp_naval_ocean_reflection_along_wind_share(wind_speed);
    return float2(total * along, total * (1.0 - along));
}

float wp_naval_ocean_reflection_azimuth_variance(float2 variances, float2 wind, float2 azimuth) {
    let along = dot(azimuth, wind);
    return lerp(variances.y, variances.x, along * along);
}


float wp_naval_ocean_reflection_inverse_mills(float t) {
    let bound = abs(t) * (2.319 / 1.4142135623730951) + sqrt(t * t * (1.52 / 2.0) + 4.0);
    let density = exp(t * t * -0.5);
    return select(t >= 0.0, density * wp_naval_ocean_reflection_INV_SQRT_2PI / (1.0 - density / bound), bound * wp_naval_ocean_reflection_INV_SQRT_2PI);
}

struct wp_naval_ocean_reflection_VisibleSlopes {
    float mean;
    float variance;
};wp_naval_ocean_reflection_VisibleSlopes wp_naval_ocean_reflection_visible_slopes(float cotangent, float variance) {
    let sigma = sqrt(max(variance, 1e-8));
    let t = max(cotangent / sigma, -2.0);
    let mills = wp_naval_ocean_reflection_inverse_mills(t);
    let total = max(mills + t, 1e-3);
    let mean = max(sigma / total, -cotangent + sigma * 0.05);
    let spread = variance * (1.0 + mills / total - 1.0 / (total * total));
    return wp_naval_ocean_reflection_VisibleSlopes(mean, min(max(spread, 0.0), variance));
}


float wp_naval_ocean_reflection_beckmann_lambda(float cosine, float variance) {
    let c = clamp(cosine, 1e-4, 1.0);
    let t = max(c / (sqrt(max(1.0 - c * c, 1e-8)) * sqrt(max(variance, 1e-8))), 1e-3);
    let bound = t * (2.319 / 1.4142135623730951) + sqrt(t * t * (1.52 / 2.0) + 4.0);
    return max(exp(t * t * -0.5) * (wp_naval_ocean_reflection_INV_SQRT_2PI - t / bound) / t, 0.0);
}


float wp_naval_ocean_reflection_mean_fresnel(float cosine, float sigma) {
    let grazing = pow(1.0 - clamp(cosine, 1e-4, 1.0), exp(sigma * -2.69) * 5.0);
    return wp_naval_ocean_reflection_WATER_F0 + (1.0 - wp_naval_ocean_reflection_WATER_F0) * grazing / (pow(sigma, 1.5) * 22.7 + 1.0);
}



float wp_naval_ocean_reflection_pmrem_roughness(float angle) {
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

struct wp_naval_ocean_reflection_ReflectionLobe {
    float3 facet;
    float3 direction;
    float3 up;
    float in_plane;
    float across;
    float sigma_view;
    float3 traced;
};float wp_naval_ocean_reflection_fresnel_falloff(float cosine) {
    let c = clamp(cosine, 0.0, 1.0);
    return pow(1.0 - c, 4.0) * (5.0 * (1.0 - wp_naval_ocean_reflection_WATER_F0)) / wp_naval_ocean_reflection_schlick(c);
}



wp_naval_ocean_reflection_ReflectionLobe wp_naval_ocean_reflection_reflection_lobe(float3 view, float3 normal, float2 variances, float2 wind) {
    let cosine = dot(normal, view);
    let tangent = view - normal * cosine;
    let sine = max(length(tangent), 1e-5);
    let toward = tangent / sine;
    let azimuth = normalize(float2(toward.x, toward.z) + float2(1e-6, 0.0));
    let in_plane_variance = wp_naval_ocean_reflection_azimuth_variance(variances, wind, azimuth);
    let across_variance = max(variances.x + variances.y - in_plane_variance, 0.0);
    let shift = wp_naval_ocean_reflection_fresnel_falloff(cosine) * in_plane_variance;
    let visible = wp_naval_ocean_reflection_visible_slopes(cosine / sine - shift, in_plane_variance);
    let facet = normalize(normal + toward * (visible.mean - shift));
    let direction = reflect(-view, facet);
    let up = normalize(facet - direction * dot(facet, direction) + float3(0.0, 1e-6, 0.0));
    
    let mean = visible.mean - shift;
    let turn = 2.0 / (mean * mean + 1.0);
    let in_plane = sqrt(visible.variance) * turn;
    let below = in_plane * wp_naval_ocean_reflection_TRACE_BELOW;
    return wp_naval_ocean_reflection_ReflectionLobe(
        facet,
        direction,
        up,
        in_plane,
        sqrt(across_variance) * max(dot(facet, view), 0.0) * 2.0,
        sqrt(in_plane_variance),
        direction * cos(below) - up * sin(below),
    );
}


float3 wp_naval_ocean_reflection_lobe_tap(Texture2D<float4> atlas, SamplerState atlas_sampler, wp_naval_ocean_sky_environment_SkyEnvironment env, wp_naval_ocean_reflection_ReflectionLobe lobe, float turn, float2 level) {
    let ray = lobe.direction * cos(turn) + lobe.up * sin(turn);
    return wp_naval_ocean_sky_environment_env_radiance_level(atlas, atlas_sampler, env, normalize(float3(ray.x, max(ray.y, 0.0), ray.z)), level);
}



float3 wp_naval_ocean_reflection_sky_lobe(Texture2D<float4> atlas, SamplerState atlas_sampler, wp_naval_ocean_sky_environment_SkyEnvironment env, wp_naval_ocean_reflection_ReflectionLobe lobe) {
    let blur = max(lobe.across, lobe.in_plane * wp_naval_ocean_reflection_TAP_BLUR);
    let tap_step = sqrt(max((lobe.in_plane * lobe.in_plane - blur * blur) * 2.0, 0.0));
    let elongated = tap_step > blur * wp_naval_ocean_reflection_TAP_SPREAD;
    let level = wp_naval_ocean_sky_environment_env_level(env, wp_naval_ocean_reflection_pmrem_roughness(select(elongated, blur, max(lobe.in_plane, lobe.across))));
    if (!elongated) {
        return wp_naval_ocean_reflection_lobe_tap(atlas, atlas_sampler, env, lobe, 0.0, level);
    }
    var sky = wp_naval_ocean_reflection_lobe_tap(atlas, atlas_sampler, env, lobe, -tap_step, level) * 0.25;
    sky += wp_naval_ocean_reflection_lobe_tap(atlas, atlas_sampler, env, lobe, 0.0, level) * 0.5;
    sky += wp_naval_ocean_reflection_lobe_tap(atlas, atlas_sampler, env, lobe, tap_step, level) * 0.25;
    return sky;
}



float wp_naval_ocean_reflection_glitter_density(float3 normal, float3 view, float3 sun, float2 variances, float2 wind) {
    let half_vector = normalize(sun + view);
    let flat_wind = float3(wind.x, 0.0, wind.y);
    let along = normalize(flat_wind - normal * dot(normal, flat_wind));
    let across = cross(normal, along);
    let cosine = max(dot(normal, half_vector), 1e-3);
    let slope_along = dot(half_vector, along) / cosine;
    let slope_across = dot(half_vector, across) / cosine;
    let along_variance = variances.x + wp_naval_ocean_reflection_SUN_DISC_VARIANCE;
    let across_variance = variances.y + wp_naval_ocean_reflection_SUN_DISC_VARIANCE;
    return exp((slope_along * slope_along / along_variance + slope_across * slope_across / across_variance) * -0.5)
        / (sqrt(along_variance * across_variance) * 2.0 * wp_naval_ocean_reflection_PI);
}




float3 wp_naval_ocean_reflection_sun_glitter(float3 normal, float3 view, float3 sun, float3 irradiance, float2 variances, float2 wind) {
    let half_vector = normalize(sun + view);
    let cosine = max(dot(normal, half_vector), 1e-3);
    let density = wp_naval_ocean_reflection_glitter_density(normal, view, sun, variances, wind);
    let to_view = dot(normal, view);
    let to_sun = dot(normal, sun);
    let spread = variances + float2(wp_naval_ocean_reflection_SUN_DISC_VARIANCE);
    let view_heading = normalize(float2(view.x, view.z) + float2(1e-6, 0.0));
    let sun_heading = normalize(float2(sun.x, sun.z) + float2(1e-6, 0.0));
    let masking = 1.0 / (1.0 + wp_naval_ocean_reflection_beckmann_lambda(to_view, wp_naval_ocean_reflection_azimuth_variance(spread, wind, view_heading))
        + wp_naval_ocean_reflection_beckmann_lambda(to_sun, wp_naval_ocean_reflection_azimuth_variance(spread, wind, sun_heading)));
    let above = smoothstep(0.0, 0.02, to_sun) * smoothstep(-0.02, 0.03, sun.y);
    let cosine2 = cosine * cosine;
    return irradiance * (wp_naval_ocean_reflection_schlick(dot(view, half_vector)) * density * masking * above / (max(to_view, 0.01) * (cosine2 * cosine2) * 4.0));
}










float wp_naval_ocean_reflection_glitter_glints(float2 xz, float area, float density, float time) {
    let level = log2(sqrt(max(area, 1e-8)));
    let lower = floor(level);
    let size = exp2(lower);
    let glints = lerp(wp_naval_ocean_reflection_glint_cell(xz, size, density, time), wp_naval_ocean_reflection_glint_cell(xz, size * 2.0, density, time), level - lower);
    return lerp(1.0, glints, smoothstep(wp_naval_ocean_reflection_GLINT_FADE_START, wp_naval_ocean_reflection_GLINT_FADE_END, sqrt(area)));
}


static const float wp_naval_ocean_reflection_GLINT_FACETS = 400.0;

static const float wp_naval_ocean_reflection_GLINT_DISC_SLOPES = 1.17e-4;

static const float wp_naval_ocean_reflection_GLINT_TWINKLE = 4.0;
static const float wp_naval_ocean_reflection_GLINT_HOLD = 0.6;

static const float wp_naval_ocean_reflection_GLINT_DENSE = 4096.0;
static const float wp_naval_ocean_reflection_GLINT_FEWEST = 1e-5;

static const float wp_naval_ocean_reflection_GLINT_FADE_START = 0.1;
static const float wp_naval_ocean_reflection_GLINT_FADE_END = 0.4;


float wp_naval_ocean_reflection_glint_cell(float2 xz, float size, float density, float time) {
    let expected = density * wp_naval_ocean_reflection_GLINT_DISC_SLOPES * wp_naval_ocean_reflection_GLINT_FACETS * size * size;
    if (expected > wp_naval_ocean_reflection_GLINT_DENSE || expected < wp_naval_ocean_reflection_GLINT_FEWEST) {
        return 1.0;
    }
    let cell = floor(xz / size);
    let clock = time * wp_naval_ocean_reflection_GLINT_TWINKLE + wp_naval_ocean_reflection_glint_hash(cell, 17u);
    let slot = floor(clock);
    let now = wp_naval_ocean_reflection_glint_count(expected, cell, wp_naval_ocean_reflection_glint_salt(slot));
    let next = wp_naval_ocean_reflection_glint_count(expected, cell, wp_naval_ocean_reflection_glint_salt(slot + 1.0));
    return lerp(now, next, smoothstep(wp_naval_ocean_reflection_GLINT_HOLD, 1.0, clock - slot)) / expected;
}

uint wp_naval_ocean_reflection_glint_salt(float slot) {
    return uint(int(slot) & 0xffff) * 977u + 3u;
}


float wp_naval_ocean_reflection_glint_hash(float2 cell, uint salt) {
    var h = (asuint(int(cell.x)) * 0x8da6b343u) ^ (asuint(int(cell.y)) * 0xd8163841u) ^ (salt * 0xcb1ab31fu);
    h ^= h >> 16u;
    h *= 0x7feb352du;
    h ^= h >> 15u;
    h *= 0x846ca68bu;
    h ^= h >> 16u;
    return (float(h >> 8u) + 0.5) / 16777216.0;
}


float wp_naval_ocean_reflection_glint_count(float expected, float2 cell, uint salt) {
    let u = wp_naval_ocean_reflection_glint_hash(cell, salt);
    if (expected > 10.0) {
        let v = wp_naval_ocean_reflection_glint_hash(cell, salt + 7919u);
        return max(expected + sqrt(expected) * sqrt(-2.0 * log(u)) * cos(2.0 * wp_naval_ocean_reflection_PI * v), 0.0);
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

float wp_naval_ocean_reflection_luminance(float3 color) {
    return dot(color, float3(0.2126, 0.7152, 0.0722));
}


float3 wp_naval_ocean_reflection_soft_knee(float3 radiance, float knee) {
    return radiance / (1.0 + wp_naval_ocean_reflection_luminance(radiance) / max(knee, 1e-4));
}




float3 wp_naval_ocean_reflection_luminance_ceiling(float3 radiance, float ceiling) {
    return radiance * min(1.0, ceiling / max(wp_naval_ocean_reflection_luminance(radiance), 1e-6));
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













struct wp_naval_motion_CameraMotion {
    float4x4 unjittered_view_projection;
    float4x4 previous_view_projection;
    float2 jitter;
    float2 padding;
};[[vk::binding(5, 0)]] ConstantBuffer<wp_naval_motion_CameraMotion> wp_naval_motion_camera_motion : register(b5, space0);

float4 wp_naval_motion_surface_motion(float3 current_world, float3 previous_world, float response) {
    let now = mul(float4(current_world, 1.0), wp_naval_motion_camera_motion.previous_view_projection);
    let before = mul(float4(previous_world, 1.0), wp_naval_motion_camera_motion.previous_view_projection);
    return float4(now.xy / now.w - before.xy / before.w, response, 1.0);
}

float4 wp_naval_motion_motion_response(float response) {
    return float4(0.0, 0.0, response, 0.0);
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


































struct Lake {
    float4 offset;
    float4 wind;
    float4 mask;
    float4 land;
    float4 sea;
    float4 fresh_absorption;
    float4 fresh_backscatter;
    float4 salt_absorption;
    float4 salt_backscatter;
    float4 photo;
    float4 photo_haze;
};[[vk::binding(0, 1)]] ConstantBuffer<Lake> lake : register(b0, space1);
[[vk::binding(1, 1)]] Texture2D<float4> lake_mask : register(t1, space1);
[[vk::binding(2, 1)]] SamplerState mask_sampler : register(s2, space1);

[[vk::binding(3, 1)]] Texture2D<float4> scene_color : register(t3, space1);
[[vk::binding(4, 1)]] Texture2D<float> scene_depth : register(t4, space1);

[[vk::binding(5, 1)]] Texture2D<float4> cloud_map : register(t5, space1);
[[vk::binding(6, 1)]] SamplerState cloud_sampler : register(s6, space1);
[[vk::binding(7, 1)]] ConstantBuffer<wp_naval_clouds_shadow_CloudShadow> cloud_params : register(b7, space1);

[[vk::binding(8, 1)]] Texture2DArray<float4> photo_map : register(t8, space1);
[[vk::binding(9, 1)]] SamplerState photo_sampler : register(s9, space1);

[[vk::binding(0, 2)]] Texture2D<float4> sky_atlas : register(t0, space2);
[[vk::binding(1, 2)]] SamplerState sky_sampler : register(s1, space2);
[[vk::binding(2, 2)]] ConstantBuffer<wp_naval_ocean_sky_environment_SkyEnvironment> sky_env : register(b2, space2);

static const float PI = 3.141592653589793;

static const float GLITTER_KNEE = 0.25;

static const float GLINT_REACH = 40.0;





static const float MASK_NEAR = 0.30;
static const float MASK_FAR = 0.42;

static const float MASK_SOFT = 0.06;


static const float MASK_DEPTH = 3.0;


static const float COARSE_RISE = 10.0;
static const float COARSE_SHARE = 0.03;

static const float SHORE_FADE = 0.25;


static const float LAND_SLACK = 0.05;



static const float SEA_BED = 0.1;
static const float SEA_BED_COARSE = -3.0;


static const float PHOTO_TRUST = 0.85;
static const float PHOTO_BIAS = 2.0;
static const float3 PHOTO_GLARE = float3(0.010, 0.013, 0.020);

static const float RIPPLE_CALM = 0.6;

static const float RIPPLE_RESOLVED = 0.6;

static const float GUST_ALONG = 170.0;
static const float GUST_ACROSS = 90.0;
static const float GUST_DRIFT = 0.6;


static const uint SHADOW_QUALITY = 1u;

struct VertexIn {
    [[vk::location(0)]] float3 position : TEXCOORD0;
    [[vk::location(1)]] float4 lake : TEXCOORD1;
};struct VertexOut {
    float4 clip : SV_Position;
    [[vk::location(0)]] float3 world : TEXCOORD0;
    [[vk::location(1)]] float2 depth : TEXCOORD1;
    [[vk::location(2)]] float4 lake : TEXCOORD2;
};float mask_led(float distance) {
    let pixels_per_radian = wp_naval_camera_camera.viewport.y / (2.0 * wp_naval_camera_camera.tan_half_fov_y);
    let spacing = lake.land.y;
    let range = max(2.0 * spacing * pixels_per_radian / lake.land.z, 8.0 * spacing * 32.0);
    let land = max(lake.land.x, spacing * max(1.0, 2.0 * distance / range));
    return smoothstep(0.75, 1.5, land / lake.land.w);
}

[shader("vertex")]
VertexOut vertex(VertexIn wp_input) {
    let world = float3(wp_input.position.x + lake.offset.x, wp_input.position.y, wp_input.position.z + lake.offset.y);
    let drawn = wp_naval_camera_curved(world);
    let to = drawn - wp_naval_camera_camera.position;
    let distance = max(length(to), 1e-3);
    let share = mask_led(distance);
    
    
    
    let rise = max(abs(to.y) / distance, 0.02);
    let over = max(share * COARSE_RISE, lake.sea.x - wp_input.position.y);
    let pull = min(over / rise, select(lake.sea.x <= wp_input.position.y, COARSE_SHARE, 0.5) * distance);
    let pulled = wp_naval_camera_camera.position + to * (1.0 - pull / distance);
    var wp_output: VertexOut = (VertexOut)0;
    wp_output.clip = mul(float4(pulled, 1.0), wp_naval_camera_camera.view_projection);
    wp_output.world = world;
    wp_output.depth = float2(-(wp_naval_camera_camera.view * float4(drawn, 1.0)).z, share);
    wp_output.lake = wp_input.lake;
    return wp_output;
}


float mask_at(float3 world) {
    let chart = world.xz - lake.offset.xy;
    return wp_sample_level(lake_mask, mask_sampler, (chart - lake.mask.xy) * lake.mask.zw, 0.0).r;
}


float contour(float share) {
    return lerp(MASK_NEAR, MASK_FAR, share);
}

struct Ripples {
    float2 slope;
    float unresolved;
};void wavelet(inout Ripples r, float2 xz, float footprint, float2 wind, float variance, float4 turn, float3 shape) {
    let heading = float2(wind.x * turn.x - wind.y * turn.y, wind.x * turn.y + wind.y * turn.x);
    let phase = turn.z * dot(heading, xz) - turn.w * wp_naval_camera_camera.time + shape.y;
    let shown = 1.0 - smoothstep(0.1, 0.2, footprint / shape.x);
    let share = variance * RIPPLE_RESOLVED * shape.z;
    
    (r).slope += heading * (sqrt(2.0 * share) * cos(phase) * shown);
    (r).unresolved -= share * shown;
}




Ripples ripples(float2 xz, float footprint, float2 wind, float variance) {
    var r = Ripples(float2(0.0), variance);
    wavelet(r, xz, footprint, wind, variance, float4(0.92866, 0.37092, 16.9816, 12.9208), float3(0.37, 0.0, 0.22));
    wavelet(r, xz, footprint, wind, variance, float4(0.86782, -0.49688, 8.8496, 9.3201), float3(0.71, 1.3, 0.24));
    wavelet(r, xz, footprint, wind, variance, float4(0.99281, 0.11971, 4.7963, 6.8600), float3(1.31, 2.9, 0.27));
    wavelet(r, xz, footprint, wind, variance, float4(0.89157, -0.45289, 2.5857, 5.0365), float3(2.43, 4.1, 0.27));
    r.unresolved = max(r.unresolved, variance * 0.05);
    return r;
}


float gusts(float2 xz, float2 wind, float speed) {
    let along = dot(xz, wind) - speed * GUST_DRIFT * wp_naval_camera_camera.time;
    let across = dot(xz, float2(-wind.y, wind.x));
    
    let turned = float2(along * 0.8 - across * 0.6, along * 0.6 + across * 0.8);
    let n = wp_naval_ocean_noise_value_noise(turned / float2(GUST_ALONG, GUST_ACROSS), 911u);
    return lerp(0.45, 1.4, smoothstep(0.1, 0.9, n));
}


struct Behind {
    float in_front;
    float height;
    bool open;
};Behind behind_at(int2 pixel, float3 world, float view_z) {
    let depth = wp_load(scene_depth, pixel, 0);
    let ray = normalize(wp_naval_camera_curved(world) - wp_naval_camera_camera.position);
    let axis = max(-(wp_naval_camera_camera.view * float4(ray, 0.0)).z, 1e-3);
    let behind_view = wp_naval_camera_view_depth(depth);
    let drawn = wp_naval_camera_camera.position + ray * (behind_view / axis);
    let across = drawn.xz - wp_naval_camera_camera.position.xz;
    return Behind((behind_view - view_z) / axis, drawn.y + wp_naval_camera_camera.curvature * dot(across, across), depth <= 0.0);
}



bool cut_away(float mask, float share, Behind behind, float steep) {
    let sea = !behind.open && behind.height < lerp(SEA_BED, SEA_BED_COARSE, share);
    let hidden = !behind.open && behind.in_front * steep < -(share * COARSE_RISE + LAND_SLACK);
    return mask <= contour(share) || sea || hidden;
}

[shader("fragment")]
[[vk::location(0)]] float4 fragment(VertexOut wp_input) : SV_Target0 {
    let world = wp_input.world;
    let share = wp_input.depth.y;
    let to_camera = wp_naval_camera_camera.position - world;
    let distance = length(to_camera);
    let view = to_camera / distance;
    let steep = max(view.y, 0.02);
    
    let pixel = int2(wp_input.clip.xy);
    let behind = behind_at(pixel, world, wp_input.depth.x);
    let mask = mask_at(world);
    if (cut_away(mask, share, behind, steep)) {
        discard;
    }
    let salt = wp_input.lake.y;
    let wind = lake.wind.xy;
    let speed = lake.wind.z;
    
    let footprint = distance * 2.0 * wp_naval_camera_camera.tan_half_fov_y * wp_naval_camera_camera.viewport.w / sqrt(max(view.y, 0.05));
    
    let fetch = clamp(sqrt(wp_input.lake.x / 10000.0), 0.25, 1.0);
    let variance = (0.003 + 0.00512 * speed) * RIPPLE_CALM * fetch * gusts(world.xz, wind, speed);
    let rippled = ripples(world.xz, footprint, wind, variance);
    let up = normalize(float3(-rippled.slope.x, 1.0, -rippled.slope.y));
    let variances = wp_naval_ocean_reflection_wind_variances(rippled.unresolved, speed);

    
    let sun_direction = sky_env.light_direction;
    let sun_intensity = sky_env.light_intensity;
    let sun_radiance = sky_env.light_color * sun_intensity;
    let shadow = wp_naval_shadow_water_sun_shadow(world, min(uint(lake.wind.w), SHADOW_QUALITY))
        * wp_naval_clouds_shadow_cloud_shadow(cloud_map, cloud_sampler, cloud_params, world);
    let lit = lerp(1.0, shadow, clamp(sun_intensity / 2.0, 0.0, 1.0));
    let daylight = wp_naval_ocean_sky_environment_env_irradiance(sky_atlas, sky_sampler, sky_env, float3(0.0, 1.0, 0.0));

    
    
    let along = select(behind.open, 1.0e4, max(behind.in_front, 0.0));
    let cut = contour(share);
    let below = max(along * steep, share * MASK_DEPTH * smoothstep(cut, 1.0, mask));
    let column = below / steep;
    let bed = wp_load(scene_color, pixel, 0).rgb;

    
    let absorption = lerp(lake.fresh_absorption.rgb, lake.salt_absorption.rgb, salt);
    let backscatter = lerp(lake.fresh_backscatter.rgb, lake.salt_backscatter.rgb, salt);
    var deep = wp_naval_ocean_water_body_upwelling(wp_naval_ocean_water_body_subsurface_reflectance(absorption, backscatter), sun_direction, sun_radiance, daylight, lit);
    
    
    
    
    let chart = world.xz - lake.offset.xy;
    let photo_uv = (chart - lake.photo.xy) * lake.photo.z;
    let photo_inside = all(photo_uv > float2(0.0)) && all(photo_uv < float2(1.0));
    if (photo_inside && mask > 0.55 && lake.photo.w > 0.5) {
        let photo_level = max(log2(footprint * lake.photo.z * lake.photo_haze.w), 0.0) + PHOTO_BIAS;
        let photo = wp_sample_level(photo_map, photo_sampler, photo_uv, 0, photo_level);
        let photo_cover = photo.a * smoothstep(0.55, 1.0, mask) * PHOTO_TRUST;
        let reflectance_photo = max(photo.rgb / max(photo.a, 1e-3) - lake.photo_haze.rgb - PHOTO_GLARE, float3(0.0));
        let irradiance = sun_radiance * max(sun_direction.y, 0.0) * lit + daylight;
        deep = lerp(deep, reflectance_photo * irradiance * (wp_naval_ocean_water_body_REFRACTION_SQUARED / PI), photo_cover);
    }
    let body = wp_naval_ocean_water_body_water_body(bed, deep, wp_naval_ocean_water_body_column_transmittance(absorption, backscatter, column, view));

    
    
    
    let mirrored = reflect(-view, up);
    let spread = sqrt(variances.x + variances.y);
    let roughness = wp_naval_ocean_reflection_pmrem_roughness(2.0 * spread);
    let reflectance = wp_naval_ocean_reflection_mean_fresnel(dot(up, view), spread);
    let sky = wp_naval_ocean_sky_environment_env_radiance(sky_atlas, sky_sampler, sky_env, normalize(float3(mirrored.x, max(mirrored.y, 0.0), mirrored.z)),
        roughness);
    
    let half_vector = normalize(sun_direction + view);
    let facing = max(dot(half_vector, up), 1e-3);
    let needed = (1.0 - facing * facing) / (facing * facing);
    var glint = float3(0.0);
    if (needed < GLINT_REACH * (variances.x + variances.y) && sun_direction.y > -0.02) {
        glint = wp_naval_ocean_reflection_soft_knee(wp_naval_ocean_reflection_sun_glitter(up, view, sun_direction, sun_radiance, variances, wind), sun_intensity * GLITTER_KNEE);
    }
    var water = lerp(body, sky, reflectance) + glint * shadow;

    
    if (below < 0.09 && speed > 2.0) {
        let lapping = smoothstep(2.0, 6.0, speed) * smoothstep(0.0, 0.02, below) * (1.0 - smoothstep(0.02, 0.09, below))
            * smoothstep(0.55, 0.8, wp_naval_ocean_noise_value_noise(world.xz * 0.45, 913u));
        let foam_light = (daylight * (1.0 / PI) + sun_radiance * max(sun_direction.y, 0.0) * lit / PI) * 0.55;
        water = lerp(water, foam_light, lapping * 0.35);
    }

    if (lake.offset.z > 0.5) {
        water = wp_naval_aerial_aerial_apply(water, world);
    }
    
    
    
    let shore = lerp(smoothstep(0.0, SHORE_FADE, along * steep), 1.0, share);
    let edge = smoothstep(cut, cut + MASK_SOFT, mask);
    return float4(lerp(bed, water, min(shore, edge)), 1.0);
}



[shader("fragment")]
[[vk::location(0)]] float4 motion(VertexOut wp_input) : SV_Target0 {
    let world = wp_input.world;
    let steep = max(normalize(wp_naval_camera_camera.position - world).y, 0.02);
    let behind = behind_at(int2(wp_input.clip.xy), world, wp_input.depth.x);
    if (cut_away(mask_at(world), wp_input.depth.y, behind, steep)) {
        discard;
    }
    return wp_naval_motion_motion_response(0.3);
}

func wp_array_b7a4d0e81d(a0: float2, a1: float2, a2: float2, a3: float2, a4: float2, a5: float2, a6: float2, a7: float2, a8: float2, a9: float2) -> float2[10] { var a: float2[10] = {a0, a1, a2, a3, a4, a5, a6, a7, a8, a9}; return a; }
func wp_array_3ae58f7b00(a0: uint, a1: uint, a2: uint, a3: uint, a4: uint) -> uint[5] { var a: uint[5] = {a0, a1, a2, a3, a4}; return a; }
func wp_array_6e5ea2a2e1(a0: float4, a1: float4, a2: float4, a3: float4, a4: float4, a5: float4, a6: float4, a7: float4, a8: float4) -> float4[9] { var a: float4[9] = {a0, a1, a2, a3, a4, a5, a6, a7, a8}; return a; }
func wp_array_ef3af5ffeb(a0: float, a1: float, a2: float, a3: float, a4: float) -> float[5] { var a: float[5] = {a0, a1, a2, a3, a4}; return a; }
