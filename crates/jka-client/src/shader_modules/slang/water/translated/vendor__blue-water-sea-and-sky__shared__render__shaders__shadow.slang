// WP04 translated source fragment: vendor/blue-water-sea-and-sky/shared/render/shaders/shadow.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.


struct ShadowMap {
    float4x4 matrix;
    float4 params;
    float4 state;
    float4 hulls;
};static const uint SHADOW_MAPS = 8u;
static const uint SHADOW_LAND_FIRST = 5u;



static const let SHADOW_ORDER = wp_array_3ae58f7b00(0u, 2u, 1u, 3u, 4u);
static const uint SHADOW_HELD = 3u;

struct Shadows {
    ShadowMap maps[8];
    float4 focus;
    float4 settings;
    float4 toward_light;
    float4 seam;
};[[vk::binding(1, 0)]] ConstantBuffer<Shadows> shadows : register(b1, space0);


[[vk::binding(2, 0)]] Texture2DArray<float> shadow_cascades : register(t2, space0);
[[vk::binding(3, 0)]] Texture2D<float> shadow_wide : register(t3, space0);

[[vk::binding(4, 0)]] SamplerComparisonState shadow_sampler : register(s4, space0);


struct SunOccluders {
    float4 axis_u;
    float4 axis_v;
    float4 axis_d;
    float4 params;
};[[vk::binding(8, 0)]] StructuredBuffer<uint> sun_occluder_texels : register(t8, space0);
[[vk::binding(9, 0)]] ConstantBuffer<SunOccluders> sun_occluders : register(b9, space0);
static const int SUN_OCCLUDER_SIZE = 256;


static const float SHADOW_EDGE_START = 0.9;
static const float SHADOW_EDGE_END = 0.98;

bool shadows_enabled() {
    return shadows.settings.z > 0.5;
}


bool shadow_land_on() {
    return shadows.settings.w > 0.5;
}


float3 shadow_light_direction() {
    return shadows.toward_light.xyz;
}



float3 shadow_coord(uint index, float3 position, float3 normal) {
    let map = shadows.maps[index];
    let projected = mul(float4(position + normal * map.params.z, 1.0), map.matrix);
    let coord = projected.xyz / projected.w;
    return float3(coord.xy, coord.z + map.params.w);
}




static const float SHADOW_FILTER_SCALE = 1.5;

float shadow_bspline(float x) {
    let a = abs(x);
    if (a < 1.0) {
        return (4.0 - 6.0 * a * a + 3.0 * a * a * a) / 6.0;
    }
    let b = max(2.0 - a, 0.0);
    return b * b * b / 6.0;
}



float shadow_filter_combine(float4 gathers[9], float2 f) {
    var g = gathers;
    var wx: float[6] = (float[6])0;
    var wy: float[6] = (float[6])0;
    var sx = 0.0;
    var sy = 0.0;
    for (var k = 0; k < 6; k++) {
        wx[k] = shadow_bspline((float(k) - 2.0 - f.x) / SHADOW_FILTER_SCALE);
        wy[k] = shadow_bspline((float(k) - 2.0 - f.y) / SHADOW_FILTER_SCALE);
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

float shadow_filter_wide(float3 coord, float size) {
    let p = coord.xy * size - 0.5;
    let base = floor(p);
    let uv = (base + 1.0) / size;
    let z = coord.z;
    return shadow_filter_combine(wp_array_6e5ea2a2e1(
        textureGatherCompare(shadow_wide, shadow_sampler, uv, z, int2(-2, -2)),
        textureGatherCompare(shadow_wide, shadow_sampler, uv, z, int2(0, -2)),
        textureGatherCompare(shadow_wide, shadow_sampler, uv, z, int2(2, -2)),
        textureGatherCompare(shadow_wide, shadow_sampler, uv, z, int2(-2, 0)),
        textureGatherCompare(shadow_wide, shadow_sampler, uv, z, int2(0, 0)),
        textureGatherCompare(shadow_wide, shadow_sampler, uv, z, int2(2, 0)),
        textureGatherCompare(shadow_wide, shadow_sampler, uv, z, int2(-2, 2)),
        textureGatherCompare(shadow_wide, shadow_sampler, uv, z, int2(0, 2)),
        textureGatherCompare(shadow_wide, shadow_sampler, uv, z, int2(2, 2)),
    ), p - base);
}

float shadow_filter_cascade(int layer, float3 coord, float size) {
    let p = coord.xy * size - 0.5;
    let base = floor(p);
    let uv = (base + 1.0) / size;
    let z = coord.z;
    return shadow_filter_combine(wp_array_6e5ea2a2e1(
        textureGatherCompare(shadow_cascades, shadow_sampler, uv, layer, z, int2(-2, -2)),
        textureGatherCompare(shadow_cascades, shadow_sampler, uv, layer, z, int2(0, -2)),
        textureGatherCompare(shadow_cascades, shadow_sampler, uv, layer, z, int2(2, -2)),
        textureGatherCompare(shadow_cascades, shadow_sampler, uv, layer, z, int2(-2, 0)),
        textureGatherCompare(shadow_cascades, shadow_sampler, uv, layer, z, int2(0, 0)),
        textureGatherCompare(shadow_cascades, shadow_sampler, uv, layer, z, int2(2, 0)),
        textureGatherCompare(shadow_cascades, shadow_sampler, uv, layer, z, int2(-2, 2)),
        textureGatherCompare(shadow_cascades, shadow_sampler, uv, layer, z, int2(0, 2)),
        textureGatherCompare(shadow_cascades, shadow_sampler, uv, layer, z, int2(2, 2)),
    ), p - base);
}



float shadow_compare(uint index, float3 coord, bool soft) {
    let size = shadows.maps[index].params.x;
    if (index == 1u) {
        if (soft) {
            return shadow_filter_wide(coord, size);
        }
        return wp_compare_level(shadow_wide, shadow_sampler, coord.xy, coord.z);
    }
    let layer = select(index == 0u, 0, int(index) - 1);
    if (soft) {
        return shadow_filter_cascade(layer, coord, size);
    }
    return wp_compare_level(shadow_cascades, shadow_sampler, coord.xy, layer, coord.z);
}




float shadow_map_visibility(uint index, float3 position, float3 normal) {
    let coord = shadow_coord(index, position, normal);
    if (any(coord.xy < float2(0.0)) || any(coord.xy > float2(1.0)) || coord.z > 1.0) {
        return 1.0;
    }
    let filtered = shadow_compare(index, coord, shadows.settings.y > 0.5);
    return lerp(1.0, filtered, shadows.settings.x);
}




float shadow_cover(uint index, float3 position) {
    let projected = shadows.maps[index].mul(float4(position, 1.0), matrix);
    let coord = projected.xyz / projected.w;
    let edge = max(abs(coord.x - 0.5), abs(coord.y - 0.5)) * 2.0;
    let depth = select(coord.z >= 0.0 && coord.z <= 1.0, 1.0, 0.0);
    var cover = (1.0 - smoothstep(SHADOW_EDGE_START, SHADOW_EDGE_END, edge)) * depth;
    if (index == 0u) {
        cover *= 1.0 - smoothstep(0.0, 1.0, dot(shadows.seam.xyz, position) + shadows.seam.w);
    }
    return cover;
}




float shadow_near_share(float3 position) {
    return shadow_cover(0u, position) * shadows.maps[0].state.x;
}



float occluder_half(uint bits) {
    let magnitude = bits & 0x7fffu;
    return select(magnitude < 0x400u, 0.0, asfloat((magnitude + 0x1c000u) << 13u));
}



float occluder_texel(int x, int y, float depth) {
    let index = clamp(y, 0, SUN_OCCLUDER_SIZE - 1) * SUN_OCCLUDER_SIZE + clamp(x, 0, SUN_OCCLUDER_SIZE - 1);
    let pair = sun_occluder_texels[SUN_OCCLUDER_SIZE * SUN_OCCLUDER_SIZE + index / 2];
    let optical = occluder_half(select((index & 1) == 1, pair >> 16u, pair & 0xffffu));
    
    if (optical <= 0.0) {
        return 1.0;
    }
    let span = sun_occluder_texels[index];
    let front = sun_occluders.params.x - occluder_half(span & 0xffffu);
    let back = sun_occluders.params.y + occluder_half(span >> 16u);
    let share = clamp((depth - front) / max(back - front, 1.0), 0.0, 1.0);
    return exp(-optical * share);
}



float occluder_transmittance(float3 position) {
    if (sun_occluders.params.w < 0.5) {
        return 1.0;
    }
    let uv = float2(dot(position, sun_occluders.axis_u.xyz) + sun_occluders.axis_u.w,
        dot(position, sun_occluders.axis_v.xyz) + sun_occluders.axis_v.w);
    let edge = min(min(uv.x, 1.0 - uv.x), min(uv.y, 1.0 - uv.y));
    if (edge <= 0.0) {
        return 1.0;
    }
    let depth = dot(position, sun_occluders.axis_d.xyz) + sun_occluders.axis_d.w;
    let p = uv * float(SUN_OCCLUDER_SIZE) - 0.5;
    let base = int2(floor(p));
    let f = p - floor(p);
    let top = lerp(occluder_texel(base.x, base.y, depth), occluder_texel(base.x + 1, base.y, depth), f.x);
    let bottom = lerp(occluder_texel(base.x, base.y + 1, depth), occluder_texel(base.x + 1, base.y + 1, depth), f.x);
    
    return lerp(1.0, lerp(top, bottom, f.y), clamp(edge * 32.0, 0.0, 1.0) * shadows.settings.x);
}






float sun_shadow(float3 position, float3 normal) {
    if (!shadows_enabled()) {
        return 1.0;
    }
    return sun_shadow_maps(position, normal) * occluder_transmittance(position);
}



float sun_shadow_maps(float3 position, float3 normal) {
    if (!shadows_enabled()) {
        return 1.0;
    }
    
    var weights = wp_array_ef3af5ffeb(0.0, 0.0, 0.0, 0.0, 0.0);
    var rest = 1.0;
    var beyond = 1.0;
    for (var k = 0u; k < 5u; k++) {
        let i = SHADOW_ORDER[k];
        let share = shadow_cover(i, position) * shadows.maps[i].state.x;
        weights[k] = rest * share;
        rest *= 1.0 - share;
        if (k + 1u == SHADOW_HELD) {
            beyond = rest;
        }
    }
    
    
    var held = 0.0;
    var outside = rest;
    for (var k = 0u; k < 5u; k++) {
        if (weights[k] > 0.0) {
            let part = weights[k] * shadow_map_visibility(SHADOW_ORDER[k], position, normal);
            if (k < SHADOW_HELD) {
                held += part;
            } else {
                outside += part;
            }
        }
    }
    
    
    if (beyond > 0.0 && shadow_land_on()) {
        outside = min(outside, beyond * shadow_land(position, normal));
    }
    return held + outside;
}






float shadow_land_compare(uint index, float3 coord) {
    let layer = int(index) - 1;
    let d = 0.5 * shadows.maps[index].params.y;
    let z = coord.z;
    return 0.25 * (wp_compare_level(shadow_cascades, shadow_sampler, coord.xy + float2(-d, -d), layer, z)
        + wp_compare_level(shadow_cascades, shadow_sampler, coord.xy + float2(d, -d), layer, z)
        + wp_compare_level(shadow_cascades, shadow_sampler, coord.xy + float2(-d, d), layer, z)
        + wp_compare_level(shadow_cascades, shadow_sampler, coord.xy + float2(d, d), layer, z));
}



float shadow_land_visibility(uint index, float3 position, float3 normal) {
    let coord = shadow_coord(index, position, normal);
    if (any(coord.xy < float2(0.0)) || any(coord.xy > float2(1.0)) || coord.z > 1.0) {
        return 1.0;
    }
    var filtered: float = (float)0;
    if (shadows.settings.y > 0.5) {
        filtered = shadow_land_compare(index, coord);
    } else {
        filtered = wp_compare_level(shadow_cascades, shadow_sampler, coord.xy, int(index) - 1, coord.z);
    }
    return lerp(1.0, filtered, shadows.settings.x);
}



float shadow_land(float3 position, float3 normal) {
    var rest = 1.0;
    var result = 0.0;
    for (var i = SHADOW_LAND_FIRST; i < SHADOW_MAPS; i++) {
        if (shadows.maps[i].state.x < 0.5) {
            continue;
        }
        let share = shadow_cover(i, position);
        if (share > 0.0) {
            result += rest * share * shadow_land_visibility(i, position, normal);
            rest *= 1.0 - share;
            if (rest <= 0.0) {
                break;
            }
        }
    }
    return result + rest;
}




float shadow_land_share(float3 position) {
    if (!shadows_enabled() || !shadow_land_on()) {
        return 0.0;
    }
    var beyond = 1.0;
    for (var k = 0u; k < SHADOW_HELD; k++) {
        let i = SHADOW_ORDER[k];
        beyond *= 1.0 - shadow_cover(i, position) * shadows.maps[i].state.x;
    }
    var rest = 1.0;
    for (var i = SHADOW_LAND_FIRST; i < SHADOW_MAPS; i++) {
        if (shadows.maps[i].state.x > 0.5) {
            rest *= 1.0 - shadow_cover(i, position);
        }
    }
    return beyond * (1.0 - rest);
}




float water_shadow_map(uint index, float3 position, bool soft) {
    let coord = shadow_coord(index, position, float3(0.0, 1.0, 0.0));
    if (any(coord < float3(0.0)) || any(coord > float3(1.0))) {
        return 1.0;
    }
    if (shadows.maps[index].hulls.z > 0.5) {
        return lerp(1.0, water_view_shadow(index, coord), shadows.settings.x);
    }
    return lerp(1.0, shadow_compare(index, coord, soft), shadows.settings.x);
}








float water_view_shadow(uint index, float3 coord) {
    let map = shadows.maps[index];
    let layer = int(index) - 1;
    let p = coord.xy * map.params.x - 0.5;
    let base = floor(p);
    let f = p - base;
    let uv = (base + 1.0) / map.params.x;
    let lit = textureGatherCompare(shadow_cascades, shadow_sampler, uv, layer, coord.z);
    let past_first = textureGatherCompare(shadow_cascades, shadow_sampler, uv, layer, map.hulls.x);
    let past_last = textureGatherCompare(shadow_cascades, shadow_sampler, uv, layer, map.hulls.y);
    
    
    let visible = float4(1.0) - (float4(1.0) - lit) * past_first * (float4(1.0) - past_last);
    
    return lerp(lerp(visible.w, visible.z, f.x), lerp(visible.x, visible.y, f.x), f.y);
}











float water_sun_shadow(float3 position, uint quality) {
    if (!shadows_enabled() || quality == 0u) {
        return 1.0;
    }
    
    
    
    var rest = 1.0;
    var result = 0.0;
    
    var held = 0.0;
    var beyond = 1.0;
    for (var k = 0u; k < 5u; k++) {
        let i = SHADOW_ORDER[k];
        if (rest > 0.0 && shadows.maps[i].state.x >= 0.5) {
            let share = shadow_cover(i, position);
            if (share > 0.0) {
                result += rest * share * water_shadow_map(i, position, water_shadow_soft(i, quality));
                rest *= 1.0 - share;
            }
        }
        if (k + 1u == SHADOW_HELD) {
            held = result;
            beyond = rest;
        }
        if (rest <= 0.0 && k + 1u >= SHADOW_HELD) {
            break;
        }
    }
    
    
    var outside = result - held + rest;
    if (beyond > 0.0 && shadow_land_on()) {
        outside = min(outside, beyond * water_land_shadow(position));
    }
    return (held + outside) * occluder_transmittance(position);
}


float water_land_shadow(float3 position) {
    var rest = 1.0;
    var result = 0.0;
    for (var i = SHADOW_LAND_FIRST; i < SHADOW_MAPS; i++) {
        if (shadows.maps[i].state.x < 0.5) {
            continue;
        }
        let share = shadow_cover(i, position);
        if (share > 0.0) {
            result += rest * share * water_shadow_map(i, position, false);
            rest *= 1.0 - share;
            if (rest <= 0.0) {
                break;
            }
        }
    }
    return result + rest;
}




bool water_shadow_soft(uint index, uint quality) {
    return ((index == 0u || index == 2u) && quality >= 2u) || (index == 1u && quality >= 3u);
}

func wp_array_3ae58f7b00(a0: uint, a1: uint, a2: uint, a3: uint, a4: uint) -> uint[5] { var a: uint[5] = {a0, a1, a2, a3, a4}; return a; }
func wp_array_6e5ea2a2e1(a0: float4, a1: float4, a2: float4, a3: float4, a4: float4, a5: float4, a6: float4, a7: float4, a8: float4) -> float4[9] { var a: float4[9] = {a0, a1, a2, a3, a4, a5, a6, a7, a8}; return a; }
func wp_array_ef3af5ffeb(a0: float, a1: float, a2: float, a3: float, a4: float) -> float[5] { var a: float[5] = {a0, a1, a2, a3, a4}; return a; }
