// WP04 source candidate, offline assembled before translation.
// Dependency-expanded declaration candidate; not exact live host composition
#include "../translated/wp04_compat.slang"








static const float wp_naval_ocean_spray_haze_PI = 3.141592653589793;

static const float wp_naval_ocean_spray_haze_SPRAY_ASYMMETRY = 0.75;

static const float wp_naval_ocean_spray_haze_SPRAY_SKY_SHARE = 0.55;
#include "djk_shared/atmosphere__wp_naval_ocean_spray_haze_spray_column_5e2ad802f854.slang"
#include "djk_shared/water__wp_naval_ocean_noise_noise_hash_79c5fb5abe11.slang"

uint wp_naval_ocean_noise_noise_seed(uint seed) {
    return seed * 0x9e3779b9u;
}
#include "djk_shared/water__wp_naval_ocean_noise_value_noise_4ff0aeab6ac5.slang"
#include "djk_shared/water__wp_naval_ocean_waves_WaveUniforms_48fe4a444ce3.slang"
#include "djk_shared/helpers__declarations_31d791f6f38b.slang"

static const float wp_naval_ocean_waves_PI = 3.141592653589793;
static const uint wp_naval_ocean_waves_GROUP_SEED = 101u;
static const float wp_naval_ocean_waves_GROUP_EDGE = 0.06;

static const float wp_naval_ocean_waves_OLDEST = 6.0;

static const int wp_naval_ocean_waves_INVERSION_STEPS = 6;
static const float wp_naval_ocean_waves_INVERSION_DAMPING = 0.7;
#include "djk_shared/water__wp_naval_ocean_waves_field_uv_725645cc83fa.slang"
static const uint wp_naval_ocean_waves_SCATTER_SEED = 211u;
static const float wp_naval_ocean_waves_SCATTER_FLOOR = 0.02;
#include "djk_shared/water__wp_naval_ocean_waves_Scatter_d4360ec9dea8.slang"
#include "djk_shared/water__wp_naval_ocean_waves_scatter_95f14e565a9e.slang"
#include "djk_shared/water__wp_naval_ocean_waves_Copies_c613f5d6c2e5.slang"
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
#include "djk_shared/water__wp_naval_ocean_waves_shore_inside_50c1314d0d7e.slang"
#include "djk_shared/water__wp_naval_ocean_sky_environment_SkyEnvironment_a68f4d5b9ef2.slang"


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
#include "djk_shared/water__wp_naval_ocean_sky_environment_CUBEUV_MIN_TILE_SIZE_f9d6fb2a706a.slang"



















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
#include "djk_shared/shadows__wp_naval_shadow_Shadows_5dbf3c31842b.slang"
static const int wp_naval_shadow_SUN_OCCLUDER_SIZE = 256;


static const float wp_naval_shadow_SHADOW_EDGE_START = 0.9;
static const float wp_naval_shadow_SHADOW_EDGE_END = 0.98;
#include "djk_shared/shadows__wp_naval_shadow_shadows_enabled_a272ded7fc43.slang"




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
#include "djk_shared/atmosphere__wp_naval_aerial_volume_AerialSample_b68794d8c51e.slang"
#include "djk_shared/interface__wp_naval_camera_Camera_2467e58af6fc.slang"
#include "djk_shared/interface__wp_naval_camera_curved_257ac5ea1b96.slang"






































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
#include "djk_shared/helpers__declarations_8bef2276b0df.slang"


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
#include "djk_shared/helpers__wp_array_6e5ea2a2e1_97ce708b6825.slang"
