// WP01 full source candidate; fast_public.wgsl
// WGSL column vectors represented as Slang rows. Compile with -matrix-layout-row-major.
// Only requested BSP entry points emitted; shared helpers retain original code.
#include "full_compat.slang"
#include "djk_shared/interface__Camera_b89b434d6011.slang"
#include "djk_shared/materials__Material_620f86f64d48.slang"
#include "djk_shared/interface__VertexIn_fb8c6b4c3b4d.slang"

struct VertexOut {
    float4 clip_position : SV_Position;
    [[vk::location(0)]] centroid float2 uv : TEXCOORD0;
    [[vk::location(1)]] centroid float2 lightmap_uv : TEXCOORD1;
    [[vk::location(2)]] float4 color : TEXCOORD2;
    [[vk::location(3)]] float4 sky_dir_ao : TEXCOORD3;
    [[vk::location(4)]] float3 world_position : TEXCOORD4;
    [[vk::location(5)]] float3 world_normal : TEXCOORD5;
    [[vk::location(6)]] nointerpolation uint shell_kind : TEXCOORD6;
    [[vk::location(7)]] float shell_coverage : TEXCOORD7;
};

struct AdditiveVertexOut {
    float4 clip_position : SV_Position;
    [[vk::location(0)]] centroid float2 uv : TEXCOORD0;
    [[vk::location(1)]] centroid float2 additive_uv1 : TEXCOORD1;
    [[vk::location(2)]] float4 color : TEXCOORD2;
    [[vk::location(3)]] centroid float2 additive_uv2 : TEXCOORD3;
    [[vk::location(4)]] float3 world_position : TEXCOORD4;
    [[vk::location(5)]] float3 world_normal : TEXCOORD5;
    [[vk::location(6)]] nointerpolation uint shell_kind : TEXCOORD6;
    [[vk::location(7)]] float shell_coverage : TEXCOORD7;
};
#include "djk_shared/interface__LegacyStampGpu_f977b4c43425.slang"

struct NinjaSnowShading {
    float3 color_scale;
    float3 normal;
    float roughness;
    // Weather ground: absolute snow colour and its cover (0 on authored snow);
    // layer weights the snow normal/roughness over the material (1 on authored snow).
    float3 color;
    float cover;
    float layer;
    // Weather ground: the composite's unlit emissive and UE Specular input.
    float3 emissive;
    float specular;
    // Weather ground: water film left by melted snow (r_snowMelt 2).
    float3 melt_water;
};

struct VanillaWakePlanes {
    float4 info;
    float4 planes[8];
};
#include "djk_shared/simulation__djk_make_NinjaSnowShading_3a78ea083eff.slang"

[[vk::binding(0, 0)]] ConstantBuffer<Camera> camera : register(b0, space0);

[[vk::binding(0, 1)]] Texture2D<float4> base_texture : register(t0, space1);

[[vk::binding(1, 1)]] SamplerState base_sampler : register(s1, space1);

[[vk::binding(2, 1)]] Texture2D<float4> lightmap_texture : register(t2, space1);

[[vk::binding(3, 1)]] SamplerState lightmap_sampler : register(s3, space1);

[[vk::binding(4, 1)]] ConstantBuffer<Material> material : register(b4, space1);

[[vk::binding(5, 1)]] Texture2D<float4> sky_rt : register(t5, space1);

[[vk::binding(6, 1)]] Texture2D<float4> sky_bk : register(t6, space1);

[[vk::binding(7, 1)]] Texture2D<float4> sky_lf : register(t7, space1);

[[vk::binding(8, 1)]] Texture2D<float4> sky_ft : register(t8, space1);

[[vk::binding(9, 1)]] Texture2D<float4> sky_up : register(t9, space1);

[[vk::binding(10, 1)]] Texture2D<float4> sky_dn : register(t10, space1);

[[vk::binding(11, 1)]] SamplerState sky_sampler : register(s11, space1);
#include "djk_shared/helpers__declarations_5d9000469ba1.slang"

[[vk::binding(31, 1)]] SamplerState additive_repeat_sampler : register(s31, space1);

static const uint CLASSIC_FULLBRIGHT = 1u;

static const uint CLASSIC_VERTEX_LIGHT = 2u;

static const uint CLASSIC_LIGHTMAP_ONLY = 4u;

#ifndef DJK_LEGACY_WORLD_ENCODED_BLEND
#define DJK_LEGACY_WORLD_ENCODED_BLEND false
#endif
static const bool LEGACY_WORLD_ENCODED_BLEND = DJK_LEGACY_WORLD_ENCODED_BLEND;

#ifndef DJK_JK2_LEGACY_COLOR
#define DJK_JK2_LEGACY_COLOR false
#endif
static const bool JK2_LEGACY_COLOR = DJK_JK2_LEGACY_COLOR;

static const uint MATERIAL_FLAG_RGB_VERTEX = 0x00000001u;

static const uint MATERIAL_FLAG_IMPLICIT_LIGHTMAP = 0x00000002u;

static const uint MATERIAL_FLAG_VERTEX_LIT = 0x00020000u;

static const uint MATERIAL_FLAG_RGB_ONE_MINUS_VERTEX = 0x00080000u;

static const uint MATERIAL_FLAG_ALPHA_VERTEX = 0x00100000u;

static const uint MATERIAL_FLAG_ALPHA_ONE_MINUS_VERTEX = 0x00200000u;

static const uint MATERIAL_FLAG_EXPLICIT_LIGHTMAP = 0x00800000u;

static const uint MATERIAL_FLAG_HAS_LIGHTMAP = 0x01000000u;

static const uint MATERIAL_FLAG_OPAQUE_STAGE = 0x02000000u;

static const uint MATERIAL_FLAG_RGB_WAVE = 0x08000000u;

static const uint MATERIAL_FLAG_ALPHA_WAVE = 0x10000000u;

static const uint MATERIAL_FLAG_LEGACY_SRGB = 0x20000000u;

static const uint MATERIAL_FLAG_MASK_TEXTURE_ALPHA = 0x40000000u;

static const uint MATERIAL_SURFACE_KIND_MASK = 0x00001f00u;

static const uint MATERIAL_FLAG_SKYBOX = 0x00000001u;

static const uint MATERIAL_FLAG_GLASS = 0x00020000u;

static const uint MATERIAL_FLAG_FOLIAGE_WIND = 0x00040000u;

static const uint MATERIAL_FLAG_BAKED_ADDITIVE = 0x00080000u;

static const uint MATERIAL_FLAG_ADDITIVE_ONE = 0x00200000u;

static const uint MATERIAL_FLAG_ADDITIVE_CLAMP = 0x01000000u;

static const uint MATERIAL_FLAG_REVERSE_LIGHTMAP_DIFFUSE = 0x02000000u;

static const uint MATERIAL_FLAG_VANILLA_WATER_WAKE = 0x04000000u;

static const uint MATERIAL_FLAG_LEGACY_CONSTANT_TINT = 0x08000000u;

static const uint MATERIAL_FLAG_ENCODED_MODULATION = 0x10000000u;

static const uint MATERIAL_FLAG_WORLD_SPECULAR_ALPHA = 0x20000000u;

static const uint MATERIAL_SURFACE_KIND_SHIFT = 8u;
#include "djk_shared/helpers__declarations_cf6d62214218.slang"

static const uint MAX_SURFACE_DEFORMATION_STAMPS = 32u;

static const uint FOOTPRINT_MODE_2D = 1u;

static const uint FOOTPRINT_MODE_3D = 2u;

static const uint FOOTPRINT_MODE_NINJA = 3u;

static const uint FOOTPRINT_MODE_NINJA_COMPOSITE = 4u;

static const uint MATERIAL_SNOW_WORD = 14u;

static const float JKA_MARK_RADIUS = 6.0;

[[vk::binding(21, 1)]] ConstantBuffer<SurfaceDeformationUniform> surface_deformation : register(b21, space1);
#include "djk_shared/helpers__declarations_a0521a005c06.slang"

#define stock_footstep_sampler additive_clamp_sampler
#include "djk_shared/helpers__declarations_f084fec00d18.slang"
#include "djk_shared/helpers__declarations_cf7f9476d6b6.slang"
#include "djk_shared/bsp_material_value.slang"
#include "djk_shared/materials__djk_value_additive_stage1_5475d538b17e.slang"

float tc_stretch_wave(uint kind, float phase);

float world_specular_alpha(float3 position, float3 normal, float3 viewer);

float wave_noise(float t);

float wave_value(uint func, float4 p, float time);

float rgb_wave_glow(uint func, float4 p, float time);

bool jk2_encoded_wave();

float rgb_wave_color(uint func, float4 p, float time);

float shader_stage_time();

float4 apply_wave_gens(float4 color);

float2 apply_tc_mods(float2 base_uv, float3 world_pos);

float2 generated_uv(VertexIn input);

float4 baked_additive_vertex_gain(float4 color, float packed_rgb);

VertexOut fast_world_vertex(VertexIn input, uint instance_index);

VertexIn autosprite_input(VertexIn original);

float3 billboard_oct_decode(float2 e);

VertexIn autosprite2_input(VertexIn original);

VertexIn moved_shader_input(VertexIn original);

float4 legacy_additive_source(float4 source, float waveform, bool has_wave);

float4 encoded_world_output(float4 color);

float4 legacy_rgb_output(float4 color);

bool uses_legacy_constant_tint(uint flags_w);

float4 legacy_constant_sample(float4 texel, float3 rgb, bool encoded_tint);

bool encoded_modulation_stage();

float4 legacy_encoded_modulate(float4 encoded_texel, float4 stage);

float4 base_texel_linear(float4 texel);

float3 legacy_rgb_encode(float3 value);

float3 legacy_rgb_decode(float3 value);

float3 jk2_fast_encode(float3 djk_linear);

float3 jk2_fast_decode(float3 encoded);

float3 implicit_lightmap_rgb(float3 diffuse, float3 lightmap);

float4 classic_three_stage_rgb(VertexOut input);

float additive_time(Material m);

float2 additive_transform_uv(float2 raw, Material m);

float2 additive_untransform_uv(float2 modified, Material m);

AdditiveVertexOut additive_vertex_output(VertexOut base, uint count);

float4 additive_stage_tint(Material m, float4 vertex_color, bool encoded_tint);

float4 additive_weighted_sample(float4 texel, Material m, float4 vertex_color, bool texel_encoded);

float4 additive_fused_contributions(AdditiveVertexOut input, uint count);

float4 competitive_one_stage_lit(VertexOut input, uint classic);

float3 foliage_noise_position(float3 position, float4 wind, float variation);

float3 foliage_wind_position(float3 position, uint material_word, float4 wind);

uint surface_material_id(uint material_word);

bool is_authored_snow(uint material_word);

bool ninja_snow_composite_mode();

float ninja_snow_weight(float3 position);

float3 ninja_snow_vertex_offset(float3 position, float3 normal);
#include "djk_shared/simulation__ninja_snow_material_bf84f2072180.slang"

float4 ninja_snow_apply_albedo(float4 base, NinjaSnowShading snow);

bool xz_inside_bounds(float2 position, float4 bounds);

float3x3 footprint_basis(LegacyStampGpu stamp);

float4 sample_stock_footprint(uint kind, float2 uv);

float4 shade_stock_2d_footprints(float3 world_position, float4 color);

float2 snowflow_uv(float2 world_xz);

float snowflow_falloff(float2 world_xz);

float4 snowflow_sample_uv(float2 uv);

float4 snowflow_sample(float2 world_xz);

float snowflow_hash21(float2 p);

float2 snowflow_grad2(float2 i);

float snowflow_noise2(float2 p);

float snowflow_filtered_height(float2 world_xz);

float3 snowflow_deformed_normal(float3 world_position, float3 base_normal);
#include "djk_shared/simulation__deform_surface_deformation_vertex_568254be9a83.slang"
#include "djk_shared/simulation__surface_deformation_should_discard_d12a8dfd41c7.slang"

float4 shade_snowflow_state(float3 world_position, float4 color);
#include "djk_shared/simulation__shade_surface_deformation_223cde7efa03.slang"

float2 vanilla_wake_uv(float2 uv, float2 slope);


float tc_stretch_wave(uint kind, float phase) {
let x = frac(phase);
    if ((kind == 0u)) { return sin(x * 6.28318530718); }
    if ((kind == 1u)) { return djk_select(djk_select(2.0 - 4.0*x, 4.0*x - 4.0, x >= 0.75), 4.0*x, x < 0.25); }
    if ((kind == 2u)) { return djk_select(-1.0, 1.0, x < 0.5); }
    if ((kind == 3u)) { return x; }
    if ((kind == 4u)) { return 1.0 - x; }
    
    let n0 = floor(phase);
    let t = frac(phase);
    let a = frac(sin(n0 * 127.1) * 43758.5453) * 2.0 - 1.0;
    let b = frac(sin((n0 + 1.0) * 127.1) * 43758.5453) * 2.0 - 1.0;
    return lerp(a, b, t*t*(3.0 - 2.0*t));
}


float world_specular_alpha(float3 position, float3 normal, float3 viewer) {
let light_delta = float3(-960.0, 96.0, -1980.0) - position;
    let view_delta = viewer - position;
    let light = light_delta * rsqrt(max(dot(light_delta, light_delta), 1e-12));
    let view = view_delta * rsqrt(max(dot(view_delta, view_delta), 1e-12));
    let n = normal * rsqrt(max(dot(normal, normal), 1e-12));
    let reflected = 2.0 * dot(n, light) * n - light;
    let l = clamp(dot(reflected, view), 0.0, 1.0);
    let l2 = l * l;
    return floor(l2 * l2 * 255.0) / 255.0;
}
#include "djk_shared/water__wave_noise_5e083e0f1151.slang"


bool jk2_encoded_wave() {
return (camera.render_flags.y & 524288u) != 0u;
}
#include "djk_shared/water__rgb_wave_color_322b25ebbbdb.slang"


float4 apply_wave_gens(float4 color) {
var djk_out = color;
    let time = shader_stage_time();
    if (((material.header.z & MATERIAL_FLAG_RGB_WAVE) != 0u)) {
        let g = rgb_wave_color(material.wave_funcs.x, material.wave_rgb, time);
        djk_out = float4(float3(g), djk_out.a);
    }
    if (((material.header.z & MATERIAL_FLAG_ALPHA_WAVE) != 0u)) {
        djk_out.a = clamp(wave_value(material.wave_funcs.y, material.wave_alpha, time), 0.0, 1.0);
    }
    return djk_out;
}
#include "djk_shared/bsp_tcmods.slang"

uint material_tc_gen() { return material.header.x; }
#include "djk_shared/bsp_tcgen.slang"
#include "djk_shared/interface__baked_additive_vertex_gain_ef6f2f5b2dc5.slang"


VertexOut fast_world_vertex(VertexIn input, uint instance_index) {
VertexOut output = (VertexOut)0;
    let deformation = deform_surface_deformation_vertex(
        input.position,
        input.normal,
        material.header.w,
        instance_index,
        true
    );
    let world_position = foliage_wind_position(deformation.xyz, material.header.w, camera.foliage_wind);
    output.clip_position = mul(float4(world_position, 1.0), camera.view_proj);
    output.uv = generated_uv(input);
    output.lightmap_uv = input.lightmap_uv;
    output.color = input.color;
    if (((material.header.w & MATERIAL_FLAG_BAKED_ADDITIVE) != 0u)) {
        output.color = baked_additive_vertex_gain(input.color, input.lightmap_uv.x);
    }
    if (((material.header.w & MATERIAL_FLAG_WORLD_SPECULAR_ALPHA) != 0u)) {
        output.color.a = world_specular_alpha(world_position, input.normal, camera.camera_pos_time.xyz);
    }
    
    
    
    let cached_static_ao = djk_select(1.0, input.static_ao, (camera.render_flags.y & 1u) != 0u);
    output.sky_dir_ao = float4(world_position - camera.camera_pos_time.xyz, cached_static_ao);
    output.world_position = world_position;
    output.world_normal = surface_deformation_vertex_normal(
        input.position, input.normal, material.header.w, instance_index, true
    );
    
    
    
    
    let shell_kind = djk_select(0u, 1u, instance_index != 0u);
    output.shell_kind = shell_kind | (camera.render_flags.z << 1u);
    output.shell_coverage = deformation.w;
    return output;
}
#include "djk_shared/helpers__autosprite_input_6c4409120281.slang"


[shader("vertex")]
VertexOut vs_autosprite(VertexIn input, uint instance_index : SV_InstanceID) {
return fast_world_vertex(autosprite_input(input), instance_index);
}


[shader("vertex")]
VertexOut vs_autosprite2(VertexIn input, uint instance_index : SV_InstanceID) {
return fast_world_vertex(autosprite2_input(input), instance_index);
}
#include "djk_shared/helpers__moved_shader_input_e63747f82aa1.slang"


[shader("vertex")]
VertexOut vs_move(VertexIn input, uint instance_index : SV_InstanceID) {
return fast_world_vertex(moved_shader_input(input), instance_index);
}


[shader("vertex")]
VertexOut vs_move_legacy(VertexIn input, [[vk::location(6)]] uint legacy_dlight_surface_id : TEXCOORD6, uint instance_index : SV_InstanceID) {
return fast_world_vertex(moved_shader_input(input), instance_index);
}


[shader("vertex")]
VertexOut vs_main(VertexIn input, uint instance_index : SV_InstanceID) {
return fast_world_vertex(input, instance_index);
}

// Match the full world path/OpenJK sky semantics: authored sky BSP polygons are
// an angular visibility mask, while the visible sky itself lives at zFar. In
// reversed-Z, depth 0 is the camera far plane.
[shader("vertex")]
VertexOut vs_sky(VertexIn input, uint instance_index : SV_InstanceID) {
    var output = fast_world_vertex(input, instance_index);
    output.clip_position.z = 0.0;
    return output;
}
#include "djk_shared/helpers__legacy_additive_source_594129e1c150.slang"


float4 legacy_rgb_output(float4 color) {
if (((material.header.z & MATERIAL_FLAG_LEGACY_SRGB) != 0u && !encoded_modulation_stage())) {
        let has_wave = (material.header.z & MATERIAL_FLAG_RGB_WAVE) != 0u && !jk2_encoded_wave();
        var wave = 1.0;
        if ((has_wave)) {
            wave = rgb_wave_glow(material.wave_funcs.x, material.wave_rgb, shader_stage_time());
        }
        let source = legacy_additive_source(color, wave, has_wave);
        if ((LEGACY_WORLD_ENCODED_BLEND)) {
            return float4(legacy_rgb_encode(source.rgb), source.a);
        }
        return source;
    }
    return encoded_world_output(color);
}
#include "djk_shared/helpers__uses_legacy_constant_tint_1d311260b692.slang"
#include "djk_shared/bsp_legacy_constant_sample.slang"


bool encoded_modulation_stage() {
return (material.header.w & MATERIAL_FLAG_ENCODED_MODULATION) != 0u;
}
#include "djk_shared/helpers__legacy_encoded_modulate_354f9b03c5fa.slang"
#include "djk_shared/helpers__jk2_fast_encode_2b0052f16a96.slang"
#include "djk_shared/lighting__implicit_lightmap_rgb_75c089c77bab.slang"


#include "djk_shared/bsp_opaque_stack_blend.slang"

float4 opaque_stack_rgb(VertexOut input, float4 shaded_base) {
    if (((input.shell_kind >> 1u) & CLASSIC_LIGHTMAP_ONLY) != 0u) { return shaded_base; }
    let raw_uv = additive_untransform_uv(input.uv, djk_value_material());
    var color = legacy_rgb_encode(shaded_base.rgb);
    let uv1 = additive_transform_uv(raw_uv, djk_value_additive_stage1());
    float4 texel1 = float4(0.0);
    if ((additive_stage1.header.w & MATERIAL_FLAG_ADDITIVE_CLAMP) != 0u) {
        texel1 = textureSample(sky_rt, additive_clamp_sampler, uv1);
    } else {
        texel1 = textureSample(sky_rt, additive_repeat_sampler, uv1);
    }
    color = opaque_stack_blend(color, texel1, djk_value_additive_stage1(), input.color, false, float3(1.0));
    if (material.deform_move_vector.w > 2.5) {
        let uv2 = additive_transform_uv(raw_uv, djk_value_additive_stage2());
        float4 texel2 = float4(0.0);
        if ((additive_stage2.header.w & MATERIAL_FLAG_ADDITIVE_CLAMP) != 0u) {
            texel2 = textureSample(sky_bk, additive_clamp_sampler, uv2);
        } else {
            texel2 = textureSample(sky_bk, additive_repeat_sampler, uv2);
        }
        color = opaque_stack_blend(color, texel2, djk_value_additive_stage2(), input.color, false, float3(1.0));
    }
    return float4(legacy_rgb_decode(color), 1.0);
}


float4 classic_three_stage_rgb(VertexOut input) {
    if (material.deform_move_vector.w > 1.5) { return opaque_stack_rgb(input, fast_shade_surface(input)); }
let wake_uv = vanilla_wake_uv(input.uv, vanilla_wake_slope(input.world_position, material.header.w, material.header.z, material.header.x));
    
    var diffuse = textureSample(base_texture, base_sampler, wake_uv).rgb;
    if ((ninja_snow_composite_mode() && ((input.shell_kind >> 1u) & CLASSIC_LIGHTMAP_ONLY) == 0u &&
        ninja_snow_receiver_active(input.shell_kind & 1u, material.header.w, material.header.x, material.header.z))) {
        let snow = ninja_snow_material(input.world_position, input.world_normal, camera.camera_pos_time.xyz, camera.camera_forward.xyz);
        diffuse *= snow.color_scale;
    }
    let lightmap = textureSample(lightmap_texture, lightmap_sampler, input.lightmap_uv).rgb;
    let overlay_sample = textureSample(sky_rt, sky_sampler, wake_uv);
    
    let vertex_alpha = clamp(input.color.a * overlay_sample.a, 0.0, 1.0);
    let encoded = lerp(
        legacy_rgb_encode(diffuse) * legacy_rgb_encode(lightmap),
        legacy_rgb_encode(overlay_sample.rgb), vertex_alpha);
    return float4(legacy_rgb_decode(encoded), 1.0);
}


[shader("fragment")]
float4 fs_legacy_srgb_three_stage(VertexOut input) : SV_Target0 {
if (((camera.render_flags.y & (1u << 23u)) != 0u)) {
        return competitive_one_stage_lit(input, input.shell_kind >> 1u);
    }
    let shell_kind = input.shell_kind & 1u;
    if ((surface_deformation_should_discard(input.world_position, material.header.w,
        input.world_normal, shell_kind, input.shell_coverage, input.clip_position.xy, true))) {
        discard;
    }
    return encoded_world_output(classic_three_stage_rgb(input));
}
#include "djk_shared/helpers__additive_time_4f8d97db18c6.slang"
#include "djk_shared/materials__additive_transform_uv_b349fd900803.slang"


AdditiveVertexOut additive_vertex_output(VertexOut base, uint count) {
AdditiveVertexOut djk_out = (AdditiveVertexOut)0;
    djk_out.clip_position = base.clip_position;
    djk_out.uv = base.uv;
    djk_out.color = base.color;
    djk_out.world_position = base.world_position;
    djk_out.world_normal = base.world_normal;
    djk_out.shell_kind = base.shell_kind;
    djk_out.shell_coverage = base.shell_coverage;
    let raw_uv = additive_untransform_uv(base.uv, djk_value_material());
    djk_out.additive_uv1 = additive_transform_uv(raw_uv, djk_value_additive_stage1());
    djk_out.additive_uv2 = float2(0.0);
    if ((count == 3u)) {
        djk_out.additive_uv2 = additive_transform_uv(raw_uv, djk_value_additive_stage2());
    }
    return djk_out;
}


[shader("vertex")]
AdditiveVertexOut vs_additive_fused2(VertexIn input, uint instance_index : SV_InstanceID) {
return additive_vertex_output(fast_world_vertex(input, instance_index), 2u);
}


[shader("vertex")]
AdditiveVertexOut vs_additive_fused3(VertexIn input, uint instance_index : SV_InstanceID) {
return additive_vertex_output(fast_world_vertex(input, instance_index), 3u);
}
#include "djk_shared/materials__additive_stage_tint_bab6cc05a53b.slang"


float4 additive_weighted_sample(float4 texel, Material m, float4 vertex_color, bool texel_encoded) {
float4 djk_sample = (float4)0;
    if (((m.header.w & MATERIAL_FLAG_ENCODED_MODULATION) != 0u)) {
        
        var encoded = texel.rgb;
        if ((!texel_encoded)) { encoded = legacy_rgb_encode(texel.rgb); }
        let tint = additive_stage_tint(m, vertex_color, false);
        djk_sample = float4(encoded * clamp(tint.rgb, float3(0.0), float3(1.0)), texel.a * tint.a);
        if ((!LEGACY_WORLD_ENCODED_BLEND)) { djk_sample = float4(legacy_rgb_decode(djk_sample.rgb), djk_sample.a); }
    } else {
    var linear_texel = texel;
    if ((texel_encoded)) { linear_texel = float4(legacy_rgb_decode(texel.rgb), texel.a); }
    let encoded_tint = uses_legacy_constant_tint(m.header.w);
    djk_sample = legacy_constant_sample(linear_texel, m.color.rgb, encoded_tint) * additive_stage_tint(m, vertex_color, encoded_tint);
    if (((m.header.z & MATERIAL_FLAG_LEGACY_SRGB) != 0u)) {
        let has_wave = (m.header.z & MATERIAL_FLAG_RGB_WAVE) != 0u && !jk2_encoded_wave();
        var wave = 1.0;
        if ((has_wave)) {
            wave = rgb_wave_glow(m.wave_funcs.x, m.wave_rgb, additive_time(m));
        }
        djk_sample = legacy_additive_source(djk_sample, wave, has_wave);
    }
    
    if ((LEGACY_WORLD_ENCODED_BLEND)) {
        djk_sample = float4(legacy_rgb_encode(djk_sample.rgb), djk_sample.a);
    }
    }
    
    
    
    
    let weight = djk_select(djk_sample.a, 1.0, (m.header.w & MATERIAL_FLAG_ADDITIVE_ONE) != 0u);
    return float4(djk_sample.rgb * weight, djk_sample.a * weight);
}


float4 additive_fused_contributions(AdditiveVertexOut input, uint count) {
let base = textureSample(base_texture, base_sampler, vanilla_wake_uv(input.uv, vanilla_wake_slope(input.world_position, material.header.w, material.header.z, material.header.x)));
    var total = additive_weighted_sample(base, djk_value_material(), input.color, encoded_modulation_stage());
    
    
    
    
    let uv1 = vanilla_wake_uv(input.additive_uv1, vanilla_wake_slope(input.world_position, additive_stage1.header.w, additive_stage1.header.z, additive_stage1.header.x));
    if (((additive_stage1.header.w & MATERIAL_FLAG_ADDITIVE_CLAMP) != 0u)) {
        total += additive_weighted_sample(textureSample(sky_rt, additive_clamp_sampler, uv1), djk_value_additive_stage1(), input.color, false);
    } else {
        total += additive_weighted_sample(textureSample(sky_rt, additive_repeat_sampler, uv1), djk_value_additive_stage1(), input.color, false);
    }
    if ((count >= 3u)) {
        let uv2 = vanilla_wake_uv(input.additive_uv2, vanilla_wake_slope(input.world_position, additive_stage2.header.w, additive_stage2.header.z, additive_stage2.header.x));
        if (((additive_stage2.header.w & MATERIAL_FLAG_ADDITIVE_CLAMP) != 0u)) {
            total += additive_weighted_sample(textureSample(sky_bk, additive_clamp_sampler, uv2), djk_value_additive_stage2(), input.color, false);
        } else {
            total += additive_weighted_sample(textureSample(sky_bk, additive_repeat_sampler, uv2), djk_value_additive_stage2(), input.color, false);
        }
    }
    return total;
}


[shader("fragment")]
float4 fs_additive_fused2(AdditiveVertexOut input) : SV_Target0 {
if ((surface_deformation_should_discard(input.world_position, material.header.w,
        input.world_normal, input.shell_kind & 1u, input.shell_coverage, input.clip_position.xy,
        true))) { discard; }
    return additive_fused_contributions(input, 2u);
}


[shader("fragment")]
float4 fs_additive_fused3(AdditiveVertexOut input) : SV_Target0 {
if ((surface_deformation_should_discard(input.world_position, material.header.w, input.world_normal, input.shell_kind & 1u, input.shell_coverage, input.clip_position.xy, true))) { discard; }
    return additive_fused_contributions(input, 3u);
}


float4 competitive_one_stage_lit(VertexOut input, uint classic) {
let texel = base_texel_linear(textureSample(base_texture, base_sampler, input.uv));
    let alpha = texel.a * material.color.a;
    if (((material.params.x > 0.0 && alpha < material.params.x
        || material.params.x < 0.0 && alpha >= -material.params.x))) { discard; }
    let flags = material.header.z;
    let fullbright = (classic & CLASSIC_FULLBRIGHT) != 0u;
    let vertex_lit = (classic & CLASSIC_VERTEX_LIGHT) != 0u;
    let debug_lightmap = (classic & CLASSIC_LIGHTMAP_ONLY) != 0u;
    var light = float3(1.0);
    if ((!fullbright)) {
        if ((vertex_lit)) {
            light = djk_select(input.color.rgb, float3(1.0), debug_lightmap);
        } else if (((flags & (MATERIAL_FLAG_IMPLICIT_LIGHTMAP | MATERIAL_FLAG_HAS_LIGHTMAP)) != 0u && input.lightmap_uv.x >= 0.0)) {
            light = textureSample(lightmap_texture, lightmap_sampler, input.lightmap_uv).rgb;
        } else if (((flags & MATERIAL_FLAG_VERTEX_LIT) != 0u)) {
            light = input.color.rgb;
        }
    }
    if ((debug_lightmap)) { return float4(light, alpha); }
    return float4(texel.rgb * djk_select(light, float3(1.0), (flags & MATERIAL_FLAG_EXPLICIT_LIGHTMAP) != 0u), alpha);
}


[shader("fragment")]
float4 fs_main(VertexOut input) : SV_Target0 {
let shell_kind = input.shell_kind & 1u;
    let classic_flags = input.shell_kind >> 1u;
    if (((camera.render_flags.y & (1u << 23u)) != 0u)) {
        return competitive_one_stage_lit(input, classic_flags);
    }
    if ((surface_deformation_should_discard(
        input.world_position, material.header.w, input.world_normal, shell_kind, input.shell_coverage, input.clip_position.xy, true
    ))) {
        discard;
    }
    if (((material.header.w & MATERIAL_FLAG_GLASS) != 0u)) {
        let to_eye = normalize(camera.camera_pos_time.xyz - input.world_position);
        let facing = abs(dot(normalize(input.world_normal), to_eye));
        let f0 = clamp(material.ocean_color.a, 0.02, 0.18);
        let fresnel = f0 + (1.0 - f0) * pow(1.0 - clamp(facing, 0.0, 1.0), 5.0);
        return float4(lerp(float3(0.65), material.ocean_color.rgb, 0.35), 0.08 + 0.55 * fresnel);
    }
    return legacy_rgb_output(fast_shade_surface(input));
}

float4 fast_shade_surface(VertexOut input) {
    let shell_kind = input.shell_kind & 1u;
    let classic_flags = input.shell_kind >> 1u;
    let classic_fullbright = (classic_flags & CLASSIC_FULLBRIGHT) != 0u;
    let classic_vertex_light = (classic_flags & CLASSIC_VERTEX_LIGHT) != 0u;
    let classic_lightmap_only = (classic_flags & CLASSIC_LIGHTMAP_ONLY) != 0u;
    let explicit_lightmap_stage = (material.header.z & MATERIAL_FLAG_EXPLICIT_LIGHTMAP) != 0u;
    let has_lightmap = (material.header.z & MATERIAL_FLAG_HAS_LIGHTMAP) != 0u;
    let opaque_stage = (material.header.z & MATERIAL_FLAG_OPAQUE_STAGE) != 0u;

    let encoded_tint = uses_legacy_constant_tint(material.header.w);
    var stage_color = float4(djk_select(material.color.rgb, float3(1.0), encoded_tint), material.color.a);
    if (((material.header.z & MATERIAL_FLAG_RGB_VERTEX) != 0u)) {
        stage_color = float4(stage_color.rgb * input.color.rgb, stage_color.a);
    } else if (((material.header.z & MATERIAL_FLAG_RGB_ONE_MINUS_VERTEX) != 0u)) {
        stage_color = float4(
            stage_color.rgb * (float3(1.0) - input.color.rgb),
            stage_color.a);
    }
    if (((material.header.z & MATERIAL_FLAG_ALPHA_VERTEX) != 0u)) {
        stage_color.a = stage_color.a * input.color.a;
    } else if (((material.header.z & MATERIAL_FLAG_ALPHA_ONE_MINUS_VERTEX) != 0u)) {
        stage_color.a = stage_color.a * (1.0 - input.color.a);
    }
    stage_color = apply_wave_gens(stage_color);
    if (((material.header.w & MATERIAL_FLAG_BAKED_ADDITIVE) != 0u)) { stage_color = float4(stage_color.rgb * input.color.rgb, stage_color.a); }

    let wake_slope = vanilla_wake_slope(input.world_position, material.header.w, material.header.z, material.header.x);
    var source_sample = textureSample(base_texture, base_sampler, vanilla_wake_uv(input.uv, wake_slope));

    if ((explicit_lightmap_stage)) {
        if ((classic_fullbright || (classic_vertex_light && classic_lightmap_only))) {
            source_sample = float4(1.0);
        } else if ((classic_vertex_light)) {
            source_sample = float4(input.color.rgb, source_sample.a);
        }
    }

    if ((classic_lightmap_only && has_lightmap
        && !explicit_lightmap_stage
        && (material.header.z & MATERIAL_FLAG_IMPLICIT_LIGHTMAP) == 0u)) {
        if ((opaque_stage)) {
            source_sample = float4(1.0);
            stage_color = float4(1.0);
        } else {
            discard;
        }
    }

    float4 base = (float4)0;
    if ((encoded_modulation_stage())) {
        base = legacy_encoded_modulate(source_sample, stage_color);
    } else {
        base = legacy_constant_sample(source_sample, material.color.rgb, encoded_tint) * stage_color;
    }
    if ((!classic_lightmap_only && ninja_snow_receiver_active(shell_kind, material.header.w, material.header.x, material.header.z))) {
        let snow = ninja_snow_material(input.world_position, input.world_normal, camera.camera_pos_time.xyz, camera.camera_forward.xyz);
        base = ninja_snow_apply_albedo(base, snow);
    }
    
    
    
    
    let mask_alpha = djk_select(base.a, source_sample.a * material.color.a,
        (material.header.z & MATERIAL_FLAG_MASK_TEXTURE_ALPHA) != 0u);
    if (((material.params.x > 0.0 && mask_alpha < material.params.x || material.params.x < 0.0 && mask_alpha >= -material.params.x))) {
        discard;
    }

    
    
    
    if (((material.header.z & MATERIAL_FLAG_IMPLICIT_LIGHTMAP) != 0u && input.lightmap_uv.x >= 0.0)) {
        var lightmap_color = textureSample(lightmap_texture, lightmap_sampler, input.lightmap_uv).rgb;
        if ((classic_fullbright)) {
            lightmap_color = float3(1.0);
        } else if ((classic_vertex_light)) {
            lightmap_color = djk_select(input.color.rgb, float3(1.0), classic_lightmap_only);
        }
        if ((classic_lightmap_only)) {
            base = float4(lightmap_color, base.a);
        } else {
            base = float4(implicit_lightmap_rgb(base.rgb, lightmap_color), base.a);
        }
    }

    if ((classic_lightmap_only && (material.header.z & MATERIAL_FLAG_VERTEX_LIT) != 0u && !has_lightmap)) {
        base = float4(djk_select(input.color.rgb, float3(1.0), classic_vertex_light), base.a);
    }

    
    if ((classic_flags == 0u
        && (material.header.x == 1u || (material.header.z & MATERIAL_FLAG_IMPLICIT_LIGHTMAP) != 0u || (material.header.z & MATERIAL_FLAG_VERTEX_LIT) != 0u))) {
        let static_ao = clamp(input.sky_dir_ao.w, 0.0, 1.0);
        base = float4(base.rgb * static_ao, base.a);
    }
    let result = shade_surface_deformation(
        input.world_position,
        input.world_normal,
        material.header.w,
        material.header.x,
        shell_kind,
        input.shell_coverage,
        base
    );
    return result;
}


float2 sky_uv(float s, float t) {
    // Quake 3 MakeSkyVec maps [-1,1] to [0,1] and flips T. Keep a tiny
    // inset to avoid bilinear/trilinear sampling across a face edge.
    return clamp(float2((s + 1.0) * 0.5, (1.0 - t) * 0.5), float2(0.001), float2(0.999));
}

// Cloud layer of a sky shader (R_InitSkyTexCoords). The view direction `d`
// (JKA axes, z up) is projected onto a spherical shell `height` above a
// 4096-unit-radius ground sphere, and the direction from the sphere's centre to
// that point gives the base coordinates as two angles in radians. The stage's
// tcMods are then applied on top, exactly like any other stage.
float2 sky_cloud_uv(float3 d, float height) {
    let radius = 4096.0;
    let dd = dot(d, d);
    let discriminant = d.z * d.z * radius * radius + dd * (2.0 * radius * height + height * height);
    let p = (-2.0 * d.z * radius + 2.0 * sqrt(discriminant)) / (2.0 * dd);
    var v = d * p;
    v.z = v.z + radius;
    v = normalize(v);
    return float2(acos(clamp(v.x, -1.0, 1.0)), acos(clamp(v.y, -1.0, 1.0)));
}

float4 sky_cloud_color(VertexOut input, float3 d) {
    // The engine never draws clouds on the bottom face of the sky box.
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
    let base = textureSample(base_texture, base_sampler, uv) * stage_color;
    if (material.params.x > 0.0 && base.a < material.params.x || material.params.x < 0.0 && base.a >= -material.params.x) {
        discard;
    }
    return base;
}

// tr_sky.cpp draws the outer box with glColor3f(identityLight); pre-compensate the output
// overbright gain. Bit 17: JK2 SDR (encoded-space halve), bit 18: linear halve.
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

float4 fast_sky_box_raw(float3 d) {
    let a = abs(d);
    if (a.x >= a.y && a.x >= a.z) {
        if (d.x >= 0.0) {
            return textureSample(sky_rt, sky_sampler, sky_uv(-d.y / a.x, d.z / a.x));
        }
        return textureSample(sky_lf, sky_sampler, sky_uv(d.y / a.x, d.z / a.x));
    }
    if (a.y >= a.x && a.y >= a.z) {
        if (d.y >= 0.0) {
            return textureSample(sky_bk, sky_sampler, sky_uv(d.x / a.y, d.z / a.y));
        }
        return textureSample(sky_ft, sky_sampler, sky_uv(-d.x / a.y, d.z / a.y));
    }
    if (d.z >= 0.0) {
        return textureSample(sky_up, sky_sampler, sky_uv(-d.y / a.z, -d.x / a.z));
    }
    return textureSample(sky_dn, sky_sampler, sky_uv(-d.y / a.z, d.x / a.z));
}
#include "djk_shared/helpers__star_nest_display_to_linear_608aedbc861f.slang"

[shader("fragment")]
float4 fs_sky(VertexOut input) : SV_Target0 {
    // Convert the renderer's [x,z,-y] direction back to JKA coordinates.
    let d = normalize(float3(input.sky_dir_ao.x, -input.sky_dir_ao.z, input.sky_dir_ao.y));
    // The runtime override replaces sky cubemaps AND authored sky-cloud stages.
    // World geometry is never touched. Restore the OpenJK sky on the next frame
    // by switching this bit off; this requires no pipeline rebuild.
    if ((camera.render_flags.y & 2u) != 0u) {
        if (material.header.x == 4u) { discard; }
        return experimental_star_nest_sky(d);
    }
    if (material.header.x == 4u) {
        // A cloud-layer stage of the sky shader (tcGen sky cloud).
        return sky_cloud_color(input, d);
    }
    if ((material.header.w & MATERIAL_FLAG_SKYBOX) == 0u) {
        // skyParms "-" has no outerbox. OpenJK draws no skybox here, so leave
        // the scene clear color visible (global-fog color when the BSP has one).
        discard;
    }

    return outer_sky_identity_light(fast_sky_box_raw(d));
}


[shader("fragment")]
float4 fs_wireframe() : SV_Target0 {
return float4(0.0, 1.0, 0.0, 1.0);
}
#include "djk_shared/simulation__foliage_noise_position_24eeabd9dec9.slang"
#include "djk_shared/materials__surface_material_id_240cf84f3f14.slang"


float3 ninja_snow_vertex_offset(float3 position, float3 normal) {
return float3(0.0);
}
#include "djk_shared/simulation__ninja_snow_material_ffdfaa6a4b91.slang"
#include "djk_shared/simulation__snowflow_uv_f22a6b55e35d.slang"


float4 snowflow_sample(float2 world_xz) {
return snowflow_sample_uv(snowflow_uv(world_xz));
}
#include "djk_shared/simulation__snowflow_hash21_07f41a2353a9.slang"
#include "djk_shared/simulation__snowflow_filtered_height_03ebb2f51aee.slang"
#include "djk_shared/simulation__surface_deformation_should_discard_539f2af35a6e.slang"
