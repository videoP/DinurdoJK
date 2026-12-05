// WP04 source candidate, offline assembled before translation.
// 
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
    float4 frames[10];
    float4 clipmap;
    float4 deformation;
    float4 tint;
    float4 reflection;
    float4 base_color;
    float4 appearance;
    float4 transmission;
    float4 shallow_color;
    float4 deep_color;
    float4 ripples;
    float4 underwater_fog;
    float4 underwater;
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
};float mask_led(float distance) { return 0.0; }

[shader("vertex")]
VertexOut vertex(VertexIn wp_input) {
    let world = jka_lake_world(wp_input);
    let drawn = wp_naval_camera_curved(world);
    let to = drawn - wp_naval_camera_camera.position;
    let distance = max(length(to), 1e-3);
    let share = mask_led(distance);
    
    
    
    let rise = max(abs(to.y) / distance, 0.02);
    let over = max(share * COARSE_RISE, lake.sea.x - wp_input.position.y);
    let pull = min(over / rise, select(lake.sea.x <= wp_input.position.y, COARSE_SHARE, 0.5) * distance);
    let pulled = wp_naval_camera_camera.position + to * (1.0 - pull / distance);
    var wp_output: VertexOut = (VertexOut)0;
    wp_output.clip = jka_lake_project(drawn);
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




[[vk::binding(10, 1)]] Texture2D<float4> jka_lake_noise : register(t10, space1);
[[vk::binding(11, 1)]] SamplerState jka_lake_repeat : register(s11, space1);




float3 jka_lake_surface(float2 xz) {
    if (lake.deformation.y < 0.5 || lake.deformation.x <= 0.0) { return float3(0.0); }
    let delta = float3(xz.x - wp_naval_camera_camera.position.x, -wp_naval_camera_camera.position.y, xz.y - wp_naval_camera_camera.position.z);
    let range = length(delta);
    let t = clamp((range - 12.0) / 20.0, 0.0, 1.0);
    let kept = 1.0 - t * t * (3.0 - 2.0 * t);
    if (kept <= 0.0) { return float3(0.0); }
    let fade_slope = (-6.0 * t * (1.0 - t) / 20.0) * delta.xz / max(range, 1e-4);
    
    
    let time = wp_naval_camera_camera.time * lake.deformation.w;
    let first = wp_sample_level(jka_lake_noise, jka_lake_repeat, xz / 32.0 + time * lake.wind.xy * 0.025, 0.0).rgb;
    let second = wp_sample_level(jka_lake_noise, jka_lake_repeat, float2(xz.y, -xz.x) / 40.0 + time * float2(-0.019, 0.031), 0.0).rgb;
    let field = first * 0.6 + float3(second.x, -second.z * 0.8, second.y * 0.8) * 0.4;
    let uv = (xz - lake.mask.xy) * lake.mask.zw;
    let shore = wp_sample_level(lake_mask, mask_sampler, uv, 0.0).r;
    let gain = lake.deformation.x * shore;
    return float3(field.x * kept, field.yz * kept + field.x * fade_slope) * gain;
}

[[vk::binding(12, 1)]] Texture2DArray<float4> jka_lake_planar : register(t12, space1);
[[vk::binding(13, 1)]] SamplerState jka_lake_planar_sampler : register(s13, space1);

float3 jka_lake_reflection(float3 world, float3 up, float3 fallback) {
    if (lake.tint.w <= 0.0) { return fallback; }
    if (lake.reflection.y > 0.5 && lake.reflection.y < 1.5) {
        return jka_lake_ssr(world, up, fallback);
    }
    if (lake.reflection.x < 0.0) { return fallback; }
    
    
    let wp_point = world.xz + up.xz * 0.2;
    let projected = mul(float4(wp_point.x, 0.0, wp_point.y, 1.0), wp_naval_camera_camera.view_projection);
    if (projected.w <= 0.0) { return fallback; }
    let uv = projected.xy / projected.w * float2(0.5, -0.5) + float2(0.5);
    if (any(uv <= float2(0.0)) || any(uv >= float2(1.0))) { return fallback; }
    let reflected = wp_sample_level(jka_lake_planar, jka_lake_planar_sampler, uv, int(lake.reflection.x), 0.0);
    
    return reflected.rgb + fallback * (1.0 - clamp(reflected.a + 1.0, 0.0, 1.0));
}



float3 jka_lake_ssr(float3 world, float3 normal, float3 fallback) {
    let reflected = reflect(normalize(world - wp_naval_camera_camera.position), normal);
    let origin = world + normal * 0.08;
    let forward = -(wp_naval_camera_camera.view * float4(reflected, 0.0)).z >= 0.0;
    let count = clamp(uint(lake.reflection.z), 8u, 32u);
    let reach = max(lake.reflection.w, 1.0);
    var previous = 0.0;
    var previous_delta = -1.0;
    for (var i = 1u; i <= count; i += 1u) {
        let fraction = float(i) / float(count);
        
        
        let near_reach = min(reach, 8.0);
        let near_fraction = min(fraction * 1.5, 1.0);
        let far_fraction = max(fraction * 3.0 - 2.0, 0.0);
        let distance = 0.04 + near_reach * near_fraction * near_fraction
            + (reach - near_reach) * far_fraction;
        let wp_point = origin + reflected * distance;
        if (wp_point.y < -0.1) { break; }
        let clip = mul(float4(wp_point, 1.0), wp_naval_camera_camera.view_projection);
        if (clip.w <= 0.0) { break; }
        let uv = clip.xy / clip.w * float2(0.5, -0.5) + float2(0.5);
        if (any(uv < float2(0.001)) || any(uv > float2(0.999))) { break; }
        let pixel = clamp(int2(uv * wp_naval_camera_camera.viewport.xy), int2(0), int2(wp_naval_camera_camera.viewport.xy) - 1);
        let depth = wp_load(scene_depth, pixel, 0);
        let ray_depth = -(wp_naval_camera_camera.view * float4(wp_point, 1.0)).z;
        let delta = ray_depth - wp_naval_camera_view_depth(depth);
        let crossing = select(forward, delta >= 0.0 && previous_delta < 0.0, delta <= 0.0 && previous_delta > 0.0);
        if (depth > 0.0 && crossing) {
            var lo = previous;
            var hi = distance;
            var hit_uv = uv;
            var hit_delta = abs(delta);
            for (var refine = 0u; refine < 5u; refine += 1u) {
                let mid = (lo + hi) * 0.5;
                let p = origin + reflected * mid;
                let c = mul(float4(p, 1.0), wp_naval_camera_camera.view_projection);
                let u = c.xy / c.w * float2(0.5, -0.5) + float2(0.5);
                let xy = clamp(int2(u * wp_naval_camera_camera.viewport.xy), int2(0), int2(wp_naval_camera_camera.viewport.xy) - 1);
                let d = wp_load(scene_depth, xy, 0);
                let difference = -(wp_naval_camera_camera.view * float4(p, 1.0)).z - wp_naval_camera_view_depth(d);
                if (d > 0.0 && select(forward, difference >= 0.0, difference <= 0.0)) {
                    hi = mid; hit_uv = u; hit_delta = abs(difference);
                }
                else { lo = mid; }
            }
            
            if (hit_delta < 0.15 + distance * 0.03) {
                let xy = clamp(int2(hit_uv * wp_naval_camera_camera.viewport.xy), int2(0), int2(wp_naval_camera_camera.viewport.xy) - 1);
                let edge = min(min(hit_uv.x, 1.0-hit_uv.x), min(hit_uv.y, 1.0-hit_uv.y));
                let confidence = smoothstep(0.0, 0.06, edge) * (1.0 - smoothstep(reach * 0.8, reach, distance));
                return lerp(fallback, wp_load(scene_color, xy, 0).rgb, confidence);
            }
            break;
        }
        previous = distance;
        previous_delta = select(depth <= 0.0, -1.0, delta);
    }
    return fallback;
}

float4 jka_lake_project(float3 world) {
    var clip = mul(float4(world, 1.0), wp_naval_camera_camera.view_projection);
    
    
    
    if (lake.offset.w > 0.5 && clip.w > 0.0) {
        clip.z = max(clip.z, clip.w * 0.000001);
    }
    return clip;
}

float3 jka_lake_world(VertexIn wp_input) {
    
    if (lake.deformation.y < 0.5) { return wp_input.position; }
    let level = uint(wp_input.lake.z);
    let frame = lake.frames[level];
    
    if (wp_input.lake.w > 0.5) {
        return float3(frame.x + wp_input.position.x, 0.0, frame.y + wp_input.position.z);
    }
    let finer = lake.frames[max(level, 1u) - 1u];
    let lattice = wp_input.position.xz * frame.w;
    let inner = max(abs(lattice.x), abs(lattice.y)) <= lake.clipmap.x * 0.25 && level > 0u;
    let index = lattice + select(inner, (finer.xy - frame.xy) * frame.w, float2(0.0));
    let snapped = frame.xy + index * frame.z;
    let reach = max(abs(snapped.x - lake.clipmap.y), abs(snapped.y - lake.clipmap.z))
        / (frame.z * lake.clipmap.x * 0.5);
    let receding = select(level == uint(lake.deformation.z), lake.clipmap.w, 0.0);
    let morph = max(smoothstep(0.6, 0.85, reach), receding);
    let odd = index - floor(index * 0.5) * 2.0;
    let grid = snapped - odd * morph * frame.z;
    return float3(grid.x, jka_lake_surface(grid).x, grid.y);
}

[shader("fragment")]
[[vk::location(0)]] float4 jka_lake_wireframe(VertexOut wp_input) : SV_Target0 {
    if (!jka_water_contains(wp_input.world.xz)) { discard; }
    return float4(0.1, 0.85, 1.0, 1.0);
}





float3 jka_underwater_spectral_transmission(float path, float range) {
    let ratios = float3(38.0 / 7.5, 38.0 / 22.0, 1.0);
    return exp2(-4.321928 * ratios * max(path, 0.0) / max(range, 0.001));
}

float3 jka_underwater_spectral_medium(float3 scene, float3 tint, float path, float visibility, float eye_depth, float darkening) {
    let transmission = jka_underwater_spectral_transmission(path, visibility);
    let downwelling = jka_underwater_spectral_transmission(eye_depth, darkening);
    return scene * transmission + tint * downwelling * (1.0 - transmission);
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
    let displacement = p.strength * (mask * -v);
    let t = phase_time * p.speed;
    let phase0 = frac(t);
    let phase1 = frac(t + 0.5);
    let uv = select(r.input_range_is_0_to_1, base_uv * 2.0 - float2(r.subtract_3_const_b), base_uv);
    let uv0 = ((uv + displacement * (phase0 - 0.5)) + float2(r.sample0_bias)) r.sample0_scale;
    let uv1 = ((uv + displacement * (phase1 - 0.5)) + float2(r.sample1_bias)) r.sample1_scale;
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
    let band = edge_mask * (((1.0 - r) r) * 50.0)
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











float4 ninja_lake_wake(Texture2D<float4> vd, Texture2D<float4> pd, Texture2D<float4> flow_map, SamplerState clamp_sampler, SamplerState wrap_sampler, float2 uv, float2 world_cm, float time) {
    let sim = ninja_river_sim_channels(wp_sample_level(vd, clamp_sampler, uv, 0.0),
        wp_sample_level(pd, clamp_sampler, uv, 0.0), 0.0);
    
    let sim_n = ninja_river_height_normal_level(pd, clamp_sampler, uv, 0.004, -8.0, float4(0.0, 1.0, 0.0, 0.0));
    let p = ninja_lake_flow_params();
    let r = ninja_lake_flow_resolved();
    let phases = ninja_river_flow_phases(ninja_river_flow_base_uv(world_cm, time, p, r), time,
        sim.velocity, sim.density, p, r);
    let raw = ninja_river_flow_raw(flow_map, wrap_sampler, phases);
    
    
    
    
    let divergence_mask = saturate((1.0 - pow(saturate(-sim.divergence), 0.1)) * 4.0);
    let flow = ninja_river_flow_density(raw, sim.density, sim.density, p, r, divergence_mask);
    let foam = ninja_lake_foam_terms(sim, flow.masked.b, sim.density);
    
    
    let speed = length(sim.velocity);
    let rg = pow(flow.raw.rg, float2(0.45)) * 2.0 - float2(1.0);
    let density_mask = saturate(pow(sim.density, p.density_pow));
    let flow_slope = rg * density_mask * (speed * speed * (p.normal_velocity_boost * 0.5));
    
    let slope = sim_n.xy / max(sim_n.z, 1e-3) + flow_slope;
    let length_slope = length(slope);
    let clamped = select(length_slope > 1.0, slope / length_slope, slope);
    return float4(clamped, saturate(foam.x + foam.y), 0.0);
}









float3 ninja_lake_caustics(Texture3D<float4> caustics, SamplerState wrap_sampler, Texture2D<float4> vd, Texture2D<float4> pd, SamplerState clamp_sampler, float2 sim_uv, bool sim_on, float2 bed_cm, float behind_cm, float eye_distance_cm, float time, float2 gx, float2 gy) {
    
    let fade = 1.0 - saturate((eye_distance_cm - 3000.0) / 2000.0);
    if (fade <= 0.0) { return float3(1.0); }
    var velocity = float2(0.0);
    var divergence = 0.0;
    if (sim_on) {
        velocity = wp_sample_level(vd, clamp_sampler, sim_uv, 0.0).rg;
        divergence = wp_sample_level(pd, clamp_sampler, sim_uv, 0.0).g;
    }
    
    let flow_uv = bed_cm * 0.003 + float2(0.1 * divergence);
    
    let shallow = saturate((1.0 - pow(0.1, 0.01)) * abs(behind_cm));
    
    
    let strength = -0.5 * clamp(velocity, float2(-3.0), float2(3.0));
    let phase0 = frac(time);
    let phase1 = frac(time + 0.5);
    let offset = float3(-0.05, 0.0, 1.2) * time;
    let uv0 = (flow_uv + strength * (phase0 - 0.5) + float2(1.0)) * 0.5;
    let uv1 = (flow_uv + strength * (phase1 - 0.5) + float2(1.0)) * 0.5;
    let dx = float3(gx * 0.0015, 0.0);
    let dy = float3(gy * 0.0015, 0.0);
    let a = wp_sample_grad(caustics, wrap_sampler, float3(uv0, 0.0) + offset, dx, dy).rgb;
    let b = wp_sample_grad(caustics, wrap_sampler, float3(uv1, 0.0) + offset, dx, dy).rgb;
    let flow = lerp(a, b, abs((phase0 - 0.5) * 2.0));
    
    let tile = flow * 2.0 + float3(4.0 * divergence);
    return float3(1.0) + max(tile * shallow, float3(-0.1)) * fade;
}





[[vk::binding(14, 1)]] Texture2D<float4> lake_fallback_normal : register(t14, space1);
[[vk::binding(15, 1)]] Texture2DArray<float4> lake_wake_atlas : register(t15, space1);
[[vk::binding(17, 1)]] Texture2D<float4> lake_submerged_scene : register(t17, space1);
[[vk::binding(18, 1)]] Texture2D<float4> lake_submerged_depth : register(t18, space1);


struct JkaNinjaLakeWake {
    float4 window;
    float4 params;
};[[vk::binding(23, 1)]] Texture2D<float4> jka_ninja_lake_vd : register(t23, space1);
[[vk::binding(24, 1)]] Texture2D<float4> jka_ninja_lake_pd : register(t24, space1);
[[vk::binding(25, 1)]] Texture2D<float4> jka_ninja_lake_flow : register(t25, space1);
[[vk::binding(26, 1)]] ConstantBuffer<JkaNinjaLakeWake> jka_ninja_lake : register(b26, space1);
[[vk::binding(27, 1)]] Texture3D<float4> jka_ninja_caustics : register(t27, space1);




float3 jka_lake_ninja_caustics(float3 bed, float3 surface, float2 gx, float2 gy) {
    let bed_cm = float2(bed.x, -bed.z) * 100.0;
    let uv = (bed_cm - jka_ninja_lake.window.xy) * jka_ninja_lake.window.z + float2(0.5);
    let sim_on = jka_ninja_lake.window.w > 0.5 && all(uv > float2(0.0)) && all(uv < float2(1.0));
    return ninja_lake_caustics(jka_ninja_caustics, jka_lake_repeat, jka_ninja_lake_vd, jka_ninja_lake_pd,
        mask_sampler, uv, sim_on, bed_cm, distance(bed, surface) * 100.0,
        distance(wp_naval_camera_camera.position, surface) * 100.0, wp_naval_camera_camera.time, gx * 100.0, gy * 100.0);
}




[[vk::binding(28, 1)]] Texture2D<float4> jka_wake_foam : register(t28, space1);
float jka_lake_host_foam(float2 world) {
    if (jka_ninja_lake.window.w < 0.5) { return 0.0; }
    let cm = float2(world.x, -world.y) * 100.0;
    let uv = (cm - jka_ninja_lake.window.xy) * jka_ninja_lake.window.z + float2(0.5);
    if (any(uv <= float2(0.0)) || any(uv >= float2(1.0))) { return 0.0; }
    let amount = wp_sample_level(jka_wake_foam, mask_sampler, uv, 0.0).r;
    if (amount <= 0.01) { return 0.0; }
    return jka_host_foam_coverage(cm, amount, wp_naval_camera_camera.time);
}



float jka_host_foam_coverage(float2 cm, float amount, float t) {
    let n1 = wp_naval_ocean_noise_value_noise(cm * 0.022 + float2(t * 0.11, t * 0.07), 71u);
    let n2 = wp_naval_ocean_noise_value_noise(cm * 0.061 - float2(t * 0.19, 0.0), 72u);
    let n3 = wp_naval_ocean_noise_value_noise(cm * 0.16 + float2(0.0, t * 0.3), 73u);
    let n = saturate((n1 * 0.5 + n2 * 0.33 + n3 * 0.17 - 0.5) * 2.6 + 0.5);
    let threshold = 1.0 - saturate(amount * 1.15);
    
    let cover = smoothstep(threshold - 0.1, threshold + 0.1, n) * smoothstep(0.02, 0.15, amount);
    let bubbles = wp_naval_ocean_noise_value_noise(cm * 0.45 + float2(t * 0.5, -t * 0.4), 74u);
    return cover * lerp(0.72, 0.96, bubbles) * lerp(0.8, 1.0, saturate(amount));
}



float4 jka_lake_ninja_wake(float2 world) {
    if (jka_ninja_lake.window.w < 0.5) { return float4(0.0); }
    
    let cm = float2(world.x, -world.y) * 100.0;
    let uv = (cm - jka_ninja_lake.window.xy) * jka_ninja_lake.window.z + float2(0.5);
    if (any(uv <= float2(0.0)) || any(uv >= float2(1.0))) { return float4(0.0); }
    let w = ninja_lake_wake(jka_ninja_lake_vd, jka_ninja_lake_pd, jka_ninja_lake_flow,
        mask_sampler, jka_lake_repeat, uv, cm, wp_naval_camera_camera.time);
    
    let edge = min(min(uv.x, 1.0 - uv.x), min(uv.y, 1.0 - uv.y));
    let fade = smoothstep(0.0, 0.1, edge);
    return float4(w.x, -w.y, w.z, 0.0) * fade;
}

float2 lake_wake(float2 world) {
    if (lake.ripples.w < 0.0) { return float2(0.0); }
    let ripple_uv = (world-lake.ripples.xy)*lake.ripples.z;
    if (any(ripple_uv <= float2(0.0)) || any(ripple_uv >= float2(1.0))) { return float2(0.0); }
    let edge = min(min(ripple_uv.x,1.0-ripple_uv.x),min(ripple_uv.y,1.0-ripple_uv.y));
    return wp_sample_level(lake_wake_atlas, mask_sampler, ripple_uv, int(lake.ripples.w), 0.0).rg
        * smoothstep(0.0,0.08,edge);
}





float4 lake_underwater(VertexOut wp_input, float3 up, float3 view) {
    let normal = -up;
    let facing = max(dot(normal, view), 0.00002);
    var fresnel = 0.02 + 0.98 * pow(1.0 - facing, 5.0);
    
    if (1.333 * 1.333 * (1.0 - facing * facing) > 1.0) { fresnel = 1.0; }
    let size = int2(wp_dims(lake_submerged_scene));
    let uv = wp_input.clip.xy / float2(size);
    let pixel = clamp(int2(wp_input.clip.xy), int2(0), size - 1);
    let receiver_depth = wp_load(lake_submerged_depth, pixel, 0).r;
    let units = max(lake.underwater.z, 0.001);
    let thickness = max(receiver_depth / units - wp_input.depth.x, 0.0);
    let edge = smoothstep(0.0, 0.06, min(min(uv.x, uv.y), min(1.0-uv.x, 1.0-uv.y)));
    let tilt = normal - float3(0.0, -1.0, 0.0);
    let screen_normal = (mul(float4(tilt, 0.0), wp_naval_camera_camera.view_projection)).xy * float2(1.0, -1.0);
    let offset = clamp(screen_normal, float2(-1.0), float2(1.0))
        * lake.transmission.y * edge * min(thickness / 1.6, 1.0);
    let shifted = clamp(int2((uv + offset) * float2(size)), int2(0), size - 1);
    let shifted_depth = wp_load(lake_submerged_depth, shifted, 0).r;
    let ndc = (float2(shifted) + 0.5) / float2(size)
        * float2(2.0, -2.0) + float2(-1.0, 1.0);
    let near_h = mul(float4(ndc, 1.0, 1.0), wp_naval_camera_camera.inverse_view_projection);
    let ray = normalize(near_h.xyz / near_h.w - wp_naval_camera_camera.position);
    let axis = max(-(wp_naval_camera_camera.view * float4(ray, 0.0)).z, 0.001);
    let hit = wp_naval_camera_camera.position + ray * (shifted_depth / units / axis);
    
    let valid = shifted_depth >= 999999.0 || hit.y > wp_input.world.y;
    let transmitted = wp_load(lake_submerged_scene, select(valid, shifted, pixel), 0).rgb;
    let direction = reflect(-view, normal);
    
    
    let reflection = wp_naval_ocean_sky_environment_env_radiance(sky_atlas, sky_sampler, sky_env, direction,
        clamp(lake.appearance.x, 0.08, 1.0)) * jka_water_sky_admission(wp_input.world.xz);
    
    let attenuation = jka_underwater_spectral_transmission(
        length(wp_input.world-wp_naval_camera_camera.position), max(lake.underwater_fog.w, 0.025));
    let ambient = lake.underwater_fog.rgb * jka_underwater_spectral_transmission(
        max(wp_input.world.y-wp_naval_camera_camera.position.y, 0.0), max(lake.underwater.y, 0.025));
    return float4(transmitted * (1.0-fresnel)
        + (reflection * attenuation + ambient * (1.0-attenuation)) * fresnel, 1.0);
}


























[[vk::binding(19, 1)]] Texture2DArray<float4> source_water_frames : register(t19, space1);




static const float SOURCE_WATER_CANAL_TILE_M = 3.2;
static const float SOURCE_WATER_COAST_TILE_M = 19.2;

bool source_water_coast() { return lake.appearance.y > 0.5; }



float2 source_water_amounts() {
    let authored = select(source_water_coast(), float2(0.5, 0.25), float2(2.1, 0.3));
    return authored * (lake.transmission.y / 0.026);
}



float3 source_water_coast_sample(float2 uv, float2 gx, float2 gy, bool loaded) {
    if (loaded) {
        let layer = wp_layers(source_water_frames) - 1u;
        return wp_sample_grad(source_water_frames, jka_lake_repeat, uv, layer, gx, gy).rgb;
    }
    return wp_sample_grad(lake_fallback_normal, jka_lake_repeat, uv, gx, gy).rgb;
}




float3 source_water_normal(float2 world, bool beneath, float2 ninja) {
    let oriented = lake.wind.w > 0.5;
    let dir = lake.wind.xy;
    let local = select(oriented, float2(dot(world, dir), dot(world, float2(-dir.y, dir.x))), world);
    let lx = ddx(local);
    let ly = ddy(local);
    let t = wp_naval_camera_camera.time * lake.deformation.w;
    var n: float3 = (float3)0;
    let loaded = wp_dims(source_water_frames).x > 1u;
    if (loaded && !source_water_coast()) {
        
        
        let uv = local / SOURCE_WATER_CANAL_TILE_M + float2(0.70710678, 0.70710678) * (0.05 * t);
        let frames = max(wp_layers(source_water_frames), 2u) - 1u;
        let frame = uint(floor(t * 30.0)) % frames;
        n = wp_sample_grad(source_water_frames, jka_lake_repeat, uv, frame, lx / SOURCE_WATER_CANAL_TILE_M, ly / SOURCE_WATER_CANAL_TILE_M).rgb * 2.0 - 1.0;
    } else {
        
        
        let tc = local / SOURCE_WATER_COAST_TILE_M;
        let gx = lx / SOURCE_WATER_COAST_TILE_M;
        let gy = ly / SOURCE_WATER_COAST_TILE_M;
        let f45 = float2(tc.x + tc.y, tc.y - tc.x);
        let scroll = select(beneath, float2(0.70710678, 0.70710678) * 0.05, float2(0.90630779, 0.42261826) * 0.02);
        let n0 = source_water_coast_sample(tc + scroll * t, gx, gy, loaded);
        let n1 = source_water_coast_sample(f45 * 0.1 + float2(0.01, 0.01) * t,
            float2(gx.x + gx.y, gx.y - gx.x) * 0.1, float2(gy.x + gy.y, gy.y - gy.x) * 0.1, loaded);
        let n2 = source_water_coast_sample(float2(tc.y, tc.x) * 0.45 + float2(-0.025, 0.025) * t,
            gx.yx * 0.45, gy.yx * 0.45, loaded);
        n = 0.33 * (n0 + n1 + n2) * 2.0 - 1.0;
    }
    if (oriented) {
        n = float3(dir.x * n.x - dir.y * n.y, dir.y * n.x + dir.x * n.y, n.z);
    }
    
    let relief = jka_lake_surface(world).yz;
    let wake = lake_wake(world) + ninja;
    return float3(n.xy - relief + wake, n.z);
}



float source_water_fog(float below, float3 ray) {
    let path = below * length(ray) / max(abs(ray.y), 1e-3);
    return saturate(path / max(lake.transmission.w, 0.001));
}









float3 source_water_fog_mix(float t) {
    let c = lake.deep_color.rgb;
    let peak = max(max(c.r, c.g), max(c.b, 1e-4));
    let rate = float3(1.0) + 4.0 * (float3(1.0) - saturate(c / peak));
    return float3(1.0) - exp2(-4.321928 * max(t, 0.0) * rate);
}







float source_water_open_shelf(bool open) {
    return select(open && jka_boundary.shelf.w > 0.0, 1.0, 0.0);
}

float3 source_water_reflection(float3 world, float3 up, float2 offset, float3 fallback) {
    
    if (lake.reflection.y > 1.5 && lake.reflection.x >= 0.0) {
        let projected = mul(float4(world.x, 0.0, world.z, 1.0), wp_naval_camera_camera.view_projection);
        if (projected.w <= 0.0) { return fallback; }
        let uv = clamp(projected.xy / projected.w * float2(0.5, -0.5) + float2(0.5) + offset,
            float2(0.001), float2(0.999));
        let reflected = wp_sample_level(jka_lake_planar, jka_lake_planar_sampler, uv, int(lake.reflection.x), 0.0);
        return reflected.rgb + fallback * (1.0 - clamp(reflected.a + 1.0, 0.0, 1.0));
    }
    return jka_lake_reflection(world, up, fallback);
}





float4 source_water_beneath(VertexOut wp_input, float3 n) {
    let size = int2(wp_dims(scene_depth));
    let pixel = clamp(int2(wp_input.clip.xy), int2(0), size - 1);
    
    let amount = select(source_water_coast(), 1.0, 0.5) * (lake.transmission.y / 0.026);
    let uv = wp_input.clip.xy / float2(size);
    let shifted = clamp(int2(clamp(uv + n.xy * amount, float2(0.0), float2(1.0))
        * float2(size)), int2(0), size - 1);
    
    
    
    
    var refract_pixel = pixel;
    let depth = wp_load(scene_depth, shifted, 0);
    if (depth <= 0.0) {
        refract_pixel = shifted;
    } else {
        let ndc = (float2(shifted) + 0.5) / float2(size)
            * float2(2.0, -2.0) + float2(-1.0, 1.0);
        let hit_h = mul(float4(ndc, depth, 1.0), wp_naval_camera_camera.inverse_view_projection);
        if (hit_h.y / hit_h.w > wp_input.world.y) { refract_pixel = shifted; }
    }
    
    
    
    return float4(wp_load(scene_color, refract_pixel, 0).rgb, 1.0);
}

[shader("fragment")]
[[vk::location(0)]] float4 jka_source_water_fragment(VertexOut wp_input) : SV_Target0 {
    if (!jka_water_contains(wp_input.world.xz)) { discard; }
    let below = wp_naval_camera_camera.position.y < wp_input.world.y;
    let source_beneath = lake.underwater.x > 1.5 && below;
    
    var ninja = jka_lake_ninja_wake(wp_input.world.xz);
    ninja.z = max(ninja.z, jka_lake_host_foam(wp_input.world.xz));
    
    let caustic_gx = ddx(wp_input.world.xz);
    let caustic_gy = ddy(wp_input.world.xz);
    let n = source_water_normal(wp_input.world.xz, source_beneath, ninja.xy);
    if (source_beneath) {
        return source_water_beneath(wp_input, n);
    }
    let up = normalize(float3(n.x, n.z, n.y));
    let view = normalize(wp_naval_camera_camera.position - wp_input.world);
    
    if (lake.underwater.x > 0.5 && below) {
        return lake_underwater(wp_input, up, view);
    }
    let size = int2(wp_dims(scene_depth));
    let pixel = clamp(int2(wp_input.clip.xy), int2(0), size - 1);
    let behind = behind_at(pixel, wp_input.world, wp_input.depth.x);
    
    
    let shelf = source_water_open_shelf(behind.open);
    let shelf_path = jka_boundary.shelf.w / max(abs(normalize(wp_input.world - wp_naval_camera_camera.position).y), 1e-3)
        / max(lake.transmission.w, 0.001);
    let fog_unwarped = lerp(select(behind.open, 1.0, saturate(max(behind.in_front, 0.0) / max(lake.transmission.w, 0.001))), saturate(shelf_path), shelf);
    
    let amounts = source_water_amounts() * fog_unwarped;
    let scale = amounts.x;
    let uv = wp_input.clip.xy / float2(size);
    
    let refract_uv = clamp(uv + n.xy * scale, float2(0.0), float2(1.0));
    let shifted = clamp(int2(refract_uv * float2(size)), int2(0), size - 1);
    var refract_pixel = pixel;
    var fog = fog_unwarped;
    var fog_color_mix = select(behind.open, float3(1.0), source_water_fog_mix(max(behind.in_front, 0.0) / max(lake.transmission.w, 0.001)));
    let depth = wp_load(scene_depth, shifted, 0);
    if (depth <= 0.0) {
        refract_pixel = shifted;
        fog = 1.0;
        fog_color_mix = float3(1.0);
    } else {
        let ndc = (float2(shifted) + 0.5) / float2(size)
            * float2(2.0, -2.0) + float2(-1.0, 1.0);
        let hit_h = mul(float4(ndc, depth, 1.0), wp_naval_camera_camera.inverse_view_projection);
        let hit = hit_h.xyz / hit_h.w;
        let across = hit.xz - wp_naval_camera_camera.position.xz;
        let below = wp_input.world.y - (hit.y + wp_naval_camera_camera.curvature * dot(across, across));
        if (below > 0.0) {
            refract_pixel = shifted;
            fog = source_water_fog(below, hit - wp_naval_camera_camera.position);
            fog_color_mix = source_water_fog_mix(
                below * length(hit - wp_naval_camera_camera.position) / max(abs(hit.y - wp_naval_camera_camera.position.y), 1e-3)
                    / max(lake.transmission.w, 0.001));
        }
    }
    if (shelf > 0.0) {
        fog = saturate(shelf_path);
        fog_color_mix = source_water_fog_mix(shelf_path);
    }
    var refraction = lerp(wp_load(scene_color, refract_pixel, 0).rgb, jka_boundary.shelf.rgb, shelf);
    
    
    if (lake.appearance.z > 0.5 && !behind.open) {
        let bed_depth = wp_load(scene_depth, refract_pixel, 0);
        if (bed_depth > 0.0) {
            let bed_ndc = (float2(refract_pixel) + 0.5) / float2(size)
                * float2(2.0, -2.0) + float2(-1.0, 1.0);
            let bed_h = mul(float4(bed_ndc, bed_depth, 1.0), wp_naval_camera_camera.inverse_view_projection);
            let bed = bed_h.xyz / bed_h.w;
            if (bed.y < wp_input.world.y) {
                refraction *= jka_lake_ninja_caustics(bed, wp_input.world, caustic_gx, caustic_gy);
            }
        }
    }
    refraction = lerp(refraction, lake.deep_color.rgb, fog_color_mix);

    let sky_dir = reflect(-view, up);
    let sky = wp_naval_ocean_sky_environment_env_radiance(sky_atlas, sky_sampler, sky_env,
        normalize(float3(sky_dir.x, max(sky_dir.y, 0.0), sky_dir.z)),
        clamp(lake.appearance.x, 0.08, 1.0)) * jka_water_sky_admission(wp_input.world.xz);
    
    
    let start = lake.underwater.w;
    let distance = length(wp_naval_camera_camera.position - wp_input.world);
    let cheap = select(start > 0.0, saturate((distance - start) / max(start * 0.5, 1e-3)), 0.0);
    var reflection = sky;
    if (cheap < 1.0) {
        reflection = source_water_reflection(wp_input.world, up,
            float2(n.x, -n.y) * amounts.y, sky);
    }

    
    
    let n_dot_v = saturate(dot(view, float3(n.x, n.z, n.y)));
    let grazing = pow(1.0 - n_dot_v, 5.0);
    let fresnel = grazing * saturate((fog - 0.05) * 20.0);
    var water = lerp(refraction, reflection, fresnel);
    if (cheap > 0.0) {
        
        
        
        
        let alpha = saturate(grazing + cheap) * saturate((fog_unwarped - 0.05) * 20.0);
        water = lerp(water, lerp(refraction, sky, alpha), cheap);
    }
    
    
    
    
    if (ninja.z > 0.0) {
        let sun_direction = sky_env.light_direction;
        let sun_intensity = sky_env.light_intensity;
        let sun_radiance = sky_env.light_color * sun_intensity;
        let shadow = wp_naval_shadow_water_sun_shadow(wp_input.world, min(uint(lake.wind.w), SHADOW_QUALITY))
            * wp_naval_clouds_shadow_cloud_shadow(cloud_map, cloud_sampler, cloud_params, wp_input.world);
        let lit = lerp(1.0, shadow, clamp(sun_intensity / 2.0, 0.0, 1.0));
        let admission = jka_water_sky_admission(wp_input.world.xz);
        let daylight = wp_naval_ocean_sky_environment_env_irradiance(sky_atlas, sky_sampler, sky_env, float3(0.0, 1.0, 0.0)) * admission;
        let foam_light = (daylight + sun_radiance * max(dot(up, sun_direction), 0.0) * lit) * (1.0 / PI);
        water = lerp(water, foam_light, saturate(ninja.z));
    }
    if (lake.offset.z > 0.5) { water = wp_naval_aerial_aerial_apply(water, wp_input.world); }
    return float4(water, 1.0);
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

func wp_array_b7a4d0e81d(a0: float2, a1: float2, a2: float2, a3: float2, a4: float2, a5: float2, a6: float2, a7: float2, a8: float2, a9: float2) -> float2[10] { var a: float2[10] = {a0, a1, a2, a3, a4, a5, a6, a7, a8, a9}; return a; }
func wp_array_3ae58f7b00(a0: uint, a1: uint, a2: uint, a3: uint, a4: uint) -> uint[5] { var a: uint[5] = {a0, a1, a2, a3, a4}; return a; }
func wp_array_6e5ea2a2e1(a0: float4, a1: float4, a2: float4, a3: float4, a4: float4, a5: float4, a6: float4, a7: float4, a8: float4) -> float4[9] { var a: float4[9] = {a0, a1, a2, a3, a4, a5, a6, a7, a8}; return a; }
func wp_array_ef3af5ffeb(a0: float, a1: float, a2: float, a3: float, a4: float) -> float[5] { var a: float[5] = {a0, a1, a2, a3, a4}; return a; }
