









float jka_wave_height(float2 position_xz, float flat_plane) {
    if (!JKA_HYBRID_WAVE) { return flat_plane; }
    let p = position_xz / max(ocean.ocean_info.z, 0.001);
    var displacement_y = 0.0;
    if (ocean.map_scales[0].z > 0.0) {
    for (var i = 0u; i < 2u; i += 1u) {
        let scale = ocean.map_scales[i];
        let uv = p * float2(1.0, -1.0) * scale.xy;
        displacement_y += wp_sample_level(wave_displacement, wave_sampler, uv, int(i), 0.0).y * scale.z;
    }
    }
    
    
    
    let phase = dot(p, ocean.swell.xy) * ocean.swell.z - ocean.swell_motion.x * ocean.swell_motion.w;
    var height = flat_plane + (displacement_y + ocean.swell.w * sin(phase)) * ocean.ocean_info.z;
    if (optics.eye_wave.y > 0.5) {
        let near = 1.0 - smoothstep(0.0, 1200.0, distance(position_xz, optics.eye.xz));
        height += optics.eye_wave.x * near;
    }
    return height;
}

float jka_wave_signed_depth(float t, float3 delta, float flat_plane) {
    let p = optics.eye.xyz + delta * t;
    return jka_wave_height(p.xz, flat_plane) - p.y;
}






float2 jka_wave_wet_span(float2 span, float3 delta, float flat_plane) {
    if (!JKA_HYBRID_WAVE) {
        return sky_fog_clip(span, optics.eye.y, delta.y, flat_plane);
    }
    if (span.y <= span.x) { return float2(1.0, 0.0); }
    var a = span.x;
    var b = span.y;
    var da = jka_wave_signed_depth(a, delta, flat_plane);
    var db = jka_wave_signed_depth(b, delta, flat_plane);
    if (da >= 0.0 && db >= 0.0) { return span; }
    if (da < 0.0 && db < 0.0) { return float2(1.0, 0.0); }
    let start_wet = da >= 0.0;
    
    
    
    for (var i = 0u; i < 2u; i += 1u) {
        let weight = abs(da) / max(abs(da) + abs(db), 1.0e-5);
        let t = lerp(a, b, weight);
        let dt = jka_wave_signed_depth(t, delta, flat_plane);
        if ((dt >= 0.0) == start_wet) {
            a = t;
            da = dt;
        } else {
            b = t;
            db = dt;
        }
    }
    let crossing = lerp(a, b, abs(da) / max(abs(da) + abs(db), 1.0e-5));
    return select(start_wet, float2(span.x, crossing), float2(crossing, span.y));
}

[shader("vertex")]
float4 vs_main(uint id : SV_VertexID) : SV_Position {
    let xy = float2(float((id << 1u) & 2u), float(id & 2u));
    return float4(xy * 2.0 - 1.0, 0.0, 1.0);
}
float2 interval(float3 a, float3 delta, float3 lo, float3 hi) {
    var near = 0.0;
    var far = 1.0;
    for (var axis = 0u; axis < 3u; axis += 1u) {
        if (abs(delta[axis]) < 0.00001) {
            if (a[axis] < lo[axis] || a[axis] > hi[axis]) { return float2(1.0, 0.0); }
        } else {
            let t0 = (lo[axis] - a[axis]) / delta[axis];
            let t1 = (hi[axis] - a[axis]) / delta[axis];
            near = max(near, min(t0, t1));
            far = min(far, max(t0, t1));
        }
    }
    return float2(near, far);
}




bool ocean_mask_contains(int slot, float2 p) {
    if (slot < 0 || slot >= 8) {
        return true;
    }
    let range = ocean.mask_ranges[slot];
    let count = uint(range.y);
    if (count == 0u) {
        return true;
    }
    let bounds = ocean.mask_bounds[slot];
    let outside_bounds = any(p < bounds.xy) || any(p > bounds.zw);
    if (any(p < bounds.xy - float2(CAUSTIC_RECEIVER_MARGIN))
        || any(p > bounds.zw + float2(CAUSTIC_RECEIVER_MARGIN))) {
        return false;
    }
    let tile_xy = uint2(clamp(
        floor((p - bounds.xy) / max(bounds.zw - bounds.xy, float2(1.0e-4)) * 8.0),
        float2(0.0), float2(7.0)));
    let tile = tile_xy.y * 8u + tile_xy.x;
    let code = (ocean.mask_tiles[slot][tile >> 4u] >> ((tile & 15u) * 2u)) & 3u;
    
    
    if (!outside_bounds && code == 1u) { return false; }
    if (!outside_bounds && code == 2u) { return true; }
    let first = uint(range.x);
    let tolerance = 0.75;
    for (var i = 0u; i < count; i = i + 1u) {
        let t0 = ocean.mask_triangles[(first + i) * 2u];
        let t1 = ocean.mask_triangles[(first + i) * 2u + 1u];
        let a = t0.xy;
        let b = t0.zw;
        let c = t1.xy;
        let lo = min(a, min(b, c)) - float2(tolerance);
        let hi = max(a, max(b, c)) + float2(tolerance);
        if (any(p < lo) || any(p > hi)) {
            continue;
        }
        let ab = b - a;
        let bc = c - b;
        let ca = a - c;
        let e0 = (ab.x * (p.y - a.y) - ab.y * (p.x - a.x)) / max(length(ab), 1.0e-4);
        let e1 = (bc.x * (p.y - b.y) - bc.y * (p.x - b.x)) / max(length(bc), 1.0e-4);
        let e2 = (ca.x * (p.y - c.y) - ca.y * (p.x - c.x)) / max(length(ca), 1.0e-4);
        if ((e0 >= -tolerance && e1 >= -tolerance && e2 >= -tolerance)
            || (e0 <= tolerance && e1 <= tolerance && e2 <= tolerance)) {
            return true;
        }
    }
    return false;
}
