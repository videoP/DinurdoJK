




uint mask_segment_class(int slot, float2 origin, float2 direction, float2 span) {
    let bounds = ocean.mask_bounds[slot];
    let axis = float(MASK_FINE_AXIS);
    let size = max((bounds.zw - bounds.xy) / axis, float2(1.0e-4));
    let p0 = (origin + direction * span.x - bounds.xy) / size;
    let p1 = (origin + direction * span.y - bounds.xy) / size;
    var cell = int2(clamp(floor(p0), float2(0.0), float2(axis - 1.0)));
    let last = int2(clamp(floor(p1), float2(0.0), float2(axis - 1.0)));
    let d = p1 - p0;
    let step = int2(select(d >= float2(0.0), float2(1.0), float2(-1.0)));
    
    let next_edge = float2(cell) + select(d >= float2(0.0), float2(1.0), float2(0.0));
    let inv = 1.0 / max(abs(d), float2(1.0e-6));
    var t_max = abs(next_edge - p0) * inv;
    let t_delta = inv;
    var seen = 0u;
    for (var i = 0u; i < 64u; i += 1u) {
        let tile = uint(cell.y * MASK_FINE_AXIS + cell.x);
        let word = uint(slot) * 64u + (tile >> 4u);
        let code = (ocean.mask_fine_tiles[word >> 2u][word & 3u] >> ((tile & 15u) * 2u)) & 3u;
        if (code == 0u) { return 0u; }
        seen |= code;
        if (seen == 3u) { return 0u; }
        if (all(cell == last)) { return seen; }
        if (t_max.x < t_max.y) {
            cell.x += step.x;
            t_max.x += t_delta.x;
        } else {
            cell.y += step.y;
            t_max.y += t_delta.y;
        }
        if (any(cell < int2(0)) || any(cell >= int2(MASK_FINE_AXIS))) { return 0u; }
    }
    return 0u;
}


void add_masked_spans(int slot, float2 span, float top, float3 delta) {
    let range = ocean.mask_ranges[slot];
    let count = uint(range.y);
    let first = uint(range.x);
    
    let bounds = ocean.mask_bounds[slot];
    let origin = optics.eye.xz;
    var inner = sky_fog_clip(span, -origin.x, -delta.x, -bounds.x);
    inner = sky_fog_clip(inner, origin.x, delta.x, bounds.z);
    inner = sky_fog_clip(inner, -origin.y, -delta.z, -bounds.y);
    inner = sky_fog_clip(inner, origin.y, delta.z, bounds.w);
    if (inner.y <= inner.x) { return; }
    
    
    let crossed = mask_segment_class(slot, origin, delta.xz, inner);
    if (crossed == 2u) { add_span(inner, top, delta.y); return; }
    if (crossed == 1u) { return; }
    var runs: float2[8] = (float2[8])0;
    var run_count = 0u;
    for (var i = 0u; i < count; i = i + 1u) {
        let t0 = ocean.mask_triangles[(first + i) * 2u];
        let t1 = ocean.mask_triangles[(first + i) * 2u + 1u];
        let piece = mask_triangle_interval(t0.xy, t0.zw, t1.xy, optics.eye.xz, delta.xz, span);
        if (piece.y <= piece.x) {
            continue;
        }
        
        
        var merged = piece;
        var kept = 0u;
        for (var k = 0u; k < run_count; k = k + 1u) {
            let run = runs[k];
            if (run.y >= merged.x - 1.0e-4 && run.x <= merged.y + 1.0e-4) {
                merged = float2(min(merged.x, run.x), max(merged.y, run.y));
            } else {
                runs[kept] = run;
                kept += 1u;
            }
        }
        if (kept < 8u) {
            runs[kept] = merged;
            kept += 1u;
        } else {
            runs[7u] = float2(min(runs[7u].x, merged.x), max(runs[7u].y, merged.y));
        }
        run_count = kept;
    }
    for (var k = 0u; k < run_count; k = k + 1u) {
        add_span(runs[k], top, delta.y);
    }
}

float2 slopes(float2 p) {
    let scale = ocean.map_scales[1];
    let uv = p / ocean.ocean_info.z * float2(1.0, -1.0) * scale.xy;
    return wp_sample_level(wave_normal, wave_sampler, uv, 1, 0.0).xy * float2(1.0, -1.0) * scale.w;
}
struct Capture {
    [[vk::location(0)]] float4 color : SV_Target0;
    [[vk::location(1)]] float depth : SV_Target1;
};
struct OpticalSample {
    float4 color;
    float depth;
    float water_distance;
    float4 receiver;
};



float animated_caustics(float2 position) {
    let phase = frac(optics.procedural_params.x * optics.procedural_params.z / 3.2) * 32.0;
    let slice = int(floor(phase));
    let blend = frac(phase);
    
    
    let advection = optics.procedural_params.x * optics.procedural_params.z * float2(0.005, -0.004);
    let uv = frac(position * (optics.procedural_params.y / 1024.0) + advection);
    let next = (slice + 1) % 32;
    let a = wp_sample_level(caustic_patterns, caustic_pattern_sampler, uv, slice / 4, 0.0)[uint(slice % 4)];
    let b = wp_sample_level(caustic_patterns, caustic_pattern_sampler, uv, next / 4, 0.0)[uint(next % 4)];
    return lerp(a, b, blend);
}
