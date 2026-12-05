// WP04 source candidate, offline assembled before translation.
// Exact concatenation
#include "../translated/wp04_compat.slang"






uint wp_naval_ocean_mx_noise_mx_rotl(uint x, uint k) {
    return (x << k) | (x >> (32u - k));
}

uint wp_naval_ocean_mx_noise_mx_bjfinal(uint a_in, uint b_in, uint c_in) {
    var a = a_in;
    var b = b_in;
    var c = c_in;
    c ^= b;
    c -= wp_naval_ocean_mx_noise_mx_rotl(b, 14u);
    a ^= c;
    a -= wp_naval_ocean_mx_noise_mx_rotl(c, 11u);
    b ^= a;
    b -= wp_naval_ocean_mx_noise_mx_rotl(a, 25u);
    c ^= b;
    c -= wp_naval_ocean_mx_noise_mx_rotl(b, 16u);
    a ^= c;
    a -= wp_naval_ocean_mx_noise_mx_rotl(c, 4u);
    b ^= a;
    b -= wp_naval_ocean_mx_noise_mx_rotl(a, 14u);
    c ^= b;
    c -= wp_naval_ocean_mx_noise_mx_rotl(b, 24u);
    return c;
}

uint wp_naval_ocean_mx_noise_mx_hash_cell(int x, int y, int z) {
    
    let seed = 0xdeadbeefu + (3u << 2u) + 13u;
    return wp_naval_ocean_mx_noise_mx_bjfinal(seed + uint(x), seed + uint(y), seed + uint(z));
}

float wp_naval_ocean_mx_noise_mx_negate_if(float value, bool b) {
    return select(b, -value, value);
}

float wp_naval_ocean_mx_noise_mx_gradient_cell(uint hash, float x, float y, float z) {
    let h = hash & 15u;
    let u = select(h < 8u, x, y);
    let v = select(h < 4u, y, select(h == 12u || h == 14u, x, z));
    return wp_naval_ocean_mx_noise_mx_negate_if(u, (h & 1u) != 0u) + wp_naval_ocean_mx_noise_mx_negate_if(v, (h & 2u) != 0u);
}

float wp_naval_ocean_mx_noise_mx_fade(float t) {
    return t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
}

float wp_naval_ocean_mx_noise_mx_trilerp(float va, float vb, float vc, float vd, float ve, float vf, float vg, float vh, float s, float t, float r) {
    let si = 1.0 - s;
    let ti = 1.0 - t;
    let ri = 1.0 - r;
    return ri * (ti * (va * si + vb * s) + t * (vc * si + vd * s)) + r * (ti * (ve * si + vf * s) + t * (vg * si + vh * s));
}


float wp_naval_ocean_mx_noise_mx_noise_float(float3 p) {
    let cell = floor(p);
    let X = int(cell.x);
    let Y = int(cell.y);
    let Z = int(cell.z);
    let fx = p.x - cell.x;
    let fy = p.y - cell.y;
    let fz = p.z - cell.z;
    let u = wp_naval_ocean_mx_noise_mx_fade(fx);
    let v = wp_naval_ocean_mx_noise_mx_fade(fy);
    let w = wp_naval_ocean_mx_noise_mx_fade(fz);
    let result = wp_naval_ocean_mx_noise_mx_trilerp(
        wp_naval_ocean_mx_noise_mx_gradient_cell(wp_naval_ocean_mx_noise_mx_hash_cell(X, Y, Z), fx, fy, fz),
        wp_naval_ocean_mx_noise_mx_gradient_cell(wp_naval_ocean_mx_noise_mx_hash_cell(X + 1, Y, Z), fx - 1.0, fy, fz),
        wp_naval_ocean_mx_noise_mx_gradient_cell(wp_naval_ocean_mx_noise_mx_hash_cell(X, Y + 1, Z), fx, fy - 1.0, fz),
        wp_naval_ocean_mx_noise_mx_gradient_cell(wp_naval_ocean_mx_noise_mx_hash_cell(X + 1, Y + 1, Z), fx - 1.0, fy - 1.0, fz),
        wp_naval_ocean_mx_noise_mx_gradient_cell(wp_naval_ocean_mx_noise_mx_hash_cell(X, Y, Z + 1), fx, fy, fz - 1.0),
        wp_naval_ocean_mx_noise_mx_gradient_cell(wp_naval_ocean_mx_noise_mx_hash_cell(X + 1, Y, Z + 1), fx - 1.0, fy, fz - 1.0),
        wp_naval_ocean_mx_noise_mx_gradient_cell(wp_naval_ocean_mx_noise_mx_hash_cell(X, Y + 1, Z + 1), fx, fy - 1.0, fz - 1.0),
        wp_naval_ocean_mx_noise_mx_gradient_cell(wp_naval_ocean_mx_noise_mx_hash_cell(X + 1, Y + 1, Z + 1), fx - 1.0, fy - 1.0, fz - 1.0),
        u, v, w,
    );
    return 0.9820 * result;
}

















static const float wp_naval_ocean_wake_TILES = 8.0;
static const int wp_naval_ocean_wake_TILE_COUNT = 64;
static const float wp_naval_ocean_wake_WAKE_EXTENT = 1536.0;
static const float wp_naval_ocean_wake_SLICK_EXTENT = 4096.0;
static const float wp_naval_ocean_wake_EDGE_FADE = 0.03;
static const int wp_naval_ocean_wake_BOW_SLOTS = 8;
static const float wp_naval_ocean_wake_TAU = 6.283185307179586;

static const int wp_naval_ocean_wake_PROFILE_STATIONS = 32;
static const int wp_naval_ocean_wake_PROFILE_LEVELS = 7;
static const float wp_naval_ocean_wake_PROFILE_LEVEL_STEP = 2.0;
static const float wp_naval_ocean_wake_PROFILE_LOWEST = -6.0;
static const int wp_naval_ocean_wake_HULL_PROFILE = 7;
static const int wp_naval_ocean_wake_HULL_STRIDE = 263;

struct wp_naval_ocean_wake_Wake {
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
};[[vk::binding(5, 1)]] ConstantBuffer<wp_naval_ocean_wake_Wake> wp_naval_ocean_wake_wake : register(b5, space1);


static const float wp_naval_ocean_wake_MESH_REACH = 4096.0;







float wp_naval_ocean_wake_mesh_spacing(float2 xz) {
    let off = xz - wp_naval_ocean_wake_wake.torpedo.zw;
    if (wp_naval_ocean_wake_wake.shading[3].w > 0.5) {
        let range = length(off);
        return range * max(wp_naval_ocean_wake_wake.field.w, wp_naval_ocean_wake_wake.bow.w * range);
    }
    let reach = max(abs(off.x), abs(off.y));
    if (reach >= wp_naval_ocean_wake_MESH_REACH) {
        return max(wp_naval_ocean_wake_wake.bow.w, 2.0 * wp_naval_ocean_wake_wake.field.w * length(off));
    }
    let half = wp_naval_ocean_wake_MESH_REACH * exp2(-floor(log2(wp_naval_ocean_wake_MESH_REACH / max(reach, 1e-3))));
    return max(wp_naval_ocean_wake_wake.bow.w, wp_naval_ocean_wake_wake.field.w * half * (1.0 + smoothstep(0.6, 0.85, reach / half)));
}
[[vk::binding(6, 1)]] Texture2D<float4> wp_naval_ocean_wake_wake_display_a : register(t6, space1);
[[vk::binding(7, 1)]] Texture2D<float4> wp_naval_ocean_wake_wake_display_b : register(t7, space1);
[[vk::binding(8, 1)]] SamplerState wp_naval_ocean_wake_wake_sampler : register(s8, space1);
[[vk::binding(9, 1)]] Texture2D<float4> wp_naval_ocean_wake_trail_atlas : register(t9, space1);
[[vk::binding(10, 1)]] Texture2D<float4> wp_naval_ocean_wake_torpedo_field : register(t10, space1);



float wp_naval_ocean_wake_edge_fade(float2 uv) {
    return smoothstep(0.0, wp_naval_ocean_wake_EDGE_FADE, uv.x) * smoothstep(0.0, wp_naval_ocean_wake_EDGE_FADE, 1.0 - uv.x) * smoothstep(0.0, wp_naval_ocean_wake_EDGE_FADE, uv.y)
        * smoothstep(0.0, wp_naval_ocean_wake_EDGE_FADE, 1.0 - uv.y);
}



float4 wp_naval_ocean_wake_wake_field(float2 xz) {
    let size = max(wp_naval_ocean_wake_wake.field.z, 1.0);
    let uv_a = (xz - wp_naval_ocean_wake_wake.field_origins.xy) / size + 0.5;
    let uv_b = (xz - wp_naval_ocean_wake_wake.field_origins.zw) / size + 0.5;
    let a = wp_sample_level(wp_naval_ocean_wake_wake_display_a, wp_naval_ocean_wake_wake_sampler, uv_a, 0.0) * wp_naval_ocean_wake_edge_fade(uv_a);
    let b = wp_sample_level(wp_naval_ocean_wake_wake_display_b, wp_naval_ocean_wake_wake_sampler, uv_b, 0.0) * wp_naval_ocean_wake_edge_fade(uv_b);
    return a * wp_naval_ocean_wake_wake.field.x + b * wp_naval_ocean_wake_wake.field.y;
}



struct wp_naval_ocean_wake_BowWaveSample {
    float height;
    float2 slope;
    float foam;
    float bubbles;
    float young;
    float variance;
};static const float wp_naval_ocean_wake_BOW_ENTRANCE = 0.3;


static const float wp_naval_ocean_wake_CLIMB_LEAD = 0.15;
static const float wp_naval_ocean_wake_HEAP_REACH = 0.07;
static const float wp_naval_ocean_wake_HEAP_WIDTH = 0.2;
static const float wp_naval_ocean_wake_HEAP_SPREAD = 0.12;


static const float wp_naval_ocean_wake_CREST_INNER = 2.2;


static const float wp_naval_ocean_wake_CREST_TROUGH = 0.25;
static const float wp_naval_ocean_wake_CREST_TROUGH_INBOARD = 3.2;


static const float wp_naval_ocean_wake_BOW_RESIDUE_LENGTH = 0.16;
static const float wp_naval_ocean_wake_BOW_RESIDUE = 0.75;
static const float wp_naval_ocean_wake_BOW_RESIDUE_YOUNG = 0.7;

static const float wp_naval_ocean_wake_BOW_TEAR = 0.45;
static const float wp_naval_ocean_wake_BOW_LACE_TEAR = 1.0;







static const float wp_naval_ocean_wake_CUSP_T = 0.35355339;
static const float wp_naval_ocean_wake_CUSP_ZETA = 1.9645;
static const float wp_naval_ocean_wake_CUSP_LINE = 1.0;
static const float wp_naval_ocean_wake_CUSP_LINE_WIDTH = 1.2;

static const float wp_naval_ocean_wake_CUSP_LINE_GAIN = 1.15;


static const float wp_naval_ocean_wake_KELVIN_ROUGHNESS = 0.12;



static const float wp_naval_ocean_wake_CUSP_INTERIOR_FROM = 6.0;
static const float wp_naval_ocean_wake_CUSP_INTERIOR_TO = 9.0;


static const float wp_naval_ocean_wake_KELVIN_FINEST = 0.6;
static const float wp_naval_ocean_wake_KELVIN_ROUGHNESS_PATCH = 180.0;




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



static const float wp_naval_ocean_wake_TRACK_RANGE = 1.3;
static const float wp_naval_ocean_wake_TRACK_ZERO = 0.1;
float wp_naval_ocean_wake_track_coordinate(float encoded) {
    return select(encoded > wp_naval_ocean_wake_TRACK_ZERO * 0.5, (1.0 - (encoded - wp_naval_ocean_wake_TRACK_ZERO) / (1.0 - wp_naval_ocean_wake_TRACK_ZERO)) * wp_naval_ocean_wake_TRACK_RANGE, -1.0);
}



static const float wp_naval_ocean_wake_YOUNG_START = 0.45;
static const float wp_naval_ocean_wake_YOUNG_FULL = 0.85;

static const float wp_naval_ocean_wake_YOUNG_STREAKS = 0.35;

static const float wp_naval_ocean_wake_STREAKS_ACROSS = 9.0;
static const float wp_naval_ocean_wake_STREAK_LENGTH = 0.45;


static const float wp_naval_ocean_wake_CORE_COVER = 0.6;
static const float wp_naval_ocean_wake_CORE_WIDTH = 0.32;
static const float wp_naval_ocean_wake_LACE_COVER = 0.1;
static const float wp_naval_ocean_wake_EDGE_AT = 0.9;
static const float wp_naval_ocean_wake_EDGE_WIDTH = 0.09;
static const float wp_naval_ocean_wake_EDGE_COVER = 0.3;

static const float wp_naval_ocean_wake_YOUNG_SIDES = 0.5;

static const float wp_naval_ocean_wake_RESIDUAL_COVER = 0.16;

static const float wp_naval_ocean_wake_EDGE_WANDER = 0.4;
static const float wp_naval_ocean_wake_RESIDUAL_WIDTH = 0.22;


static const float wp_naval_ocean_wake_WAKE_TEAR = 0.3;


static const float wp_naval_ocean_wake_BUBBLES_INSIDE = 0.3;
static const float wp_naval_ocean_wake_OLD_BUBBLES = 0.4;

static const float wp_naval_ocean_wake_SPLASH_YOUNG = 0.7;


static const float wp_naval_ocean_wake_SPLASH_MOTTLE = 2.8;
static const float wp_naval_ocean_wake_SPLASH_THINNEST = 0.3;



float wp_naval_ocean_wake_wake_streaks(float band, float2 world, float beam, float time) {
    let along = world / (beam * wp_naval_ocean_wake_STREAK_LENGTH);
    let braid = wp_naval_ocean_mx_noise_mx_noise_float(float3(along * 0.31 + 11.0, time * 0.02)) * 1.4
        + wp_naval_ocean_mx_noise_mx_noise_float(float3(along * 1.3 + 29.0, time * 0.04)) * 0.5;
    let across = band * wp_naval_ocean_wake_STREAKS_ACROSS + braid;
    let coarse = wp_naval_ocean_mx_noise_mx_noise_float(float3(across, along.x, along.y + time * 0.015));
    let fine = wp_naval_ocean_mx_noise_mx_noise_float(float3(across * 2.3 + 17.0, along.x * 2.6 + 5.0, along.y * 2.6 + time * 0.03));
    let flecks = wp_naval_ocean_mx_noise_mx_noise_float(float3(across * 4.1 + 41.0, along * 6.0 + time * 0.05));
    return clamp((coarse * 0.55 + fine * 0.35 + flecks * 0.25) * 1.35 + 0.5, 0.0, 1.0);
}



float wp_naval_ocean_wake_torn_foam(float cover, float pattern, float tear, float resolved) {
    let share = clamp(cover, 0.0, 1.0);
    let threshold = 1.0 - share;
    let width = max(min(tear, min(share, threshold)), 1e-4);
    return lerp(smoothstep(0.0, 1.0, share), smoothstep(threshold - width, threshold + width, pattern), resolved)
        * smoothstep(0.0, 1e-3, share);
}

struct wp_naval_ocean_wake_TrailSample {
    float foam;
    float bubbles;
    float slick;
    float young;
};wp_naval_ocean_wake_TrailSample wp_naval_ocean_wake_trail_read(float2 at, float footprint) {
    
    if (wp_naval_ocean_wake_wake.trail.x < 0.5) {
        return wp_naval_ocean_wake_TrailSample(0.0, 0.0, 0.0, 0.0);
    }
    let foam_start = wp_naval_ocean_wake_wake.shading[0].x;
    let foam_full = wp_naval_ocean_wake_wake.shading[0].y;
    let foam_cover = wp_naval_ocean_wake_wake.shading[0].z;
    let tear = wp_naval_ocean_wake_wake.shading[0].w;
    let bubble_start = wp_naval_ocean_wake_wake.shading[1].x;
    let bubble_full = wp_naval_ocean_wake_wake.shading[1].y;
    let bubble_share = wp_naval_ocean_wake_wake.shading[1].z;
    let bubble_tear = wp_naval_ocean_wake_wake.shading[1].w;
    let lobes = wp_naval_ocean_wake_wake.shading[2].x;
    let k = wp_naval_ocean_wake_wake.shading[2].y;
    let f = wp_naval_ocean_wake_wake.shading[2].z;
    let fine = wp_naval_ocean_wake_wake.shading[2].w;
    let slick_full = wp_naval_ocean_wake_wake.shading[3].x;
    let calm_share = wp_naval_ocean_wake_wake.shading[3].y;
    let residue = wp_naval_ocean_wake_wake.shading[3].z;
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
    
    if (wp_naval_ocean_wake_within(at, wp_naval_ocean_wake_wake.trail_reach)) {
        
        world = at + float2(wp_naval_ocean_wake_sway(at, k, 1.3) + wp_naval_ocean_wake_sway(at.yx, k * 1.83, 4.1) * 0.5,
            wp_naval_ocean_wake_sway(at.yx, k * 1.19, 2.9) + wp_naval_ocean_wake_sway(at, k * 2.07, 0.7) * 0.5) * lobes;
        let count = int(wp_naval_ocean_wake_wake.trail.x);
        for (var i = 0; i < count; i++) {
            if (!wp_naval_ocean_wake_within(world, wp_naval_ocean_wake_wake.tiles[4 * wp_naval_ocean_wake_TILE_COUNT + i])) {
                continue;
            }
            let bounds = wp_naval_ocean_wake_wake.tiles[i];
            let slick_row = wp_naval_ocean_wake_wake.tiles[wp_naval_ocean_wake_TILE_COUNT + i];
            let slick_uv = (world - slick_row.xy) / wp_naval_ocean_wake_SLICK_EXTENT + 0.5;
            if (wp_naval_ocean_wake_within(world, wp_naval_ocean_wake_wake.tiles[3 * wp_naval_ocean_wake_TILE_COUNT + i]) && wp_naval_ocean_wake_inside_square(slick_uv)) {
                let wide = wp_sample_level(wp_naval_ocean_wake_trail_atlas, wp_naval_ocean_wake_wake_sampler, (slick_uv + bounds.zw) / wp_naval_ocean_wake_TILES, 0.0);
                let value = wide.g * wp_naval_ocean_wake_square_edge(slick_uv);
                if (value > slick) {
                    slick = value;
                    slick_band = wp_naval_ocean_wake_track_coordinate(wide.a);
                    slick_beam = max(slick_row.z, 1.0);
                }
            }
            let uv = (world - bounds.xy) / wp_naval_ocean_wake_WAKE_EXTENT + 0.5;
            if (wp_naval_ocean_wake_within(world, wp_naval_ocean_wake_wake.tiles[2 * wp_naval_ocean_wake_TILE_COUNT + i]) && wp_naval_ocean_wake_inside_square(uv)) {
                let tile = wp_sample_level(wp_naval_ocean_wake_trail_atlas, wp_naval_ocean_wake_wake_sampler, (uv + bounds.zw) / wp_naval_ocean_wake_TILES, 0.0);
                let value = tile.r * wp_naval_ocean_wake_square_edge(uv);
                if (value > turbulence) {
                    turbulence = value;
                    strongest = i;
                    beam = max(slick_row.z, 1.0);
                }
            }
        }
        
        
        if (strongest >= 0) {
            let bounds = wp_naval_ocean_wake_wake.tiles[strongest];
            let uv = (at - bounds.xy) / wp_naval_ocean_wake_WAKE_EXTENT + 0.5;
            band = wp_naval_ocean_wake_track_coordinate(wp_sample_level(wp_naval_ocean_wake_trail_atlas, wp_naval_ocean_wake_wake_sampler, (uv + bounds.zw) / wp_naval_ocean_wake_TILES, 0.0).b);
            if (band < 0.0) {
                
                
                let source = (world - bounds.xy) / wp_naval_ocean_wake_WAKE_EXTENT + 0.5;
                let there = wp_sample_level(wp_naval_ocean_wake_trail_atlas, wp_naval_ocean_wake_wake_sampler, (source + bounds.zw) / wp_naval_ocean_wake_TILES, 0.0).b;
                band = select(wp_naval_ocean_wake_track_coordinate(there) >= 0.0, wp_naval_ocean_wake_TRACK_RANGE, -1.0);
            }
        }
        let time = wp_naval_ocean_wake_wake.trail.y;
        
        let resolved = 1.0 - smoothstep(0.15, 0.6, footprint * f);
        if (turbulence > 0.01) {
            
            let coarse = 1.0 - fine;
            let eddies = wp_naval_ocean_mx_noise_mx_noise_float(float3(world * f, time * 0.05)) * (coarse * 0.56)
                + wp_naval_ocean_mx_noise_mx_noise_float(float3(world * (f * 2.4) + 17.0, time * 0.09)) * (coarse * 0.44)
                + wp_naval_ocean_mx_noise_mx_noise_float(float3(world * (f * 6.0) + 41.0, time * 0.16)) * fine;
            var pattern = clamp(eddies * 1.3 + 0.5, 0.0, 1.0);
            young = smoothstep(wp_naval_ocean_wake_YOUNG_START, wp_naval_ocean_wake_YOUNG_FULL, turbulence);
            if (band < 0.0) {
                
                young = smoothstep(wp_naval_ocean_wake_SPLASH_YOUNG, 1.0, turbulence);
            }
            var cover = smoothstep(foam_start, foam_full, turbulence) * foam_cover;
            var aerated = 1.0;
            if (band >= 0.0) {
                
                let wander = 1.0 + (wp_naval_ocean_mx_noise_mx_noise_float(float3(world / (beam * 2.2), time * 0.01)) * 0.7
                    + wp_naval_ocean_mx_noise_mx_noise_float(float3(world / (beam * 0.6) + 7.0, time * 0.02)) * 0.3) * wp_naval_ocean_wake_EDGE_WANDER;
                let across = band * wander;
                
                let streaks = wp_naval_ocean_wake_wake_streaks(band, world, beam, time);
                let middle = 1.0 - smoothstep(wp_naval_ocean_wake_CORE_WIDTH * 0.35, wp_naval_ocean_wake_CORE_WIDTH, across);
                let inside = 1.0 - smoothstep(0.75, 1.0, across);
                let edge = exp(-pow((across - wp_naval_ocean_wake_EDGE_AT) / wp_naval_ocean_wake_EDGE_WIDTH, 2.0));
                let old_cover = smoothstep(0.0, foam_full, turbulence)
                    * max(max(middle * wp_naval_ocean_wake_CORE_COVER, inside * wp_naval_ocean_wake_LACE_COVER), edge * wp_naval_ocean_wake_EDGE_COVER);
                
                
                pattern = lerp(streaks, lerp(pattern, streaks, wp_naval_ocean_wake_YOUNG_STREAKS), young);
                let young_cover = cover * (1.0 - smoothstep(0.35, 0.9, across) * wp_naval_ocean_wake_YOUNG_SIDES) * (1.0 - smoothstep(0.8, 1.1, across));
                cover = lerp(old_cover, max(young_cover, edge * wp_naval_ocean_wake_EDGE_COVER), young);
                
                
                let patches = smoothstep(0.2, 0.8, streaks * 0.5 + (eddies * 0.5 + 0.5) * 0.5);
                aerated = (1.0 - smoothstep(wp_naval_ocean_wake_BUBBLES_INSIDE, 1.1, across)) * lerp(1.0, lerp(0.35, 1.0, patches), 1.0 - young)
                    * lerp(wp_naval_ocean_wake_OLD_BUBBLES, 1.0, young);
            }
            if (band < 0.0) {
                
                
                
                let mottle = wp_naval_ocean_mx_noise_mx_noise_float(float3(world * (f / wp_naval_ocean_wake_SPLASH_MOTTLE) + 53.0, time * 0.03)) * 0.9
                    + eddies * 0.35;
                foam = cover * lerp(wp_naval_ocean_wake_SPLASH_THINNEST, 1.0, clamp(mottle + 0.6, 0.0, 1.0));
                pattern = clamp(mottle * 0.8 + 0.5, 0.0, 1.0);
            } else {
                foam = wp_naval_ocean_wake_torn_foam(cover, pattern, max(tear, wp_naval_ocean_wake_WAKE_TEAR), resolved);
            }
            bubbles = smoothstep(bubble_start, bubble_full, turbulence + eddies * bubble_tear) * (pattern * 0.4 + 0.6)
                * bubble_share * aerated;
        }
        
        
        if (slick > 0.01 && slick_band < 0.0) {
            slick_edge = 0.0;
        }
        if (slick > 0.01 && slick_band >= 0.0) {
            
            let wander = 1.0 + wp_naval_ocean_mx_noise_mx_noise_float(float3(world / (slick_beam * 3.1) + 23.0, time * 0.01)) * wp_naval_ocean_wake_EDGE_WANDER;
            let across = slick_band * wander;
            slick_edge = 1.0 - smoothstep(0.45, 1.0, across);
            
            let strength = smoothstep(0.0, 0.6, slick);
            let middle = 1.0 - smoothstep(wp_naval_ocean_wake_RESIDUAL_WIDTH * 0.4, wp_naval_ocean_wake_RESIDUAL_WIDTH, across);
            let streaks = wp_naval_ocean_wake_wake_streaks(slick_band * 0.5, world, slick_beam, time);
            let residual = wp_naval_ocean_wake_torn_foam(strength * middle * wp_naval_ocean_wake_RESIDUAL_COVER, streaks, tear, resolved);
            foam = max(foam, residual * (1.0 - young));
            let patches = smoothstep(0.25, 0.75, streaks);
            bubbles = max(bubbles, strength * (1.0 - smoothstep(0.2, 0.75, across)) * lerp(0.5, 1.0, patches) * residue);
        }
    }
    let calm = smoothstep(0.0, max(slick_full, 1e-6), slick) * slick_edge;
    return wp_naval_ocean_wake_TrailSample(foam, bubbles, calm * calm_share, young);
}



float wp_naval_ocean_wake_torpedo_foam(float2 at) {
    if (wp_naval_ocean_wake_wake.trail.w < 0.5) {
        return 0.0;
    }
    let uv = (at - wp_naval_ocean_wake_wake.torpedo.xy) / wp_naval_ocean_wake_WAKE_EXTENT + 0.5;
    var energy = 0.0;
    if (uv.x > 0.0 && uv.x < 1.0 && uv.y > 0.0 && uv.y < 1.0) {
        let coverage = wp_sample_level(wp_naval_ocean_wake_torpedo_field, wp_naval_ocean_wake_wake_sampler, uv, 0.0).r;
        if (coverage > 0.01) {
            
            let time = wp_naval_ocean_wake_wake.trail.z;
            let clumps = wp_naval_ocean_mx_noise_mx_noise_float(float3(at * 0.32, time * 0.12));
            let patches = wp_naval_ocean_mx_noise_mx_noise_float(float3(at * 0.09 + 31.0, time * 0.05));
            let edge = smoothstep(0.0, 0.03, uv.x) * (1.0 - smoothstep(0.97, 1.0, uv.x)) * smoothstep(0.0, 0.03, uv.y)
                * (1.0 - smoothstep(0.97, 1.0, uv.y));
            energy = coverage * clamp(clumps * 0.55 + patches * 0.5 + 0.74, 0.3, 1.0) * edge;
        }
    }
    return energy;
}





float wp_naval_ocean_wake_hull_foam(float x, float z, float3 world) {
    var foam = 0.0;
    let wp_point = float4(world, 1.0);
    let eye = wp_naval_camera_camera.position.xyz;
    let range = max(length(float3(eye.x - x, eye.y, eye.z - z)), 1.0);
    
    let finest = range * wp_naval_ocean_wake_wake.hull.z / max(abs(eye.y) / range, 0.04) * 3.0;
    let count = int(wp_naval_ocean_wake_wake.hull.x);
    for (var i = 0; i < count; i++) {
        let base = i * wp_naval_ocean_wake_HULL_STRIDE;
        let bound = wp_naval_ocean_wake_wake.hull_data[base];
        let dx = world.x - bound.x;
        let dz = world.z - bound.y;
        if (dx * dx + dz * dz >= bound.z) {
            continue;
        }
        let shape = wp_naval_ocean_wake_wake.hull_data[base + 4];
        let drive = wp_naval_ocean_wake_wake.hull_data[base + 5];
        let lx = dot(wp_naval_ocean_wake_wake.hull_data[base + 1], wp_point);
        let lz = dot(wp_naval_ocean_wake_wake.hull_data[base + 3], wp_point);
        let width = drive.z;
        let hull_length = drive.w;
        let half = shape.z;
        if (!(abs(lx) < half + width * 3.0 && lz > shape.w - width * 3.0 - shape.y
            && lz < shape.w + hull_length + width * 3.0 + shape.y)) {
            continue;
        }
        
        let ly = dot(wp_naval_ocean_wake_wake.hull_data[base + 2], wp_point);
        let level = clamp((ly - wp_naval_ocean_wake_PROFILE_LOWEST) / wp_naval_ocean_wake_PROFILE_LEVEL_STEP, 0.0, float(wp_naval_ocean_wake_PROFILE_LEVELS - 1));
        let lower = min(floor(level), float(wp_naval_ocean_wake_PROFILE_LEVELS - 2));
        let rise = level - lower;
        let station = clamp((lz - shape.x) / shape.y, 0.0, float(wp_naval_ocean_wake_PROFILE_STATIONS - 1));
        let first = min(floor(station), float(wp_naval_ocean_wake_PROFILE_STATIONS - 2));
        let along = station - first;
        let cell = base + wp_naval_ocean_wake_HULL_PROFILE + int(lower) * wp_naval_ocean_wake_PROFILE_STATIONS + int(first);
        let below = wp_naval_ocean_wake_wake.hull_data[cell];
        let above = wp_naval_ocean_wake_wake.hull_data[cell + wp_naval_ocean_wake_PROFILE_STATIONS];
        let breadth = lerp(lerp(below.xy, below.zw, along), lerp(above.xy, above.zw, along), rise);
        
        let edge = select(lx >= 0.0, lx - breadth.x, -lx - breadth.y);
        let blurred = max(width, finest);
        let across = (edge - blurred * 0.3) / blurred;
        let wp_line = exp(-(across * across)) * smoothstep(-0.6, 0.0, edge) * (width / blurred);
        let from_bow = max((lz - shape.w) / hull_length, 0.0);
        let strength = drive.x + drive.y * (1.0 - smoothstep(0.0, wp_naval_ocean_wake_wake.hull.w, from_bow));
        let white = wp_line * strength;
        if (white > 0.01) {
            
            let time = wp_naval_ocean_wake_wake.hull.y;
            let strands = wp_naval_ocean_mx_noise_mx_noise_float(float3(x * 0.21, z * 0.21, time * 0.35));
            let flecks = wp_naval_ocean_mx_noise_mx_noise_float(float3(x * 0.63 + 5.0, z * 0.63, time * 0.8));
            
            let detail = 1.0 - smoothstep(1.5, 6.0, finest);
            let noise = (strands * 0.6 + flecks * 0.4) * detail;
            foam = max(foam, smoothstep(0.1, 0.7, white + noise * 0.6) * min(white, 0.55));
        }
    }
    return foam;
}



static const int wp_naval_ocean_wake_HULL_SIDES = wp_naval_ocean_wake_HULL_PROFILE + wp_naval_ocean_wake_PROFILE_LEVELS * wp_naval_ocean_wake_PROFILE_STATIONS;
static const float wp_naval_ocean_wake_PI = 3.141592653589793;

static const float wp_naval_ocean_wake_SHELTER_FADE = 3.0;
static const float wp_naval_ocean_wake_SHELTER_REACH = 5.0;

static const float wp_naval_ocean_wake_MIRROR_EDGE = 0.02;


float wp_naval_ocean_wake_side_top(int base, float station, bool starboard) {
    let first = min(floor(station), float(wp_naval_ocean_wake_PROFILE_STATIONS - 2));
    let along = station - first;
    let cell = wp_naval_ocean_wake_wake.hull_data[base + wp_naval_ocean_wake_HULL_SIDES + int(first)];
    let height = lerp(cell.xy, cell.zw, along);
    return select(starboard, height.x, height.y);
}




float wp_naval_ocean_wake_side_height(int base, float station, bool starboard, float3 local, float breadth, float3 up) {
    let top = float3(select(starboard, breadth, -breadth), wp_naval_ocean_wake_side_top(base, station, starboard), local.z);
    return max(dot(up, top - local), 0.0);
}



float wp_naval_ocean_wake_wall_end(float x, float k) {
    return atan(x) - atan(x * k) * k;
}




float4 wp_naval_ocean_wake_hull_shelter(float3 world, float3 direction, float spread) {
    var open = 1.0;
    var mirror = 0.0;
    var outward = float2(0.0);
    var dominant = 0.0;
    let wp_point = float4(world, 1.0);
    let ray = float4(direction, 0.0);
    let edge_softness = max(spread, wp_naval_ocean_wake_MIRROR_EDGE);
    let count = int(wp_naval_ocean_wake_wake.hull.x);
    for (var i = 0; i < count; i++) {
        let base = i * wp_naval_ocean_wake_HULL_STRIDE;
        let bound = wp_naval_ocean_wake_wake.hull_data[base];
        let dx = world.x - bound.x;
        let dz = world.z - bound.y;
        if (dx * dx + dz * dz >= bound.w) {
            continue;
        }
        let across = wp_naval_ocean_wake_wake.hull_data[base + 1];
        let row_y = wp_naval_ocean_wake_wake.hull_data[base + 2];
        let row_z = wp_naval_ocean_wake_wake.hull_data[base + 3];
        let shape = wp_naval_ocean_wake_wake.hull_data[base + 4];
        let drive = wp_naval_ocean_wake_wake.hull_data[base + 5];
        let shelter = wp_naval_ocean_wake_wake.hull_data[base + 6];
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
        let first = min(floor(station), float(wp_naval_ocean_wake_PROFILE_STATIONS - 2));
        let along = station - first;
        let level = clamp((ly - wp_naval_ocean_wake_PROFILE_LOWEST) / wp_naval_ocean_wake_PROFILE_LEVEL_STEP, 0.0, float(wp_naval_ocean_wake_PROFILE_LEVELS - 1));
        let lower = min(floor(level), float(wp_naval_ocean_wake_PROFILE_LEVELS - 2));
        let rise = level - lower;
        let cell = base + wp_naval_ocean_wake_HULL_PROFILE + int(lower) * wp_naval_ocean_wake_PROFILE_STATIONS + int(first);
        let below = wp_naval_ocean_wake_wake.hull_data[cell];
        let above = wp_naval_ocean_wake_wake.hull_data[cell + wp_naval_ocean_wake_PROFILE_STATIONS];
        let breadth = lerp(lerp(below.xy, below.zw, along), lerp(above.xy, above.zw, along), rise);
        let side = select(starboard, breadth.x, breadth.y);
        let out_dist = max(abs(lx) - side, 0.05);
        let up = float3(across.y, row_y.y, row_z.y);
        let wall = wp_naval_ocean_wake_side_height(base, station, starboard, float3(lx, ly, lz), side, up);
        let fade = (1.0 - smoothstep(wall * wp_naval_ocean_wake_SHELTER_FADE, wall * wp_naval_ocean_wake_SHELTER_REACH + 1e-3, out_dist)) * strength;
        
        let ratio = wall / out_dist;
        let k = 1.0 / sqrt(ratio * ratio + 1.0);
        let hidden = clamp((wp_naval_ocean_wake_wall_end((lz - bow) / out_dist, k) + wp_naval_ocean_wake_wall_end((stern - lz) / out_dist, k)) / (2.0 * wp_naval_ocean_wake_PI), 0.0, 0.5);
        let hides = hidden * fade;
        open *= 1.0 - hides;
        
        let local = float3(dot(across, ray), dot(row_y, ray), dot(row_z, ray));
        let toward = select(starboard, -local.x, local.x);
        let flat_length = max(length(local.xz), 1e-4);
        let travel = min(out_dist / max(toward, 1e-3), 4000.0);
        let hit = lz + local.z * travel;
        let hit_station = clamp((hit - shape.x) / shape.y, first_station, last_station);
        
        let top = atan2(max(wp_naval_ocean_wake_side_top(base, hit_station, starboard) - ly, 0.0), travel * flat_length) - atan2(max(local.y, 0.0), flat_length);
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



static const float wp_naval_ocean_wake_HULL_ALBEDO = 0.3;
static const float wp_naval_ocean_wake_SIDE_SKY = 0.5;
static const float wp_naval_ocean_wake_SIDE_SUN = 1.0;

struct wp_naval_ocean_wake_HullShelter {
    float3 irradiance;
    float sky_share;
    float3 side_radiance;
    float mirrored;
};wp_naval_ocean_wake_HullShelter wp_naval_ocean_wake_shelter_light(float4 shelter, float3 irradiance, float3 sun_irradiance, float3 sun) {
    let hidden = shelter.x;
    let outward = float3(shelter.z, 0.0, shelter.w);
    let sunlit = sun_irradiance * (max(dot(outward, sun), 0.0) * smoothstep(-0.1, 0.05, sun.y) * wp_naval_ocean_wake_SIDE_SUN);
    let side = (irradiance * wp_naval_ocean_wake_SIDE_SKY + sunlit) * wp_naval_ocean_wake_HULL_ALBEDO;
    return wp_naval_ocean_wake_HullShelter(lerp(irradiance, side, hidden), 1.0 - hidden * (1.0 - wp_naval_ocean_wake_HULL_ALBEDO * wp_naval_ocean_wake_SIDE_SKY), side / wp_naval_ocean_wake_PI, shelter.y);
}


float3 wp_naval_ocean_wake_shelter_reflect(wp_naval_ocean_wake_HullShelter contact, float3 sky) {
    return lerp(sky, min(sky, contact.side_radiance), contact.mirrored);
}




float wp_naval_ocean_wake_wake_height(float2 xz) {
    return wp_naval_ocean_wake_wake_field(xz).x + wp_naval_ocean_wake_bow_waves(xz.x, xz.y, true).height;
}

struct wp_naval_ocean_wake_WakeSurface {
    float3 normal;
    float foam;
    float bubbles;
    float slick;
    float young;
    float variance;
};wp_naval_ocean_wake_WakeSurface wp_naval_ocean_wake_wake_surface(float2 xz, float3 world, float footprint) {
    let field = wp_naval_ocean_wake_wake_field(xz);
    let base = normalize(float3(-field.y, 1.0, -field.z));
    let bow = wp_naval_ocean_wake_bow_waves(xz.x, xz.y, false);
    let normal = normalize(float3(base.x - bow.slope.x * base.y, base.y, base.z - bow.slope.y * base.y));
    let trail = wp_naval_ocean_wake_trail_read(xz, footprint);
    let fresh = max(max(max(field.w, 0.0), wp_naval_ocean_wake_torpedo_foam(xz)), wp_naval_ocean_wake_hull_foam(xz.x, xz.y, world));
    let other = max(fresh, bow.foam);
    
    
    let young = select(trail.foam > other, trail.young, select(bow.foam > fresh, bow.young, 1.0));
    return wp_naval_ocean_wake_WakeSurface(normal, max(other, trail.foam), max(trail.bubbles, bow.bubbles), trail.slick, young, bow.variance);
}








float wp_naval_ocean_noise_noise_hash(int x, int y, uint seed_mix) {
    let h0 = (asuint(x) * 0x27d4eb2du) ^ (asuint(y) * 0x165667b1u) ^ seed_mix;
    let h1 = (h0 ^ (h0 >> 15u)) * 0x85ebca6bu;
    let h2 = (h1 ^ (h1 >> 13u)) * 0xc2b2ae35u;
    return float(h2 ^ (h2 >> 16u)) * (1.0 / 4294967296.0);
}

uint wp_naval_ocean_noise_noise_seed(uint seed) {
    return seed * 0x9e3779b9u;
}


float wp_naval_ocean_noise_value_noise(float2 p, uint seed) {
    let mixed = wp_naval_ocean_noise_noise_seed(seed);
    let cell = floor(p);
    let f = p - cell;
    let s = f * f * (3.0 - 2.0 * f);
    let x = int(cell.x);
    let y = int(cell.y);
    let top = lerp(wp_naval_ocean_noise_noise_hash(x, y, mixed), wp_naval_ocean_noise_noise_hash(x + 1, y, mixed), s.x);
    let bottom = lerp(wp_naval_ocean_noise_noise_hash(x, y + 1, mixed), wp_naval_ocean_noise_noise_hash(x + 1, y + 1, mixed), s.x);
    return lerp(top, bottom, s.y);
}













struct wp_naval_ocean_waves_WaveUniforms {
    float4 tile;
    float4 texels;
    float4 longest;
    float4 slopes;
    float4 slope_lengths;
    float4 gates;
    float4 gust_shares;
    float4 groups[3];
    float4 tail;
    float4 info;
    float4 wind;
    float4 gusts;
    float4 sea;
    float4 slick_shares;
    float4 wp_naval_ocean_waves_shore_heights;
    float4 wp_naval_ocean_waves_shore_exposure;
    float4 shore_waves;
    float4 shore;
    float4 shore_fetch[16];
};struct wp_naval_ocean_waves_HullSea {
    float4 slots[32];
    float4 wp_naval_ocean_waves_waves[2];
    float4 swell[16];
    float4 origin;
    float4 count;
    float4 clock;
};[[vk::binding(0, 2)]] Texture2DArray<float4> wp_naval_ocean_waves_field_displacement : register(t0, space2);
[[vk::binding(1, 2)]] Texture2DArray<float4> wp_naval_ocean_waves_field_derivatives : register(t1, space2);
[[vk::binding(2, 2)]] Texture2DArray<float4> wp_naval_ocean_waves_field_extras : register(t2, space2);
[[vk::binding(3, 2)]] SamplerState wp_naval_ocean_waves_field_sampler : register(s3, space2);
[[vk::binding(4, 2)]] ConstantBuffer<wp_naval_ocean_waves_WaveUniforms> wp_naval_ocean_waves_waves : register(b4, space2);
[[vk::binding(5, 2)]] ConstantBuffer<wp_naval_ocean_waves_HullSea> wp_naval_ocean_waves_hull_sea : register(b5, space2);


[[vk::binding(6, 2)]] Texture2D<float4> wp_naval_ocean_waves_shore_heights : register(t6, space2);
[[vk::binding(7, 2)]] Texture2D<float4> wp_naval_ocean_waves_shore_exposure : register(t7, space2);
[[vk::binding(8, 2)]] SamplerState wp_naval_ocean_waves_shore_sampler : register(s8, space2);

static const float wp_naval_ocean_waves_PI = 3.141592653589793;
static const uint wp_naval_ocean_waves_GROUP_SEED = 101u;
static const float wp_naval_ocean_waves_GROUP_EDGE = 0.06;

static const float wp_naval_ocean_waves_OLDEST = 6.0;

static const int wp_naval_ocean_waves_INVERSION_STEPS = 6;
static const float wp_naval_ocean_waves_INVERSION_DAMPING = 0.7;

float2 wp_naval_ocean_waves_field_uv(float2 xz, int i) {
    return xz / wp_naval_ocean_waves_waves.tile[i] + 0.5 / wp_naval_ocean_waves_waves.info.z;
}









static const float wp_naval_ocean_waves_SCATTER_CELL = 0.93;
static const uint wp_naval_ocean_waves_SCATTER_SEED = 211u;
static const float wp_naval_ocean_waves_SCATTER_FLOOR = 0.02;



struct wp_naval_ocean_waves_Scatter {
    float2 uv_a;
    float2 uv_b;
    float2 uv_c;
    float3 weights;
};float2 wp_naval_ocean_waves_scatter_shift(float2 vertex, int i) {
    let x = int(vertex.x);
    let y = int(vertex.y);
    let seed = wp_naval_ocean_noise_noise_seed(wp_naval_ocean_waves_SCATTER_SEED + uint(i));
    return float2(wp_naval_ocean_noise_noise_hash(x, y, seed), wp_naval_ocean_noise_noise_hash(x, y, seed ^ 0x5bd1e995u));
}

wp_naval_ocean_waves_Scatter wp_naval_ocean_waves_scatter(float2 xz, int i) {
    let uv = wp_naval_ocean_waves_field_uv(xz, i);
    if (i >= 2) {
        return wp_naval_ocean_waves_Scatter(uv, uv, uv, float3(1.0, 0.0, 0.0));
    }
    let p = float2(xz.x * 0.8 - xz.y * 0.6, xz.x * 0.6 + xz.y * 0.8) / (wp_naval_ocean_waves_waves.tile[i] * wp_naval_ocean_waves_SCATTER_CELL);
    
    let skewed = float2(p.x - p.y * 0.57735027, p.y * 1.15470054);
    let base = floor(skewed);
    let f = skewed - base;
    let z = 1.0 - f.x - f.y;
    var barycentric = float3(-z, 1.0 - f.y, 1.0 - f.x);
    var first = base + float2(1.0, 1.0);
    if (z > 0.0) {
        barycentric = float3(z, f.y, f.x);
        first = base;
    }
    let second = base + select(z > 0.0, float2(0.0, 1.0), float2(1.0, 0.0));
    let third = base + select(z > 0.0, float2(1.0, 0.0), float2(0.0, 1.0));
    let squared = barycentric * barycentric;
    let raised = squared * barycentric;
    let kept = select(raised < float3(max(raised.x, max(raised.y, raised.z)) * wp_naval_ocean_waves_SCATTER_FLOOR), float3(0.0), raised);
    return wp_naval_ocean_waves_Scatter(uv + wp_naval_ocean_waves_scatter_shift(first, i), uv + wp_naval_ocean_waves_scatter_shift(second, i), uv + wp_naval_ocean_waves_scatter_shift(third, i),
        kept / length(kept));
}


struct wp_naval_ocean_waves_Copies {
    float4 a;
    float4 b;
    float4 c;
};wp_naval_ocean_waves_Copies wp_naval_ocean_waves_copies_level(Texture2DArray<float4> map, wp_naval_ocean_waves_Scatter at, int i, float level) {
    var read = wp_naval_ocean_waves_Copies(float4(0.0), float4(0.0), float4(0.0));
    if (at.weights.x > 0.0) {
        read.a = wp_sample_level(map, wp_naval_ocean_waves_field_sampler, at.uv_a, i, level);
    }
    if (at.weights.y > 0.0) {
        read.b = wp_sample_level(map, wp_naval_ocean_waves_field_sampler, at.uv_b, i, level);
    }
    if (at.weights.z > 0.0) {
        read.c = wp_sample_level(map, wp_naval_ocean_waves_field_sampler, at.uv_c, i, level);
    }
    return read;
}


wp_naval_ocean_waves_Copies wp_naval_ocean_waves_copies_grad(Texture2DArray<float4> map, wp_naval_ocean_waves_Scatter at, int i, float2 dx, float2 dy) {
    var read = wp_naval_ocean_waves_Copies(float4(0.0), float4(0.0), float4(0.0));
    if (at.weights.x > 0.0) {
        read.a = wp_sample_grad(map, wp_naval_ocean_waves_field_sampler, at.uv_a, i, dx, dy);
    }
    if (at.weights.y > 0.0) {
        read.b = wp_sample_grad(map, wp_naval_ocean_waves_field_sampler, at.uv_b, i, dx, dy);
    }
    if (at.weights.z > 0.0) {
        read.c = wp_sample_grad(map, wp_naval_ocean_waves_field_sampler, at.uv_c, i, dx, dy);
    }
    return read;
}


float4 wp_naval_ocean_waves_mix_zero(wp_naval_ocean_waves_Copies read, wp_naval_ocean_waves_Scatter at) {
    return read.a * at.weights.x + read.b * at.weights.y + read.c * at.weights.z;
}


float4 wp_naval_ocean_waves_mix_mean(wp_naval_ocean_waves_Copies read, wp_naval_ocean_waves_Scatter at) {
    let shares = at.weights * at.weights;
    return read.a * shares.x + read.b * shares.y + read.c * shares.z;
}



float wp_naval_ocean_waves_mix_variance(wp_naval_ocean_waves_Copies extras, wp_naval_ocean_waves_Copies derivatives, wp_naval_ocean_waves_Scatter at) {
    let shares = at.weights * at.weights;
    return max(extras.a.z - dot(derivatives.a.xy, derivatives.a.xy), 0.0) * shares.x
        + max(extras.b.z - dot(derivatives.b.xy, derivatives.b.xy), 0.0) * shares.y
        + max(extras.c.z - dot(derivatives.c.xy, derivatives.c.xy), 0.0) * shares.z;
}




float wp_naval_ocean_waves_breaking_group(float2 xz, float foam, float bubbles, int i) {
    let group = wp_naval_ocean_waves_waves.groups[i];
    let wind = wp_naval_ocean_waves_waves.wind.xy;
    let fresh = clamp(bubbles / max(foam, 1e-5), exp(-wp_naval_ocean_waves_OLDEST), 1.0);
    let born = wp_naval_ocean_waves_waves.wind.z + log(fresh) * group.w;
    let along = dot(xz, wind) - born * group.z;
    let across = dot(xz, float2(-wind.y, wind.x));
    let cut = wp_naval_ocean_waves_waves.wind.w;
    return smoothstep(cut - wp_naval_ocean_waves_GROUP_EDGE, cut + wp_naval_ocean_waves_GROUP_EDGE, wp_naval_ocean_noise_value_noise(float2(along, across) * group.xy, wp_naval_ocean_waves_GROUP_SEED + uint(i)));
}




struct wp_naval_ocean_waves_Shore {
    float4 scales;
    float depth;
    float arriving;
};static const float wp_naval_ocean_waves_SHORE_BREAKING = 0.42;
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

bool wp_naval_ocean_waves_shore_inside(float2 uv) {
    return all(uv >= float2(0.0)) && all(uv <= float2(1.0));
}

float2 wp_naval_ocean_waves_shore_height(float2 uv) {
    let height = wp_sample_level(wp_naval_ocean_waves_shore_heights, wp_naval_ocean_waves_shore_sampler, uv, 0.0).rg;
    return float2(height.x / max(height.y, 0.5), height.y);
}

wp_naval_ocean_waves_Shore wp_naval_ocean_waves_shore_at(float2 xz) {
    if (wp_naval_ocean_waves_waves.shore.x < 0.5) {
        return wp_naval_ocean_waves_Shore(float4(1.0), wp_naval_ocean_waves_SHORE_DEEP, 0.0);
    }
    let heights_uv = (xz - wp_naval_ocean_waves_waves.shore_heights.xy) * wp_naval_ocean_waves_waves.shore_heights.zw;
    var depth = wp_naval_ocean_waves_SHORE_DEEP;
    if (wp_naval_ocean_waves_shore_inside(heights_uv)) {
        let height = wp_naval_ocean_waves_shore_height(heights_uv);
        depth = select(height.y >= 0.5, -height.x, wp_naval_ocean_waves_SHORE_DEEP);
    }
    let exposure_uv = (xz - wp_naval_ocean_waves_waves.shore_exposure.xy) * wp_naval_ocean_waves_waves.shore_exposure.zw;
    var fetch = float2(wp_naval_ocean_waves_SHORE_OPEN_KM);
    if (wp_naval_ocean_waves_shore_inside(exposure_uv)) {
        fetch = wp_sample_level(wp_naval_ocean_waves_shore_exposure, wp_naval_ocean_waves_shore_sampler, exposure_uv, 0.0).rg;
    }
    
    let entry = clamp(log(max(fetch.x, 1e-4) / wp_naval_ocean_waves_SHORE_FETCH_LEAST_KM) / log(wp_naval_ocean_waves_SHORE_OPEN_KM / wp_naval_ocean_waves_SHORE_FETCH_LEAST_KM)
        * wp_naval_ocean_waves_SHORE_FETCH_LAST, 0.0, wp_naval_ocean_waves_SHORE_FETCH_LAST);
    let below = min(uint(entry), uint(wp_naval_ocean_waves_SHORE_FETCH_LAST) - 1u);
    var scales = lerp(wp_naval_ocean_waves_waves.shore_fetch[below], wp_naval_ocean_waves_waves.shore_fetch[below + 1u], entry - float(below));
    
    let fill = 1.0 - exp(-max(fetch.y, 0.0) * wp_naval_ocean_waves_waves.shore.z);
    scales.w = min(fill / (1.0 - exp(-wp_naval_ocean_waves_SHORE_OPEN_KM * wp_naval_ocean_waves_waves.shore.z)), 1.0);
    let arriving = length(wp_naval_ocean_waves_waves.shore_waves * scales);
    
    scales = min(scales, wp_naval_ocean_waves_SHORE_BREAKING * max(depth, 0.0) / max(wp_naval_ocean_waves_waves.shore_waves, float4(1e-3)));
    return wp_naval_ocean_waves_Shore(scales, depth, arriving);
}



float wp_naval_ocean_waves_shore_whitecaps(wp_naval_ocean_waves_Shore shore) {
    let open = dot(wp_naval_ocean_waves_waves.shore_waves.xyz, wp_naval_ocean_waves_waves.shore_waves.xyz);
    if (wp_naval_ocean_waves_waves.shore.x < 0.5 || open <= 0.0) {
        return 1.0;
    }
    let kept = shore.scales.xyz * wp_naval_ocean_waves_waves.shore_waves.xyz;
    return dot(kept, kept) / open;
}


float wp_naval_ocean_waves_shore_slope(float2 xz, float bed) {
    let size = float2(wp_dims(wp_naval_ocean_waves_shore_heights));
    let uv = (xz - wp_naval_ocean_waves_waves.shore_heights.xy) * wp_naval_ocean_waves_waves.shore_heights.zw;
    let du = float2(1.0 / size.x, 0.0);
    let dv = float2(0.0, 1.0 / size.y);
    let right = wp_naval_ocean_waves_shore_height(uv + du);
    let left = wp_naval_ocean_waves_shore_height(uv - du);
    let next = wp_naval_ocean_waves_shore_height(uv + dv);
    let prev = wp_naval_ocean_waves_shore_height(uv - dv);
    let forward_valid = float2(right.y, next.y) >= float2(0.5);
    let backward_valid = float2(left.y, prev.y) >= float2(0.5);
    let forward = select(forward_valid, float2(right.x, next.x), float2(bed));
    let backward = select(backward_valid, float2(left.x, prev.x), float2(bed));
    
    let steps = float2(select(forward_valid.x && backward_valid.x, 2.0, 1.0),
        select(forward_valid.y && backward_valid.y, 2.0, 1.0));
    return length((forward - backward) * size * wp_naval_ocean_waves_waves.shore_heights.zw / steps);
}








float2 wp_naval_ocean_waves_surf(float2 xz, wp_naval_ocean_waves_Shore shore, float across, float along) {
    let breaking = shore.arriving / wp_naval_ocean_waves_SHORE_BREAKING;
    let frequency = wp_naval_ocean_waves_waves.shore.y;
    if (breaking < 0.1 || shore.depth <= 0.0 || shore.depth >= breaking || frequency <= 0.0) {
        return float2(0.0);
    }
    let depth = shore.depth;
    let slope = clamp(wp_naval_ocean_waves_shore_slope(xz, -depth), wp_naval_ocean_waves_SURF_GENTLEST, 1.0);
    let phase = wp_naval_ocean_waves_waves.shore.w + frequency * 2.0 * sqrt(depth) / (slope * sqrt(wp_naval_ocean_waves_SURF_GRAVITY));
    let spacing = 6.2831853 * sqrt(wp_naval_ocean_waves_SURF_GRAVITY * depth) / frequency;
    let resolved = smoothstep(2.0, 6.0, spacing / max(across, 1e-3));
    let wp_line = lerp(wp_naval_ocean_waves_SURF_LINE_MEAN, smoothstep(0.35, 0.85, 0.5 + 0.5 * cos(phase)), resolved);
    let which = floor(phase / 6.2831853 + 0.5);
    let tear = wp_naval_ocean_noise_value_noise(xz / wp_naval_ocean_waves_SURF_TEAR + float2(which * 7.31, which * 3.17), 613u);
    let tear_shown = (1.0 - smoothstep(wp_naval_ocean_waves_SURF_TEAR * 0.25, wp_naval_ocean_waves_SURF_TEAR * 0.6, along)) * resolved;
    let fresh = wp_line * lerp(wp_naval_ocean_waves_SURF_TORN_MEAN, smoothstep(0.2, 0.5, tear), tear_shown);
    let zone = smoothstep(1.0, 0.75, depth / breaking);
    return float2(lerp(wp_naval_ocean_waves_SURF_RESIDUE, 1.0, fresh), fresh) * zone;
}


float2 wp_naval_ocean_waves_surf_at(float2 xz, float across, float along) {
    if (wp_naval_ocean_waves_waves.shore.x < 0.5) {
        return float2(0.0);
    }
    return wp_naval_ocean_waves_surf(xz, wp_naval_ocean_waves_shore_at(xz), across, along);
}



float4 wp_naval_ocean_waves_long_wave(Texture2DArray<float4> map, float2 xz, float fine) {
    let level = clamp(max(fine, wp_naval_ocean_waves_hull_sea.origin.z), 0.0, wp_naval_ocean_waves_waves.info.x);
    let at = wp_naval_ocean_waves_scatter(xz, 0);
    return wp_naval_ocean_waves_mix_zero(wp_naval_ocean_waves_copies_level(map, at, 0, level), at) * wp_naval_ocean_waves_hull_sea.origin.w;
}


bool wp_naval_ocean_waves_hull_sea_everywhere() {
    return wp_naval_ocean_waves_hull_sea.count.y > 0.5;
}



float wp_naval_ocean_waves_hull_weight(float2 xz) {
    if (wp_naval_ocean_waves_hull_sea_everywhere()) {
        return 1.0;
    }
    var keep = 1.0;
    let count = int(wp_naval_ocean_waves_hull_sea.count.x);
    for (var i = 0; i < count; i++) {
        let a = wp_naval_ocean_waves_hull_sea.slots[i * 2];
        let b = wp_naval_ocean_waves_hull_sea.slots[i * 2 + 1];
        let relative = xz - a.xy;
        let t = clamp(dot(relative, a.zw), -b.x, b.x);
        let distance = length(relative - a.zw * t);
        keep *= 1.0 - b.w * (1.0 - smoothstep(b.y, b.z, distance));
    }
    return 1.0 - keep;
}


float3 wp_naval_ocean_waves_hull_weight_gradient(float2 xz) {
    if (wp_naval_ocean_waves_hull_sea_everywhere()) {
        return float3(1.0, 0.0, 0.0);
    }
    var keep = 1.0;
    var gradient = float2(0.0);
    let count = int(wp_naval_ocean_waves_hull_sea.count.x);
    for (var i = 0; i < count; i++) {
        let a = wp_naval_ocean_waves_hull_sea.slots[i * 2];
        let b = wp_naval_ocean_waves_hull_sea.slots[i * 2 + 1];
        let relative = xz - a.xy;
        let t = clamp(dot(relative, a.zw), -b.x, b.x);
        let offset = relative - a.zw * t;
        let distance = length(offset);
        let span = max(b.z - b.y, 1e-3);
        let s = clamp((distance - b.y) / span, 0.0, 1.0);
        let w = b.w * (1.0 - s * s * (3.0 - 2.0 * s));
        let rate = b.w * s * (1.0 - s) * -6.0 / span / max(distance, 1e-3);
        gradient = gradient * (1.0 - w) - offset * rate * keep;
        keep *= 1.0 - w;
    }
    return float3(1.0 - keep, -gradient);
}


struct wp_naval_ocean_waves_HullBlend {
    float lowpass;
    float sea;
    float2 lowpass_gradient;
    float2 sea_gradient;
};wp_naval_ocean_waves_HullBlend wp_naval_ocean_waves_hull_blend(float w, float2 gradient) {
    let n = rsqrt(1.0 - w * 2.0 + w * w * 2.0);
    let dn = (1.0 - w * 2.0) * n * n * n;
    return wp_naval_ocean_waves_HullBlend(n * (1.0 - w) - 1.0, n * w, gradient * (dn * (1.0 - w) - n), gradient * (dn * w + n));
}










float wp_naval_ocean_waves_swell_keep(int j, float free) {
    let share = select(j == 0, wp_naval_ocean_waves_hull_sea.count.z, wp_naval_ocean_waves_hull_sea.count.w) * (1.0 - wp_naval_ocean_waves_hull_sea.clock.x);
    return sqrt(max(1.0 - free * free * (1.0 - share), 0.0));
}




float wp_naval_ocean_waves_swell_freedom(float2 at) {
    if (!wp_naval_ocean_waves_hull_sea_everywhere()) {
        return 0.0;
    }
    var free = 1.0;
    let count = int(wp_naval_ocean_waves_hull_sea.count.x);
    for (var i = 0; i < count; i++) {
        let a = wp_naval_ocean_waves_hull_sea.slots[i * 2];
        let b = wp_naval_ocean_waves_hull_sea.slots[i * 2 + 1];
        let relative = at - a.xy;
        let t = clamp(dot(relative, a.zw), -b.x, b.x);
        free *= smoothstep(b.y, b.z, length(relative - a.zw * t));
    }
    return lerp(free, 1.0, wp_naval_ocean_waves_hull_sea.clock.x);
}



float wp_naval_ocean_waves_swell_component_height(float4 wave, float2 relative, float scale, float spacing) {
    let k = length(wave.xy);
    let fade = select(spacing > 0.0, 1.0 - smoothstep(wp_naval_ocean_waves_PI / 2.0, wp_naval_ocean_waves_PI, spacing * k), 1.0);
    return wave.z * scale * fade * sin(dot(wave.xy, relative) + wave.w);
}




float wp_naval_ocean_waves_hull_height(float2 at, float spacing, float shelter) {
    let relative = at - wp_naval_ocean_waves_hull_sea.origin.xy;
    let free = wp_naval_ocean_waves_swell_freedom(at);
    var height = 0.0;
    for (var j = 0; j < 2; j++) {
        height += wp_naval_ocean_waves_swell_component_height(wp_naval_ocean_waves_hull_sea.waves[j], relative, wp_naval_ocean_waves_swell_keep(j, free), spacing);
    }
    if (free > 0.0) {
        for (var i = 0; i < 16; i++) {
            height += wp_naval_ocean_waves_swell_component_height(wp_naval_ocean_waves_hull_sea.swell[i], relative, free, spacing);
        }
    }
    return height * lerp(1.0, shelter, free);
}




float4 wp_naval_ocean_waves_swell_component_surface(float4 wave, float2 relative, float scale, float footprint) {
    let k = length(wave.xy);
    let amplitude = wave.z * scale;
    let phase = dot(wave.xy, relative) + wave.w;
    let resolved = exp(pow(footprint * k, 2.0) / -8.0);
    let steepness = amplitude * k;
    return float4(amplitude * sin(phase), wave.xy * (amplitude * cos(phase) * resolved),
        steepness * steepness * 0.5 * (1.0 - resolved * resolved));
}




float4 wp_naval_ocean_waves_hull_sea_surface(float2 at, float footprint, float shelter) {
    let relative = at - wp_naval_ocean_waves_hull_sea.origin.xy;
    let free = wp_naval_ocean_waves_swell_freedom(at);
    var result = float4(0.0);
    for (var j = 0; j < 2; j++) {
        result += wp_naval_ocean_waves_swell_component_surface(wp_naval_ocean_waves_hull_sea.waves[j], relative, wp_naval_ocean_waves_swell_keep(j, free), footprint);
    }
    if (free > 0.0) {
        for (var i = 0; i < 16; i++) {
            result += wp_naval_ocean_waves_swell_component_surface(wp_naval_ocean_waves_hull_sea.swell[i], relative, free, footprint);
        }
    }
    let kept = lerp(1.0, shelter, free);
    return result * float4(kept, kept, kept, kept * kept);
}


bool wp_naval_ocean_waves_hull_sea_active() {
    return wp_naval_ocean_waves_hull_sea.count.x > 0.5 || wp_naval_ocean_waves_hull_sea_everywhere();
}




float3 wp_naval_ocean_waves_displacement(float2 xz, float spacing) {
    let shore = wp_naval_ocean_waves_shore_at(xz);
    var sum = float3(0.0);
    for (var i = 0; i < int(wp_naval_ocean_waves_waves.info.y); i++) {
        let level = clamp(log2(spacing * wp_naval_ocean_waves_waves.texels[i]), 0.0, wp_naval_ocean_waves_waves.info.x);
        let fade = 1.0 - smoothstep(wp_naval_ocean_waves_waves.longest[i] * 0.25, wp_naval_ocean_waves_waves.longest[i] * 0.5, spacing);
        let at = wp_naval_ocean_waves_scatter(xz, i);
        sum += wp_naval_ocean_waves_mix_zero(wp_naval_ocean_waves_copies_level(wp_naval_ocean_waves_field_displacement, at, i, level), at).xyz * (fade * shore.scales[i]);
    }
    if (!wp_naval_ocean_waves_hull_sea_active()) {
        return sum;
    }
    let long_fade = 1.0 - smoothstep(wp_naval_ocean_waves_waves.longest[0] * 0.25, wp_naval_ocean_waves_waves.longest[0] * 0.5, spacing);
    let long = wp_naval_ocean_waves_long_wave(wp_naval_ocean_waves_field_displacement, xz, log2(spacing * wp_naval_ocean_waves_waves.texels[0])).xyz * (long_fade * shore.scales.x);
    let blend = wp_naval_ocean_waves_hull_blend(wp_naval_ocean_waves_hull_weight(xz), float2(0.0));
    let moved = sum + long * blend.lowpass;
    return float3(moved.x, moved.y + blend.sea * wp_naval_ocean_waves_hull_height(xz + moved.xz, spacing, shore.scales.w), moved.z);
}




struct wp_naval_ocean_waves_HullSurface {
    float2 slope;
    float3 strain;
    float2 world;
    float variance;
};wp_naval_ocean_waves_HullSurface wp_naval_ocean_waves_hull_surface(float2 xz, float2 at, float footprint, wp_naval_ocean_waves_Shore shore) {
    let weight = wp_naval_ocean_waves_hull_weight_gradient(xz);
    let blend = wp_naval_ocean_waves_hull_blend(weight.x, weight.yz);
    let level = log2(footprint * wp_naval_ocean_waves_waves.texels[0]);
    let derivatives = wp_naval_ocean_waves_long_wave(wp_naval_ocean_waves_field_derivatives, xz, level) * shore.scales.x;
    let extras = wp_naval_ocean_waves_long_wave(wp_naval_ocean_waves_field_extras, xz, level) * shore.scales.x;
    let height = wp_naval_ocean_waves_long_wave(wp_naval_ocean_waves_field_displacement, xz, level).y * shore.scales.x;
    let sea = wp_naval_ocean_waves_hull_sea_surface(at, footprint, shore.scales.w);
    return wp_naval_ocean_waves_HullSurface(
        derivatives.xy * blend.lowpass,
        float3(derivatives.zw, extras.x) * blend.lowpass,
        sea.yz * blend.sea + blend.lowpass_gradient * height + blend.sea_gradient * sea.x,
        sea.w * blend.sea * blend.sea,
    );
}


float2 wp_naval_ocean_waves_horizontal(float2 at, float4 scales) {
    var sum = float2(0.0);
    for (var i = 0; i < int(wp_naval_ocean_waves_waves.info.y); i++) {
        let copies = wp_naval_ocean_waves_scatter(at, i);
        sum += wp_naval_ocean_waves_mix_zero(wp_naval_ocean_waves_copies_level(wp_naval_ocean_waves_field_displacement, copies, i, 0.0), copies).xz * scales[i];
    }
    return sum;
}






float wp_naval_ocean_waves_drawn_height_at(float2 xz, float spacing) {
    var grid = xz;
    var moved = wp_naval_ocean_waves_displacement(grid, spacing);
    for (var step = 0; step < wp_naval_ocean_waves_INVERSION_STEPS; step++) {
        let target_point = xz - moved.xz;
        if (step == 0) {
            grid = target_point;
        } else {
            grid += (target_point - grid) * wp_naval_ocean_waves_INVERSION_DAMPING;
        }
        moved = wp_naval_ocean_waves_displacement(grid, spacing);
    }
    return moved.y;
}




float wp_naval_ocean_waves_height_at(float2 xz) {
    let shore = wp_naval_ocean_waves_shore_at(xz);
    let hulls = wp_naval_ocean_waves_hull_blend(wp_naval_ocean_waves_hull_weight(xz), float2(0.0));
    let lowpass = hulls.lowpass * shore.scales.x;
    var long = wp_naval_ocean_waves_long_wave(wp_naval_ocean_waves_field_displacement, xz, 0.0).xz * lowpass;
    var grid = xz;
    for (var step = 0; step < wp_naval_ocean_waves_INVERSION_STEPS; step++) {
        let target_point = xz - (wp_naval_ocean_waves_horizontal(grid, shore.scales) + long);
        if (step == 0) {
            grid = target_point;
            long = wp_naval_ocean_waves_long_wave(wp_naval_ocean_waves_field_displacement, grid, 0.0).xz * lowpass;
        } else {
            grid += (target_point - grid) * wp_naval_ocean_waves_INVERSION_DAMPING;
        }
    }
    var height = 0.0;
    for (var i = 0; i < int(wp_naval_ocean_waves_waves.info.y); i++) {
        let at = wp_naval_ocean_waves_scatter(grid, i);
        height += wp_naval_ocean_waves_mix_zero(wp_naval_ocean_waves_copies_level(wp_naval_ocean_waves_field_displacement, at, i, 0.0), at).y * shore.scales[i];
    }
    return height + wp_naval_ocean_waves_long_wave(wp_naval_ocean_waves_field_displacement, grid, 0.0).y * lowpass
        + wp_naval_ocean_waves_hull_height(xz, 0.0, shore.scales.w) * hulls.sea;
}







struct wp_naval_camera_Camera {
    float4x4 view;
    float4x4 projection;
    float4x4 view_projection;
    float4x4 inverse_view;
    float4x4 inverse_projection;
    float4x4 inverse_view_projection;
    float3 position;
    float time;
    float4 viewport;
    float near;
    float far;
    float tan_half_fov_y;
    float aspect;
    float dt;
    uint frame;
    float curvature;
    uint padding;
};[[vk::binding(0, 0)]] ConstantBuffer<wp_naval_camera_Camera> wp_naval_camera_camera : register(b0, space0);





float3 wp_naval_camera_curved(float3 world) {
    let across = world.xz - wp_naval_camera_camera.position.xz;
    return float3(world.x, world.y - wp_naval_camera_camera.curvature * dot(across, across), world.z);
}

float4 wp_naval_camera_world_to_clip(float3 world) {
    return mul(float4(wp_naval_camera_curved(world), 1.0), wp_naval_camera_camera.view_projection);
}



float2 wp_naval_camera_ndc_from_pixel(float2 pixel) {
    let uv = pixel * wp_naval_camera_camera.viewport.zw;
    return float2(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0);
}


float3 wp_naval_camera_view_ray(float2 ndc) {
    let near_point = mul(float4(ndc, 1.0, 1.0), wp_naval_camera_camera.inverse_view_projection);
    return normalize(near_point.xyz / near_point.w - wp_naval_camera_camera.position);
}




float wp_naval_camera_view_depth(float depth) {
    return wp_naval_camera_camera.far * wp_naval_camera_camera.near / (depth * (wp_naval_camera_camera.far - wp_naval_camera_camera.near) + wp_naval_camera_camera.near);
}












struct MarkerVertex {
    float4 clip : SV_Position;
    [[vk::location(0)]] float4 color : TEXCOORD0;
    [[vk::location(1)]] float2 sample_grid : TEXCOORD1;
};











[shader("vertex")]
MarkerVertex marker_vertex(uint vertex_id : SV_VertexID) {
    var wp_out: MarkerVertex = (MarkerVertex)0;
    let sample_grid = wp_naval_camera_camera.position.xz;
    let ray_forward = wp_naval_camera_view_ray(float2(0.0, 0.0)).xz;
    let forward = select(length(ray_forward) > 0.00001, ray_forward / max(length(ray_forward), 0.00001), float2(1.0, 0.0));
    let display_grid = sample_grid + forward * 2.5; 

    
    let raw = jka_hybrid_displacement(sample_grid, wp_naval_ocean_wake_mesh_spacing(sample_grid));
    let raw_height = raw.y + wp_naval_ocean_wake_wake_height(sample_grid);

    
    
    
    var unmoved_grid = sample_grid;
    for (var step: uint = 0u; step < 3u; step = step + 1u) {
        let d = jka_hybrid_displacement(unmoved_grid, wp_naval_ocean_wake_mesh_spacing(unmoved_grid));
        unmoved_grid = sample_grid - d.xz;
    }
    let sampled = jka_hybrid_displacement(unmoved_grid, wp_naval_ocean_wake_mesh_spacing(unmoved_grid));
    let wave_height = sampled.y + wp_naval_ocean_wake_wake_height(unmoved_grid);

    
    
    var probe_grid = sample_grid;
    var probe_d = jka_hybrid_displacement(probe_grid, wp_naval_ocean_wake_mesh_spacing(probe_grid));
    for (var step: uint = 0u; step < 6u; step = step + 1u) {
        probe_grid = sample_grid - probe_d.xz;
        probe_d = jka_hybrid_displacement(probe_grid, wp_naval_ocean_wake_mesh_spacing(probe_grid));
    }
    let probe_height = probe_d.y;
    let eye_height = wp_naval_camera_camera.position.y;
    let at = float3(display_grid.x, 0.0, display_grid.y);
    let series = vertex_id / 6u;
    var a: float3 = (float3)0;
    var b: float3 = (float3)0;
    var color: float4 = (float4)0;
    if (series == 0u) {
        a = at + float3(0.0, eye_height, 0.0);
        b = at + float3(0.0, wave_height, 0.0);
        color = float4(1.0, 0.06, 0.06, 1.0);
    } else if (series == 1u) {
        a = at + float3(-0.33, wave_height, 0.0);
        b = at + float3( 0.33, wave_height, 0.0);
        color = float4(1.0, 0.95, 0.07, 1.0);
    } else if (series == 2u) {
        a = at + float3(-0.22, raw_height, 0.0);
        b = at + float3( 0.22, raw_height, 0.0);
        color = float4(1.0, 0.44, 0.02, 1.0);
    } else if (series == 3u) {
        a = at + float3(-0.27, probe_height, 0.0);
        b = at + float3( 0.27, probe_height, 0.0);
        color = float4(1.0, 0.05, 0.98, 1.0);
    } else if (series == 4u) {
        a = at + float3(-0.30, 0.0, 0.0);
        b = at + float3( 0.30, 0.0, 0.0);
        color = float4(0.05, 0.91, 1.0, 1.0);
    } else {
        a = at + float3(-0.25, eye_height, 0.0);
        b = at + float3( 0.25, eye_height, 0.0);
        color = select(wave_height > eye_height, float4(0.05, 1.0, 0.20, 1.0), float4(1.0, 0.05, 0.05, 1.0));
    }

    
    
    let clip_a = wp_naval_camera_world_to_clip(a);
    let clip_b = wp_naval_camera_world_to_clip(b);
    let pa = clip_a.xy / max(clip_a.w, 0.00001);
    let pb = clip_b.xy / max(clip_b.w, 0.00001);
    let delta = pb - pa;
    let tangent = select(dot(delta, delta) > 1e-8, delta / max(length(delta), 1e-4), float2(0.0, 1.0));
    let perpendicular = float2(-tangent.y, tangent.x);
    let half_width = float2(5.0 / max(wp_naval_camera_camera.viewport.x, 1.0),
                              5.0 / max(wp_naval_camera_camera.viewport.y, 1.0));
    let corner = vertex_id % 6u;
    let at_b = corner == 1u || corner == 2u || corner == 4u;
    let side = select(corner == 2u || corner == 4u || corner == 5u, 1.0, -1.0);
    var clip = select(at_b, clip_b, clip_a);
    
    clip = float4(clip.xy + perpendicular * half_width * side * clip.w, clip.z, clip.w);
    if (clip_a.w <= 0.0 || clip_b.w <= 0.0) {
        clip = float4(-10.0, -10.0, 0.0, 1.0);
    }
    wp_out.clip = clip;
    wp_out.color = color;
    wp_out.sample_grid = sample_grid;
    return wp_out;
}

[shader("fragment")]
[[vk::location(0)]] float4 marker_fragment(MarkerVertex wp_input) : SV_Target0 {
    
    if (!jka_water_contains(wp_input.sample_grid)) { discard; }
    return wp_input.color;
}



struct JkaWaterBoundary {
    float4 bounds;
    float4 depth;
    uint4 counts;
    float4 scale;
    uint4 tiles;
    uint4 pvs[8];
    float4 triangles[512];
    float4 sky[16];
    uint4 candidates[128];
    float4 sky_uv;
    float4 sky_plane;
    float4 shelf;
};[[vk::binding(16, 1)]] ConstantBuffer<JkaWaterBoundary> jka_boundary : register(b16, space1);
[[vk::binding(22, 1)]] Texture2D<float4> jka_sky_roof : register(t22, space1);




bool jka_water_is_admitted_exterior(float2 grid) {
    let p = grid * jka_boundary.scale.x;
    let exterior = any(p < jka_boundary.bounds.xy) || any(p > jka_boundary.bounds.zw);
    return exterior && jka_boundary.counts.y > 0u && jka_water_contains(grid);
}



static const float JKA_WATER_COVER_REACH = 2048.0;





bool jka_water_covered(float2 grid, float height) {
    if (jka_boundary.sky_uv.z <= 0.0) { return false; }
    let uv = (grid * jka_boundary.scale.x - jka_boundary.sky_uv.xy) * jka_boundary.sky_uv.zw;
    if (any(uv < float2(0.0)) || any(uv >= float2(1.0))) { return false; }
    let cover = wp_load(jka_sky_roof, int2(uv * float2(wp_dims(jka_sky_roof))), 0).xy;
    let above = select(cover.x > height, cover.x, cover.y);
    return above > height && above < height + JKA_WATER_COVER_REACH;
}

float jka_water_sky_admission(float2 grid) {
    if (jka_water_is_admitted_exterior(grid)) { return 1.0; }
    return select(jka_water_covered(grid, jka_boundary.sky_plane.x + 8.0), 0.0, 1.0);
}
float jka_water_sun_admission(float2 grid) {
    return jka_water_sky_admission(grid);
}

bool jka_water_column_contains(float3 position) {
    return (jka_boundary.depth.y < 0.5 || position.y >= jka_boundary.depth.x)
        && jka_water_contains(position.xz);
}

bool jka_water_contains(float2 grid) {
    
    if (jka_boundary.counts.w == 2u) { return true; }
    let p = grid * jka_boundary.scale.x;
    let bounds = jka_boundary.bounds;
    if (any(p < bounds.xy) || any(p > bounds.zw)) {
        
        var found_x = false;
        var found_z = false;
        let xs = select(p.x < bounds.x, 1u, select(p.x > bounds.z, 2u, 0u));
        let zs = select(p.y < bounds.y, 3u, select(p.y > bounds.w, 4u, 0u));
        let xc = select(xs == 1u, bounds.x, bounds.z);
        let zc = select(zs == 3u, bounds.y, bounds.w);
        for (var i = 0u; i < jka_boundary.counts.y; i += 1u) {
            let s = jka_boundary.sky[i];
            let side = uint(s.w);
            if ((side == 1u && p.x <= s.x + 2.0 && p.y >= s.y && p.y <= s.z)
                || (side == 2u && p.x >= s.x - 2.0 && p.y >= s.y && p.y <= s.z)
                || (side == 3u && p.y <= s.x + 2.0 && p.x >= s.y && p.x <= s.z)
                || (side == 4u && p.y >= s.x - 2.0 && p.x >= s.y && p.x <= s.z)) {
                return true;
            }
            if (side == xs && zc >= s.y - 2.0 && zc <= s.z + 2.0) { found_x = true; }
            if (side == zs && xc >= s.y - 2.0 && xc <= s.z + 2.0) { found_z = true; }
        }
        return xs != 0u && zs != 0u && found_x && found_z;
    }
    let uv = clamp((p - bounds.xy) / max(bounds.zw - bounds.xy, float2(1e-4)),
        float2(0.0), float2(0.999999));
    if (jka_boundary.counts.z != 0u) {
        let xy = uint2(floor(uv * 32.0));
        let row = jka_boundary.pvs[xy.y >> 2u][xy.y & 3u];
        if ((row & (1u << xy.x)) == 0u) { return false; }
    }
    if (jka_boundary.counts.w == 1u || jka_boundary.counts.x == 0u) { return true; }
    let xy = uint2(floor(uv * 8.0));
    let tile = xy.y * 8u + xy.x;
    let code = (jka_boundary.tiles[tile >> 4u] >> ((tile & 15u) * 2u)) & 3u;
    if (code == 1u) { return false; }
    if (code == 2u) { return true; }
    let tolerance = jka_boundary.scale.y;
    for (var i = 0u; i < jka_boundary.counts.x; i += 1u) {
        if (jka_boundary.counts.w == 3u) {
            let word = tile * 8u + (i >> 5u);
            if ((jka_boundary.candidates[word >> 2u][word & 3u] & (1u << (i & 31u))) == 0u) { continue; }
        }
        let t0 = jka_boundary.triangles[i * 2u];
        let t1 = jka_boundary.triangles[i * 2u + 1u];
        let a = t0.xy;
        let b = t0.zw;
        let c = t1.xy;
        if (any(p < min(a, min(b, c)) - float2(tolerance))
            || any(p > max(a, max(b, c)) + float2(tolerance))) { continue; }
        let ab = b - a;
        let bc = c - b;
        let ca = a - c;
        let e0 = (ab.x * (p.y - a.y) - ab.y * (p.x - a.x)) / max(length(ab), 1e-4);
        let e1 = (bc.x * (p.y - b.y) - bc.y * (p.x - b.x)) / max(length(bc), 1e-4);
        let e2 = (ca.x * (p.y - c.y) - ca.y * (p.x - c.x)) / max(length(ca), 1e-4);
        if (all(float3(e0, e1, e2) >= float3(-tolerance))
            || all(float3(e0, e1, e2) <= float3(tolerance))) { return true; }
    }
    return false;
}





float jka_crest_scale_from_bounds(float4 bounds, float fft_mix, float analytic, float mode) {
    if (mode < 0.5) { return 1.0; }
    let band_bound = dot(bounds.xyz, float3(1.732051, 1.732051, 1.0));
    var bound = band_bound;
    var budget = 0.9;
    if (mode > 2.5) {
        bound = max(band_bound, bounds.w);
        
        
        
        if (fft_mix > 0.0 && bound <= 0.0) { return 0.00006103515625; }
    } else if (mode > 1.5) {
        if (bounds.w > 0.0) { bound = bounds.w; }
        budget = 1.15;
    }
    return min(1.0, budget / max(bound * fft_mix + analytic, 1e-5));
}





float jka_crest_jacobian(float3 strain) {
    return (1.0 + strain.x) * (1.0 + strain.y) - strain.z * strain.z;
}
float jka_crest_spilling_cue(float jacobian, float height_metres, float significant_height) {
    let high = smoothstep(0.0, 0.22, height_metres / max(significant_height, 0.1));
    return (1.0 - smoothstep(0.15, 0.7, jacobian)) * high;
}




[[vk::binding(9, 2)]] StructuredBuffer<float4> jka_crest_bounds : register(t9, space2);

float jka_crest_scale(float4 wave, float4 motion, float mode) {
    return jka_crest_scale_from_bounds(jka_crest_bounds[0], motion.z,
        abs(wave.w * wave.z * motion.y), mode);
}





struct JkaHybridSwell {
    float4 direction_wave;
    float4 motion_mix;
    float4 breaker;
};[[vk::binding(17, 1)]] ConstantBuffer<JkaHybridSwell> jka_hybrid : register(b17, space1);




struct JkaInteractionDomain {
    float4 region;
    float4 bounds;
    float4 controls;
    float4 identity;
};struct JkaInteractionDomains {
    JkaInteractionDomain domains[4];
};[[vk::binding(23, 1)]] Texture2DArray<float4> jka_interaction_field : register(t23, space1);
[[vk::binding(24, 1)]] ConstantBuffer<JkaInteractionDomains> jka_interactions : register(b24, space1);

float3 jka_player_interaction(float2 grid) {
    if (jka_interactions.domains[0].controls.w < 0.5) { return float3(0.0); }
    let pos = grid * jka_boundary.scale.x;
    for (var i = 0u; i < 4u; i++) {
        let domain = jka_interactions.domains[i];
        if (domain.controls.x < 0.5
            || abs(domain.region.w - jka_boundary.sky_plane.x) > 0.5
            || any(abs(domain.bounds - jka_boundary.bounds) > float4(0.1))) { continue; }
        let uv = (pos - domain.region.xy) * domain.region.z;
        if (any(uv < float2(0.0)) || any(uv > float2(1.0))) { return float3(0.0); }
        return wp_sample_level(jka_interaction_field, wake_sampler, uv, int(i), 0.0).xyz
            * domain.controls.z;
    }
    return float3(0.0);
}

float3 jka_hybrid_raw_displacement(float2 grid, float spacing) {
    var base = float3(0.0);
    if (jka_hybrid.motion_mix.z > 0.0) {
        base = wp_naval_ocean_waves_displacement(grid, spacing) * jka_hybrid.motion_mix.z;
    }
    let a = jka_hybrid.direction_wave.w * wp_naval_ocean_waves_shore_at(grid).scales.w;
    if (a <= 0.0) { return base; }
    let phase = dot(grid, jka_hybrid.direction_wave.xy) * jka_hybrid.direction_wave.z
        - jka_hybrid.motion_mix.x * jka_hybrid.motion_mix.w;
    let horizontal = a * jka_hybrid.motion_mix.y * cos(phase);
    return base + float3(jka_hybrid.direction_wave.x * horizontal,
        a * sin(phase), jka_hybrid.direction_wave.y * horizontal);
}

float jka_hybrid_crest_scale() {
    return jka_crest_scale(jka_hybrid.direction_wave, jka_hybrid.motion_mix, jka_hybrid.breaker.x);
}

float3 jka_hybrid_displacement(float2 grid, float spacing) {
    let raw = jka_hybrid_raw_displacement(grid, spacing);
    let scale = jka_hybrid_crest_scale();
    let player = jka_player_interaction(grid);
    return raw * float3(scale, 1.0, scale)
        + float3(0.0, player.x / jka_boundary.scale.x, 0.0);
}



float3 jka_hybrid_parent_displacement(float2 grid, float spacing) {
    if (jka_hybrid.breaker.x > 0.5) { return jka_hybrid_displacement(grid, spacing); }
    let player = jka_player_interaction(grid);
    return wp_naval_ocean_waves_displacement(grid, spacing)
        + float3(0.0, player.x / jka_boundary.scale.x, 0.0);
}

float3 jka_hybrid_strain(float2 grid) {
    let a = jka_hybrid.direction_wave.w * wp_naval_ocean_waves_shore_at(grid).scales.w;
    let direction = jka_hybrid.direction_wave.xy;
    let phase = dot(grid, direction) * jka_hybrid.direction_wave.z
        - jka_hybrid.motion_mix.x * jka_hybrid.motion_mix.w;
    let rate = -a * jka_hybrid.motion_mix.y * jka_hybrid.direction_wave.z * sin(phase);
    return float3(direction.x * direction.x, direction.y * direction.y, direction.x * direction.y) * rate;
}

float2 jka_hybrid_slope(float2 grid) {
    let a = jka_hybrid.direction_wave.w * wp_naval_ocean_waves_shore_at(grid).scales.w;
    if (a <= 0.0) { return float2(0.0); }
    let phase = dot(grid, jka_hybrid.direction_wave.xy) * jka_hybrid.direction_wave.z
        - jka_hybrid.motion_mix.x * jka_hybrid.motion_mix.w;
    return jka_hybrid.direction_wave.xy * (a * jka_hybrid.direction_wave.z * cos(phase));
}


