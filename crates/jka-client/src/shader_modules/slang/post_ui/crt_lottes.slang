// Live on Vulkan (renderer/ui_slang.rs). Keep in step with crt_lottes.wgsl, the other-backend path.
#include "fullscreen.slang"
[shader("vertex")] FullscreenOut vs_main(uint index:SV_VulkanVertexID) {
    const float2 p[3]={float2(-1,-3),float2(3,1),float2(-1,1)};
    FullscreenOut o;o.position=float4(p[index],0,1);o.uv=p[index]*float2(0.5,-0.5)+0.5;return o;
}
struct CrtUniform {float4 output_input_size;float4 filter_params;float4 mask_corner;};
[[vk::binding(0, 0)]] Texture2D<float4> source_tex : register(t0, space0);
[[vk::binding(1, 0)]] SamplerState source_sampler : register(s1, space0);
[[vk::binding(2, 0)]] ConstantBuffer<CrtUniform> crt : register(b2, space0);
// Upstream crt-lottes defaults.
static const float HARD_SCAN = -8.0;
static const float HARD_PIX = -3.0;
static const float WARP_X = 0.031;
static const float WARP_Y = 0.041;
static const float MASK_DARK = 0.5;
static const float MASK_LIGHT = 1.5;
static const uint SHADOW_MASK = 3u;
static const float BRIGHT_BOOST = 1.0;
static const float HARD_BLOOM_PIX = -1.5;
static const float HARD_BLOOM_SCAN = -2.0;
static const float BLOOM_AMOUNT = 0.15;
static const float KERNEL_SHAPE = 2.0;

float3 fetch_crt(float2 pos_in, float2 off) {
    float2 source_size = crt.output_input_size.zw;
    float2 sample_uv = (floor(pos_in * source_size + off) + float2(0.5)) / source_size;
    return source_tex.SampleLevel(source_sampler, sample_uv, 0.0).rgb * BRIGHT_BOOST;
}

float2 dist_to_texel(float2 pos_in) {
    float2 p = pos_in * crt.output_input_size.zw;
    return -((p - floor(p)) - float2(0.5));
}

float gaus(float pos, float scale) {
    return exp2(scale * pow(abs(pos), KERNEL_SHAPE));
}

float3 horz3(float2 pos, float off) {
    float3 b = fetch_crt(pos, float2(-1.0, off));
    float3 c = fetch_crt(pos, float2( 0.0, off));
    float3 d = fetch_crt(pos, float2( 1.0, off));
    float dst = dist_to_texel(pos).x;
    float wb = gaus(dst - 1.0, HARD_PIX);
    float wc = gaus(dst, HARD_PIX);
    float wd = gaus(dst + 1.0, HARD_PIX);
    return (b * wb + c * wc + d * wd) / (wb + wc + wd);
}

float3 horz5(float2 pos, float off) {
    float3 a = fetch_crt(pos, float2(-2.0, off));
    float3 b = fetch_crt(pos, float2(-1.0, off));
    float3 c = fetch_crt(pos, float2( 0.0, off));
    float3 d = fetch_crt(pos, float2( 1.0, off));
    float3 e = fetch_crt(pos, float2( 2.0, off));
    float dst = dist_to_texel(pos).x;
    float wa = gaus(dst - 2.0, HARD_PIX);
    float wb = gaus(dst - 1.0, HARD_PIX);
    float wc = gaus(dst, HARD_PIX);
    float wd = gaus(dst + 1.0, HARD_PIX);
    float we = gaus(dst + 2.0, HARD_PIX);
    return (a * wa + b * wb + c * wc + d * wd + e * we) / (wa + wb + wc + wd + we);
}

float3 horz7(float2 pos, float off) {
    float3 a = fetch_crt(pos, float2(-3.0, off));
    float3 b = fetch_crt(pos, float2(-2.0, off));
    float3 c = fetch_crt(pos, float2(-1.0, off));
    float3 d = fetch_crt(pos, float2( 0.0, off));
    float3 e = fetch_crt(pos, float2( 1.0, off));
    float3 f = fetch_crt(pos, float2( 2.0, off));
    float3 g = fetch_crt(pos, float2( 3.0, off));
    float dst = dist_to_texel(pos).x;
    float wa = gaus(dst - 3.0, HARD_BLOOM_PIX);
    float wb = gaus(dst - 2.0, HARD_BLOOM_PIX);
    float wc = gaus(dst - 1.0, HARD_BLOOM_PIX);
    float wd = gaus(dst, HARD_BLOOM_PIX);
    float we = gaus(dst + 1.0, HARD_BLOOM_PIX);
    float wf = gaus(dst + 2.0, HARD_BLOOM_PIX);
    float wg = gaus(dst + 3.0, HARD_BLOOM_PIX);
    return (a * wa + b * wb + c * wc + d * wd + e * we + f * wf + g * wg) /
        (wa + wb + wc + wd + we + wf + wg);
}

float scan(float2 pos, float off) {
    return gaus(dist_to_texel(pos).y + off, HARD_SCAN);
}

float bloom_scan(float2 pos, float off) {
    return gaus(dist_to_texel(pos).y + off, HARD_BLOOM_SCAN);
}

float3 tri(float2 pos) {
    float3 a = horz3(pos, -1.0);
    float3 b = horz5(pos,  0.0);
    float3 c = horz3(pos,  1.0);
    return a * scan(pos, -1.0) + b * scan(pos, 0.0) + c * scan(pos, 1.0);
}

float3 crt_bloom(float2 pos) {
    float3 a = horz5(pos, -2.0);
    float3 b = horz7(pos, -1.0);
    float3 c = horz7(pos,  0.0);
    float3 d = horz7(pos,  1.0);
    float3 e = horz5(pos,  2.0);
    return a * bloom_scan(pos, -2.0) +
           b * bloom_scan(pos, -1.0) +
           c * bloom_scan(pos,  0.0) +
           d * bloom_scan(pos,  1.0) +
           e * bloom_scan(pos,  2.0);
}

float2 warp(float2 pos_in) {
    float2 pos = pos_in * 2.0 - float2(1.0);
    pos = pos * float2(
        1.0 + pos.y * pos.y * WARP_X,
        1.0 + pos.x * pos.x * WARP_Y);
    return pos * 0.5 + float2(0.5);
}

float3 crt_mask(float2 pos_in) {
    float2 pos = pos_in;
    float3 mask = float3(MASK_DARK);
    if (SHADOW_MASK == 1u) {
        float line = MASK_LIGHT;
        float odd = 0.0;
        if (frac(pos.x * (1.0 / 6.0)) < 0.5) { odd = 1.0; }
        if (frac((pos.y + odd) * 0.5) < 0.5) { line = MASK_DARK; }
        pos.x = frac(pos.x * (1.0 / 3.0));
        if (pos.x < 0.333) { mask.r = MASK_LIGHT; }
        else if (pos.x < 0.666) { mask.g = MASK_LIGHT; }
        else { mask.b = MASK_LIGHT; }
        mask = mask * line;
    } else if (SHADOW_MASK == 2u) {
        pos.x = frac(pos.x * (1.0 / 3.0));
        if (pos.x < 0.333) { mask.r = MASK_LIGHT; }
        else if (pos.x < 0.666) { mask.g = MASK_LIGHT; }
        else { mask.b = MASK_LIGHT; }
    } else if (SHADOW_MASK == 3u) {
        pos.x = pos.x + pos.y * 3.0;
        pos.x = frac(pos.x * (1.0 / 6.0));
        if (pos.x < 0.333) { mask.r = MASK_LIGHT; }
        else if (pos.x < 0.666) { mask.g = MASK_LIGHT; }
        else { mask.b = MASK_LIGHT; }
    } else if (SHADOW_MASK == 4u) {
        pos = floor(pos * float2(1.0, 0.5));
        pos.x = pos.x + pos.y * 3.0;
        pos.x = frac(pos.x * (1.0 / 6.0));
        if (pos.x < 0.333) { mask.r = MASK_LIGHT; }
        else if (pos.x < 0.666) { mask.g = MASK_LIGHT; }
        else { mask.b = MASK_LIGHT; }
    } else {
        return float3(1.0);
    }
    return mask;
}

[shader("fragment")] float4 fs_lottes(FullscreenOut input):SV_Target0 {
    float2 pos = warp(input.uv);
    // The source shader's intent is black outside the warped CRT face rather
    // than stretching edge texels through the curved border.
    if (pos.x <= 0.0001 || pos.x >= 0.9999 || pos.y <= 0.0001 || pos.y >= 0.9999) {
        return float4(0.0, 0.0, 0.0, 1.0);
    }
    float3 color = tri(pos);
    color = color + crt_bloom(pos) * BLOOM_AMOUNT;
    if (SHADOW_MASK > 0u) {
        color = color * crt_mask(input.position.xy * 1.000001);
    }
    return float4(color, 1.0);
}
