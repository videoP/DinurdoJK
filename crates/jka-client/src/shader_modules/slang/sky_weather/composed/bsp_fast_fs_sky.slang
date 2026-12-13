// WP05 composed source translation; no native compiler/reflection results yet.
// Origin: sky_weather.bsp_fast.wgsl.fs_sky
// Original upstream licenses apply (vendor/blue-water-sea-and-sky/LICENSE and shader notices).
// Matrices: transposed Slang representation, row_major ABI; WGSL M*v = mul(v,M).
typedef float4 DjkArray_float4_8[8];
#include "djk_shared/interface__VertexOut_ee2949270414.slang"
#include "djk_shared/interface__Camera_eb1dd4ff6efe.slang"

[[vk::binding(0, 0)]] ConstantBuffer<Camera> camera;
#include "djk_shared/materials__Material_620f86f64d48.slang"

[[vk::binding(4, 1)]] ConstantBuffer<Material> material;
#include "djk_shared/helpers__star_nest_display_to_linear_8c34da865c9b.slang"
#include "djk_shared/materials__shader_stage_time_27f2f3f677f3.slang"
#include "djk_shared/simulation__sky_cloud_uv_1f0f2038e96e.slang"

static const uint MATERIAL_FLAG_RGB_VERTEX = 0x00000001u;

static const uint MATERIAL_FLAG_RGB_ONE_MINUS_VERTEX = 0x00080000u;

static const uint MATERIAL_FLAG_ALPHA_VERTEX = 0x00100000u;

static const uint MATERIAL_FLAG_ALPHA_ONE_MINUS_VERTEX = 0x00200000u;

static const uint MATERIAL_FLAG_RGB_WAVE = 0x08000000u;
#include "djk_shared/water__wave_noise_32528a71dd7e.slang"

static const uint MATERIAL_FLAG_ALPHA_WAVE = 0x10000000u;

float4 apply_wave_gens(float4 color) {
    var djk_out = color;
    let time = shader_stage_time();
    if ((material.header.z & MATERIAL_FLAG_RGB_WAVE) != 0u) {
        let g = rgb_wave_color(material.wave_funcs.x, material.wave_rgb, time);
        djk_out = float4(float3(g), djk_out.a);
    }
    if ((material.header.z & MATERIAL_FLAG_ALPHA_WAVE) != 0u) {
        djk_out.a = clamp(wave_value(material.wave_funcs.y, material.wave_alpha, time), 0.0, 1.0);
    }
    return djk_out;
}

static const uint MATERIAL_FLAG_BAKED_ADDITIVE = 0x00080000u;

[[vk::binding(0, 1)]] Texture2D<float4> base_texture;

[[vk::binding(1, 1)]] SamplerState base_sampler;

float4 sky_cloud_color(VertexOut input, float3 d) {

    let a = abs(d);
    if (d.z < 0.0 && a.z >= a.x && a.z >= a.y) {
        discard;
    }
    let uv = apply_tc_mods(sky_cloud_uv(d, material.params.z), float3(0.0));
    var stage_color = material.color;
    if ((material.header.z & MATERIAL_FLAG_RGB_VERTEX) != 0u) {
        stage_color = float4(stage_color.rgb * input.color.rgb, stage_color.a);
    } else if ((material.header.z & MATERIAL_FLAG_RGB_ONE_MINUS_VERTEX) != 0u) {
        stage_color = float4(stage_color.rgb * (float3(1.0) - input.color.rgb), stage_color.a);
    }
    if ((material.header.z & MATERIAL_FLAG_ALPHA_VERTEX) != 0u) {
        stage_color.a = stage_color.a * input.color.a;
    } else if ((material.header.z & MATERIAL_FLAG_ALPHA_ONE_MINUS_VERTEX) != 0u) {
        stage_color.a = stage_color.a * (1.0 - input.color.a);
    }
    stage_color = apply_wave_gens(stage_color);
    if ((material.header.w & MATERIAL_FLAG_BAKED_ADDITIVE) != 0u) { stage_color = float4(stage_color.rgb * input.color.rgb, stage_color.a); }
    let base = base_texture.Sample(base_sampler, uv) * stage_color;
    if ((material.params.x > 0.0 && base.a < material.params.x || material.params.x < 0.0 && base.a >= -material.params.x)) {
        discard;
    }
    return base;
}

static const uint MATERIAL_FLAG_SKYBOX = 0x00000001u;

float3 jk2_fast_decode(float3 encoded) {
    let x = clamp(encoded, float3(0.0), float3(1.0));
    let high = 0.000945259493 + x * (0.032443209706 + x * (
        0.516486173775 + x * (0.700847650651 + x * (
        -0.409055501740 + x * (0.207285015737 - x * 0.048960661348)))));
    return select(x <= float3(0.04045), x / 12.92, high);
}

float3 jk2_fast_encode(float3 djk_linear) {
    let x = clamp(djk_linear, float3(0.0), float3(1.0));
    let root = sqrt(x);
    let fourth = sqrt(root);
    let eighth = sqrt(fourth);
    let high = 0.662002687 * root + 0.684122060 * fourth
        - 0.323583601 * eighth - 0.022541147 * x;
    return select(x <= float3(0.0031308), 12.92 * x, high);
}

float4 outer_sky_identity_light(float4 color) {
    let sky_flags = camera.render_flags.y;
    if ((sky_flags & 131072u) != 0u) {
        return float4(jk2_fast_decode(jk2_fast_encode(color.rgb) * 0.5), color.a);
    }
    if ((sky_flags & 262144u) != 0u) {
        return float4(color.rgb * 0.5, color.a);
    }
    return color;
}

[[vk::binding(5, 1)]] Texture2D<float4> sky_rt;

[[vk::binding(11, 1)]] SamplerState sky_sampler;

float2 sky_uv(float s, float t) {

    return clamp(float2((s + 1.0) * 0.5, (1.0 - t) * 0.5), float2(0.001), float2(0.999));
}

[[vk::binding(7, 1)]] Texture2D<float4> sky_lf;

[[vk::binding(6, 1)]] Texture2D<float4> sky_bk;

[[vk::binding(8, 1)]] Texture2D<float4> sky_ft;

[[vk::binding(9, 1)]] Texture2D<float4> sky_up;

[[vk::binding(10, 1)]] Texture2D<float4> sky_dn;

float4 fast_sky_box_raw(float3 d) {
    let a = abs(d);
    if (a.x >= a.y && a.x >= a.z) {
        if (d.x >= 0.0) {
            let m = a.x;
            return sky_rt.Sample(sky_sampler, sky_uv(-d.y / m, d.z / m));
        }
        let m = a.x;
        return sky_lf.Sample(sky_sampler, sky_uv(d.y / m, d.z / m));
    }
    if (a.y >= a.x && a.y >= a.z) {
        if (d.y >= 0.0) {
            let m = a.y;
            return sky_bk.Sample(sky_sampler, sky_uv(d.x / m, d.z / m));
        }
        let m = a.y;
        return sky_ft.Sample(sky_sampler, sky_uv(-d.x / m, d.z / m));
    }
    if (d.z >= 0.0) {
        let m = a.z;
        return sky_up.Sample(sky_sampler, sky_uv(-d.y / m, -d.x / m));
    }
    let m = a.z;
    return sky_dn.Sample(sky_sampler, sky_uv(-d.y / m, d.x / m));
}

[shader("fragment")]
float4 fs_sky(VertexOut input) : SV_Target0 {

    let d = normalize(float3(input.sky_dir_ao.x, -input.sky_dir_ao.z, input.sky_dir_ao.y));

    if ((camera.render_flags.y & 2u) != 0u) {
        if (material.header.x == 4u) { discard; }
        return experimental_star_nest_sky(d);
    }
    if (material.header.x == 4u) {

        return sky_cloud_color(input, d);
    }
    if ((material.header.w & MATERIAL_FLAG_SKYBOX) == 0u) {

        discard;
    }

    return outer_sky_identity_light(fast_sky_box_raw(d));
}
