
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
