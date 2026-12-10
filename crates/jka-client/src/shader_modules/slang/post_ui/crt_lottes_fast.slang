// Live on Vulkan (renderer/ui_slang.rs). Keep in step with crt_lottes_fast.wgsl.
#include "fullscreen.slang"
[shader("vertex")] FullscreenOut vs_main(uint index:SV_VulkanVertexID) {
    const float2 p[3]={float2(-1,-3),float2(3,1),float2(-1,1)};
    FullscreenOut o;o.position=float4(p[index],0,1);o.uv=p[index]*float2(0.5,-0.5)+0.5;return o;
}
struct CrtUniform {float4 output_input_size;float4 filter_params;float4 mask_corner;};
[[vk::binding(0, 0)]] Texture2D<float4> source_tex : register(t0, space0);
[[vk::binding(1, 0)]] SamplerState source_sampler : register(s1, space0);
[[vk::binding(2, 0)]] ConstantBuffer<CrtUniform> crt : register(b2, space0);
float3 fetch_linear(float2 uv) {
    return source_tex.SampleLevel(source_sampler, uv, 0.0).rgb;
}

float3 crt_mask(float2 pos_in, float dark, uint mask_kind) {
    float2 pos = pos_in;
    if (mask_kind == 2u) {
        float3 m = float3(dark);
        float x = frac(pos.x * (1.0 / 3.0));
        if (x < (1.0 / 3.0)) {
            m.r = 1.0;
        } else if (x < (2.0 / 3.0)) {
            m.g = 1.0;
        } else {
            m.b = 1.0;
        }
        return m;
    }
    if (mask_kind == 1u) {
        float3 m = float3(1.0);
        float x = frac(pos.x * (1.0 / 3.0));
        if (x < (1.0 / 3.0)) {
            m.r = dark;
        } else if (x < (2.0 / 3.0)) {
            m.g = dark;
        } else {
            m.b = dark;
        }
        return m;
    }
    if (mask_kind == 0u) {
        return float3(1.0);
    }

    // CRTS_MASK_SHADOW. Keep the original 2.9999 offset that prevents exact
    // integer alignment from collapsing the staggered pattern.
    pos.x += pos.y * 2.9999;
    float3 m = float3(dark);
    float x = frac(pos.x * (1.0 / 6.0));
    if (x < (1.0 / 3.0)) {
        m.r = 1.0;
    } else if (x < (2.0 / 3.0)) {
        m.g = 1.0;
    } else {
        m.b = 1.0;
    }
    return m;
}

float4 crt_tone(float thin, float mask_in, uint mask_kind) {
    float mask = mask_in;
    if (mask_kind == 0u) {
        mask = 1.0;
    }
    if (mask_kind == 1u) {
        mask = 0.5 + mask * 0.5;
    }
    float contrast = 1.0;
    float saturation = 0.0;
    float mid_out = 0.18 / ((1.5 - thin) * (0.5 * mask + 0.5));
    float p_mid_in = pow(0.18, contrast);
    return float4(
        contrast,
        ((-p_mid_in) + mid_out) / ((1.0 - p_mid_in) * mid_out),
        ((-p_mid_in) * mid_out + p_mid_in) / (mid_out * (-p_mid_in) + mid_out),
        contrast + saturation);
}

struct FilterSetup {
    float2 pos;
    float y0;
    float scan_a;
    float scan_b;
    float vignette;
};

FilterSetup filter_setup(float2 ipos, float2 input_size, float2 output_size, float thin, float curvature, float corner) {
    // CRTS_WARP is enabled in crt-lottes-fast.glsl.
    float2 pos = ipos * (2.0 / output_size) - float2(1.0);
    float2 warp = float2(curvature, (3.0 / 4.0) * curvature);
    pos *= float2(
        1.0 + (pos.y * pos.y) * warp.x,
        1.0 + (pos.x * pos.x) * warp.y);
    float vin = (1.0 - ((1.0 - clamp(pos.x * pos.x, 0.0, 1.0)) *
                     (1.0 - clamp(pos.y * pos.y, 0.0, 1.0)))) *
              (0.998 + (0.001 * corner));
    vin = clamp((-vin) * input_size.y + input_size.y, 0.0, 1.0);
    pos = pos * (0.5 * input_size) + (0.5 * input_size);

    float y0 = floor(pos.y - 0.5) + 0.5;
    float off = pos.y - y0;
    float pi2 = 6.28318530717958;
    float scan_a = cos(min(0.5, off * thin) * pi2) * 0.5 + 0.5;
    float scan_b = cos(min(0.5, (-off) * thin + thin) * pi2) * 0.5 + 0.5;
    FilterSetup r; r.pos=pos;r.y0=y0;r.scan_a=scan_a;r.scan_b=scan_b;r.vignette=vin;return r;
}

float3 finish_crt(float3 color_in, float2 ipos, float thin, float mask, uint mask_kind) {
    float3 color = color_in * crt_mask(ipos, mask, mask_kind);
    float4 tone = crt_tone(thin, mask, mask_kind);
    float peak = max(1.0 / (256.0 * 65536.0), max(color.r, max(color.g, color.b)));
    float3 ratio = color / peak;
    float toned_peak = peak / (peak * tone.y + tone.z);
    return ratio * toned_peak;
}

float3 crt_fast(float2 ipos) {
    float2 output_size = crt.output_input_size.xy;
    float2 input_size = crt.output_input_size.zw;
    float2 rcp_input = 1.0 / input_size;
    float thin = 0.5 + 0.5 * crt.filter_params.x;
    float mask = 1.0 - crt.filter_params.z;
    uint mask_kind = uint(round(crt.mask_corner.y));
    FilterSetup setup = filter_setup(ipos, input_size, output_size, thin, crt.filter_params.w, crt.mask_corner.x);

    // CRTS_2_TAP: Inigo Quilez' improved texture interpolation in X, then one
    // bilinear sample from each of the two nearest scanlines.
    float2 pos = setup.pos;
    pos.x += 0.5;
    float xi = floor(pos.x);
    float xf = pos.x - xi;
    xf = xf * xf * xf * (xf * (xf * 6.0 - 15.0) + 10.0);
    float x0 = xi + xf - 0.5;
    float2 p = float2(x0 * rcp_input.x, setup.y0 * rcp_input.y);
    float3 col_a = fetch_linear(p);
    p.y += rcp_input.y;
    float3 col_b = fetch_linear(p);
    float3 color = (col_a * setup.scan_a + col_b * setup.scan_b) * setup.vignette;
    return finish_crt(color, ipos, thin, mask, mask_kind);
}

float3 crt_quality(float2 ipos) {
    float2 output_size = crt.output_input_size.xy;
    float2 input_size = crt.output_input_size.zw;
    float2 rcp_input = 1.0 / input_size;
    float thin = 0.5 + 0.5 * crt.filter_params.x;
    float blur = -crt.filter_params.y;
    float mask = 1.0 - crt.filter_params.z;
    uint mask_kind = uint(round(crt.mask_corner.y));
    FilterSetup setup = filter_setup(ipos, input_size, output_size, thin, crt.filter_params.w, crt.mask_corner.x);

    float x0 = floor(setup.pos.x - 1.5) + 0.5;
    float2 p = float2(x0 * rcp_input.x, setup.y0 * rcp_input.y);
    float3 col_a0 = fetch_linear(p);
    p.x += rcp_input.x;
    float3 col_a1 = fetch_linear(p);
    p.x += rcp_input.x;
    float3 col_a2 = fetch_linear(p);
    p.x += rcp_input.x;
    float3 col_a3 = fetch_linear(p);
    p.y += rcp_input.y;
    float3 col_b3 = fetch_linear(p);
    p.x -= rcp_input.x;
    float3 col_b2 = fetch_linear(p);
    p.x -= rcp_input.x;
    float3 col_b1 = fetch_linear(p);
    p.x -= rcp_input.x;
    float3 col_b0 = fetch_linear(p);

    float off0 = setup.pos.x - x0;
    float off1 = off0 - 1.0;
    float off2 = off0 - 2.0;
    float off3 = off0 - 3.0;
    float pix0 = exp2(blur * off0 * off0);
    float pix1 = exp2(blur * off1 * off1);
    float pix2 = exp2(blur * off2 * off2);
    float pix3 = exp2(blur * off3 * off3);
    float pix_t = setup.vignette / (pix0 + pix1 + pix2 + pix3);
    float scan_a = setup.scan_a * pix_t;
    float scan_b = setup.scan_b * pix_t;
    float3 color =
        (col_a0 * pix0 + col_a1 * pix1 + col_a2 * pix2 + col_a3 * pix3) * scan_a +
        (col_b0 * pix0 + col_b1 * pix1 + col_b2 * pix2 + col_b3 * pix3) * scan_b;
    return finish_crt(color, ipos, thin, mask, mask_kind);
}

[shader("fragment")] float4 fs_fast(FullscreenOut input):SV_Target0 {
    return float4(crt_fast(input.position.xy), 1.0);
}

[shader("fragment")] float4 fs_quality(FullscreenOut input):SV_Target0 {
    return float4(crt_quality(input.position.xy), 1.0);
}
