// Live on Vulkan (renderer/ui_slang.rs). Keep in step with neon_menu/neon_window.wgsl, the other-backend path.
// Source translation of fully composed neon_window WGSL.
#include "post_translation_ops.slang"
struct Window {
    float4 size;
    float4 fog;
    float4 sill;
    float4 film;
    float4 counts;
    float4 wipes[18];
    float4 drips[32];
};
[[vk::binding(0, 0)]] Texture2D<float4> street : register(t0, space0);
[[vk::binding(1, 0)]] Texture2D<float4> fog_chain : register(t1, space0);
[[vk::binding(2, 0)]] Texture2D<float4> halo : register(t2, space0);
[[vk::binding(4, 0)]] SamplerState linear_sampler : register(s4, space0);
[[vk::binding(5, 0)]] ConstantBuffer<Window> window : register(b5, space0);
struct DJK_glass_Block { float4 values[9]; };
[[vk::binding(6, 0)]] ConstantBuffer<DJK_glass_Block> glass : register(b6, space0);
[[vk::binding(7, 0)]] Texture2D<float4> scene : register(t7, space0);

[[vk::binding(8, 0)]] Texture2D<float4> dry_street : register(t8, space0);

struct Out {
    float4 position : SV_Position;
    [[vk::location(0)]] float2 uv : TEXCOORD0;
};
[shader("vertex")]
Out vs_main(uint index : SV_VulkanVertexID) {
    let positions : float2[3] = {float2(-1.0, -3.0), float2(-1.0, 1.0), float2(3.0, 1.0)};
    let p = positions[index];
    var djk_out : Out = {};
    djk_out.position = float4(p, 0.0, 1.0);
    djk_out.uv = p * float2(0.5, -0.5) + 0.5;
    return djk_out;
}

[shader("fragment")]
float4 fs_passthrough(Out djk_in) : SV_Target0 {
    return float4(scene.SampleLevel(linear_sampler, djk_in.uv, 0.0).rgb, 1.0);
}

static const float3 LUMA = float3(0.2126, 0.7152, 0.0722);

float hash12(float2 p) {
    var q = frac(p * float2(0.1031, 0.1030));
    q += dot(q, q.yx + 33.33);
    return frac((q.x + q.y) * q.x);
}
float value_noise(float2 p) {
    let i = floor(p);
    let f = frac(p);
    let u = f * f * (3.0 - 2.0 * f);
    return lerp(lerp(hash12(i), hash12(i + float2(1.0, 0.0)), u.x),
        lerp(hash12(i + float2(0.0, 1.0)), hash12(i + float2(1.0, 1.0)), u.x), u.y);
}
float fbm(float2 p) {
    return value_noise(p) * 0.55 + value_noise(p * 2.13 + 7.1) * 0.30 + value_noise(p * 4.37 + 3.7) * 0.15;
}

float2 liquid_profile(float t) {
    let x = clamp(t, 0.001, 0.999);
    let circle = sqrt(max(1.0 - (1.0 - x) * (1.0 - x), 0.0001));
    let circle_slope = (1.0 - x) / circle;
    let quartic = max(1.0 - pow(1.0 - x, 4.0), 0.0001);
    let squircle = pow(quartic, 0.25);
    let squircle_slope = pow(1.0 - x, 3.0) * pow(quartic, -0.75);
    let profile = uint(glass.values[5].z + 0.5);
    if (profile == 1u) { return float2(squircle, squircle_slope); }
    if (profile == 2u) { return float2(1.0 - circle, -circle_slope); }
    if (profile == 3u) {
        let blend = x * x * (3.0 - 2.0 * x);
        let derivative = 6.0 * x * (1.0 - x);
        return float2(lerp(squircle, 1.0 - circle, blend), lerp(squircle_slope, -circle_slope, blend) + (1.0 - circle - squircle) * derivative);
    }
    return float2(circle, circle_slope);
}

float2 liquid_offset(float edge_distance, float edge_width, float2 edge_direction) {
    let edge_t = clamp(edge_distance / max(edge_width, 0.001), 0.0, 1.0);
    if (edge_t >= 1.0) { return float2(0.0); }
    let curve = liquid_profile(edge_t);
    let bevel_normal = normalize(float3(edge_direction * curve.y, -1.0));
    let bevel_ray = refract(float3(0.0, 0.0, 1.0), bevel_normal, 1.0 / glass.values[0].x);
    let height = curve.x * edge_width + glass.values[0].y;
    return -bevel_ray.xy / max(abs(bevel_ray.z), 0.05) * height * glass.values[5].y;
}

float liquid_rim(float edge_distance, float2 edge_direction) {
    let light = float2(cos(glass.values[6].w), -sin(glass.values[6].w));
    let lobe = pow(abs(dot(edge_direction, light)), 4.0);
    let rim = 1.0 - smoothstep(glass.values[6].y, glass.values[6].y + glass.values[6].z, edge_distance);
    return clamp(rim * lobe * glass.values[6].x, 0.0, 1.0);
}

float2 rotate(float2 v, float angle) {
    let c = cos(angle);
    let s = sin(angle);
    return float2(c * v.x + s * v.y, -s * v.x + c * v.y);
}

float2 wipe_smear(float2 p, float4 rect, float4 params) {
    let centre = (rect.xy + rect.zw) * 0.5;
    let djk_half = (rect.zw - rect.xy) * 0.5;
    let q = rotate(p - centre, params.z);
    let seed = params.w * 17.0;
    let u = (q.x + djk_half.x) / max(2.0 * djk_half.x, 1.0);
    let v = q.y / max(djk_half.y, 1.0);
    
    let streak = fbm(float2(q.x * 0.006, q.y * 0.16) + seed);
    let fine = value_noise(float2(q.x * 0.012, q.y * 0.55) + seed * 1.3);
    let front = params.x;
    let returning = 1.0 - params.y;
    
    let reach = front - returning * (0.25 + 0.3 * streak);
    let start = 0.0 + returning * (0.25 + 0.3 * fine);
    var along = smoothstep(start - 0.06, start + 0.10, u) * (1.0 - smoothstep(reach - 0.14 - streak * 0.08, reach + 0.01, u));
    
    let edge = 1.0 - 0.14 * value_noise(float2(u * 2.5, seed)) - returning * (0.75 + 0.35 * streak) + (streak - 0.5) * 0.18;
    let feather = 0.22 + 0.22 * fine;
    let across = 1.0 - smoothstep(edge - feather, edge + feather * 0.35, abs(v));
    
    let pressure = 0.78 + 0.22 * smoothstep(0.25, 0.75, fine) - 0.12 * pow(0.5 + 0.5 * sin(v * 9.0 + streak * 4.0 + seed), 6.0);
    let clear = clamp(along * across * pressure, 0.0, 1.0) * smoothstep(0.0, 0.15, params.y);
    
    let moving = 1.0 - smoothstep(0.92, 1.0, front);
    let pushed = exp(-pow((u - front - 0.03) / 0.035, 2.0)) * across * moving * 0.35;
    return float2(clear, pushed);
}

float3 street_at(float2 uv, float2 dispersion) {
    let g = street.SampleLevel(linear_sampler, uv, 0.0);
    if (dot(dispersion, dispersion) < 1e-10) { return g.rgb; }
    let r = street.SampleLevel(linear_sampler, uv - dispersion, 0.0).r;
    let b = street.SampleLevel(linear_sampler, uv + dispersion, 0.0).b;
    return float3(r, g.g, b);
}

float rounded_box(float2 p, float2 djk_half, float radius) {
    let q = abs(p) - djk_half + float2(radius);
    return length(max(q, float2(0.0))) + min(max(q.x, q.y), 0.0) - radius;
}
float3 linear_to_srgb(float3 c) {
    return select(c <= float3(0.0031308), c * 12.92, 1.055 * pow(c, float3(1.0 / 2.4)) - 0.055);
}

[shader("fragment")]
float4 fs_main(Out djk_in) : SV_Target0 {
    let size = window.size.xy;
    let p = djk_in.position.xy;
    let uv = djk_in.uv;
    let time = window.size.z;
    let reveal = window.sill.w;
    let sill_top = window.sill.x;

    var offset = float2(0.0);
    var bead = 0.0;
    var highlight = 0.0;
    var clear = 0.0;
    let drip_count = uint(window.counts.y);
    for (var i = 0u; i < drip_count; i += 1u) {
        let a = window.drips[i * 2u];
        let b = window.drips[i * 2u + 1u];
        let r = a.z;
        let delta = p - a.xy;
        
        let stretch = select(delta.y < 0.0, b.z, 1.0);
        let e = delta / float2(1.0, stretch);
        let d = length(e) - r;
        
        let top = b.x;
        if (b.y > 0.001 && p.y > top - r && p.y < a.y) {
            let wobble = (value_noise(float2(p.y * 0.05, b.w * 17.0)) - 0.5) * r * 0.5;
            let trail = abs(p.x - a.x - wobble) - r * 0.62 * (0.75 + 0.25 * value_noise(float2(p.y * 0.11, b.w)));
            clear = max(clear, (1.0 - smoothstep(-1.0, 1.5, trail)) * b.y);
        }
        if (d < 1.5 && a.w > 0.001) {
            let coverage = (1.0 - smoothstep(-1.0, 1.0, d)) * a.w;
            let edge_distance = max(-d, 0.0);
            let direction = normalize(delta + float2(1e-4, 0.0));
            offset += liquid_offset(edge_distance, r, direction) * coverage;
            highlight = max(highlight, liquid_rim(edge_distance, direction) * coverage);
            
            let glint = exp(-dot(delta - float2(-0.35, -0.42) * r, delta - float2(-0.35, -0.42) * r) / (r * r * 0.025));
            highlight = max(highlight, glint * coverage * 0.9);
            bead = max(bead, coverage);
        }
    }

    var pushed = 0.0;
    var dry = 0.0;
    let wipe_count = uint(window.counts.x);
    let drying_wipes = uint(window.counts.z);
    for (var i = 0u; i < wipe_count; i += 1u) {
        let rect = window.wipes[i * 2u];
        let params = window.wipes[i * 2u + 1u];
        if (params.x < 0.001 || params.y < 0.001) { continue; }
        let reach = (rect.w - rect.y) * 0.6 + 8.0;
        if (p.x < rect.x - reach || p.x > rect.z + reach || p.y < rect.y - reach || p.y > rect.w + reach) { continue; }
        let smear = wipe_smear(p, rect, params);
        clear = max(clear, smear.x);
        pushed = max(pushed, smear.y);
        
        if (i < drying_wipes) {
            dry = max(dry, smear.x);
        }
    }
    let max_offset = max(glass.values[5].w, 4.0) * 1.6;
    offset *= min(1.0, max_offset / max(length(offset), 1e-4));

    var density = window.fog.x * (0.72 + 0.28 * fbm(uv * float2(3.1, 2.3) + float2(0.0, time * 0.004)));
    density += 0.16 * smoothstep(0.55, 1.0, uv.y);
    density = clamp(clamp(density, 0.0, 0.97) * (1.0 - clear) + pushed, 0.0, 0.97) * (1.0 - bead);

    let sample_uv = clamp(uv + offset / size, float2(0.0), float2(1.0));
    let dispersion = offset / size * glass.values[2].x * glass.values[8].z * 6.0;
    var sharp = street_at(sample_uv, dispersion);
    if (dry > 0.001) {
        sharp = lerp(sharp, dry_street.SampleLevel(linear_sampler, sample_uv, 0.0).rgb, dry);
    }
    let diffuse = fog_chain.SampleLevel(linear_sampler, sample_uv, window.fog.y).rgb;
    let wider = fog_chain.SampleLevel(linear_sampler, uv, window.fog.y + 1.5).rgb;
    let glow = halo.SampleLevel(linear_sampler, uv, 0.0).rgb / max(window.film.w, 1.0);
    let milk = window.fog.z * (float3(0.030, 0.038, 0.050) + dot(wider, LUMA) * float3(0.20, 0.22, 0.26));
    let fogged = lerp(diffuse, wider, 0.25) * 0.92 + milk;
    var color = lerp(sharp, fogged, density);
    color += glow * window.fog.w * (0.18 + density * 0.9);
    
    let lit_rim = highlight;
    color = lerp(color, float3(1.0) * (0.55 + dot(glow, LUMA) * 2.0), lit_rim * 0.75);
    
    color *= 1.0 - bead * 0.12;

    if (p.y > sill_top) {
        let depth = p.y - sill_top;
        let ripple = float2(value_noise(float2(p.x * 0.018, depth * 0.07 - time * 0.55)) - 0.5,
            value_noise(float2(p.x * 0.011 + 9.0, depth * 0.05 - time * 0.4)) - 0.5) * (2.0 + depth * 0.09) * window.sill.z;
        
        let mirror = float2(p.x + ripple.x, sill_top - depth * 1.7 + ripple.y * 3.0);
        let ruv = clamp(mirror / size, float2(0.0), float2(1.0));
        let lod = window.fog.y + 0.5 + depth / size.y * 12.0;
        var reflected = fog_chain.SampleLevel(linear_sampler, ruv, lod).rgb;
        reflected += halo.SampleLevel(linear_sampler, ruv, 0.0).rgb / max(window.film.w, 1.0) * 1.2;
        let fresnel = 0.28 + 0.42 * exp(-depth / (size.y * 0.035));
        let stone = float3(0.008, 0.009, 0.011);
        var sill = stone + reflected * fresnel * window.sill.y;
        
        sill += (glow * 1.6 + float3(0.02, 0.022, 0.026)) * exp(-pow((depth - 1.5) / 1.2, 2.0));
        color = lerp(color, sill, smoothstep(sill_top - 0.5, sill_top + 0.5, p.y));
    }

    let knee = 0.78;
    let over = max(color - float3(knee), float3(0.0));
    color = min(color, float3(knee)) + (1.0 - knee) * (float3(1.0) - exp(-over / (1.0 - knee)));
    color = color * (1.0 - window.film.x) + window.film.x * float3(0.42, 0.55, 0.70) * 0.6;
    let luma = dot(color, LUMA);
    let grain = (hash12(p + frac(time * 7.13) * float2(173.0, 311.0)) - 0.5) * window.film.y * (0.35 + sqrt(max(luma, 0.0)));
    color += float3(grain);
    let v = (uv - 0.5) * float2(1.0, 0.82);
    color *= 1.0 - window.film.z * pow(min(length(v) * 1.35, 1.0), 2.4);
    color = clamp(color, float3(0.0), float3(1.0));
    if (window.size.w > 0.5) {
        color = linear_to_srgb(color);
    }
    return float4(color, 1.0);
}
