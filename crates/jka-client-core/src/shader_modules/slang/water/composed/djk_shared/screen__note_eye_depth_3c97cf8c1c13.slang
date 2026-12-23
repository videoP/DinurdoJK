





void note_eye_depth(float top, float delta_y, float span_x, bool first) {
    let depth = max(top - (optics.eye.y + delta_y * span_x), 0.0);
    if (optics.eye.y > top) {
        g_eye_depth = select(first, depth, min(g_eye_depth, depth));
    } else {
        g_eye_depth = max(g_eye_depth, depth);
    }
}

void add_span(float2 span, float top, float delta_y) {
    if (span.y <= span.x) {
        return;
    }
    if (g_span_count >= OCEAN_MAX_SPANS) {
        
        
        
        
        g_spans[OCEAN_MAX_SPANS - 1u] = float2(
            min(g_spans[OCEAN_MAX_SPANS - 1u].x, span.x),
            max(g_spans[OCEAN_MAX_SPANS - 1u].y, span.y),
        );
        note_eye_depth(top, delta_y, span.x, false);
        return;
    }
    
    let first_span = g_span_count == 0u;
    var j = g_span_count;
    while (true) {
        if (j == 0u) { break; }
        if (g_spans[j - 1u].x <= span.x) { break; }
        g_spans[j] = g_spans[j - 1u];
        j -= 1u;
    }
    g_spans[j] = span;
    g_span_count += 1u;
    note_eye_depth(top, delta_y, span.x, first_span);
}



float2 mask_triangle_interval(float2 a, float2 b, float2 c, float2 origin, float2 direction, float2 span) {
    let miss = float2(1.0, 0.0);
    let tolerance = 0.75;
    let p0 = origin + direction * span.x;
    let p1 = origin + direction * span.y;
    let lo = min(a, min(b, c)) - float2(tolerance);
    let hi = max(a, max(b, c)) + float2(tolerance);
    if (any(max(p0, p1) < lo) || any(min(p0, p1) > hi)) {
        return miss;
    }
    let area = (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
    if (abs(area) < 1.0e-4) {
        return miss;
    }
    let winding = select(area > 0.0, 1.0, -1.0);
    var t = span;
    for (var edge_index = 0u; edge_index < 3u; edge_index += 1u) {
        var start = a;
        var finish = b;
        if (edge_index == 1u) {
            start = b;
            finish = c;
        } else if (edge_index == 2u) {
            start = c;
            finish = a;
        }
        let edge = finish - start;
        let inv_length = 1.0 / max(length(edge), 1.0e-4);
        
        let at_origin = winding * (edge.x * (origin.y - start.y) - edge.y * (origin.x - start.x)) * inv_length + tolerance;
        let slope = winding * (edge.x * direction.y - edge.y * direction.x) * inv_length;
        if (abs(slope) < 1.0e-9) {
            if (at_origin < 0.0) {
                return miss;
            }
        } else {
            let bound = -at_origin / slope;
            if (slope > 0.0) {
                t.x = max(t.x, bound);
            } else {
                t.y = min(t.y, bound);
            }
        }
    }
    return t;
}



float2 sky_fog_clip(float2 span, float origin, float delta, float limit) {
    if (abs(delta) < 1.0e-7) {
        return select(origin > limit, float2(1.0, 0.0), span);
    }
    let t = (limit - origin) / delta;
    if (delta > 0.0) {
        return float2(span.x, min(span.y, t));
    }
    return float2(max(span.x, t), span.y);
}

float2 sky_fog_column(float2 span, float2 origin, float2 delta, float4 wall) {
    let side = uint(round(wall.w));
    var result = span;
    if (side == 1u || side == 2u) {
        
        result = sky_fog_clip(result, origin.x * select(side == 2u, -1.0, 1.0),
            delta.x * select(side == 2u, -1.0, 1.0),
            wall.x * select(side == 2u, -1.0, 1.0) + 2.0);
        result = sky_fog_clip(result, -origin.y, -delta.y, -wall.y);
        result = sky_fog_clip(result, origin.y, delta.y, wall.z);
    } else if (side == 3u || side == 4u) {
        
        result = sky_fog_clip(result, origin.y * select(side == 4u, -1.0, 1.0),
            delta.y * select(side == 4u, -1.0, 1.0),
            wall.x * select(side == 4u, -1.0, 1.0) + 2.0);
        result = sky_fog_clip(result, -origin.x, -delta.x, -wall.y);
        result = sky_fog_clip(result, origin.x, delta.x, wall.z);
    } else {
        return float2(1.0, 0.0);
    }
    return result;
}





void add_sky_ocean_spans(float3 delta) {
    if (JKA_SUBMERGED_FOG) { return; }
    let origin = optics.eye.xz;
    let direction = delta.xz;
    for (var i = 0u; i < uint(optics.sky_info.x); i += 1u) {
        let top = optics.sky_regions[i].plane.x;
        let above_floor = sky_fog_clip(float2(0.0, 1.0), -optics.eye.y, -delta.y, -optics.sky_regions[i].plane.w);
        let wet = jka_wave_wet_span(above_floor, delta, top);
        if (wet.y <= wet.x) { continue; }
        for (var j = 0u; j < uint(optics.sky_regions[i].plane.y); j += 1u) {
            let seg = optics.sky_regions[i].segments[j];
            let span = sky_fog_column(wet, origin, direction, seg);
            if (span.y > span.x) { add_span(span, top, delta.y); }
        }
        let corners = uint(round(optics.sky_regions[i].plane.z));
        for (var c = 0u; c < 4u; c += 1u) {
            if ((corners & (1u << c)) == 0u) { continue; }
            
            let right = (c & 1u) != 0u;
            let far = (c & 2u) != 0u;
            
            let x_edge = select(right, optics.sky_regions[i].bounds.z, optics.sky_regions[i].bounds.x);
            let z_edge = select(far, optics.sky_regions[i].bounds.w, optics.sky_regions[i].bounds.y);
            var span = sky_fog_clip(wet, origin.x * select(right, -1.0, 1.0),
                direction.x * select(right, -1.0, 1.0), x_edge * select(right, -1.0, 1.0));
            span = sky_fog_clip(span, origin.y * select(far, -1.0, 1.0),
                direction.y * select(far, -1.0, 1.0), z_edge * select(far, -1.0, 1.0));
            if (span.y > span.x) { add_span(span, top, delta.y); }
        }
    }
}
