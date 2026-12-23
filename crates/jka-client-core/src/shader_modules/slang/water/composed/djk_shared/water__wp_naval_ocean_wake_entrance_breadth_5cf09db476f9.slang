



float2 wp_naval_ocean_wake_entrance_breadth(float along, float entrance, float4 nodes, float full) {
    let u = along / entrance;
    if (u < 0.125) {
        return float2(nodes.x * u * 8.0, nodes.x * 8.0 / entrance);
    }
    if (u < 0.25) {
        return float2(lerp(nodes.x, nodes.y, (u - 0.125) * 8.0), (nodes.y - nodes.x) * 8.0 / entrance);
    }
    if (u < 0.5) {
        return float2(lerp(nodes.y, nodes.z, (u - 0.25) * 4.0), (nodes.z - nodes.y) * 4.0 / entrance);
    }
    if (u < 1.0) {
        return float2(lerp(nodes.z, nodes.w, (u - 0.5) * 2.0), (nodes.w - nodes.z) * 2.0 / entrance);
    }
    
    let t = clamp(u - 1.0, 0.0, 1.0);
    let more = max(full, nodes.w) - nodes.w;
    return float2(nodes.w + more * t * t * (3.0 - 2.0 * t), more * 6.0 * t * (1.0 - t) / entrance);
}



wp_naval_ocean_wake_BowWaveSample wp_naval_ocean_wake_bow_waves(float x, float z, bool vertex_stage) {
    var height = 0.0;
    var slope_x = 0.0;
    var slope_z = 0.0;
    var foam = 0.0;
    var bubbles = 0.0;
    var young = 1.0;
    var variance = 0.0;
    let crest_angle = wp_naval_ocean_wake_wake.bow_knobs[0].x;
    let crest_width = wp_naval_ocean_wake_wake.bow_knobs[0].y;
    let hump_share = wp_naval_ocean_wake_wake.bow_knobs[0].z;
    let transverse = wp_naval_ocean_wake_wake.bow_knobs[0].w;
    let divergent_gain = wp_naval_ocean_wake_wake.bow_knobs[1].x;
    let kelvin_interior = wp_naval_ocean_wake_wake.bow_knobs[1].y;
    let foam_gain = wp_naval_ocean_wake_wake.bow_knobs[1].z;
    let foam_length = wp_naval_ocean_wake_wake.bow_knobs[1].w;
    let foam_spread = wp_naval_ocean_wake_wake.bow_knobs[2].x;
    let wash_gain = wp_naval_ocean_wake_wake.bow_knobs[2].y;
    let wash_width = wp_naval_ocean_wake_wake.bow_knobs[2].z;
    let kelvin_foam = wp_naval_ocean_wake_wake.bow_knobs[2].w;
    let kelvin_steep = wp_naval_ocean_wake_wake.bow_knobs[3].x;
    let kelvin_foam_length = wp_naval_ocean_wake_wake.bow_knobs[3].y;
    let breakup = wp_naval_ocean_wake_wake.bow_knobs[3].z;
    let vertex_feature = wp_naval_ocean_wake_wake.bow_knobs[3].w;
    let eye = wp_naval_camera_camera.position.xyz;
    let range = max(length(float3(eye.x - x, eye.y, eye.z - z)), 1.0);
    
    let mesh = wp_naval_ocean_wake_wake.torpedo.zw;
    let mesh_range = max(length(float3(mesh.x - x, eye.y, mesh.y - z)), 1.0);
    
    
    
    let fan_range = length(mesh - float2(x, z));
    let cell = select(wp_naval_ocean_wake_wake.shading[3].w > 0.5, fan_range * max(wp_naval_ocean_wake_wake.field.w, wp_naval_ocean_wake_wake.bow.w * fan_range), wp_naval_ocean_wake_wake.bow.w + mesh_range * wp_naval_ocean_wake_wake.field.w);
    let finest = select(vertex_stage, cell * vertex_feature, range * wp_naval_ocean_wake_wake.bow.z / max(abs(eye.y) / range, 0.04) * 5.0);
    let count = int(wp_naval_ocean_wake_wake.bow.x);
    for (var i = 0; i < count; i++) {
        let pose = wp_naval_ocean_wake_wake.bow_slots[i];
        let wave = wp_naval_ocean_wake_wake.bow_slots[wp_naval_ocean_wake_BOW_SLOTS + i];
        let hull = wp_naval_ocean_wake_wake.bow_slots[2 * wp_naval_ocean_wake_BOW_SLOTS + i];
        let bend = wp_naval_ocean_wake_wake.bow_slots[3 * wp_naval_ocean_wake_BOW_SLOTS + i].x;
        
        
        let shading_share = wp_naval_ocean_wake_wake.bow_slots[3 * wp_naval_ocean_wake_BOW_SLOTS + i].y / max(wave.y, 1e-6);
        let dx = x - pose.x;
        let dz = z - pose.y;
        let hull_length = hull.x;
        let beam = hull.y;
        
        let reach = max(wp_naval_ocean_wake_wake.bow_slots[3 * wp_naval_ocean_wake_BOW_SLOTS + i].w, hull_length);
        
        let span = reach * 1.42 + beam * 1.5;
        if (dx * dx + dz * dz > span * span) {
            continue;
        }
        
        let a = dz * pose.w - dx * pose.z;
        let y = dx * pose.w + dz * pose.z;
        let ay = abs(y);
        let side = sign(y);
        var slope_a = 0.0;
        var slope_y = 0.0;
        var white = 0.0;
        var aerated = 0.0;
        var fresh = 1.0;
        let along = max(a, 0.0);
        
        let peak_at = max(wp_naval_ocean_wake_wake.bow_slots[3 * wp_naval_ocean_wake_BOW_SLOTS + i].z, 0.5);
        
        
        if (a > -wp_naval_ocean_wake_CLIMB_LEAD * peak_at && a < hull_length * 0.8 && ay < beam * 0.9 + along * 0.3) {
            let crest_height = wave.z;
            let crest_length = wave.w;
            
            let breadth = wp_naval_ocean_wake_entrance_breadth(along, hull_length * wp_naval_ocean_wake_BOW_ENTRANCE, wp_naval_ocean_wake_wake.bow_slots[4 * wp_naval_ocean_wake_BOW_SLOTS + i], beam * 0.5);
            let half_beam = breadth.x;
            let half_beam_rate = breadth.y;
            
            
            
            let offset = ay - (half_beam + along * crest_angle);
            let width = beam * crest_width + 0.8 + along * 0.05;
            let blurred = max(width, finest * select(vertex_stage, 0.4, 0.2));
            let rise = clamp((a + wp_naval_ocean_wake_CLIMB_LEAD * peak_at) / ((1.0 + wp_naval_ocean_wake_CLIMB_LEAD) * peak_at), 0.0, 1.0);
            let climb = rise * rise * (3.0 - 2.0 * rise);
            let climb_rate = 6.0 * rise * (1.0 - rise) / ((1.0 + wp_naval_ocean_wake_CLIMB_LEAD) * peak_at);
            let fall = exp(-max(along - peak_at, 0.0) / crest_length);
            let fall_rate = -fall * step(peak_at, along) / crest_length;
            let scale = crest_height * (width / blurred);
            let crest = scale * climb * fall;
            let face = select(offset > 0.0, blurred, blurred * wp_naval_ocean_wake_CREST_INNER);
            let across = offset / face;
            let inboard = (offset + blurred * wp_naval_ocean_wake_CREST_TROUGH_INBOARD) / (blurred * wp_naval_ocean_wake_CREST_INNER);
            let peak = exp(-(across * across));
            let trough = exp(-(inboard * inboard)) * wp_naval_ocean_wake_CREST_TROUGH;
            let profile = peak - trough;
            
            let outboard = max(ay - half_beam, 0.0);
            let heap_reach = hull_length * wp_naval_ocean_wake_HEAP_REACH;
            let heap_width = beam * wp_naval_ocean_wake_HEAP_WIDTH + 1.0 + along * wp_naval_ocean_wake_HEAP_SPREAD;
            let heap_along = max(along - 2.0 * peak_at, 0.0) / heap_reach;
            let heap_across = outboard / heap_width;
            let heap = crest_height * hump_share * exp(-(heap_along * heap_along + heap_across * heap_across));
            if (vertex_stage) {
                height += crest * profile + heap * climb;
            } else {
                let rate = across * -2.0 / face * peak + inboard * 2.0 / (blurred * wp_naval_ocean_wake_CREST_INNER) * trough;
                let heap_rate = heap * -2.0 * heap_across / heap_width * step(half_beam, ay);
                slope_a += scale * (climb_rate * fall + climb * fall_rate) * profile
                    + crest * rate * -(half_beam_rate + crest_angle)
                    + heap * climb_rate - heap * climb * 2.0 * heap_along / heap_reach - heap_rate * climb * half_beam_rate;
                slope_y += (crest * rate + heap_rate * climb) * side;
                
                
                let breaking = smoothstep(0.03, 0.18, crest_height / (beam * 0.12 + 1.5))
                    * smoothstep(0.12, 0.6, crest_height);
                
                
                
                let run = breaking * smoothstep(0.0, peak_at * 0.6, a)
                    * exp(-max(along - peak_at, 0.0) / (crest_length * foam_length))
                    * (1.0 - smoothstep(hull_length * 0.25, hull_length * 0.5, along));
                let narrow = max(beam * 0.03 + 1.0, finest * 0.2);
                let spread = narrow + along * foam_spread;
                let band = (offset - blurred * 0.35) / spread;
                let ribbon = run * sqrt(narrow / spread) * exp(-(band * band) * 1.6);
                
                
                let passed = max(-offset, 0.0) / max(half_beam_rate + crest_angle, 0.05);
                let residue = run * wp_naval_ocean_wake_BOW_RESIDUE * exp(-passed / (hull_length * wp_naval_ocean_wake_BOW_RESIDUE_LENGTH))
                    * (1.0 - smoothstep(0.0, blurred * 0.6, offset));
                
                let root = breaking * smoothstep(0.0, 1.0, a) * exp(-along / (peak_at * 1.5)) * exp(-(outboard * outboard) / 2.5);
                
                let edge = (outboard - wash_width * 0.5) / wash_width;
                let wash = exp(-(edge * edge)) * smoothstep(hull_length * 0.02, hull_length * 0.1, a)
                    * (1.0 - smoothstep(hull_length * 0.45, hull_length * 0.75, a)) * hull.w * wash_gain;
                let breaker = max(ribbon, root);
                white = max(breaker, max(residue, wash));
                
                fresh = lerp(wp_naval_ocean_wake_BOW_RESIDUE_YOUNG, 1.0, clamp(breaker / max(white, 1e-3), 0.0, 1.0));
                
                
                let fringe = 1.0 - smoothstep((beam * 0.9 + along * 0.3) * 0.7, beam * 0.9 + along * 0.3, ay);
                aerated = white * 0.22 * fringe;
                white *= fringe;
            }
        }
        
        
        
        let course = wp_naval_ocean_wake_wake.bow_slots[5 * wp_naval_ocean_wake_BOW_SLOTS + i];
        let v_a = dz * course.y - dx * course.x;
        let v_y = dx * course.y + dz * course.x;
        let cross_term = 1.0 - bend * v_y;
        let off = (v_y * 2.0 - bend * (v_y * v_y + v_a * v_a))
            / (1.0 + sqrt(bend * bend * v_a * v_a + cross_term * cross_term));
        let run = select(abs(bend) > 1e-6, atan2(abs(bend) * v_a, cross_term) / max(abs(bend), 1e-6), v_a);
        let aoff = abs(off);
        let off_side = sign(off);
        let k_zero = wave.x;
        let t_off = max(aoff / max(run, 0.5), 1e-3);
        var zeta = -4.0;
        var interior = 0.0;
        
        if (run > 1.0 && run < reach && aoff < run * 0.42 + beam * 1.5) {
            zeta = wp_naval_ocean_wake_CUSP_ZETA * pow(k_zero * run, 2.0 / 3.0) * (wp_naval_ocean_wake_CUSP_T - t_off);
            interior = 1.0 - smoothstep(wp_naval_ocean_wake_CUSP_INTERIOR_FROM, wp_naval_ocean_wake_CUSP_INTERIOR_TO, zeta)
                * smoothstep(hull_length * 2.0, hull_length * 4.0, run);
        }
        if (zeta > -3.0 && interior > 0.0) {
            var along_slope = 0.0;
            var off_slope = 0.0;
            
            
            let beyond = max(-zeta, 0.0);
            let settle = exp(-beyond * (sqrt(beyond) * 0.6667 + 0.25));
            let inner = max(zeta - wp_naval_ocean_wake_CUSP_LINE, 0.0) / wp_naval_ocean_wake_CUSP_LINE_WIDTH;
            let wp_line = lerp(kelvin_interior, wp_naval_ocean_wake_CUSP_LINE_GAIN, exp(-(inner * inner)));
            let t = min(t_off, wp_naval_ocean_wake_CUSP_T);
            let t_sq = t * t;
            let r = max(max(sqrt(run * run + off * off), beam), wp_naval_ocean_wake_TAU * 0.3 / k_zero);
            let root = sqrt(max(1.0 - t_sq * 8.0, 0.0));
            let cusp = pow(k_zero * r, -1.0 / 3.0) * 1.5;
            
            let fade = min(reach * 0.5, hull_length * 3.0);
            let envelope = smoothstep(0.0, hull_length * 0.2, run) * (1.0 - smoothstep(reach - fade, reach, run))
                * settle * interior * wave.y;
            let secant = sqrt(t_sq + 1.0);
            var unresolved = 0.0;
            for (var system = 0; system < 2; system++) {
                let divergent = system == 1;
                let T = select(divergent, (root + 1.0) / (t * 4.0), t * 2.0 / (root + 1.0));
                let shift = select(divergent, -0.7853981633974483, 0.7853981633974483);
                let gain = select(divergent, divergent_gain, transverse);
                let big_t_sq = T * T;
                let s_sq = big_t_sq + 1.0;
                let S = sqrt(s_sq);
                let k = k_zero * s_sq;
                let phase = k_zero * S * (run - aoff * T) + shift;
                let cos_ta = max((1.0 - t * T) / (S * secant), 0.05);
                
                let phase_bend = max(abs(1.0 - big_t_sq * 2.0), cusp);
                let shortest = select(vertex_stage, finest, finest * wp_naval_ocean_wake_KELVIN_FINEST);
                let resolved = smoothstep(shortest * 0.5, shortest, wp_naval_ocean_wake_TAU / k);
                let wave_amp = envelope * gain * exp(-k * hull.z) * sqrt(wp_naval_ocean_wake_TAU / (k_zero * r * s_sq * cos_ta * phase_bend));
                let amp = wave_amp * resolved;
                if (vertex_stage) {
                    height += amp * cos(phase);
                    continue;
                }
                
                let unresolved_slope = wave_amp * shading_share * wp_line * k;
                unresolved += 0.5 * unresolved_slope * unresolved_slope * (1.0 - resolved);
                let swing = sin(phase) * amp * shading_share * wp_line * k_zero * S;
                along_slope -= swing;
                off_slope += swing * T * off_side;
                if (divergent) {
                    
                    
                    
                    let crest_foam = smoothstep(0.55, 0.98, cos(phase)) * smoothstep(0.06, 0.11, t_sq)
                        * smoothstep(kelvin_steep, kelvin_steep * 3.3, amp * k)
                        * exp(-run / (hull_length * kelvin_foam_length)) * kelvin_foam;
                    
                    if (crest_foam > white) {
                        white = crest_foam;
                        fresh = 1.0;
                    }
                }
            }
            if (unresolved > 0.0) {
                variance += unresolved * wp_naval_ocean_wake_KELVIN_ROUGHNESS * clamp(0.9 + wp_naval_ocean_mx_noise_mx_noise_float(float3(run / wp_naval_ocean_wake_KELVIN_ROUGHNESS_PATCH,
                    off_side * 5.3 + float(i) * 11.7, wp_naval_ocean_wake_wake.bow.y * 0.02)) * 1.2, 0.15, 1.6);
            }
            if (!vertex_stage) {
                
                
                let turn = bend * run;
                let turn_cos = cos(turn);
                let turn_sin = sin(turn);
                let v_slope_a = along_slope * turn_cos - off_slope * turn_sin;
                let v_slope_y = along_slope * turn_sin + off_slope * turn_cos;
                slope_x += v_slope_y * course.y - v_slope_a * course.x;
                slope_z += v_slope_a * course.y + v_slope_y * course.x;
            }
        }
        if (!vertex_stage) {
            
            slope_x += slope_y * pose.w - slope_a * pose.z;
            slope_z += slope_a * pose.w + slope_y * pose.z;
            if (max(white, aerated) > 0.02) {
                
                
                
                let downstream = x * pose.z - z * pose.w;
                let abeam = x * pose.w + z * pose.z;
                let time = wp_naval_ocean_wake_wake.bow.y;
                let strands = wp_naval_ocean_mx_noise_mx_noise_float(float3(downstream * 0.02, abeam * 0.3, time * 0.25))
                    * (1.0 - smoothstep(4.0, 10.0, finest));
                let lace = wp_naval_ocean_mx_noise_mx_noise_float(float3(downstream * 0.06 + 7.0, abeam * 0.55, time * 0.4))
                    * (1.0 - smoothstep(2.0, 5.5, finest));
                let fleck = wp_naval_ocean_mx_noise_mx_noise_float(float3(downstream * 0.35 + 3.0, abeam * 0.9, time * 0.9))
                    * (1.0 - smoothstep(1.2, 3.5, finest));
                let noise = (strands * 0.5 + lace * 0.4 + fleck * 0.2) * breakup;
                
                let tear = lerp(wp_naval_ocean_wake_BOW_LACE_TEAR, wp_naval_ocean_wake_BOW_TEAR, smoothstep(wp_naval_ocean_wake_BOW_RESIDUE_YOUNG, 1.0, fresh));
                let coverage = smoothstep(0.18, 0.58, white + noise * tear);
                let covered = coverage * min(white, 0.85) * foam_gain;
                if (covered > foam) {
                    foam = covered;
                    young = fresh;
                }
                bubbles = max(bubbles, aerated * clamp(0.8 + noise * 0.4, 0.45, 1.0));
            }
        }
    }
    return wp_naval_ocean_wake_BowWaveSample(height, float2(slope_x, slope_z), min(foam, 1.0), bubbles, young, variance);
}



bool wp_naval_ocean_wake_inside_square(float2 uv) {
    return uv.x > 0.025 && uv.x < 0.975 && uv.y > 0.025 && uv.y < 0.975;
}

bool wp_naval_ocean_wake_within(float2 p, float4 b) {
    return p.x > b.x && p.y > b.y && p.x < b.z && p.y < b.w;
}

float wp_naval_ocean_wake_square_edge(float2 uv) {
    return smoothstep(0.025, 0.05, uv.x) * (1.0 - smoothstep(0.95, 0.975, uv.x)) * smoothstep(0.025, 0.05, uv.y)
        * (1.0 - smoothstep(0.95, 0.975, uv.y));
}

float wp_naval_ocean_wake_sway(float2 p, float f, float phase) {
    return sin(p.x * f + sin(p.y * (f * 0.61) + phase) * 1.7);
}
