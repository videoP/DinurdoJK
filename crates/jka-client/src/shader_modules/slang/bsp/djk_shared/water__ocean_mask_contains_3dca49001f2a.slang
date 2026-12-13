

bool ocean_mask_contains(int slot, float2 p) {
if ((slot < 0 || slot >= 8)) {
        return true;
    }
    let range = ocean.mask_ranges[slot];
    let count = uint(range.y);
    let bounds = ocean.mask_bounds[slot];
    if ((range.z > 0.5)) {
        
        
        if ((any(p < bounds.xy) || any(p > bounds.zw))) {
            for (var i = 0u; i < uint(range.z); i = i + 1u) {
                let segment = ocean.sky_segments[i];
                let side = uint(segment.w);
                if (((side == 1u && p.x <= segment.x + 2.0 && p.y >= segment.y && p.y <= segment.z)
                    || (side == 2u && p.x >= segment.x - 2.0 && p.y >= segment.y && p.y <= segment.z)
                    || (side == 3u && p.y <= segment.x + 2.0 && p.x >= segment.y && p.x <= segment.z)
                    || (side == 4u && p.y >= segment.x - 2.0 && p.x >= segment.y && p.x <= segment.z))) {
                    return true;
                }
            }
            
            
            let xside = djk_select(djk_select(0u, 2u, p.x > bounds.z), 1u, p.x < bounds.x);
            let zside = djk_select(djk_select(0u, 4u, p.y > bounds.w), 3u, p.y < bounds.y);
            if ((xside != 0u && zside != 0u)) {
                let xc = djk_select(bounds.z, bounds.x, xside == 1u);
                let zc = djk_select(bounds.w, bounds.y, zside == 3u);
                var found_x = false;
                var found_z = false;
                for (var i = 0u; i < uint(range.z); i = i + 1u) {
                    let s = ocean.sky_segments[i];
                    let side = uint(s.w);
                    if ((side == xside && zc >= s.y - 2.0 && zc <= s.z + 2.0)) { found_x = true; }
                    if ((side == zside && xc >= s.y - 2.0 && xc <= s.z + 2.0)) { found_z = true; }
                }
                if ((found_x && found_z)) { return true; }
            }
            return false;
        }
    }
    if ((count == 0u)) { return true; }
    if ((any(p < bounds.xy) || any(p > bounds.zw))) { return false; }
    let tile_xy = uint2(clamp(
        floor((p - bounds.xy) / max(bounds.zw - bounds.xy, float2(1.0e-4)) * 8.0),
        float2(0.0), float2(7.0)));
    let tile = tile_xy.y * 8u + tile_xy.x;
    let code = (ocean.mask_tiles[slot][tile >> 4u] >> ((tile & 15u) * 2u)) & 3u;
    if ((code == 1u)) { return false; }
    if ((code == 2u)) { return true; }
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
        if ((any(p < lo) || any(p > hi))) {
            continue;
        }

        let ab = b - a;
        let bc = c - b;
        let ca = a - c;
        let e0 = (ab.x * (p.y - a.y) - ab.y * (p.x - a.x)) / max(length(ab), 1.0e-4);
        let e1 = (bc.x * (p.y - b.y) - bc.y * (p.x - b.x)) / max(length(bc), 1.0e-4);
        let e2 = (ca.x * (p.y - c.y) - ca.y * (p.x - c.x)) / max(length(ca), 1.0e-4);
        if (((e0 >= -tolerance && e1 >= -tolerance && e2 >= -tolerance)
            || (e0 <= tolerance && e1 <= tolerance && e2 <= tolerance))) {
            return true;
        }
    }
    return false;
}
