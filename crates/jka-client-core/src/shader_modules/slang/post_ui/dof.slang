#include "fullscreen.slang"
[shader("vertex")] FullscreenOut vs_main(uint index : SV_VulkanVertexID) {return fullscreen(index);}
struct DofSettings {float4 focus_strength;float4 quality;};
[[vk::binding(0, 0)]] Texture2D<float4> scene_texture : register(t0, space0);
[[vk::binding(1, 0)]] SamplerState scene_sampler : register(s1, space0);
[[vk::binding(2, 0)]] Texture2D<float4> linear_depth_texture : register(t2, space0);
[[vk::binding(3, 0)]] ConstantBuffer<DofSettings> settings : register(b3, space0);
float3 source(float2 uv) {
    return scene_texture.Sample(scene_sampler,
        clamp(uv, float2(0.0), float2(1.0))
    ).rgb;
}

float depth_at_uv(float2 uv) {
    uint2 dims = dimensions(linear_depth_texture);
    float2 dims_f = float2(float(dims.x), float(dims.y));
    int2 max_pixel = int2(int(dims.x) - 1, int(dims.y) - 1);
    int2 pixel = clamp(
        int2(float2(uv.x, uv.y) * dims_f),
        int2(0),
        max_pixel
    );
    return linear_depth_texture.Load(int3(pixel,0)).r;
}

float coc_radius_px(float depth) {
    float strength = clamp(settings.focus_strength.y, 0.0, 1.0);
    if (strength <= 0.001 || depth <= 0.0 || depth >= 999999.0) {
        return 0.0;
    }

    // Same core quantity used by physical CoC models: defocus grows with the
    // relative displacement from the focal plane. We expose only a strength
    // control, so it maps to a bounded maximum CoC diameter instead of asking
    // players for aperture/focal-length camera parameters.
    float focus = max(settings.focus_strength.x, 32.0);
    float relative_defocus = abs(depth - focus) / max(depth, 32.0);
    float max_radius = lerp(2.0, 14.0, strength);
    return smoothstep(0.015, 0.95, relative_defocus) * max_radius;
}

[shader("fragment")] float4 fs_horizontal(FullscreenOut input) : SV_Target0 {
    float3 center = source(input.uv);
    float radius = coc_radius_px(depth_at_uv(input.uv));
    if (radius < 0.20) {
        return float4(center, 1.0);
    }

    // Bevy's fast DOF uses a separable Gaussian whose support follows CoC.
    // PERFORMANCE always uses the compact five-sample kernel. ADAPTIVE only
    // pays for the denser kernel once wide CoC would expose sample spacing;
    // HIGH uses it for every blurred pixel.
    float texel_x = 1.0 / max(settings.focus_strength.z, 1.0);
    bool high_quality = settings.quality.x > 1.5 ||
        (settings.quality.x > 0.5 && radius >= 6.0);
    float3 blurred;
    if (high_quality) {
        float scale = radius / 7.30294072;
        float o1 = 1.45842952 * scale * texel_x;
        float o2 = 3.40398481 * scale * texel_x;
        float o3 = 5.35180578 * scale * texel_x;
        float o4 = 7.30294072 * scale * texel_x;
        blurred = center * 0.13357122;
        blurred += (source(input.uv + float2( o1, 0.0)) + source(input.uv + float2(-o1, 0.0))) * 0.23330843;
        blurred += (source(input.uv + float2( o2, 0.0)) + source(input.uv + float2(-o2, 0.0))) * 0.13592781;
        blurred += (source(input.uv + float2( o3, 0.0)) + source(input.uv + float2(-o3, 0.0))) * 0.05138318;
        blurred += (source(input.uv + float2( o4, 0.0)) + source(input.uv + float2(-o4, 0.0))) * 0.01259497;
    } else {
        float scale = radius / 3.23076923;
        float o1 = 1.38461538 * scale * texel_x;
        float o2 = 3.23076923 * scale * texel_x;
        blurred = center * 0.22702703;
        blurred += source(input.uv + float2( o1, 0.0)) * 0.31621622;
        blurred += source(input.uv + float2(-o1, 0.0)) * 0.31621622;
        blurred += source(input.uv + float2( o2, 0.0)) * 0.07027027;
        blurred += source(input.uv + float2(-o2, 0.0)) * 0.07027027;
    }
    float blend = smoothstep(0.20, 1.25, radius);
    return float4(lerp(center, blurred, blend), 1.0);
}
