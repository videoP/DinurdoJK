// WP04 translated source fragment: vendor/blue-water-sea-and-sky/ocean/shaders/wake.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.




static const float TILES = 8.0;
static const int TILE_COUNT = 64;
static const float WAKE_EXTENT = 1536.0;
static const float SLICK_EXTENT = 4096.0;
static const float EDGE_FADE = 0.03;
static const int BOW_SLOTS = 8;
static const float TAU = 6.283185307179586;

static const int PROFILE_STATIONS = 32;
static const int PROFILE_LEVELS = 7;
static const float PROFILE_LEVEL_STEP = 2.0;
static const float PROFILE_LOWEST = -6.0;
static const int HULL_PROFILE = 7;
static const int HULL_STRIDE = 263;

struct Wake {
    float4 field_origins;
    float4 field;
    float4 trail;
    float4 trail_reach;
    float4 torpedo;
    float4 shading[4];
    float4 bow;
    float4 bow_knobs[4];
    float4 hull;
    float4 tiles[320];
    float4 bow_slots[48];
    float4 hull_data[2104];
};[[vk::binding(5, 1)]] ConstantBuffer<Wake> wake : register(b5, space1);


static const float MESH_REACH = 4096.0;







float mesh_spacing(float2 xz) {
    let off = xz - wake.torpedo.zw;
    if (wake.shading[3].w > 0.5) {
        let range = length(off);
        return range * max(wake.field.w, wake.bow.w * range);
    }
    let reach = max(abs(off.x), abs(off.y));
    if (reach >= MESH_REACH) {
        return max(wake.bow.w, 2.0 * wake.field.w * length(off));
    }
    let half = MESH_REACH * exp2(-floor(log2(MESH_REACH / max(reach, 1e-3))));
    return max(wake.bow.w, wake.field.w * half * (1.0 + smoothstep(0.6, 0.85, reach / half)));
}
[[vk::binding(6, 1)]] Texture2D<float4> wake_display_a : register(t6, space1);
[[vk::binding(7, 1)]] Texture2D<float4> wake_display_b : register(t7, space1);
[[vk::binding(8, 1)]] SamplerState wake_sampler : register(s8, space1);
[[vk::binding(9, 1)]] Texture2D<float4> trail_atlas : register(t9, space1);
[[vk::binding(10, 1)]] Texture2D<float4> torpedo_field : register(t10, space1);



float edge_fade(float2 uv) {
    return smoothstep(0.0, EDGE_FADE, uv.x) * smoothstep(0.0, EDGE_FADE, 1.0 - uv.x) * smoothstep(0.0, EDGE_FADE, uv.y)
        * smoothstep(0.0, EDGE_FADE, 1.0 - uv.y);
}



float4 wake_field(float2 xz) {
    let size = max(wake.field.z, 1.0);
    let uv_a = (xz - wake.field_origins.xy) / size + 0.5;
    let uv_b = (xz - wake.field_origins.zw) / size + 0.5;
    let a = wp_sample_level(wake_display_a, wake_sampler, uv_a, 0.0) * edge_fade(uv_a);
    let b = wp_sample_level(wake_display_b, wake_sampler, uv_b, 0.0) * edge_fade(uv_b);
    return a * wake.field.x + b * wake.field.y;
}



struct BowWaveSample {
    float height;
    float2 slope;
    float foam;
    float bubbles;
    float young;
    float variance;
};static const float BOW_ENTRANCE = 0.3;


static const float CLIMB_LEAD = 0.15;
static const float HEAP_REACH = 0.07;
static const float HEAP_WIDTH = 0.2;
static const float HEAP_SPREAD = 0.12;


static const float CREST_INNER = 2.2;


static const float CREST_TROUGH = 0.25;
static const float CREST_TROUGH_INBOARD = 3.2;


static const float BOW_RESIDUE_LENGTH = 0.16;
static const float BOW_RESIDUE = 0.75;
static const float BOW_RESIDUE_YOUNG = 0.7;

static const float BOW_TEAR = 0.45;
static const float BOW_LACE_TEAR = 1.0;







static const float CUSP_T = 0.35355339;
static const float CUSP_ZETA = 1.9645;
static const float CUSP_LINE = 1.0;
static const float CUSP_LINE_WIDTH = 1.2;

static const float CUSP_LINE_GAIN = 1.15;


static const float KELVIN_ROUGHNESS = 0.12;



static const float CUSP_INTERIOR_FROM = 6.0;
static const float CUSP_INTERIOR_TO = 9.0;


static const float KELVIN_FINEST = 0.6;
static const float KELVIN_ROUGHNESS_PATCH = 180.0;




float2 entrance_breadth(float along, float entrance, float4 nodes, float full) {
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



BowWaveSample bow_waves(float x, float z, bool vertex_stage) {
    var height = 0.0;
    var slope_x = 0.0;
    var slope_z = 0.0;
    var foam = 0.0;
    var bubbles = 0.0;
    var young = 1.0;
    var variance = 0.0;
    let crest_angle = wake.bow_knobs[0].x;
    let crest_width = wake.bow_knobs[0].y;
    let hump_share = wake.bow_knobs[0].z;
    let transverse = wake.bow_knobs[0].w;
    let divergent_gain = wake.bow_knobs[1].x;
    let kelvin_interior = wake.bow_knobs[1].y;
    let foam_gain = wake.bow_knobs[1].z;
    let foam_length = wake.bow_knobs[1].w;
    let foam_spread = wake.bow_knobs[2].x;
    let wash_gain = wake.bow_knobs[2].y;
    let wash_width = wake.bow_knobs[2].z;
    let kelvin_foam = wake.bow_knobs[2].w;
    let kelvin_steep = wake.bow_knobs[3].x;
    let kelvin_foam_length = wake.bow_knobs[3].y;
    let breakup = wake.bow_knobs[3].z;
    let vertex_feature = wake.bow_knobs[3].w;
    let eye = camera.position.xyz;
    let range = max(length(float3(eye.x - x, eye.y, eye.z - z)), 1.0);
    
    let mesh = wake.torpedo.zw;
    let mesh_range = max(length(float3(mesh.x - x, eye.y, mesh.y - z)), 1.0);
    
    
    
    let fan_range = length(mesh - float2(x, z));
    let cell = select(wake.shading[3].w > 0.5, fan_range * max(wake.field.w, wake.bow.w * fan_range), wake.bow.w + mesh_range * wake.field.w);
    let finest = select(vertex_stage, cell * vertex_feature, range * wake.bow.z / max(abs(eye.y) / range, 0.04) * 5.0);
    let count = int(wake.bow.x);
    for (var i = 0; i < count; i++) {
        let pose = wake.bow_slots[i];
        let wave = wake.bow_slots[BOW_SLOTS + i];
        let hull = wake.bow_slots[2 * BOW_SLOTS + i];
        let bend = wake.bow_slots[3 * BOW_SLOTS + i].x;
        
        
        let shading_share = wake.bow_slots[3 * BOW_SLOTS + i].y / max(wave.y, 1e-6);
        let dx = x - pose.x;
        let dz = z - pose.y;
        let hull_length = hull.x;
        let beam = hull.y;
        
        let reach = max(wake.bow_slots[3 * BOW_SLOTS + i].w, hull_length);
        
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
        
        let peak_at = max(wake.bow_slots[3 * BOW_SLOTS + i].z, 0.5);
        
        
        if (a > -CLIMB_LEAD * peak_at && a < hull_length * 0.8 && ay < beam * 0.9 + along * 0.3) {
            let crest_height = wave.z;
            let crest_length = wave.w;
            
            let breadth = entrance_breadth(along, hull_length * BOW_ENTRANCE, wake.bow_slots[4 * BOW_SLOTS + i], beam * 0.5);
            let half_beam = breadth.x;
            let half_beam_rate = breadth.y;
            
            
            
            let offset = ay - (half_beam + along * crest_angle);
            let width = beam * crest_width + 0.8 + along * 0.05;
            let blurred = max(width, finest * select(vertex_stage, 0.4, 0.2));
            let rise = clamp((a + CLIMB_LEAD * peak_at) / ((1.0 + CLIMB_LEAD) * peak_at), 0.0, 1.0);
            let climb = rise * rise * (3.0 - 2.0 * rise);
            let climb_rate = 6.0 * rise * (1.0 - rise) / ((1.0 + CLIMB_LEAD) * peak_at);
            let fall = exp(-max(along - peak_at, 0.0) / crest_length);
            let fall_rate = -fall * step(peak_at, along) / crest_length;
            let scale = crest_height * (width / blurred);
            let crest = scale * climb * fall;
            let face = select(offset > 0.0, blurred, blurred * CREST_INNER);
            let across = offset / face;
            let inboard = (offset + blurred * CREST_TROUGH_INBOARD) / (blurred * CREST_INNER);
            let peak = exp(-(across * across));
            let trough = exp(-(inboard * inboard)) * CREST_TROUGH;
            let profile = peak - trough;
            
            let outboard = max(ay - half_beam, 0.0);
            let heap_reach = hull_length * HEAP_REACH;
            let heap_width = beam * HEAP_WIDTH + 1.0 + along * HEAP_SPREAD;
            let heap_along = max(along - 2.0 * peak_at, 0.0) / heap_reach;
            let heap_across = outboard / heap_width;
            let heap = crest_height * hump_share * exp(-(heap_along * heap_along + heap_across * heap_across));
            if (vertex_stage) {
                height += crest * profile + heap * climb;
            } else {
                let rate = across * -2.0 / face * peak + inboard * 2.0 / (blurred * CREST_INNER) * trough;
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
                let residue = run * BOW_RESIDUE * exp(-passed / (hull_length * BOW_RESIDUE_LENGTH))
                    * (1.0 - smoothstep(0.0, blurred * 0.6, offset));
                
                let root = breaking * smoothstep(0.0, 1.0, a) * exp(-along / (peak_at * 1.5)) * exp(-(outboard * outboard) / 2.5);
                
                let edge = (outboard - wash_width * 0.5) / wash_width;
                let wash = exp(-(edge * edge)) * smoothstep(hull_length * 0.02, hull_length * 0.1, a)
                    * (1.0 - smoothstep(hull_length * 0.45, hull_length * 0.75, a)) * hull.w * wash_gain;
                let breaker = max(ribbon, root);
                white = max(breaker, max(residue, wash));
                
                fresh = lerp(BOW_RESIDUE_YOUNG, 1.0, clamp(breaker / max(white, 1e-3), 0.0, 1.0));
                
                
                let fringe = 1.0 - smoothstep((beam * 0.9 + along * 0.3) * 0.7, beam * 0.9 + along * 0.3, ay);
                aerated = white * 0.22 * fringe;
                white *= fringe;
            }
        }
        
        
        
        let course = wake.bow_slots[5 * BOW_SLOTS + i];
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
            zeta = CUSP_ZETA * pow(k_zero * run, 2.0 / 3.0) * (CUSP_T - t_off);
            interior = 1.0 - smoothstep(CUSP_INTERIOR_FROM, CUSP_INTERIOR_TO, zeta)
                * smoothstep(hull_length * 2.0, hull_length * 4.0, run);
        }
        if (zeta > -3.0 && interior > 0.0) {
            var along_slope = 0.0;
            var off_slope = 0.0;
            
            
            let beyond = max(-zeta, 0.0);
            let settle = exp(-beyond * (sqrt(beyond) * 0.6667 + 0.25));
            let inner = max(zeta - CUSP_LINE, 0.0) / CUSP_LINE_WIDTH;
            let wp_line = lerp(kelvin_interior, CUSP_LINE_GAIN, exp(-(inner * inner)));
            let t = min(t_off, CUSP_T);
            let t_sq = t * t;
            let r = max(max(sqrt(run * run + off * off), beam), TAU * 0.3 / k_zero);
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
                let shortest = select(vertex_stage, finest, finest * KELVIN_FINEST);
                let resolved = smoothstep(shortest * 0.5, shortest, TAU / k);
                let wave_amp = envelope * gain * exp(-k * hull.z) * sqrt(TAU / (k_zero * r * s_sq * cos_ta * phase_bend));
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
                variance += unresolved * KELVIN_ROUGHNESS * clamp(0.9 + mx_noise_float(float3(run / KELVIN_ROUGHNESS_PATCH,
                    off_side * 5.3 + float(i) * 11.7, wake.bow.y * 0.02)) * 1.2, 0.15, 1.6);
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
                let time = wake.bow.y;
                let strands = mx_noise_float(float3(downstream * 0.02, abeam * 0.3, time * 0.25))
                    * (1.0 - smoothstep(4.0, 10.0, finest));
                let lace = mx_noise_float(float3(downstream * 0.06 + 7.0, abeam * 0.55, time * 0.4))
                    * (1.0 - smoothstep(2.0, 5.5, finest));
                let fleck = mx_noise_float(float3(downstream * 0.35 + 3.0, abeam * 0.9, time * 0.9))
                    * (1.0 - smoothstep(1.2, 3.5, finest));
                let noise = (strands * 0.5 + lace * 0.4 + fleck * 0.2) * breakup;
                
                let tear = lerp(BOW_LACE_TEAR, BOW_TEAR, smoothstep(BOW_RESIDUE_YOUNG, 1.0, fresh));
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
    return BowWaveSample(height, float2(slope_x, slope_z), min(foam, 1.0), bubbles, young, variance);
}



bool inside_square(float2 uv) {
    return uv.x > 0.025 && uv.x < 0.975 && uv.y > 0.025 && uv.y < 0.975;
}

bool within(float2 p, float4 b) {
    return p.x > b.x && p.y > b.y && p.x < b.z && p.y < b.w;
}

float square_edge(float2 uv) {
    return smoothstep(0.025, 0.05, uv.x) * (1.0 - smoothstep(0.95, 0.975, uv.x)) * smoothstep(0.025, 0.05, uv.y)
        * (1.0 - smoothstep(0.95, 0.975, uv.y));
}

float sway(float2 p, float f, float phase) {
    return sin(p.x * f + sin(p.y * (f * 0.61) + phase) * 1.7);
}



static const float TRACK_RANGE = 1.3;
static const float TRACK_ZERO = 0.1;
float track_coordinate(float encoded) {
    return select(encoded > TRACK_ZERO * 0.5, (1.0 - (encoded - TRACK_ZERO) / (1.0 - TRACK_ZERO)) * TRACK_RANGE, -1.0);
}



static const float YOUNG_START = 0.45;
static const float YOUNG_FULL = 0.85;

static const float YOUNG_STREAKS = 0.35;

static const float STREAKS_ACROSS = 9.0;
static const float STREAK_LENGTH = 0.45;


static const float CORE_COVER = 0.6;
static const float CORE_WIDTH = 0.32;
static const float LACE_COVER = 0.1;
static const float EDGE_AT = 0.9;
static const float EDGE_WIDTH = 0.09;
static const float EDGE_COVER = 0.3;

static const float YOUNG_SIDES = 0.5;

static const float RESIDUAL_COVER = 0.16;

static const float EDGE_WANDER = 0.4;
static const float RESIDUAL_WIDTH = 0.22;


static const float WAKE_TEAR = 0.3;


static const float BUBBLES_INSIDE = 0.3;
static const float OLD_BUBBLES = 0.4;

static const float SPLASH_YOUNG = 0.7;


static const float SPLASH_MOTTLE = 2.8;
static const float SPLASH_THINNEST = 0.3;



float wake_streaks(float band, float2 world, float beam, float time) {
    let along = world / (beam * STREAK_LENGTH);
    let braid = mx_noise_float(float3(along * 0.31 + 11.0, time * 0.02)) * 1.4
        + mx_noise_float(float3(along * 1.3 + 29.0, time * 0.04)) * 0.5;
    let across = band * STREAKS_ACROSS + braid;
    let coarse = mx_noise_float(float3(across, along.x, along.y + time * 0.015));
    let fine = mx_noise_float(float3(across * 2.3 + 17.0, along.x * 2.6 + 5.0, along.y * 2.6 + time * 0.03));
    let flecks = mx_noise_float(float3(across * 4.1 + 41.0, along * 6.0 + time * 0.05));
    return clamp((coarse * 0.55 + fine * 0.35 + flecks * 0.25) * 1.35 + 0.5, 0.0, 1.0);
}



float torn_foam(float cover, float pattern, float tear, float resolved) {
    let share = clamp(cover, 0.0, 1.0);
    let threshold = 1.0 - share;
    let width = max(min(tear, min(share, threshold)), 1e-4);
    return lerp(smoothstep(0.0, 1.0, share), smoothstep(threshold - width, threshold + width, pattern), resolved)
        * smoothstep(0.0, 1e-3, share);
}

struct TrailSample {
    float foam;
    float bubbles;
    float slick;
    float young;
};TrailSample trail_read(float2 at, float footprint) {
    
    if (wake.trail.x < 0.5) {
        return TrailSample(0.0, 0.0, 0.0, 0.0);
    }
    let foam_start = wake.shading[0].x;
    let foam_full = wake.shading[0].y;
    let foam_cover = wake.shading[0].z;
    let tear = wake.shading[0].w;
    let bubble_start = wake.shading[1].x;
    let bubble_full = wake.shading[1].y;
    let bubble_share = wake.shading[1].z;
    let bubble_tear = wake.shading[1].w;
    let lobes = wake.shading[2].x;
    let k = wake.shading[2].y;
    let f = wake.shading[2].z;
    let fine = wake.shading[2].w;
    let slick_full = wake.shading[3].x;
    let calm_share = wake.shading[3].y;
    let residue = wake.shading[3].z;
    var turbulence = 0.0;
    var slick = 0.0;
    
    var band = -1.0;
    var slick_band = -1.0;
    var beam = 10.0;
    var slick_beam = 10.0;
    var foam = 0.0;
    var bubbles = 0.0;
    var young = 0.0;
    var world = at;
    var strongest = -1;
    
    var slick_edge = 1.0;
    
    if (within(at, wake.trail_reach)) {
        
        world = at + float2(sway(at, k, 1.3) + sway(at.yx, k * 1.83, 4.1) * 0.5,
            sway(at.yx, k * 1.19, 2.9) + sway(at, k * 2.07, 0.7) * 0.5) * lobes;
        let count = int(wake.trail.x);
        for (var i = 0; i < count; i++) {
            if (!within(world, wake.tiles[4 * TILE_COUNT + i])) {
                continue;
            }
            let bounds = wake.tiles[i];
            let slick_row = wake.tiles[TILE_COUNT + i];
            let slick_uv = (world - slick_row.xy) / SLICK_EXTENT + 0.5;
            if (within(world, wake.tiles[3 * TILE_COUNT + i]) && inside_square(slick_uv)) {
                let wide = wp_sample_level(trail_atlas, wake_sampler, (slick_uv + bounds.zw) / TILES, 0.0);
                let value = wide.g * square_edge(slick_uv);
                if (value > slick) {
                    slick = value;
                    slick_band = track_coordinate(wide.a);
                    slick_beam = max(slick_row.z, 1.0);
                }
            }
            let uv = (world - bounds.xy) / WAKE_EXTENT + 0.5;
            if (within(world, wake.tiles[2 * TILE_COUNT + i]) && inside_square(uv)) {
                let tile = wp_sample_level(trail_atlas, wake_sampler, (uv + bounds.zw) / TILES, 0.0);
                let value = tile.r * square_edge(uv);
                if (value > turbulence) {
                    turbulence = value;
                    strongest = i;
                    beam = max(slick_row.z, 1.0);
                }
            }
        }
        
        
        if (strongest >= 0) {
            let bounds = wake.tiles[strongest];
            let uv = (at - bounds.xy) / WAKE_EXTENT + 0.5;
            band = track_coordinate(wp_sample_level(trail_atlas, wake_sampler, (uv + bounds.zw) / TILES, 0.0).b);
            if (band < 0.0) {
                
                
                let source = (world - bounds.xy) / WAKE_EXTENT + 0.5;
                let there = wp_sample_level(trail_atlas, wake_sampler, (source + bounds.zw) / TILES, 0.0).b;
                band = select(track_coordinate(there) >= 0.0, TRACK_RANGE, -1.0);
            }
        }
        let time = wake.trail.y;
        
        let resolved = 1.0 - smoothstep(0.15, 0.6, footprint * f);
        if (turbulence > 0.01) {
            
            let coarse = 1.0 - fine;
            let eddies = mx_noise_float(float3(world * f, time * 0.05)) * (coarse * 0.56)
                + mx_noise_float(float3(world * (f * 2.4) + 17.0, time * 0.09)) * (coarse * 0.44)
                + mx_noise_float(float3(world * (f * 6.0) + 41.0, time * 0.16)) * fine;
            var pattern = clamp(eddies * 1.3 + 0.5, 0.0, 1.0);
            young = smoothstep(YOUNG_START, YOUNG_FULL, turbulence);
            if (band < 0.0) {
                
                young = smoothstep(SPLASH_YOUNG, 1.0, turbulence);
            }
            var cover = smoothstep(foam_start, foam_full, turbulence) * foam_cover;
            var aerated = 1.0;
            if (band >= 0.0) {
                
                let wander = 1.0 + (mx_noise_float(float3(world / (beam * 2.2), time * 0.01)) * 0.7
                    + mx_noise_float(float3(world / (beam * 0.6) + 7.0, time * 0.02)) * 0.3) * EDGE_WANDER;
                let across = band * wander;
                
                let streaks = wake_streaks(band, world, beam, time);
                let middle = 1.0 - smoothstep(CORE_WIDTH * 0.35, CORE_WIDTH, across);
                let inside = 1.0 - smoothstep(0.75, 1.0, across);
                let edge = exp(-pow((across - EDGE_AT) / EDGE_WIDTH, 2.0));
                let old_cover = smoothstep(0.0, foam_full, turbulence)
                    * max(max(middle * CORE_COVER, inside * LACE_COVER), edge * EDGE_COVER);
                
                
                pattern = lerp(streaks, lerp(pattern, streaks, YOUNG_STREAKS), young);
                let young_cover = cover * (1.0 - smoothstep(0.35, 0.9, across) * YOUNG_SIDES) * (1.0 - smoothstep(0.8, 1.1, across));
                cover = lerp(old_cover, max(young_cover, edge * EDGE_COVER), young);
                
                
                let patches = smoothstep(0.2, 0.8, streaks * 0.5 + (eddies * 0.5 + 0.5) * 0.5);
                aerated = (1.0 - smoothstep(BUBBLES_INSIDE, 1.1, across)) * lerp(1.0, lerp(0.35, 1.0, patches), 1.0 - young)
                    * lerp(OLD_BUBBLES, 1.0, young);
            }
            if (band < 0.0) {
                
                
                
                let mottle = mx_noise_float(float3(world * (f / SPLASH_MOTTLE) + 53.0, time * 0.03)) * 0.9
                    + eddies * 0.35;
                foam = cover * lerp(SPLASH_THINNEST, 1.0, clamp(mottle + 0.6, 0.0, 1.0));
                pattern = clamp(mottle * 0.8 + 0.5, 0.0, 1.0);
            } else {
                foam = torn_foam(cover, pattern, max(tear, WAKE_TEAR), resolved);
            }
            bubbles = smoothstep(bubble_start, bubble_full, turbulence + eddies * bubble_tear) * (pattern * 0.4 + 0.6)
                * bubble_share * aerated;
        }
        
        
        if (slick > 0.01 && slick_band < 0.0) {
            slick_edge = 0.0;
        }
        if (slick > 0.01 && slick_band >= 0.0) {
            
            let wander = 1.0 + mx_noise_float(float3(world / (slick_beam * 3.1) + 23.0, time * 0.01)) * EDGE_WANDER;
            let across = slick_band * wander;
            slick_edge = 1.0 - smoothstep(0.45, 1.0, across);
            
            let strength = smoothstep(0.0, 0.6, slick);
            let middle = 1.0 - smoothstep(RESIDUAL_WIDTH * 0.4, RESIDUAL_WIDTH, across);
            let streaks = wake_streaks(slick_band * 0.5, world, slick_beam, time);
            let residual = torn_foam(strength * middle * RESIDUAL_COVER, streaks, tear, resolved);
            foam = max(foam, residual * (1.0 - young));
            let patches = smoothstep(0.25, 0.75, streaks);
            bubbles = max(bubbles, strength * (1.0 - smoothstep(0.2, 0.75, across)) * lerp(0.5, 1.0, patches) * residue);
        }
    }
    let calm = smoothstep(0.0, max(slick_full, 1e-6), slick) * slick_edge;
    return TrailSample(foam, bubbles, calm * calm_share, young);
}



float torpedo_foam(float2 at) {
    if (wake.trail.w < 0.5) {
        return 0.0;
    }
    let uv = (at - wake.torpedo.xy) / WAKE_EXTENT + 0.5;
    var energy = 0.0;
    if (uv.x > 0.0 && uv.x < 1.0 && uv.y > 0.0 && uv.y < 1.0) {
        let coverage = wp_sample_level(torpedo_field, wake_sampler, uv, 0.0).r;
        if (coverage > 0.01) {
            
            let time = wake.trail.z;
            let clumps = mx_noise_float(float3(at * 0.32, time * 0.12));
            let patches = mx_noise_float(float3(at * 0.09 + 31.0, time * 0.05));
            let edge = smoothstep(0.0, 0.03, uv.x) * (1.0 - smoothstep(0.97, 1.0, uv.x)) * smoothstep(0.0, 0.03, uv.y)
                * (1.0 - smoothstep(0.97, 1.0, uv.y));
            energy = coverage * clamp(clumps * 0.55 + patches * 0.5 + 0.74, 0.3, 1.0) * edge;
        }
    }
    return energy;
}





float hull_foam(float x, float z, float3 world) {
    var foam = 0.0;
    let wp_point = float4(world, 1.0);
    let eye = camera.position.xyz;
    let range = max(length(float3(eye.x - x, eye.y, eye.z - z)), 1.0);
    
    let finest = range * wake.hull.z / max(abs(eye.y) / range, 0.04) * 3.0;
    let count = int(wake.hull.x);
    for (var i = 0; i < count; i++) {
        let base = i * HULL_STRIDE;
        let bound = wake.hull_data[base];
        let dx = world.x - bound.x;
        let dz = world.z - bound.y;
        if (dx * dx + dz * dz >= bound.z) {
            continue;
        }
        let shape = wake.hull_data[base + 4];
        let drive = wake.hull_data[base + 5];
        let lx = dot(wake.hull_data[base + 1], wp_point);
        let lz = dot(wake.hull_data[base + 3], wp_point);
        let width = drive.z;
        let hull_length = drive.w;
        let half = shape.z;
        if (!(abs(lx) < half + width * 3.0 && lz > shape.w - width * 3.0 - shape.y
            && lz < shape.w + hull_length + width * 3.0 + shape.y)) {
            continue;
        }
        
        let ly = dot(wake.hull_data[base + 2], wp_point);
        let level = clamp((ly - PROFILE_LOWEST) / PROFILE_LEVEL_STEP, 0.0, float(PROFILE_LEVELS - 1));
        let lower = min(floor(level), float(PROFILE_LEVELS - 2));
        let rise = level - lower;
        let station = clamp((lz - shape.x) / shape.y, 0.0, float(PROFILE_STATIONS - 1));
        let first = min(floor(station), float(PROFILE_STATIONS - 2));
        let along = station - first;
        let cell = base + HULL_PROFILE + int(lower) * PROFILE_STATIONS + int(first);
        let below = wake.hull_data[cell];
        let above = wake.hull_data[cell + PROFILE_STATIONS];
        let breadth = lerp(lerp(below.xy, below.zw, along), lerp(above.xy, above.zw, along), rise);
        
        let edge = select(lx >= 0.0, lx - breadth.x, -lx - breadth.y);
        let blurred = max(width, finest);
        let across = (edge - blurred * 0.3) / blurred;
        let wp_line = exp(-(across * across)) * smoothstep(-0.6, 0.0, edge) * (width / blurred);
        let from_bow = max((lz - shape.w) / hull_length, 0.0);
        let strength = drive.x + drive.y * (1.0 - smoothstep(0.0, wake.hull.w, from_bow));
        let white = wp_line * strength;
        if (white > 0.01) {
            
            let time = wake.hull.y;
            let strands = mx_noise_float(float3(x * 0.21, z * 0.21, time * 0.35));
            let flecks = mx_noise_float(float3(x * 0.63 + 5.0, z * 0.63, time * 0.8));
            
            let detail = 1.0 - smoothstep(1.5, 6.0, finest);
            let noise = (strands * 0.6 + flecks * 0.4) * detail;
            foam = max(foam, smoothstep(0.1, 0.7, white + noise * 0.6) * min(white, 0.55));
        }
    }
    return foam;
}



static const int HULL_SIDES = HULL_PROFILE + PROFILE_LEVELS * PROFILE_STATIONS;
static const float PI = 3.141592653589793;

static const float SHELTER_FADE = 3.0;
static const float SHELTER_REACH = 5.0;

static const float MIRROR_EDGE = 0.02;


float side_top(int base, float station, bool starboard) {
    let first = min(floor(station), float(PROFILE_STATIONS - 2));
    let along = station - first;
    let cell = wake.hull_data[base + HULL_SIDES + int(first)];
    let height = lerp(cell.xy, cell.zw, along);
    return select(starboard, height.x, height.y);
}




float side_height(int base, float station, bool starboard, float3 local, float breadth, float3 up) {
    let top = float3(select(starboard, breadth, -breadth), side_top(base, station, starboard), local.z);
    return max(dot(up, top - local), 0.0);
}



float wall_end(float x, float k) {
    return atan(x) - atan(x * k) * k;
}




float4 hull_shelter(float3 world, float3 direction, float spread) {
    var open = 1.0;
    var mirror = 0.0;
    var outward = float2(0.0);
    var dominant = 0.0;
    let wp_point = float4(world, 1.0);
    let ray = float4(direction, 0.0);
    let edge_softness = max(spread, MIRROR_EDGE);
    let count = int(wake.hull.x);
    for (var i = 0; i < count; i++) {
        let base = i * HULL_STRIDE;
        let bound = wake.hull_data[base];
        let dx = world.x - bound.x;
        let dz = world.z - bound.y;
        if (dx * dx + dz * dz >= bound.w) {
            continue;
        }
        let across = wake.hull_data[base + 1];
        let row_y = wake.hull_data[base + 2];
        let row_z = wake.hull_data[base + 3];
        let shape = wake.hull_data[base + 4];
        let drive = wake.hull_data[base + 5];
        let shelter = wake.hull_data[base + 6];
        let lx = dot(across, wp_point);
        let ly = dot(row_y, wp_point);
        let lz = dot(row_z, wp_point);
        let bow = shape.w;
        let stern = shape.w + drive.w;
        let starboard = lx >= 0.0;
        let strength = shelter.x;
        let reach = shelter.y;
        
        if (!(abs(lx) < shape.z + reach && lz > bow - reach && lz < stern + reach)) {
            continue;
        }
        let first_station = (bow - shape.x) / shape.y;
        let last_station = (stern - shape.x) / shape.y;
        
        let station = clamp((lz - shape.x) / shape.y, first_station, last_station);
        let first = min(floor(station), float(PROFILE_STATIONS - 2));
        let along = station - first;
        let level = clamp((ly - PROFILE_LOWEST) / PROFILE_LEVEL_STEP, 0.0, float(PROFILE_LEVELS - 1));
        let lower = min(floor(level), float(PROFILE_LEVELS - 2));
        let rise = level - lower;
        let cell = base + HULL_PROFILE + int(lower) * PROFILE_STATIONS + int(first);
        let below = wake.hull_data[cell];
        let above = wake.hull_data[cell + PROFILE_STATIONS];
        let breadth = lerp(lerp(below.xy, below.zw, along), lerp(above.xy, above.zw, along), rise);
        let side = select(starboard, breadth.x, breadth.y);
        let out_dist = max(abs(lx) - side, 0.05);
        let up = float3(across.y, row_y.y, row_z.y);
        let wall = side_height(base, station, starboard, float3(lx, ly, lz), side, up);
        let fade = (1.0 - smoothstep(wall * SHELTER_FADE, wall * SHELTER_REACH + 1e-3, out_dist)) * strength;
        
        let ratio = wall / out_dist;
        let k = 1.0 / sqrt(ratio * ratio + 1.0);
        let hidden = clamp((wall_end((lz - bow) / out_dist, k) + wall_end((stern - lz) / out_dist, k)) / (2.0 * PI), 0.0, 0.5);
        let hides = hidden * fade;
        open *= 1.0 - hides;
        
        let local = float3(dot(across, ray), dot(row_y, ray), dot(row_z, ray));
        let toward = select(starboard, -local.x, local.x);
        let flat_length = max(length(local.xz), 1e-4);
        let travel = min(out_dist / max(toward, 1e-3), 4000.0);
        let hit = lz + local.z * travel;
        let hit_station = clamp((hit - shape.x) / shape.y, first_station, last_station);
        
        let top = atan2(max(side_top(base, hit_station, starboard) - ly, 0.0), travel * flat_length) - atan2(max(local.y, 0.0), flat_length);
        let ends = smoothstep(bow - shape.y, bow + shape.y, hit) * (1.0 - smoothstep(stern - shape.y, stern + shape.y, hit));
        let met = smoothstep(-edge_softness, edge_softness, top) * smoothstep(0.0, 0.05, toward) * ends * fade;
        mirror = max(mirror, met);
        
        if (max(met, hides) > dominant) {
            dominant = max(met, hides);
            outward = normalize(across.xz * select(starboard, 1.0, -1.0) + float2(1e-6, 0.0));
        }
    }
    return float4(1.0 - open, mirror, outward);
}



static const float HULL_ALBEDO = 0.3;
static const float SIDE_SKY = 0.5;
static const float SIDE_SUN = 1.0;

struct HullShelter {
    float3 irradiance;
    float sky_share;
    float3 side_radiance;
    float mirrored;
};HullShelter shelter_light(float4 shelter, float3 irradiance, float3 sun_irradiance, float3 sun) {
    let hidden = shelter.x;
    let outward = float3(shelter.z, 0.0, shelter.w);
    let sunlit = sun_irradiance * (max(dot(outward, sun), 0.0) * smoothstep(-0.1, 0.05, sun.y) * SIDE_SUN);
    let side = (irradiance * SIDE_SKY + sunlit) * HULL_ALBEDO;
    return HullShelter(lerp(irradiance, side, hidden), 1.0 - hidden * (1.0 - HULL_ALBEDO * SIDE_SKY), side / PI, shelter.y);
}


float3 shelter_reflect(HullShelter contact, float3 sky) {
    return lerp(sky, min(sky, contact.side_radiance), contact.mirrored);
}




float wake_height(float2 xz) {
    return wake_field(xz).x + bow_waves(xz.x, xz.y, true).height;
}

struct WakeSurface {
    float3 normal;
    float foam;
    float bubbles;
    float slick;
    float young;
    float variance;
};WakeSurface wake_surface(float2 xz, float3 world, float footprint) {
    let field = wake_field(xz);
    let base = normalize(float3(-field.y, 1.0, -field.z));
    let bow = bow_waves(xz.x, xz.y, false);
    let normal = normalize(float3(base.x - bow.slope.x * base.y, base.y, base.z - bow.slope.y * base.y));
    let trail = trail_read(xz, footprint);
    let fresh = max(max(max(field.w, 0.0), torpedo_foam(xz)), hull_foam(xz.x, xz.y, world));
    let other = max(fresh, bow.foam);
    
    
    let young = select(trail.foam > other, trail.young, select(bow.foam > fresh, bow.young, 1.0));
    return WakeSurface(normal, max(other, trail.foam), max(trail.bubbles, bow.bubbles), trail.slick, young, bow.variance);
}


