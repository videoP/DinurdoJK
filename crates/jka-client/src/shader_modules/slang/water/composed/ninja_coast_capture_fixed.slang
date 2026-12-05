// WP04 source candidate, offline assembled before translation.
// Private provider source/precision composition
#include "../translated/wp04_compat.slang"













float2 ninja_unit(uint2 index, uint2 dimensions) {
    return (float2(index) + float2(0.5)) / float2(dimensions);
}

int2 ninja_unit_to_index(float2 unit, uint2 dimensions) {
    return int2(round(unit * float2(dimensions) - float2(0.5)));
}


float sat(float x) { return clamp(x, 0.0, 1.0); }
float ninja_edge(float2 uv, float width, float exponent, bool one_bit) {
    let k = 1.0 / max(width, 0.001);
    let p = abs(2.0 * k * uv - float2(k));
    let q = sat(k - 0.01 - max(p.x, p.y));
    if (one_bit) { return select(q < 1.0, 0.0, 1.0); }
    return pow(q, max(exponent, 0.01));
}
float4 ninja_translucent(float4 source, float4 dest, float exponent) {
    
    
    let k = select(exponent == 0.0, 1.0, pow(source.a, exponent));
    return float4(source.rgb * source.a + dest.rgb * (1.0 - k), max(source.a, dest.a));
}


float hlsl_clamp(float x, float lo, float hi) { return min(max(x, lo), hi); }











struct CoastCaptureParams {
    float4 frame;
    float4 world;
    float4 texel;
    float4 wave;
    float4 wave2;
    float4 misc;
    float4 landscape;
    float4 host;
};[[vk::binding(0, 0)]] ConstantBuffer<CoastCaptureParams> cp : register(b0, space0);
[[vk::binding(1, 0)]] Texture2D<float4> terrain : register(t1, space0);      
[[vk::binding(2, 0)]] Texture2D<float4> prev_a : register(t2, space0);
[[vk::binding(3, 0)]] Texture2D<float4> prev_b : register(t3, space0);
[[vk::binding(4, 0)]] Texture2D<float4> composite_prev : register(t4, space0); 
[[vk::binding(5, 0)]] [vk::image_format("rgba32f")] RWTexture2D<float4> out_a : register(u5, space0);
[[vk::binding(6, 0)]] [vk::image_format("rgba32f")] RWTexture2D<float4> out_b : register(u6, space0);
[[vk::binding(7, 0)]] [vk::image_format("rgba16f")] RWTexture2D<float4> out_capture : register(u7, space0);
[[vk::binding(8, 0)]] [vk::image_format("rgba16f")] RWTexture2D<float4> out_mask : register(u8, space0); 


[[vk::binding(9, 0)]] Texture2D<float4> landscape_vertices : register(t9, space0);
[[vk::binding(10, 0)]] [vk::image_format("rgba32f")] RWTexture2D<float4> out_landscape_vertices : register(u10, space0);

static const float COAST_TAU = 6.283185307179586;



float4 coast_bilinear(Texture2D<float4> tex, float2 unit) {
    let size = int2(wp_dims(tex));
    let p = clamp(unit, float2(0.0), float2(1.0)) * float2(size) - float2(0.5);
    let i = int2(floor(p));
    let f = p - floor(p);
    let hi = size - int2(1);
    let a = wp_load(tex, clamp(i, int2(0), hi), 0);
    let b = wp_load(tex, clamp(i + int2(1, 0), int2(0), hi), 0);
    let c = wp_load(tex, clamp(i + int2(0, 1), int2(0), hi), 0);
    let d = wp_load(tex, clamp(i + int2(1, 1), int2(0), hi), 0);
    return lerp(lerp(a, b, f.x), lerp(c, d, f.x), f.y);
}



float coast_rand(uint2 cell, uint stream) {
    var v = cell.x * 1664525u + cell.y * 22695477u + uint(cp.frame.w) * 2891336453u + stream * 747796405u;
    v = v * 747796405u + 2891336453u;
    let w = ((v >> ((v >> 28u) + 4u)) ^ v) * 277803737u;
    return float((w >> 22u) ^ w) * (1.0 / 4294967296.0);
}




float3 coast_mod289_3(float3 x) { return x - floor(x * (1.0 / 289.0)) * 289.0; }
float4 coast_mod289_4(float4 x) { return x - floor(x * (1.0 / 289.0)) * 289.0; }
float4 coast_permute(float4 x) { return coast_mod289_4(((x * 34.0) + 10.0) * x); }
float coast_simplex3(float3 v) {
    let c = float2(1.0 / 6.0, 1.0 / 3.0);
    var i = floor(v + dot(v, float3(c.y)));
    let x0 = v - i + dot(i, float3(c.x));
    let g = step(x0.yzx, x0.xyz);
    let l = 1.0 - g;
    let i1 = min(g.xyz, l.zxy);
    let i2 = max(g.xyz, l.zxy);
    let x1 = x0 - i1 + c.x;
    let x2 = x0 - i2 + c.y;
    let x3 = x0 - 0.5;
    i = coast_mod289_3(i);
    let p = coast_permute(coast_permute(coast_permute(i.z + float4(0.0, i1.z, i2.z, 1.0))
        + i.y + float4(0.0, i1.y, i2.y, 1.0)) + i.x + float4(0.0, i1.x, i2.x, 1.0));
    let ns = float3(2.0 / 7.0, -0.9285714285714286, 0.14285714285714285);
    let j = p - 49.0 * floor(p * ns.z * ns.z);
    let x_ = floor(j * ns.z);
    let y_ = floor(j - 7.0 * x_);
    let xx = x_ * ns.x + ns.yyyy;
    let yy = y_ * ns.x + ns.yyyy;
    let h = 1.0 - abs(xx) - abs(yy);
    let b0 = float4(xx.xy, yy.xy);
    let b1 = float4(xx.zw, yy.zw);
    let s0 = floor(b0) * 2.0 + 1.0;
    let s1 = floor(b1) * 2.0 + 1.0;
    let sh = -step(h, float4(0.0));
    let a0 = b0.xzyw + s0.xzyw * sh.xxyy;
    let a1 = b1.xzyw + s1.xzyw * sh.zzww;
    var p0 = float3(a0.xy, h.x);
    var p1 = float3(a0.zw, h.y);
    var p2 = float3(a1.xy, h.z);
    var p3 = float3(a1.zw, h.w);
    let norm = rsqrt(float4(dot(p0, p0), dot(p1, p1), dot(p2, p2), dot(p3, p3)));
    p0 *= norm.x; p1 *= norm.y; p2 *= norm.z; p3 *= norm.w;
    var m = max(float4(0.6) - float4(dot(x0, x0), dot(x1, x1), dot(x2, x2), dot(x3, x3)), float4(0.0));
    m = m * m;
    return 42.0 * dot(m * m, float4(dot(p0, x0), dot(p1, x1), dot(p2, x2), dot(p3, x3)));
}


float coast_sine(float angle, float period) { return sin(COAST_TAU * angle / period); }

struct CoastTerrain {
    bool valid;
    float height;
    float3 normal;
};groupshared float2 coast_vertex_sum[64];
[shader("compute")]
[numthreads(8, 8, 1)]
void coast_landscape_vertices(uint3 group : SV_GroupID, uint lane : SV_GroupIndex, uint3 local : SV_GroupThreadID) {
    let size = int2(wp_dims(terrain));
    let spacing = cp.landscape.x;
    let cell = cp.texel.z;
    let vertex = (cp.landscape.yz + float2(group.xy)) * spacing;
    let low_world = cp.world.xy - 0.5 * cp.world.zw;
    let lo = int2(ceil((vertex - 0.5 * spacing - low_world) / cell - 0.5));
    let hi = int2(floor((vertex + 0.5 * spacing - low_world) / cell - 0.5));
    let expected = float(max(hi.x - lo.x + 1, 0) * max(hi.y - lo.y + 1, 0));
    let a = max(lo, int2(0));
    let b = min(hi, size - int2(1));
    var sum = float2(0.0);
    for (var y = a.y + int(local.y); y <= b.y; y += 8) {
        for (var x = a.x + int(local.x); x <= b.x; x += 8) {
            let t = wp_load(terrain, int2(x, y), 0);
            if (t.y > 0.5) { sum += float2(t.x, 1.0); }
        }
    }
    coast_vertex_sum[lane] = sum;
    GroupMemoryBarrierWithGroupSync();
    for (var stride = 32u; stride > 0u; stride >>= 1u) {
        if (lane < stride) { coast_vertex_sum[lane] += coast_vertex_sum[lane + stride]; }
        GroupMemoryBarrierWithGroupSync();
    }
    if (lane == 0u) {
        let total = coast_vertex_sum[0];
        let valid = total.y > 0.0 && total.y * 4.0 >= expected;
        wp_store(out_landscape_vertices, int2(group.xy), float4(select(valid, total.x / max(total.y, 1.0), 0.0), select(valid, 1.0, 0.0), 0.0, 0.0));
    }
}


float4 coast_landscape_vertex(int2 index, int2 offset) {
    let size = int2(wp_dims(landscape_vertices));
    let at = index + offset;
    if (any(at < int2(0)) || any(at >= size)) { return float4(0.0); }
    let v = wp_load(landscape_vertices, at, 0);
    return float4(float2(offset) * cp.landscape.x, v.x, select(v.y > 0.5, 1.0, 0.0));
}


float3 coast_triangle_normal(float4 p0, float4 p1, float4 p2) {
    let w = p0.w * p1.w * p2.w;
    if (w == 0.0) { return float3(0.0); }
    return normalize(cross(p0.xyz - p1.xyz, p1.xyz - p2.xyz)) * w;
}






float3 coast_landscape_normal(float2 world) {
    let index = int2(floor(world / cp.landscape.x + float2(0.25))) - int2(cp.landscape.yz);
    let CC = coast_landscape_vertex(index, int2(0, 0));
    if (CC.w == 0.0) { return float3(0.0); }
    let TL = coast_landscape_vertex(index, int2(-1, -1));
    let TT = coast_landscape_vertex(index, int2(0, -1));
    let LL = coast_landscape_vertex(index, int2(-1, 0));
    let RR = coast_landscape_vertex(index, int2(1, 0));
    let BR = coast_landscape_vertex(index, int2(1, 1));
    let BB = coast_landscape_vertex(index, int2(0, 1));
    let sum = coast_triangle_normal(CC, LL, TL) + coast_triangle_normal(TL, TT, CC)
        + coast_triangle_normal(LL, CC, BB) + coast_triangle_normal(RR, CC, TT)
        + coast_triangle_normal(BR, BB, CC) + coast_triangle_normal(CC, RR, BR);
    if (dot(sum, sum) < 1e-12) { return float3(0.0); }
    return normalize(sum);
}







CoastTerrain coast_terrain(int2 cell, float2 world) {
    let size = int2(wp_dims(terrain));
    let c = wp_load(terrain, cell, 0);
    if (c.y < 0.5) { return CoastTerrain(false, 0.0, float3(0.0, 0.0, 1.0)); }
    
    
    
    
    let gain = float3(cp.texel.w, cp.texel.w, 1.0);
    if (cp.landscape.w > 0.5) {
        let n = coast_landscape_normal(world);
        if (n.z > 0.0) { return CoastTerrain(true, c.x, normalize(n * gain)); }
    }
    var slope = float2(0.0);
    for (var axis = 0; axis < 2; axis++) {
        let o = select(axis == 0, int2(1, 0), int2(0, 1));
        let hi = clamp(cell + o, int2(0), size - int2(1));
        let lo = clamp(cell - o, int2(0), size - int2(1));
        let a = wp_load(terrain, hi, 0);
        let b = wp_load(terrain, lo, 0);
        let span_hi = float(dot(hi - cell, o));
        let span_lo = float(dot(cell - lo, o));
        var d = 0.0;
        if (a.y > 0.5 && b.y > 0.5 && span_hi + span_lo > 0.0) { d = (a.x - b.x) / (span_hi + span_lo); }
        else if (a.y > 0.5 && span_hi > 0.0) { d = (a.x - c.x) / span_hi; }
        else if (b.y > 0.5 && span_lo > 0.0) { d = (c.x - b.x) / span_lo; }
        slope[axis] = d / cp.texel.z;
    }
    return CoastTerrain(true, c.x, normalize(float3(-slope, 1.0) * gain));
}

[shader("compute")]
[numthreads(8, 8, 1)]
void coast_capture(uint3 id : SV_DispatchThreadID) {
    let size = wp_dims(out_a);
    if (any(id.xy >= size)) { return; }
    let uv = ninja_unit(id.xy, size);
    let l = cp.frame.x;
    let sim_z = cp.frame.y;
    let time = cp.frame.z;
    let ts = cp.texel.xy;
    
    
    let shift = cp.misc.zw;
    let prev_center_a = coast_bilinear(prev_a, uv + shift);
    let prev_center_b = coast_bilinear(prev_b, uv + shift);
    
    let world = float3(cp.world.xy + (uv - float2(0.5)) * cp.world.zw, sim_z);
    let t = coast_terrain(int2(id.xy), world.xy);
    
    let noise = coast_simplex3(world * float3(0.0015, 0.0015, 0.0)) * cp.wave2.z;
    let h = l + t.height + noise;
    
    let clamped = select(t.valid, max(h, l - 1.0), l - 1.0);
    
    
    
    let without_mass = select(t.valid, clamped - sim_z, prev_center_b.y);
    
    let gap = cp.misc.y;
    let density = coast_bilinear(composite_prev, uv + shift).z;
    let jitter = float2(coast_rand(id.xy, 1u) * 0.001 - 0.0005);
    let prev_mass = coast_bilinear(prev_b, uv + shift + jitter).x;
    let mass = density * ((1.0 - gap) * 0.15 + 0.025)
        + (0.905 + 0.1 * gap) * (ninja_edge(uv, 0.05, 2.0, false) * prev_mass);
    
    let elevation = select(t.valid, without_mass + mass, prev_center_a.z);

    
    
    let gts = 0.5 * ts + float2((coast_rand(id.xy, 2u) * 0.0002 - 0.0001) * 0.1 * sat(without_mass));
    let raw = float2(
        coast_bilinear(prev_a, uv + shift - float2(gts.x, 0.0)).z - coast_bilinear(prev_a, uv + shift + float2(gts.x, 0.0)).z,
        coast_bilinear(prev_a, uv + shift - float2(0.0, gts.y)).z - coast_bilinear(prev_a, uv + shift + float2(0.0, gts.y)).z);
    
    let g = clamp(cp.wave.w * raw, float2(-cp.wave2.w), float2(cp.wave2.w));

    
    var waves = float2(0.0);
    if (t.valid) {
        let n_raw = t.normal;
        let n = normalize(n_raw); 
        let speed_time = cp.wave.x * time; 
        let k = cp.wave.y + 0.01 * cp.wave2.x * degrees(atan2(n_raw.x, n_raw.y)); 
        let period = 80.0 / k; 
        let amplitude = clamp(abs(1.0 / ((h - (l - 1.0)) * 0.01)), clamp(cp.wave.z, 0.5, 1.0), 1.0);
        let carrier = coast_sine(h * pow(n.z, 4.0) - speed_time, period) + 0.5;
        let envelope = coast_sine(speed_time * 1.87, period) * (coast_sine(speed_time, 1.0) * 0.1 + 0.5) + cp.wave2.y;
        waves = amplitude * n.xy * carrier * envelope * ninja_edge(uv, 0.25, 0.5, false);
        
        
        
        let shoreward = -n.xy;
        let reach = length(shoreward);
        if (cp.host.z > 0.0 && reach > 1e-4) {
            let facing = dot(shoreward / reach, cp.host.xy);
            waves *= lerp(1.0, smoothstep(-0.3, 0.6, facing), cp.host.z);
        }
    }
    
    let bound = max(cp.wave.z / 8.0, 0.25);
    let sea = clamp(waves * -1.0 * cp.wave.z, float2(-bound), float2(bound));
    let blend = sat((without_mass + sim_z - l) * 0.25 * max(1.0 - sat(max(abs(raw.x), abs(raw.y))), 0.1));
    let gradient = lerp(sea, g, blend);

    
    let pa = cp.misc.x;
    let pts = ts * (8.0 + coast_rand(id.xy, 3u) + pa * pa * pa);
    let m = prev_center_a.xy;
    var hp = float2(1e30); var hn = float2(1e30);
    var vp = float2(1e30); var vn = float2(1e30);
    for (var r = 1.0; r <= 4.0; r *= 2.0) {
        hp = min(hp, coast_bilinear(prev_a, uv + shift + float2(pts.x * r, 0.0)).xy);
        hn = min(hn, coast_bilinear(prev_a, uv + shift - float2(pts.x * r, 0.0)).xy);
        vp = min(vp, coast_bilinear(prev_a, uv + shift + float2(0.0, pts.y * r)).xy);
        vn = min(vn, coast_bilinear(prev_a, uv + shift - float2(0.0, pts.y * r)).xy);
    }
    let pass_h1 = hp.x - hn.x;
    let pass_v1 = vp.y - vn.y;
    let pass_v2 = vn.y - vp.y;
    let peaks_out = (max(pass_h1, pass_v1) + sat(pass_h1 * pass_v2) * 4.0) * (1.0 - sat(dot(m, m))) * 4.0 * pa;
    
    let peaks = (1.0 - sat(peaks_out)) * ninja_edge(uv, 0.05, 2.0, false);

    let a = float4(gradient, elevation, peaks);
    wp_store(out_a, int2(id.xy), a);
    wp_store(out_b, int2(id.xy), float4(mass, without_mass, 0.0, 0.0));
    wp_store(out_capture, int2(id.xy), a);
    
    
    
    
    
    
    let runup = select(t.valid, 1.0 - smoothstep(100.0, 150.0, h - (l - 1.0)), 1.0);
    
    
    
    
    let inject = select(t.valid, 1.0 - smoothstep(0.0, 25.0, h - (l - 1.0)), 1.0);
    wp_store(out_mask, int2(id.xy), float4(select(elevation < l - sim_z + 1.0, 1.0, 0.0), runup, inject, 0.0));
}


