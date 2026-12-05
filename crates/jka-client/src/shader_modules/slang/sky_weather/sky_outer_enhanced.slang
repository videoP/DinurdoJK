// WP05 source port; offline compiler/reflection and runtime parity pending.
// Reference: bsp.wgsl::fs_sky_outer; sky geometry, legacy color, dynamic diagnostic, Star Nest helpers
#ifndef ENABLE_SKY_DEBUG
#define ENABLE_SKY_DEBUG 1
#endif
#ifndef ENABLE_DYNAMIC_LIGHT_DEBUG
#define ENABLE_DYNAMIC_LIGHT_DEBUG 1
#endif
struct Camera {
    column_major float4x4 view_proj;
    float4 camera_pos_time;
    float4 clip_plane;
    uint4 render_flags;
    float4 camera_forward;
    column_major float4x4 unjittered_view_proj;
    column_major float4x4 previous_unjittered_view_proj;
    float4 jump_shade;
    float4 foliage_wind;

};
struct LightingSettings {
    uint4 values; // enabled, light count, viewport width, viewport height
    uint4 local_shadows; // enabled, shadowed count, cubemap size, reserved
    uint4 feature_flags; // emissive area lights, voxel/probe GI, point/entity lights, reflection quality
    float4 map_ambient; // xyz q3map2 ambient RGB; w RT sample count
    float4 map_minlight; // source-.map q3map2 minlight RGB; unused by compute/fog consumers
    float4 baked_sun_direction_strength; // xyz toward old sun, w removal strength
    float4 baked_sun_radiance; // RGB old sun intensity / 255
    column_major float4x4 original_sun_shadow_view_proj;
    float4 original_sun_shadow_params; // x requested, y shadow texel size, z cache ready
    float4 baked_indirect_adjust; // x residual exposure, y residual saturation, z shadow PCF softness, w removal budget
    float4 baked_indirect_curve; // x gamma-like power in linear light, y highlight retention, zw reserved
    uint4 baked_sun_debug_mode; // x: 0 off, 1 removal amount, 2 old-sun visibility
    float4 runtime_sun_direction; // xyz toward sun; w 0..1 vanilla sky night blend
    float4 runtime_sun_radiance; // xyz radiance, w live BSP sunlight enabled

};
[[vk::binding(0, 0)]] ConstantBuffer<Camera> camera;
[[vk::binding(5, 1)]] Texture2D<float4> sky_rt;
[[vk::binding(6, 1)]] Texture2D<float4> sky_bk;
[[vk::binding(7, 1)]] Texture2D<float4> sky_lf;
[[vk::binding(8, 1)]] Texture2D<float4> sky_ft;
[[vk::binding(9, 1)]] Texture2D<float4> sky_up;
[[vk::binding(10, 1)]] Texture2D<float4> sky_dn;
[[vk::binding(11, 1)]] SamplerState sky_sampler;
[[vk::binding(2, 2)]] ConstantBuffer<LightingSettings> lighting_settings;
float3 jk2_fast_encode(float3 linear) {
    let x = clamp(linear, float3(0.0), float3(1.0));
    let root = sqrt(x);
    let fourth = sqrt(root);
    let eighth = sqrt(fourth);
    let high = 0.662002687 * root + 0.684122060 * fourth
        - 0.323583601 * eighth - 0.022541147 * x;
    return select(x <= float3(0.0031308), 12.92 * x, high);
}
float3 jk2_fast_decode(float3 encoded) {
    let x = clamp(encoded, float3(0.0), float3(1.0));
    let high = 0.000945259493 + x * (0.032443209706 + x * (
        0.516486173775 + x * (0.700847650651 + x * (
        -0.409055501740 + x * (0.207285015737 - x * 0.048960661348)))));
    return select(x <= float3(0.04045), x / 12.92, high);
}
float4 vanilla_sky_night_tone(float4 color) {
    let night = clamp(lighting_settings.runtime_sun_direction.w, 0.0, 1.0);
    if (night <= 0.0) { return color; }
    let luminance = dot(color.rgb, float3(0.2126, 0.7152, 0.0722));
    let muted = lerp(color.rgb, float3(luminance), night * 0.35);
    let night_gain = lerp(float3(1.0), float3(0.0125, 0.01875, 0.03), float3(night));
    return float4(muted * night_gain, color.a);
}

float4 outer_sky_identity_light(float4 color) {
    let sky_flags = camera.render_flags.y;
    var compensated = color;
    if ((sky_flags & 131072u) != 0u) {
        compensated = float4(jk2_fast_decode(jk2_fast_encode(color.rgb) * 0.5), color.a);
    } else if ((sky_flags & 262144u) != 0u) {
        compensated = float4(color.rgb * 0.5, color.a);
    }
    return vanilla_sky_night_tone(compensated);
}
float2 sky_uv(float s, float t) {
    // Quake 3 MakeSkyVec maps [-1,1] to [0,1] and flips T. Keep a tiny
    // inset to avoid bilinear/trilinear sampling across a face edge.
    return clamp(float2((s + 1.0) * 0.5, (1.0 - t) * 0.5), float2(0.001), float2(0.999));
}

float4 sample_outer_sky(float3 d) {
    return outer_sky_identity_light(sample_outer_sky_raw(d));
}
float4 sample_outer_sky_raw(float3 d) {
    let a = abs(d);
    if (a.x >= a.y && a.x >= a.z) {
        let inv = 1.0 / max(a.x, 0.0000001);
        if (d.x >= 0.0) {
            return sky_rt.Sample(sky_sampler, sky_uv(-d.y * inv, d.z * inv));
        }
        return sky_lf.Sample(sky_sampler, sky_uv(d.y * inv, d.z * inv));
    }
    if (a.y >= a.x && a.y >= a.z) {
        let inv = 1.0 / max(a.y, 0.0000001);
        if (d.y >= 0.0) {
            return sky_bk.Sample(sky_sampler, sky_uv(d.x * inv, d.z * inv));
        }
        return sky_ft.Sample(sky_sampler, sky_uv(-d.x * inv, d.z * inv));
    }
    let inv = 1.0 / max(a.z, 0.0000001);
    if (d.z >= 0.0) {
        return sky_up.Sample(sky_sampler, sky_uv(-d.y * inv, -d.x * inv));
    }
    return sky_dn.Sample(sky_sampler, sky_uv(-d.y * inv, d.x * inv));
}

// Fast native PSO for the normal TaystJK outerbox stage only. Its material
// identity guarantees six sky faces, so it never tests cloud/no-outerbox modes
// and never uses discard; this permits early depth rejection of covered sky.
// The optional fractal override still behaves exactly as before.
// Sky cost sweep. Diagnostic modes affect only outer skybox texture shading.
// They deliberately retain sky BSP geometry, its pipeline, and framebuffer writes.
// Mode 1: raster/fill/color write, no texture. Mode 2: one texel repeatedly.
// Mode 3: one face with varying projective UV. Mode 0: original six-face selection.
float4 sample_sky_cost_probe(float3 d, uint probe) {
    if (probe == 1u) {
        return float4(0.2, 0.4, 0.6, 1.0);
    }
    if (probe == 2u) {
        return sky_rt.Sample(sky_sampler, float2(0.5, 0.5));
    }
    if (probe == 3u) {
        let inv = 1.0 / max(abs(d.z), 0.0000001);
        return sky_up.Sample(sky_sampler, sky_uv(-d.y * inv, -d.x * inv));
    }
    return sample_outer_sky(d);
}
bool dynamic_light_debug_enabled() {
    // feature_flags.z low byte is the normal point-light/cluster mode. Bit 8 is
    // a session-only receiver diagnostic flag so the uniform ABI stays stable.
    // Callers test ENABLE_DYNAMIC_LIGHT_DEBUG first so the branch folds away.
    return (lighting_settings.feature_flags.z & 0x100u) != 0u;
}

// Experimental sky override adapted from "Star Nest" by Pablo Roman Andrioli (Kali).
// Original shader: https://www.shadertoy.com/view/XlfGRj
// Original work is MIT licensed. Copyright (c) Pablo Roman Andrioli.
// Changes: JKA world-space rays/camera translation, no Shadertoy mouse/camera,
// bounded fractal denominator and a smaller per-pixel budget (12 x 10).
// This routine is called ONLY from the BSP sky fragment, never on world geometry.
// Shadertoy's final vec4 is display-encoded (drawn directly to an LDR canvas).
// JKA's BSP stage writes linear light into an sRGB or float scene attachment.
// Decode before writing, so the swapchain's sRGB transfer doesn't lift blacks.
float star_nest_display_to_linear(float channel) {
    if (channel <= 0.04045) {
        return channel / 12.92;
    }
    return pow((channel + 0.055) / 1.055, 2.4);
}
float4 experimental_star_nest_sky(float3 jka_direction) {
    // Convert the WGPU camera translation back to JKA coordinates (Z up).
    // Scaling defines the apparent depth of this *experimental* sky: a 1000u
    // translation moves the fractal eye about 0.12 field units.
    let eye = float3(
        camera.camera_pos_time.x,
        -camera.camera_pos_time.z,
        camera.camera_pos_time.y
    ) * 0.00012;
    let t = camera.camera_pos_time.w * 0.003;
    let origin = float3(1.0, 0.5, 0.5) + eye + float3(t * 2.0, t, -0.5);
    let direction = normalize(jka_direction);
    let tile = 0.85;
    let period = tile * 2.0;
    var distance = 0.1;
    var fade = 1.0;
    var radiance = float3(0.0);
    for (var step = 0u; step < 12u; step = step + 1u) {
        var point = origin + distance * direction * 0.5;
        point = abs(float3(tile) - (point - floor(point / period) * period));
        var previous_length = 0.0;
        var accumulated = 0.0;
        for (var i = 0u; i < 10u; i = i + 1u) {
            point = abs(point) / max(dot(point, point), 0.0001) - float3(0.53);
            let current_length = length(point);
            accumulated += abs(current_length - previous_length);
            previous_length = current_length;
        }
        let dark = max(0.0, 0.3 - accumulated * accumulated * 0.001);
        if (step > 6u) {
            fade *= 1.0 - dark;
        }
        let contrast = accumulated * accumulated * accumulated;
        radiance += float3(fade);
        radiance += float3(distance, distance * distance,
            distance * distance * distance * distance) * contrast * 0.0015 * fade;
        fade *= 0.73;
        distance += 0.1;
    }
    radiance = lerp(float3(length(radiance)), radiance, 0.85);
    // Restore the Shadertoy brightness (0.01, not 0.016). Its output is LDR
    // display-encoded RGB; convert that to linear-light RGB for this renderer.
    // Clamping matches the original canvas's normalized framebuffer.
    let display_rgb = clamp(radiance * 0.01, float3(0.0), float3(1.0));
    return float4(
        star_nest_display_to_linear(display_rgb.r),
        star_nest_display_to_linear(display_rgb.g),
        star_nest_display_to_linear(display_rgb.b),
        1.0
    );
}

struct VertexOut {
    [[vk::location(3)]] float4 sky_dir_ao : TEXCOORD3;

};
bool ocean_connected_sky_below_horizon(float direction_z) {
    return (camera.render_flags.y & 65536u) != 0u && direction_z < 0.0;
}

[shader("fragment")]
float4 fs_sky_outer(VertexOut input) : SV_Target0 {
    if ((ENABLE_DYNAMIC_LIGHT_DEBUG && dynamic_light_debug_enabled())) {
        return float4(0.012, 0.012, 0.012, 1.0);
    }
    let direction = float3(input.sky_dir_ao.x, -input.sky_dir_ao.z, input.sky_dir_ao.y);
    if (ocean_connected_sky_below_horizon(direction.z)) {
        return float4(0.0, 0.0, 0.0, 1.0);
    }
    if (ENABLE_SKY_DEBUG) {
        let probe = (camera.render_flags.y >> 8u) & 3u;
        if (probe != 0u) { return sample_sky_cost_probe(direction, probe); }
        if ((camera.render_flags.y & 2u) != 0u) {
            return experimental_star_nest_sky(normalize(direction));
        }
    }
    return sample_outer_sky(direction);
}

