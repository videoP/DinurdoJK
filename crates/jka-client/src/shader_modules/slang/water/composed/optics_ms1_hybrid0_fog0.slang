// WP04 source candidate, offline assembled before translation.
// MSAA, Hybrid and fog source specialization
#include "../translated/wp04_compat.slang"

struct SkyFogRegion {
    float4 bounds;
    float4 plane;
    float4 segments[16];
};
struct Optics {
    float4x4 inverse_view_projection;
    float4 eye;
    float4 forward;
    float4 fog;
    float4 params;
    float4 minimum[8];
    float4 maximum[8];
    SkyFogRegion sky_regions[8];
    float4 sky_info;
    float4 caustic_tuning;
    float4 procedural_params;
    float4 eye_wave;
};
[[vk::binding(0, 0)]] Texture2DMS<float4> scene_color : register(t0, space0);
[[vk::binding(1, 0)]] SamplerState scene_sampler : register(s1, space0);
[[vk::binding(2, 0)]] Texture2DMS<float> scene_depth : register(t2, space0);
[[vk::binding(3, 0)]] ConstantBuffer<Optics> optics : register(b3, space0);
[[vk::binding(4, 0)]] Texture2DArray<float4> caustic_patterns : register(t4, space0);
[[vk::binding(5, 0)]] SamplerState caustic_pattern_sampler : register(s5, space0);
struct OceanRenderSettings {
    float4 map_scales[3];
    float4 water_color;
    float4 foam_color;
    float4 ocean_info;
    float4 surface;
    float4 clipmap;
    float4 sun_direction_intensity;
    float4 sun_color;
    float4 sky_ambient;
    float4 spray_info;
    float4 spray_bounds[8];
    float4 spray_planes[8];
    float4 swell;
    float4 swell_motion;
    float4 wind_motion;
    float4 authored_bounds;
    float4 authored_plane;
    float4 mask_ranges[8];
    float4 mask_bounds[8];
    uint4 mask_tiles[8];
    float4 mask_triangles[512];
    float4 sky_segments[16];
    float4 appearance_a;
    float4 appearance_b;
    float4 appearance_c;
    float4 hybrid_eye;
    float4 native_frames[10];
    float4 native_clipmap;
    float4 native_detail;
    uint4 mask_fine_tiles[128];
};


[[vk::binding(0, 1)]] Texture2DArray<float4> wave_displacement : register(t0, space1);
[[vk::binding(1, 1)]] Texture2DArray<float4> wave_normal : register(t1, space1);
[[vk::binding(2, 1)]] SamplerState wave_sampler : register(s2, space1);
[[vk::binding(3, 1)]] ConstantBuffer<OceanRenderSettings> ocean : register(b3, space1);






static const float CAUSTIC_RECEIVER_MARGIN = 0.75;


static const bool JKA_HYBRID_WAVE = false;



static const bool JKA_SUBMERGED_FOG = false;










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










static const uint OCEAN_MAX_SPANS = 8u;
static float2 g_spans[OCEAN_MAX_SPANS] = (float2[OCEAN_MAX_SPANS])0;
static uint g_span_count = (uint)0;
static float g_eye_depth = (float)0;



static const float MASK_DRY_DEPTH = 128.0;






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

static const int MASK_FINE_AXIS = 32;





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
OpticalSample capture_sample(float2 uv, float depth, float3 sample_color) {
    let h = mul(float4(uv * float2(2.0, -2.0) + float2(-1.0, 1.0), depth, 1.0), optics.inverse_view_projection);
    let world = h.xyz / h.w;
    let delta = world - optics.eye.xyz;
    let ray_length = length(delta);
    
    
    let world_dx = ddx(world);
    let world_dy = ddy(world);
    var color = sample_color;
    g_span_count = 0u;
    g_eye_depth = 0.0;
    
    
    let caustic_limit = optics.caustic_tuning.w;
    
    
    
    let caustic_sun_eligible = ocean.sun_direction_intensity.w > 0.001 || optics.procedural_params.w > 0.5;
    let caustic_receiver_in_range = optics.params.z > 0.0 && depth > 0.0 && caustic_sun_eligible &&
        (caustic_limit <= 0.0 || ray_length < caustic_limit);
    var bottom_depth = 0.0;
    for (var i = 0u; i < select(JKA_SUBMERGED_FOG, 0u, min(uint(optics.params.w), 8u)); i += 1u) {
        let lo = optics.minimum[i].xyz;
        let hi = optics.maximum[i].xyz;
        let slot = int(round(optics.minimum[i].w)) - 1;
        
        
        
        
        let candidate_hi = select(JKA_HYBRID_WAVE, float3(hi.x, hi.y + 4096.0, hi.z), hi);
        let candidate = interval(optics.eye.xyz, delta, lo, candidate_hi);
        let span = jka_wave_wet_span(candidate, delta, hi.y);
        if (span.y > span.x) {
            let local_top = jka_wave_height(optics.eye.xz, hi.y);
            if (slot >= 0 && slot < 8) {
                add_masked_spans(slot, span, local_top, delta);
                
                
                add_span(sky_fog_clip(span, optics.eye.y, delta.y, hi.y - MASK_DRY_DEPTH), local_top, delta.y);
            } else {
                add_span(span, local_top, delta.y);
            }
        }
        let receiver_margin = float3(CAUSTIC_RECEIVER_MARGIN);
        if (caustic_receiver_in_range && all(world >= lo - receiver_margin)
            && all(world <= candidate_hi + receiver_margin)
            && ocean_mask_contains(slot, world.xz)) {
            bottom_depth = max(bottom_depth, max(jka_wave_height(world.xz, hi.y) - world.y, 0.0));
        }
    }
    
    
    
    
    
    if (depth > 0.0) {
        add_sky_ocean_spans(delta);
    }
    var eye_depth = g_eye_depth;
    var water_fraction = 0.0;
    var end = 0.0;
    for (var i = 0u; i < g_span_count; i += 1u) {
        water_fraction += max(g_spans[i].y - max(g_spans[i].x, end), 0.0);
        end = max(end, g_spans[i].y);
    }
    if (JKA_SUBMERGED_FOG) {
        
        
        let top = optics.eye.w;
        water_fraction = select(delta.y > 0.0, clamp((top - optics.eye.y) / delta.y, 0.0, 1.0), 1.0);
        let floor_span = sky_fog_clip(float2(0.0, water_fraction), -optics.eye.y, -delta.y, -optics.forward.w);
        water_fraction = max(floor_span.y - floor_span.x, 0.0);
        eye_depth = max(top - optics.eye.y, 0.0);
        if (caustic_receiver_in_range && world.y >= optics.forward.w - CAUSTIC_RECEIVER_MARGIN) {
            bottom_depth = max(top - world.y, 0.0);
        }
    }
    
    
    if (caustic_receiver_in_range && bottom_depth > 2.0) {
        
        let own_margin = float2(CAUSTIC_RECEIVER_MARGIN);
        let own_water = ocean.authored_plane.x < 0.5 || (all(world.xz >= ocean.authored_bounds.xy - own_margin) && all(world.xz <= ocean.authored_bounds.zw + own_margin));
        let sun = normalize(-ocean.sun_direction_intensity.xyz);
        if (own_water && sun.y > 0.05) {
            let normal_cross = cross(world_dx, world_dy);
            let normal_length = length(normal_cross);
            
            
            if (normal_length > 0.000001) {
                let scene_normal = normal_cross / normal_length;
                let world_pixel_span = max(length(world_dx), length(world_dy));
                let viewport = float2(wp_dims(scene_color));
                let expected_pixel_span = max(ray_length * 4.0 / max(min(viewport.x, viewport.y), 1.0), 0.25);
                let caustic_surface_confidence = 1.0 - smoothstep(
                    expected_pixel_span * 4.0,
                    expected_pixel_span * 12.0,
                    world_pixel_span,
                );
                let refracted = refract(-sun, float3(0.0, 1.0, 0.0), 1.0 / 1.333);
                
                
                
                var focus = 0.0;
                if (optics.procedural_params.w > 0.5) {
                    
                    
                    let surface = world.xz - refracted.xz * bottom_depth / max(-refracted.y, 0.1);
                    focus = (animated_caustics(surface) - 0.26) * 1.75 * optics.procedural_params.w;
                } else {
                    let density = max(optics.caustic_tuning.x, 1.0);
                    let surface = (world.xz - refracted.xz * bottom_depth / max(-refracted.y, 0.1)) * density;
                    let step = 8.0 / density;
                    var divergence = 0.0;
                    if (optics.caustic_tuning.z > 0.5) {
                        let c = slopes(surface);
                        let sx = slopes(surface + float2(step, 0.0));
                        let sz = slopes(surface + float2(0.0, step));
                        divergence = ((sx.x - c.x) + (sz.y - c.y)) / step;
                    } else {
                        let dx = (slopes(surface + float2(step,0.0)) - slopes(surface - float2(step,0.0))) / (2.0*step);
                        let dz = (slopes(surface + float2(0.0,step)) - slopes(surface - float2(0.0,step))) / (2.0*step);
                        divergence = dx.x + dz.y;
                    }
                    focus = clamp(1.0 / max(0.25, 1.0 + bottom_depth * 0.25 * divergence) - 1.0, -0.4, 2.0);
                }
                let fade = exp2(-4.321928 * bottom_depth / max(optics.fog.w, 1.0));
                
                
                let tuned_focus = min(focus, 0.0) + max(focus, 0.0) * optics.caustic_tuning.y;
                
                
                var range_fade = 1.0;
                if (caustic_limit > 0.0) {
                    range_fade = 1.0 - smoothstep(caustic_limit * 0.75, caustic_limit, ray_length);
                }
                let caustic = tuned_focus * optics.params.z * fade * range_fade * abs(dot(scene_normal, sun)) * select(optics.procedural_params.w > 0.5, max(min(ocean.sun_direction_intensity.w, 1.0), 0.25), min(ocean.sun_direction_intensity.w, 1.0));
                
                let caustic_multiplier = max(1.0 + caustic, 0.65);
                color *= lerp(1.0, caustic_multiplier, caustic_surface_confidence);
            }
        }
    }
    
    
    let receiver_color = float4(color, 1.0);
    
    
    
    
    
    if (depth <= 0.0 && delta.y < 0.0) {
        for (var i = 0u; i < uint(optics.sky_info.x); i += 1u) {
            if (optics.eye.y > jka_wave_height(optics.eye.xz, optics.sky_regions[i].plane.x)) {
                water_fraction = 1.0;
                
                
                
                eye_depth = 0.0;
            }
        }
    }
    if (water_fraction > 0.0) {
        
        let ratios = float3(38.0/7.5, 38.0/22.0, 1.0);
        let transmission = exp2(-4.321928 * ratios * ray_length * water_fraction / max(optics.fog.w, 1.0));
        let downwelling = exp2(-4.321928 * ratios * eye_depth / max(optics.params.x, 1.0));
        color = color * transmission + optics.fog.rgb * downwelling * (1.0 - transmission);
    }
    var wp_out: OpticalSample = (OpticalSample)0;
    wp_out.color = float4(color, 1.0);
    wp_out.depth = select(depth <= 0.0, 1000000.0, max(dot(delta, optics.forward.xyz), 0.0));
    wp_out.water_distance = ray_length * water_fraction;
    wp_out.receiver = receiver_color;
    return wp_out;
}

OpticalSample capture_pixel(float4 p) {
    let pixel = int2(p.xy);
    let uv = p.xy / float2(wp_dims(scene_color));
    let sample_count = wp_samples(scene_depth);
    let first_depth = wp_load(scene_depth, pixel, 0);
    var min_depth = first_depth;
    var max_depth = first_depth;
    for (var i = 1u; i < sample_count; i += 1u) {
        let d = wp_load(scene_depth, pixel, int(i));
        min_depth = min(min_depth, d);
        max_depth = max(max_depth, d);
    }
    
    
    
    if (max_depth - min_depth <= 0.00001) {
        return capture_sample(uv, first_depth, wp_load(scene_color, pixel, 0).rgb);
    }
    var wp_out: OpticalSample = (OpticalSample)0;
    wp_out.color = float4(0.0);
    wp_out.depth = 1000000.0;
    wp_out.water_distance = 0.0;
    wp_out.receiver = float4(0.0);
    for (var i = 0u; i < sample_count; i += 1u) {
        let wp_sample_value = capture_sample(
            uv,
            wp_load(scene_depth, pixel, int(i)),
            wp_load(scene_color, pixel, int(i)).rgb,
        );
        wp_out.color += wp_sample_value.color;
        wp_out.depth = min(wp_out.depth, wp_sample_value.depth);
        wp_out.water_distance = max(wp_out.water_distance, wp_sample_value.water_distance);
        wp_out.receiver += wp_sample_value.receiver;
    }
    wp_out.color = float4(wp_out.color.rgb / float(sample_count), 1.0);
    wp_out.receiver = float4(wp_out.receiver.rgb / float(sample_count), 1.0);
    return wp_out;
}
[shader("fragment")]
Capture fs_capture(float4 p : SV_Position) {
    let wp_sample_value = capture_pixel(p);
    return Capture(wp_sample_value.color, wp_sample_value.depth);
}
struct CaptureReceiver {
    [[vk::location(0)]] float4 color : SV_Target0;
    [[vk::location(1)]] float depth : SV_Target1;
    [[vk::location(2)]] float4 receiver : SV_Target2;
};
[shader("fragment")]
CaptureReceiver fs_capture_receiver(float4 p : SV_Position) {
    let wp_sample_value = capture_pixel(p);
    return CaptureReceiver(wp_sample_value.color, wp_sample_value.depth, wp_sample_value.receiver);
}
[shader("fragment")]
[[vk::location(0)]] float fs_water_distance(float4 p : SV_Position) : SV_Target0 {
    return capture_pixel(p).water_distance / 40.0;
}
[shader("fragment")]
[[vk::location(0)]] float4 fs_glass_background(float4 p : SV_Position) : SV_Target0 {
    let wp_sample_value=capture_pixel(p);
    
    
    return float4(wp_sample_value.color.rgb,min(wp_sample_value.depth,60000.0));
}


